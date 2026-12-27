//! 输入守护的内核级测试：用 uinput 造一个“物理鼠标”，经真正的守护进程转发，再以旁观者身份读虚拟鼠标。
//! 会独占系统里的全部鼠标，所以只在虚拟机里运行（scripts/linux/kernel-test.sh）；
//! 只有设了 `MOUSETROKE_KERNEL_TEST=1` 才会运行。
#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
fn main() {
    linux::main();
}

#[cfg(target_os = "linux")]
mod linux {
    use mousetroke_linux::guard::{self, Button, Client, FromGuard, Inject, Notice};
    use std::fs::{File, OpenOptions};
    use std::io::{Read, Write};
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::OpenOptionsExt;
    use std::time::{Duration, Instant};

    const KEY: u16 = 1;
    const REL: u16 = 2;
    const L: u16 = 0x110;
    const R: u16 = 0x111;
    const SIDE: u16 = 0x113;
    const HI_RES: u16 = 11;
    type Ev = (u16, u16, i32);

    pub fn main() {
        if std::env::args().nth(1).as_deref() == Some("input-guard") {
            return guard::serve_stdin().unwrap();
        }
        if std::env::var("MOUSETROKE_KERNEL_TEST").as_deref() != Ok("1") {
            println!("跳过：只在虚拟机里运行（MOUSETROKE_KERNEL_TEST=1）");
            return;
        }
        if std::env::args().nth(1).as_deref() == Some("main-stub") {
            return main_stub();
        }
        let tests: &[(&str, fn())] = &[
            ("转发的事件序列与原始一致", events_are_forwarded_unchanged),
            ("吞下、补发单击与补发拖动", swallow_and_replay),
            ("守护被杀后松开按键并自动恢复", guard_killed),
            ("守护被暂停后由主进程结束", guard_stopped),
            ("主进程不答复时放行并释放", main_unresponsive),
            ("主进程被杀后释放", main_killed),
            ("按住时拔出再插入", unplug_while_pressed),
            ("左右键同按 3 秒后保持释放", emergency_release),
            ("启动时按着键则等松开再独占", grab_waits_for_release),
            ("停止与恢复独占", grab_off_and_on),
        ];
        for (name, test) in tests {
            let start = Instant::now();
            test();
            println!("通过 {name}（{:.1}s）", start.elapsed().as_secs_f32());
        }
        println!("全部 {} 项通过", tests.len());
    }

    fn client() -> Client {
        Client::new(std::env::current_exe().unwrap(), &["input-guard"])
    }

    /// 被 `main_killed` 杀掉的假主进程。
    fn main_stub() {
        let mut client = client();
        client.set_grab(true);
        loop {
            client.poll(Instant::now(), &mut Vec::new());
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    // ---------------------------------------------------------------- 设备

    fn ioctl(file: &File, request: u64, arg: u64) {
        let result = unsafe { libc::ioctl(file.as_raw_fd(), request as _, arg) };
        assert!(result >= 0, "ioctl {request:#x}: {}", std::io::Error::last_os_error());
    }

    fn send(mut file: &File, events: &[Ev]) {
        let mut bytes = Vec::new();
        for (kind, code, value) in events.iter().chain(&[(0, 0, 0)]) {
            bytes.extend([0; 16]);
            bytes.extend(kind.to_ne_bytes());
            bytes.extend(code.to_ne_bytes());
            bytes.extend(value.to_ne_bytes());
        }
        file.write_all(&bytes).unwrap();
    }

    fn event_nodes() -> Vec<std::path::PathBuf> {
        let mut nodes: Vec<_> = std::fs::read_dir("/dev/input").into_iter().flatten().flatten().map(|e| e.path())
            .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("event")).collect();
        nodes.sort();
        nodes
    }

    fn open_node(path: &std::path::Path) -> Option<File> {
        OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(path).ok()
    }

    fn text(file: &File, nr: u64) -> String {
        let mut buffer = [0u8; 80];
        let n = unsafe { libc::ioctl(file.as_raw_fd(), (2 << 30 | 80 << 16 | 0x45 << 8 | nr) as _, buffer.as_mut_ptr()) };
        String::from_utf8_lossy(&buffer[..n.max(1) as usize - 1]).into_owned()
    }

    /// 最新出现的、名称与 phys 前缀符合的设备。
    fn find(name: &str, virtual_one: bool) -> Option<File> {
        event_nodes().iter().filter_map(|p| open_node(p)).filter(|f| text(f, 6) == name && text(f, 7).starts_with("mousetroke/") == virtual_one).last()
    }

    fn until<T>(what: &str, limit: Duration, mut step: impl FnMut() -> Option<T>) -> T {
        let start = Instant::now();
        loop {
            if let Some(value) = step() {
                return value;
            }
            assert!(start.elapsed() < limit, "超时：{what}");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    struct Physical {
        output: File,
        /// 旁观者打开的物理设备：读得到事件说明没有被独占。
        watch: File,
        name: String,
    }

    impl Physical {
        fn plug(name: &str) -> Self {
            let output = OpenOptions::new().write(true).open("/dev/uinput").unwrap();
            let set = |nr: u64, value: u64| ioctl(&output, 1 << 30 | 4 << 16 | 0x55 << 8 | nr, value);
            set(100, KEY as u64);
            set(100, REL as u64);
            (L..L + 5).for_each(|k| set(101, k as u64));
            [0, 1, 6, 8, HI_RES as u64, 12].into_iter().for_each(|r| set(102, r));
            let mut setup = [0u8; 92];
            setup[..8].copy_from_slice(&[3, 0, 0x6d, 4, 0x82, 0xc0, 1, 0]);
            setup[8..8 + name.len()].copy_from_slice(name.as_bytes());
            ioctl(&output, 1 << 30 | 92 << 16 | 0x55 << 8 | 3, setup.as_ptr() as u64);
            ioctl(&output, 0x55 << 8 | 1, 0);
            let watch = until("物理设备节点", Duration::from_secs(5), || find(name, false));
            Self { output, watch, name: name.into() }
        }
        fn send(&self, events: &[Ev]) {
            send(&self.output, events);
        }
        fn key(&self, code: u16, down: bool) {
            self.send(&[(KEY, code, down as i32)]);
        }
        /// 物理鼠标是否直通（桌面能直接收到）。
        fn is_direct(&self) -> bool {
            read(&self.watch);
            self.send(&[(REL, 0, 1)]);
            std::thread::sleep(Duration::from_millis(20));
            !read(&self.watch).is_empty()
        }
        fn virtual_mouse(&self) -> File {
            until("虚拟鼠标", Duration::from_secs(5), || find(&self.name, true))
        }
    }

    fn read(mut file: &File) -> Vec<Ev> {
        let mut out = Vec::new();
        let mut buffer = [0u8; 24 * 64];
        while let Ok(n) = file.read(&mut buffer) {
            for raw in buffer[..n].chunks_exact(24) {
                let half = |i: usize| u16::from_ne_bytes([raw[i], raw[i + 1]]);
                if half(16) != 0 {
                    out.push((half(16), half(18), i32::from_ne_bytes(raw[20..24].try_into().unwrap())));
                }
            }
        }
        out
    }

    // ---------------------------------------------------------------- 主进程

    struct Rig {
        client: Client,
        notices: Vec<Notice>,
    }

    impl Rig {
        fn start(watch: u32) -> Self {
            let mut client = client();
            client.set_watch(watch);
            client.set_grab(true);
            Self { client, notices: Vec::new() }
        }
        fn poll(&mut self) {
            self.client.poll(Instant::now(), &mut self.notices);
        }
        fn wait_for(&mut self, what: &str, limit: u64, mut pick: impl FnMut(&Notice) -> bool) -> Notice {
            until(what, Duration::from_secs(limit), || {
                self.poll();
                let index = self.notices.iter().position(&mut pick)?;
                Some(self.notices.drain(..=index).last().unwrap())
            })
        }
        fn grabbed(&mut self) {
            self.wait_for("独占鼠标", 15, |n| matches!(n, Notice::Guard(FromGuard::Mice(1))));
        }
        fn answer_down(&mut self, code: u16, swallow: bool) {
            let notice = self.wait_for("按下", 3, |n| matches!(n, Notice::Guard(FromGuard::Down { .. })));
            let Notice::Guard(FromGuard::Down { seq, button }) = notice else { unreachable!() };
            assert_eq!(button, Button(code));
            self.client.verdict(seq, swallow);
        }
        /// 收集旁观者读到的事件，直到数量足够。
        fn collect(&mut self, file: &File, count: usize) -> Vec<Ev> {
            let mut events = Vec::new();
            until("虚拟鼠标事件", Duration::from_secs(3), || {
                self.poll();
                events.extend(read(file));
                (events.len() >= count).then_some(())
            });
            std::thread::sleep(Duration::from_millis(20));
            events.extend(read(file));
            events
        }
    }

    const WATCH_RIGHT: u32 = 2;

    // ---------------------------------------------------------------- 用例

    fn events_are_forwarded_unchanged() {
        let mouse = Physical::plug("t-forward");
        let mut rig = Rig::start(WATCH_RIGHT);
        rig.grabbed();
        let output = mouse.virtual_mouse();
        assert!(!mouse.is_direct());
        rig.collect(&output, 1);
        let frames: &[&[Ev]] = &[
            &[(KEY, L, 1)], &[(KEY, L, 0)], &[(KEY, L, 1)], &[(KEY, L, 0)], // 双击
            &[(KEY, L, 1)], &[(REL, 0, 7), (REL, 1, -3)], &[(REL, 0, 2)], &[(KEY, L, 0)], // 拖动
            &[(REL, HI_RES, 30)], &[(REL, 8, 1), (REL, HI_RES, 90)], &[(REL, 6, -1), (REL, 12, -120)], // 滚轮
            &[(KEY, SIDE, 1)], &[(KEY, SIDE, 0)],
        ];
        frames.iter().for_each(|f| mouse.send(f));
        let expected: Vec<Ev> = frames.concat();
        assert_eq!(rig.collect(&output, expected.len()), expected);
    }

    fn swallow_and_replay() {
        let mouse = Physical::plug("t-replay");
        let mut rig = Rig::start(WATCH_RIGHT);
        rig.grabbed();
        let output = mouse.virtual_mouse();
        // 放行的右键
        mouse.key(R, true);
        rig.answer_down(R, false);
        mouse.key(R, false);
        assert_eq!(rig.collect(&output, 2), [(KEY, R, 1), (KEY, R, 0)]);
        // 吞下后移动照常转发，再补发单击
        mouse.key(R, true);
        rig.answer_down(R, true);
        mouse.send(&[(REL, 0, 9)]);
        mouse.key(R, false);
        rig.wait_for("抬起", 3, |n| *n == Notice::Guard(FromGuard::Up(Button(R))));
        rig.client.inject(Button(R), Inject::Click);
        assert_eq!(rig.collect(&output, 3), [(REL, 0, 9), (KEY, R, 1), (KEY, R, 0)]);
        // 按住不动：补发按下，抬起随物理键
        mouse.key(R, true);
        rig.answer_down(R, true);
        rig.client.inject(Button(R), Inject::Down);
        assert_eq!(rig.collect(&output, 1), [(KEY, R, 1)]);
        mouse.key(R, false);
        assert_eq!(rig.collect(&output, 1), [(KEY, R, 0)]);
    }

    fn guard_killed() {
        let mouse = Physical::plug("t-kill");
        let mut rig = Rig::start(WATCH_RIGHT);
        rig.grabbed();
        let output = mouse.virtual_mouse();
        mouse.key(L, true);
        assert_eq!(rig.collect(&output, 1), [(KEY, L, 1)]);
        let old = rig.client.pid().unwrap();
        unsafe { libc::kill(old as i32, libc::SIGKILL) };
        until("物理鼠标直通", Duration::from_secs(2), || mouse.is_direct().then_some(()));
        mouse.key(L, false);
        rig.grabbed();
        assert_ne!(rig.client.pid().unwrap(), old);
        assert!(!mouse.is_direct());
    }

    fn guard_stopped() {
        let mouse = Physical::plug("t-stop");
        let mut rig = Rig::start(WATCH_RIGHT);
        rig.grabbed();
        let old = rig.client.pid().unwrap();
        unsafe { libc::kill(old as i32, libc::SIGSTOP) };
        let start = Instant::now();
        rig.wait_for("守护重启", 5, |n| *n == Notice::Guard(FromGuard::Reset));
        println!("  暂停到恢复直通 {:.2}s", start.elapsed().as_secs_f32());
        assert!(mouse.is_direct());
        rig.grabbed();
    }

    fn main_unresponsive() {
        let mouse = Physical::plug("t-hang");
        let mut rig = Rig::start(WATCH_RIGHT);
        rig.grabbed();
        let output = mouse.virtual_mouse();
        let mut events = Vec::new();
        // 不再调用 poll，相当于主进程卡住
        for _ in 0..3 {
            mouse.key(R, true);
            mouse.key(R, false);
            std::thread::sleep(Duration::from_millis(150)); // 同一次卡顿内的连点只算一次
            events.extend(read(&output)); // 虚拟鼠标销毁后就读不到了
        }
        until("物理鼠标直通", Duration::from_secs(3), || {
            events.extend(read(&output));
            mouse.is_direct().then_some(())
        });
        events.retain(|e| e.0 == KEY);
        assert!(events.len() >= 4 && events.chunks(2).all(|c| c == [(KEY, R, 1), (KEY, R, 0)]), "{events:?}");
        // 恢复响应后自动重新开始
        rig.grabbed();
    }

    fn main_killed() {
        let mouse = Physical::plug("t-main");
        let mut stub = std::process::Command::new(std::env::current_exe().unwrap()).arg("main-stub").spawn().unwrap();
        until("独占鼠标", Duration::from_secs(15), || (!mouse.is_direct()).then_some(()));
        let output = mouse.virtual_mouse();
        read(&output);
        mouse.key(L, true);
        until("按下", Duration::from_secs(2), || read(&output).contains(&(KEY, L, 1)).then_some(()));
        stub.kill().unwrap();
        stub.wait().unwrap();
        until("物理鼠标直通", Duration::from_secs(2), || mouse.is_direct().then_some(()));
        until("虚拟鼠标消失", Duration::from_secs(2), || find("t-main", true).is_none().then_some(()));
    }

    fn unplug_while_pressed() {
        let mouse = Physical::plug("t-unplug");
        let mut rig = Rig::start(WATCH_RIGHT);
        rig.grabbed();
        let output = mouse.virtual_mouse();
        mouse.key(R, true);
        rig.answer_down(R, true);
        rig.client.inject(Button(R), Inject::Down);
        assert_eq!(rig.collect(&output, 1), [(KEY, R, 1)]);
        drop(mouse);
        // 内核在设备消失前会补发抬起，但守护不一定来得及读到
        rig.wait_for("抬起或取消", 3, |n| [Notice::Guard(FromGuard::Up(Button(R))), Notice::Guard(FromGuard::Reset)].contains(n));
        rig.wait_for("没有鼠标", 3, |n| *n == Notice::Guard(FromGuard::Mice(0)));
        let mouse = Physical::plug("t-unplug");
        rig.grabbed();
        let output = mouse.virtual_mouse();
        mouse.key(L, true);
        mouse.key(L, false);
        assert_eq!(rig.collect(&output, 2), [(KEY, L, 1), (KEY, L, 0)]);
    }

    fn emergency_release() {
        let mouse = Physical::plug("t-panic");
        let mut rig = Rig::start(WATCH_RIGHT);
        rig.grabbed();
        mouse.key(L, true);
        mouse.key(R, true);
        rig.answer_down(R, true);
        rig.wait_for("紧急释放", 6, |n| *n == Notice::Emergency);
        mouse.key(L, false);
        mouse.key(R, false);
        // 不会自己重新独占
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(2) {
            rig.poll();
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(rig.client.pid().is_none() && mouse.is_direct());
        rig.client.resume();
        rig.grabbed();
        assert!(!mouse.is_direct());
    }

    fn grab_waits_for_release() {
        let mouse = Physical::plug("t-held");
        mouse.key(L, true);
        let mut rig = Rig::start(WATCH_RIGHT);
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(2) {
            rig.poll();
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(mouse.is_direct());
        mouse.key(L, false);
        assert!(read(&mouse.watch).contains(&(KEY, L, 0)) || { std::thread::sleep(Duration::from_millis(20)); read(&mouse.watch).contains(&(KEY, L, 0)) });
        rig.grabbed();
        assert!(!mouse.is_direct());
    }

    fn grab_off_and_on() {
        let mouse = Physical::plug("t-toggle");
        let mut rig = Rig::start(WATCH_RIGHT);
        rig.grabbed();
        let output = mouse.virtual_mouse();
        mouse.key(L, true);
        assert_eq!(rig.collect(&output, 1), [(KEY, L, 1)]);
        rig.client.set_grab(false);
        assert_eq!(rig.collect(&output, 1), [(KEY, L, 0)]);
        assert!(mouse.is_direct());
        mouse.key(L, false);
        rig.client.set_grab(true);
        rig.grabbed();
        // 虚拟鼠标没有重建，桌面不用重新识别
        read(&output);
        mouse.send(&[(REL, 0, 4)]);
        assert_eq!(rig.collect(&output, 1), [(REL, 0, 4)]);
    }
}
