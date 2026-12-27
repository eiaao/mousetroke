//! 主进程一侧：启动守护、心跳、卡死时杀掉、异常退出后重启。
use std::io;
use std::os::fd::{AsRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use super::protocol::{Channel, ExitReason, FromGuard, Inject, ToGuard, Button};

const PING_EVERY: Duration = Duration::from_millis(500);
/// 心跳这么久没有答复就杀掉守护。
const PONG_TIMEOUT: Duration = Duration::from_millis(1500);
const RESTART_DELAY: Duration = Duration::from_millis(500);
const RESTART_WINDOW: Duration = Duration::from_secs(60);
const MAX_RESTARTS: usize = 3;
/// 正常退出时留给守护松开按键的时间。
const EXIT_GRACE: Duration = Duration::from_millis(300);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    Guard(FromGuard),
    /// 用户紧急释放。不会自动重新独占，要等 [`Client::resume`]。
    Emergency,
    /// 反复失败，已放弃；鼠标保持直通，要等 [`Client::resume`]。
    GaveUp,
}

struct Link {
    channel: Channel,
    child: Child,
    next_ping: Instant,
    /// 已发出、尚未得到答复的心跳。
    waiting_since: Option<Instant>,
    /// 有命令没发出去：两边状态已不一致，只能重启守护。
    broken: bool,
}

enum State {
    Running(Link),
    RestartAt(Instant),
    /// 等用户恢复。
    Stopped,
    /// 用户切走了，见 [`Client::set_present`]。
    Away,
}

pub struct Client {
    program: PathBuf,
    args: Vec<String>,
    state: State,
    restarts: Vec<Instant>,
    grab: bool,
    watch: u32,
}

impl Client {
    /// `program args…` 从标准输入取得 socket 并调用 [`super::serve_stdin`]。启动在第一次 [`Self::poll`] 时进行。
    pub fn new(program: PathBuf, args: &[&str]) -> Self {
        Self {
            program,
            args: args.iter().map(|a| a.to_string()).collect(),
            state: State::RestartAt(Instant::now()),
            restarts: Vec::new(),
            grab: false,
            watch: 0,
        }
    }

    pub fn fd(&self) -> Option<RawFd> {
        match &self.state {
            State::Running(link) => Some(link.channel.stream.as_raw_fd()),
            _ => None,
        }
    }

    pub fn pid(&self) -> Option<u32> {
        match &self.state {
            State::Running(link) => Some(link.child.id()),
            _ => None,
        }
    }

    pub fn set_grab(&mut self, on: bool) {
        self.grab = on;
        self.send(ToGuard::Grab(on));
    }

    /// 空闲时哪些键按下要裁决（[`Button::bit`] 的组合）。
    pub fn set_watch(&mut self, mask: u32) {
        self.watch = mask;
        self.send(ToGuard::Watch(mask));
    }

    pub fn verdict(&mut self, seq: u32, swallow: bool) {
        self.send(ToGuard::Verdict { seq, swallow });
    }

    pub fn inject(&mut self, button: Button, how: Inject) {
        self.send(ToGuard::Inject(button, how));
    }

    /// 紧急释放或放弃之后，由用户恢复。
    pub fn resume(&mut self) {
        if matches!(self.state, State::Stopped) {
            self.restarts.clear();
            self.state = State::RestartAt(Instant::now());
        }
    }

    /// 用户切走时结束守护，不再打开任何鼠标；回来后重新启动。已经放开鼠标的保持原状。
    pub fn set_present(&mut self, present: bool) {
        match self.state {
            State::Running(_) | State::RestartAt(_) if !present => {
                self.stop();
                self.state = State::Away;
            }
            State::Away if present => self.state = State::RestartAt(Instant::now()),
            _ => {}
        }
    }

    /// 处理到达的消息和到期的计时；返回下次最迟何时再调用（`fd` 可读时也要调用）。
    pub fn poll(&mut self, now: Instant, out: &mut Vec<Notice>) -> Option<Instant> {
        if let State::RestartAt(at) = self.state {
            if now >= at {
                self.launch(now, out);
            }
        }
        if let State::Running(link) = &mut self.state {
            let mut messages = Vec::new();
            let mut alive = link.channel.receive(&mut messages).is_ok() && !link.broken;
            let mut emergency = false;
            for message in messages {
                match message {
                    FromGuard::Pong => link.waiting_since = None,
                    // 不等连接关闭：那可能要到下一次调用才看得到，到时就不知道原因了
                    FromGuard::Exiting(reason) => {
                        alive = false;
                        emergency = reason == ExitReason::Emergency;
                    }
                    message => out.push(Notice::Guard(message)),
                }
            }
            // 先收消息再判断超时：本线程自己耽搁过，不能算在守护头上
            if link.waiting_since.is_some_and(|t| now >= t + PONG_TIMEOUT) {
                crate::log!("输入守护 {PONG_TIMEOUT:?} 没有响应，强制结束");
                alive = false;
            }
            if alive && link.waiting_since.is_none() && now >= link.next_ping {
                alive = link.channel.send(ToGuard::Ping).is_ok();
                link.waiting_since = Some(now);
                link.next_ping = now + PING_EVERY;
            }
            if !alive {
                self.stop();
                out.push(Notice::Guard(FromGuard::Reset));
                if emergency {
                    self.state = State::Stopped;
                    out.push(Notice::Emergency);
                } else {
                    self.failed(now, out);
                }
            }
        }
        match &self.state {
            State::Running(link) => Some(link.waiting_since.map_or(link.next_ping, |t| t + PONG_TIMEOUT)),
            State::RestartAt(at) => Some(*at),
            State::Stopped | State::Away => None,
        }
    }

    fn launch(&mut self, now: Instant, out: &mut Vec<Notice>) {
        let start = || -> io::Result<Link> {
            let (ours, theirs) = UnixStream::pair()?;
            // 自成进程组：在终端里按 Ctrl+Z 只会停住主程序，守护等不到答复就放开鼠标
            let child = Command::new(&self.program).args(&self.args).stdin(Stdio::from(OwnedFd::from(theirs))).process_group(0).spawn()?;
            Ok(Link { channel: Channel::new(ours)?, child, next_ping: now + PING_EVERY, waiting_since: None, broken: false })
        };
        match start() {
            Ok(link) => {
                self.state = State::Running(link);
                self.send(ToGuard::Watch(self.watch));
                self.send(ToGuard::Grab(self.grab));
            }
            Err(e) => {
                crate::log!("启动输入守护失败: {e}");
                self.failed(now, out);
            }
        }
    }

    fn failed(&mut self, now: Instant, out: &mut Vec<Notice>) {
        self.restarts.retain(|t| now.duration_since(*t) < RESTART_WINDOW);
        if self.restarts.len() >= MAX_RESTARTS {
            self.state = State::Stopped;
            out.push(Notice::GaveUp);
        } else {
            self.restarts.push(now);
            self.state = State::RestartAt(now + RESTART_DELAY);
        }
    }

    /// 发送失败（已断开或长时间不读）由下一次 [`Self::poll`] 处理。
    fn send(&mut self, message: ToGuard) {
        if let State::Running(link) = &mut self.state {
            link.broken |= link.channel.send(message).is_err();
        }
    }

    /// 结束守护。被杀时内核会解除独占、松开虚拟键。
    fn stop(&mut self) {
        if let State::Running(link) = &mut self.state {
            let _ = link.child.kill();
            let _ = link.child.wait();
        }
        self.state = State::Stopped;
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let State::Running(link) = std::mem::replace(&mut self.state, State::Stopped) else { return };
        let Link { channel, mut child, .. } = link;
        drop(channel); // 守护据此松开按键后退出
        let deadline = Instant::now() + EXIT_GRACE;
        while Instant::now() < deadline {
            if !matches!(child.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = child.kill();
        let _ = child.wait();
    }
}
