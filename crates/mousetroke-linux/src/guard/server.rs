//! 守护进程的主循环：单线程 `poll`，没有事件时完全休眠。
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::device::{Mouse, Virtual};
use super::protocol::{Channel, ExitReason, FromGuard, ToGuard};
use super::router::{MouseId, Out, Router};

const INPUT_DIR: &str = "/dev/input";
/// 新建虚拟鼠标后，等桌面打开它再独占物理鼠标，否则这段时间的移动会丢。
const SETTLE: Duration = Duration::from_millis(500);

struct Slot {
    id: MouseId,
    path: PathBuf,
    identity: ([u8; 8], String),
    /// 停止独占时关闭物理设备，但保留虚拟鼠标，恢复时不必让桌面重新识别。
    mouse: Option<Mouse>,
    grabbed: bool,
    ready_at: Instant,
    output: Virtual,
}

struct Server {
    channel: Channel,
    router: Router,
    slots: Vec<Slot>,
    next_id: MouseId,
    grab: bool,
    watcher: OwnedFd,
    reported: u32,
    buttons_held: bool,
}

/// 从标准输入取得已连接的 socket 并运行（`mousetroke input-guard`）。
pub fn serve_stdin() -> io::Result<()> {
    // 安全：标准输入由启动者设为 socket，本进程此后不再以其他方式使用它。
    serve(unsafe { UnixStream::from_raw_fd(0) })
}

/// 运行到对方断开、紧急释放或对方失去响应为止。返回后所有鼠标都已释放。
pub fn serve(stream: UnixStream) -> io::Result<()> {
    let mut server = Server {
        channel: Channel::new(stream)?,
        router: Router::default(),
        slots: Vec::new(),
        next_id: 1,
        grab: false,
        watcher: watch_input_dir()?,
        reported: 0,
        buttons_held: false,
    };
    let result = server.run();
    // 先发抬起再销毁虚拟设备：设备消失后，来不及读的事件会一起丢掉
    server.release_all();
    match result {
        Ok(Some(reason)) => {
            let _ = server.channel.send(FromGuard::Exiting(reason));
            Ok(())
        }
        Ok(None) => Ok(()),
        // 主进程刚好在我们发消息时退出
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(e) => Err(e),
    }
}

fn watch_input_dir() -> io::Result<OwnedFd> {
    // 安全：返回值检查后才接管；路径是以 NUL 结尾的常量。
    unsafe {
        let fd = libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC);
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        let fd = OwnedFd::from_raw_fd(fd);
        // IN_ATTRIB：udev 稍后才授予访问权限
        if libc::inotify_add_watch(fd.as_raw_fd(), c"/dev/input".as_ptr(), libc::IN_CREATE | libc::IN_DELETE | libc::IN_ATTRIB) < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(fd)
    }
}

impl Server {
    fn run(&mut self) -> io::Result<Option<ExitReason>> {
        loop {
            let now = Instant::now();
            self.router.tick(now);
            for index in 0..self.slots.len() {
                self.try_grab(index, now);
            }
            if let Some(reason) = self.flush()? {
                return Ok(Some(reason));
            }
            self.report_mice()?;

            let mut fds = vec![poll_fd(self.channel.stream.as_raw_fd()), poll_fd(self.watcher.as_raw_fd())];
            fds.extend(self.slots.iter().map(|s| poll_fd(s.mouse.as_ref().map_or(-1, Mouse::fd))));
            self.wait(&mut fds, now)?;

            let now = Instant::now();
            // 先处理主进程的答复，再读新的鼠标事件
            if fds[0].revents != 0 && !self.commands(now)? {
                return Ok(None);
            }
            let mut unplugged = Vec::new();
            for (slot, fd) in self.slots.iter_mut().zip(&fds[2..]) {
                let Some(mouse) = slot.mouse.as_mut().filter(|_| fd.revents != 0) else { continue };
                let mut items = Vec::new();
                let result = mouse.read(&mut items);
                if slot.grabbed {
                    for item in items {
                        self.router.input(slot.id, item, now);
                    }
                }
                if result.is_err() {
                    unplugged.push(slot.id);
                    self.router.remove(slot.id, now);
                }
            }
            if fds[1].revents != 0 {
                drain(&self.watcher);
            }
            if !unplugged.is_empty() || fds[1].revents != 0 {
                // 虚拟键的抬起要在虚拟设备销毁之前写出去
                if let Some(reason) = self.flush()? {
                    return Ok(Some(reason));
                }
                self.slots.retain(|s| !unplugged.contains(&s.id));
                self.rescan();
            }
        }
    }

    fn wait(&self, fds: &mut [libc::pollfd], now: Instant) -> io::Result<()> {
        let settling = self.slots.iter().filter(|s| s.mouse.is_some() && !s.grabbed && s.ready_at > now).map(|s| s.ready_at);
        let timeout = settling.chain(self.router.deadline()).min().map_or(-1, |t| {
            // 向上取整，避免提前醒来空转
            t.saturating_duration_since(now).as_micros().div_ceil(1000) as libc::c_int
        });
        // 安全：指针和长度来自同一个切片；fd 为 -1 的项会被忽略。
        let result = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, timeout) };
        if result < 0 {
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::Interrupted {
                return Err(error);
            }
            fds.iter_mut().for_each(|f| f.revents = 0);
        }
        Ok(())
    }

    /// 返回 false 表示主进程已断开。
    fn commands(&mut self, now: Instant) -> io::Result<bool> {
        let mut messages = Vec::new();
        let connected = self.channel.receive(&mut messages).is_ok();
        for message in messages {
            match message {
                ToGuard::Grab(true) if !self.grab => {
                    self.grab = true;
                    self.rescan();
                }
                ToGuard::Grab(true) => {}
                ToGuard::Grab(false) => {
                    self.grab = false;
                    self.release_all();
                }
                ToGuard::Watch(mask) => self.router.set_watch(mask),
                ToGuard::Verdict { seq, swallow } => self.router.verdict(seq, swallow, now),
                ToGuard::Inject(button, how) => self.router.inject(button, how),
                ToGuard::Ping => self.channel.send(FromGuard::Pong)?,
            }
        }
        Ok(connected)
    }

    /// 松开全部虚拟键并关闭物理鼠标（关闭即解除独占）。
    fn release_all(&mut self) {
        let now = Instant::now();
        for index in 0..self.slots.len() {
            self.router.remove(self.slots[index].id, now);
        }
        let _ = self.flush();
        for slot in &mut self.slots {
            slot.mouse = None;
            slot.grabbed = false;
        }
    }

    /// 通知发不出去也写完其余事件：停止独占时虚拟鼠标还留着，漏掉抬起就会一直按着。
    fn flush(&mut self) -> io::Result<Option<ExitReason>> {
        let mut told = Ok(());
        for out in self.router.take() {
            match out {
                Out::Emit(id, events) => {
                    if let Some(slot) = self.slots.iter_mut().find(|s| s.id == id) {
                        slot.output.emit(&events)?;
                    }
                }
                Out::Tell(message) if told.is_ok() => told = self.channel.send(message),
                Out::Tell(_) => {}
                Out::Quit(reason) => return Ok(Some(reason)),
            }
        }
        // 拖动时不触发角落。左键等直接放行的键也计入，不等主进程裁决。
        if self.buttons_held != self.router.buttons_held() {
            self.buttons_held = self.router.buttons_held();
            self.channel.send(FromGuard::ButtonsHeld(self.buttons_held))?;
        }
        told.map(|()| None)
    }

    fn try_grab(&mut self, index: usize, now: Instant) {
        let slot = &mut self.slots[index];
        let Some(mouse) = slot.mouse.as_mut().filter(|_| !slot.grabbed && now >= slot.ready_at) else { return };
        match mouse.try_grab() {
            Ok(grabbed) => slot.grabbed = grabbed,
            Err(e) => {
                // 被其他程序独占等：放弃这个鼠标，它照常直通
                eprintln!("mousetroke input-guard: {}: {e}", slot.path.display());
                slot.mouse = None;
            }
        }
    }

    fn report_mice(&mut self) -> io::Result<()> {
        let count = self.slots.iter().filter(|s| s.grabbed).count() as u32;
        if count != self.reported {
            self.reported = count;
            self.channel.send(FromGuard::Mice(count))?;
        }
        Ok(())
    }

    /// 与 /dev/input 的现状对齐：去掉已拔出的，打开新插入的。
    fn rescan(&mut self) {
        if !self.grab {
            return;
        }
        self.slots.retain(|s| s.mouse.is_some() || s.path.exists());
        let Ok(entries) = std::fs::read_dir(INPUT_DIR) else { return };
        for path in entries.flatten().map(|e| e.path()) {
            if !path.file_name().is_some_and(|n| n.to_string_lossy().starts_with("event")) {
                continue;
            }
            self.open(&path);
        }
    }

    fn open(&mut self, path: &Path) {
        if self.slots.iter().any(|s| s.path == path && s.mouse.is_some()) {
            return;
        }
        // 没有权限的节点（键盘等）很常见，不算错误
        let Ok(Some(mouse)) = Mouse::open(path) else { return };
        let Ok(identity) = mouse.identity() else { return };
        // 停止独占期间保留的虚拟鼠标，仍是同一个鼠标才接着用
        if let Some(slot) = self.slots.iter_mut().find(|s| s.path == path && s.identity == identity) {
            slot.mouse = Some(mouse);
            return;
        }
        self.slots.retain(|s| s.path != path);
        let id = self.next_id;
        match Virtual::clone_of(&mouse, id) {
            Ok(output) => {
                self.next_id += 1;
                self.slots.push(Slot { id, path: path.into(), identity, mouse: Some(mouse), grabbed: false, ready_at: Instant::now() + SETTLE, output });
            }
            Err(e) => eprintln!("mousetroke input-guard: uinput: {e}"),
        }
    }
}

fn poll_fd(fd: i32) -> libc::pollfd {
    libc::pollfd { fd, events: libc::POLLIN, revents: 0 }
}

fn drain(fd: &OwnedFd) {
    let mut buffer = [0u8; 4096];
    // 安全：缓冲区长度与传入长度一致；内容不需要，只用来清空。
    while unsafe { libc::read(fd.as_raw_fd(), buffer.as_mut_ptr().cast(), buffer.len()) } > 0 {}
}
