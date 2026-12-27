//! KWin 脚本桥的测试：加载真正的 kwin.js，对照虚拟 KWin 里一个真实窗口的状态。
//! 会操作前台窗口、结束 KWin，所以只在 scripts/linux/kwin-test.sh 建立的独立会话里运行（它会设 `MOUSETROKE_KWIN_TEST`）。
#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
fn main() {
    // KWin 的进程号文件；KWin 退出后由脚本重新启动
    match std::env::var("MOUSETROKE_KWIN_TEST") {
        Ok(pid_file) => linux::run(&pid_file),
        Err(_) => println!("跳过：请用 scripts/linux/kwin-test.sh 运行"),
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use mousetroke_linux::kwin::{self, Bridge, Event, Window};
    use std::sync::mpsc::{channel, Receiver};
    use std::time::{Duration, Instant};

    /// 等到 `pick` 取得结果，忽略之前的其他事件。
    fn wait<T>(events: &Receiver<Event>, what: &str, mut pick: impl FnMut(Event) -> Option<T>) -> T {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let event = events.recv_timeout(deadline.saturating_duration_since(Instant::now())).unwrap_or_else(|_| panic!("没有等到：{what}"));
            if let Some(found) = pick(event) {
                return found;
            }
        }
    }

    struct Rig {
        bridge: Bridge,
        events: Receiver<Event>,
        number: u32,
    }

    impl Rig {
        /// 开始一次再结束，返回当时的前台窗口；序号必须原样返回。
        fn active(&mut self) -> Option<Window> {
            self.number += 1;
            let sent = self.number;
            self.bridge.begin(sent);
            let active = wait(&self.events, "Begin", |e| match e {
                Event::Begin { number, active, .. } if number == sent => Some(active),
                _ => None,
            });
            self.bridge.end(sent);
            wait(&self.events, "End", |e| matches!(e, Event::End { number, .. } if number == sent).then_some(()));
            active
        }

        fn active_when(&mut self, what: &str, ready: impl Fn(&Window) -> bool) -> Window {
            let deadline = Instant::now() + Duration::from_secs(10);
            loop {
                match self.active() {
                    Some(w) if ready(&w) => return w,
                    w => assert!(Instant::now() < deadline, "{what}：{w:?}"),
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }

        fn activate(&mut self, wid: usize) -> Option<bool> {
            self.number += 1;
            let sent = self.number;
            self.bridge.activate(sent, wid);
            wait(&self.events, "Activated", |e| match e {
                Event::Activated { number, switched } if number == sent => Some(switched),
                _ => None,
            })
        }
    }

    pub fn run(pid_file: &str) {
        let (tx, events) = channel();
        let bridge = Bridge::start(move |e| drop(tx.send(e))).unwrap();
        let screens = wait(&events, "Screens", |e| if let Event::Screens(s) = e { Some(s) } else { None });
        assert!(screens[0].width > 0.0 && screens[0].work[2] > 0.0);
        let mut rig = Rig { bridge, events, number: 0 };
        println!("通过 加载脚本并取得屏幕布局");

        let window = rig.active_when("没有前台窗口", |w| !w.desktop && !w.panel);
        assert!(window.pid > 0 && window.wid() != 0);
        println!("通过 序号对应，取得前台窗口（{}）", window.class);

        rig.bridge.window("snap_left", window.wid());
        let [x, y, width, height] = screens[0].work;
        // 终端的大小按字符格取整，会略小
        let about = |size: f64, full: f64| size <= full && size > full - 40.0;
        rig.active_when("没有贴到左半边", |w| (w.x, w.y) == (x, y) && about(w.width, width / 2.0) && about(w.height, height));
        assert_eq!(rig.activate(window.wid()), Some(false), "本来就在前台");
        assert_eq!(rig.activate(1), None, "窗口不存在");
        println!("通过 窗口操作与切换");

        assert!(Bridge::start(|_| ()).is_err(), "只允许运行一份");
        assert!(kwin::forward("Pause", "x").unwrap());
        wait(&rig.events, "转交的命令", |e| (e == Event::Control { command: "Pause".into(), argument: "x".into() }).then_some(()));
        println!("通过 单实例与命令转交");

        let pid = std::fs::read_to_string(pid_file).unwrap();
        assert!(std::process::Command::new("kill").arg(pid.trim()).status().unwrap().success());
        wait(&rig.events, "Lost", |e| (e == Event::Lost).then_some(()));
        wait(&rig.events, "Ready", |e| (e == Event::Ready).then_some(()));
        rig.active();
        println!("通过 KWin 重启后恢复");

        rig.bridge.unload();
        println!("全部 5 项通过");
    }
}
