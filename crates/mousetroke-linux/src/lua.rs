//! 脚本在独立进程运行。Lua 的 hook 管不了阻塞的 C 函数，也不能保证 pcall 退出。
//! 主程序负责超时、锁屏和回收。脚本独占的 uinput 设备随进程退出而释放。
use std::io::{self, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::net::UnixDatagram;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mousetroke_core::i18n::{keys, t};
use mousetroke_core::keyseq::{Action, Key, KeySeq, ModKey, MouseKey};
use mousetroke_core::vars::Vars;
use mousetroke_engine::push_toast;
use mousetroke_lua::{KeyPhase, LuaCtx, LuaPlatform};
use serde::{Deserialize, Serialize};

use crate::guard::{RawEvent, Virtual};
use crate::keyboard::Layout;
use crate::{clipboard, kwin, launch, typing};

const PLUGIN: &str = "mousetroke-lua";
const LIMIT: Duration = Duration::from_secs(5);

/// 从手势排队开始就带着同一张凭证。恢复时换新凭证，旧任务不能随之复活。
#[derive(Clone)]
pub(crate) struct Ticket {
    allowed: Arc<AtomicBool>,
    running: Arc<Mutex<()>>,
}

impl Default for Ticket {
    fn default() -> Self {
        Self {
            allowed: Arc::new(AtomicBool::new(true)),
            running: Arc::default(),
        }
    }
}

impl Ticket {
    pub fn update(&mut self, allowed: bool) {
        if !allowed {
            self.allowed.store(false, Ordering::Release);
        } else if !self.valid() {
            self.allowed = Arc::new(AtomicBool::new(true));
        }
    }

    pub fn valid(&self) -> bool {
        self.allowed.load(Ordering::Acquire)
    }

    pub fn shutdown(&self) {
        self.allowed.store(false, Ordering::Release);
        // 等工作进程退出且剪贴板恢复完毕。
        drop(self.running.lock().unwrap_or_else(|e| e.into_inner()));
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Script {
    #[serde(skip)]
    pub ticket: Ticket,
    pub code: String,
    pub pos: (i32, i32),
    pub wid: usize,
    pub pid: u32,
    pub vars: Vars,
    pub keymap: String,
    pub layout: u32,
    pub paused: bool,
}

#[derive(Serialize, Deserialize)]
enum Notice {
    Log(String),
    Error,
    Unsupported(String),
    Toast(String, u64),
    Pause(bool),
    Settings,
}

pub(crate) fn spawn(
    notify: impl Fn(crate::actions::Request) + Send + 'static,
    done: impl Fn() + Send + 'static,
) -> io::Result<std::sync::mpsc::SyncSender<Script>> {
    let (tx, rx) = std::sync::mpsc::sync_channel::<Script>(0);
    std::thread::Builder::new().name("lua".into()).spawn(move || {
        for script in rx {
            let ticket = script.ticket.clone();
            let _running = ticket.running.lock().unwrap_or_else(|e| e.into_inner());
            if !ticket.valid() {
                continue;
            }
            if let Err(e) = supervise(script, &ticket.allowed, |event| {
                use crate::actions::Request;
                let request = |r| notify(Request::Script(ticket.clone(), Box::new(r)));
                match event {
                    Notice::Log(text) => crate::log!("{text}"),
                    Notice::Toast(text, ms) => push_toast(text, ms.min(60000)),
                    Notice::Pause(value) => request(Request::SetPaused(value)),
                    Notice::Settings => request(Request::Settings),
                    Notice::Error => push_toast(t(keys::LINUX_LUA_ERROR).into(), 2000),
                    Notice::Unsupported(name) => {
                        crate::log!("Lua API unavailable: {name}");
                        push_toast(format!("{name}: {}", t(keys::PRESET_STATUS_PENDING)), 2000);
                    }
                }
                done();
            }) {
                crate::log!("Lua: {e}");
                push_toast(
                    t(if e.kind() == io::ErrorKind::TimedOut {
                        keys::LINUX_LUA_TIMEOUT
                    } else {
                        keys::LINUX_LUA_ERROR
                    })
                    .into(),
                    2000,
                );
                done();
            }
        }
    })?;
    Ok(tx)
}

fn supervise(script: Script, allowed: &AtomicBool, notify: impl Fn(Notice)) -> io::Result<()> {
    let mut command = Command::new("/proc/self/exe");
    command.arg("lua-worker");
    run_worker(command, &serde_json::to_vec(&script)?, LIMIT, allowed, notify)
}

fn run_worker(mut command: Command, data: &[u8], limit: Duration, allowed: &AtomicBool, notify: impl Fn(Notice)) -> io::Result<()> {
    let (rx, tx) = UnixDatagram::pair()?;
    rx.set_read_timeout(Some(Duration::from_millis(10)))?;
    let mut child = command.stdin(Stdio::piped()).stdout(OwnedFd::from(tx)).stderr(Stdio::null()).spawn()?;
    let mut backup = None;
    let result = (|| {
        let deadline = Instant::now() + limit;
        child.stdin.take().unwrap().write_all(data)?;
        let mut buf = [0; 32768];
        let mut notices = 0;
        let mut text = Vec::new();
        loop {
            if !allowed.load(Ordering::Acquire) {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(io::ErrorKind::TimedOut.into());
            }
            match rx.recv(&mut buf) {
                Ok(n) => {
                    if !allowed.load(Ordering::Acquire) {
                        return Ok(());
                    }
                    if Instant::now() >= deadline {
                        return Err(io::ErrorKind::TimedOut.into());
                    }
                    // 文本分块传输，避免 JSON 转义膨胀或单个数据报被截断。
                    if n != 0 && buf[0] == DATA {
                        if text.len() + n - 1 > clipboard::MAX_BYTES {
                            return Err(io::ErrorKind::InvalidData.into());
                        }
                        text.extend_from_slice(&buf[1..n]);
                        continue;
                    }
                    // 限制错误脚本刷日志、反复打开设置或挤满主线程消息队列。
                    notices += 1;
                    if notices > 128 {
                        return Err(io::Error::other("Lua notification limit"));
                    }
                    if n == 1 {
                        let valid = || allowed.load(Ordering::Acquire) && Instant::now() < deadline;
                        let value = std::str::from_utf8(&text).map_err(io::Error::other)?;
                        match buf[0] {
                            SET if backup.is_none() => clipboard::set_text(value)?,
                            BORROW if backup.is_none() => {
                                backup = clipboard::begin_paste(value, valid)?;
                                if backup.is_none() {
                                    return Err(io::ErrorKind::Unsupported.into());
                                }
                            }
                            RESTORE => backup.take().ok_or(io::ErrorKind::InvalidData)?.restore()?,
                            _ => return Err(io::ErrorKind::InvalidData.into()),
                        }
                        text.clear();
                        if valid() {
                            rx.send(&[1])?;
                        }
                    } else if let Ok(event) = serde_json::from_slice(&buf[..n]) {
                        notify(event);
                    }
                }
                Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {
                    if let Some(status) = child.try_wait()? {
                        return if status.success() {
                            Ok(())
                        } else {
                            Err(io::Error::other(status.to_string()))
                        };
                    }
                }
                Err(e) => return Err(e),
            }
        }
    })();
    let _ = child.kill();
    let _ = child.wait();
    if let Some(backup) = backup {
        backup.restore()?;
    }
    result
}

pub fn worker() -> i32 {
    // 安全：父进程结束时内核同时终止本进程，不留下仍可注入按键的孤儿。
    unsafe {
        libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
    }
    let Ok(script) = serde_json::from_reader::<_, Script>(io::stdin()) else {
        return 1;
    };
    let Ok(fd) = io::stdout().as_fd().try_clone_to_owned() else {
        return 1;
    };
    let events = UnixDatagram::from(fd);
    if events.peer_addr().is_err() {
        return 1;
    }
    let ctx = LuaCtx::from_vars(script.pos, script.wid, script.pid, &script.vars);
    let host = Arc::new(Host {
        events,
        paused: AtomicBool::new(script.paused),
        input: Mutex::default(),
        keymap: script.keymap,
        layout: script.layout,
        pos: script.pos,
    });
    mousetroke_lua::run_lua(&script.code, &ctx, host.clone());
    drop(host);
    0
}

// 与 JSON 通知复用双向数据报。子进程等待确认后才能读取新内容或发出粘贴键。
const DATA: u8 = 0;
const SET: u8 = 1;
const BORROW: u8 = 2;
const RESTORE: u8 = 3;

fn clipboard_request(events: &UnixDatagram, op: u8, text: &str) -> io::Result<()> {
    if text.len() > clipboard::MAX_BYTES {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    for chunk in text.as_bytes().chunks(32767) {
        let mut data = Vec::with_capacity(chunk.len() + 1);
        data.push(DATA);
        data.extend_from_slice(chunk);
        events.send(&data)?;
    }
    events.send(&[op])?;
    let mut ack = [0];
    if events.recv(&mut ack)? != 1 || ack != [1] {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

struct Host {
    events: UnixDatagram,
    paused: AtomicBool,
    input: Mutex<Input>,
    keymap: String,
    layout: u32,
    pos: (i32, i32),
}

impl Host {
    fn send(&self, event: Notice) {
        if let Ok(data) = serde_json::to_vec(&event) {
            let _ = self.events.send(&data);
        }
    }

    fn check<T, E>(&self, result: Result<T, E>) -> Option<T> {
        result.map_err(|_| self.send(Notice::Error)).ok()
    }

    fn window(&self, wid: i64, operation: &'static str) {
        // 只插入十六进制编号和编译期固定的命令，不拼接脚本提供的文字。
        let js = format!(
            r#"
            const w = workspace.windowList().find(w => !w.specialWindow &&
                String(w.internalId).replace(/[^0-9a-f]/gi, "").slice(0,16).toLowerCase() === "{wid:016x}");
            if (w) {{ {operation} }}
            reply(w ? "ok" : "");
        "#
        );
        if self.check(kwin::named_query(PLUGIN, &js)).as_deref() == Some("") {
            self.send(Notice::Error);
        }
    }
}

fn activate(wid: i64, mut query: impl FnMut(&str) -> Option<String>) -> bool {
    if wid == 0 {
        return false;
    }
    let deadline = Instant::now() + Duration::from_millis(500);
    let mut request = "if (w) { w.minimized=false; workspace.activeWindow=w; }";
    loop {
        let js = format!(
            r#"
            const w = workspace.windowList().find(w => !w.specialWindow &&
                String(w.internalId).replace(/[^0-9a-f]/gi, "").slice(0,16).toLowerCase() === "{wid:016x}");
            {request}
            reply(!w ? "gone" : workspace.activeWindow === w ? "active" : "waiting");
        "#
        );
        match query(&js).as_deref() {
            Some("active") if request.is_empty() => return true,
            Some("active" | "waiting") if Instant::now() < deadline => (),
            _ => return false,
        }
        // 只请求一次，给异步激活留出时间，再独立确认前台窗口。
        request = "";
        std::thread::sleep(Duration::from_millis(30));
    }
}

impl LuaPlatform for Host {
    fn log(&self, message: &str) {
        if message.starts_with("Lua: ") {
            self.send(Notice::Log(message.chars().take(2048).collect()));
        } else {
            // 错误可能包含按键、剪贴板或脚本源码，只记诊断类别和行号。
            let category = message.split(':').next().unwrap_or_default();
            let line = message
                .split("gesture_script\"]:")
                .nth(1)
                .and_then(|s| s.split(':').next()?.parse::<u32>().ok());
            let location = line.map(|n| format!(" (gesture_script:{n})")).unwrap_or_default();
            self.send(Notice::Log(format!("Lua: {category}{location}")));
            self.send(Notice::Error);
        }
    }
    fn unsupported(&self, name: &str) {
        self.send(Notice::Unsupported(name.into()));
    }
    fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }
    fn set_paused(&self, value: bool) {
        self.paused.store(value, Ordering::Relaxed);
        self.send(Notice::Pause(value));
    }
    fn show_settings(&self) {
        self.send(Notice::Settings);
    }
    fn show_toast(&self, text: String, ms: u64) {
        self.send(Notice::Toast(text.chars().take(1024).collect(), ms));
    }
    fn open_url(&self, url: &str) {
        self.check(launch::open_url(url, None));
    }
    fn run_shell(&self, code: &str) {
        self.check(launch::shell(code, &Vars::new()));
    }
    fn launch_app(&self, file: &str, args: Option<&str>) {
        self.check(launch::program(file, args.unwrap_or_default(), &Vars::new()));
    }
    fn get_clipboard_text(&self) -> Option<String> {
        clipboard::text()
    }
    fn set_clipboard_text(&self, text: &str) {
        self.check(clipboard_request(&self.events, SET, text));
    }
    fn cursor_pos(&self) -> (i32, i32) {
        self.check(kwin::named_query(
            PLUGIN,
            "const p=workspace.cursorPos; reply(JSON.stringify([Math.round(p.x),Math.round(p.y)]));",
        ))
        .and_then(|data| serde_json::from_str(&data).ok())
        .unwrap_or(self.pos)
    }
    fn set_cursor(&self, x: i32, y: i32) {
        self.check(typing::move_pointer(x, y));
    }
    fn screen_of(&self, x: i32, y: i32) -> Option<(i32, i32, i32, i32)> {
        let data = self.check(kwin::named_query(
            PLUGIN,
            "reply(JSON.stringify(workspace.screens.map(s=>{const g=s.geometry;return [g.x,g.y,g.x+g.width,g.y+g.height]})));",
        ))?;
        serde_json::from_str::<Vec<(i32, i32, i32, i32)>>(&data)
            .ok()?
            .into_iter()
            .find(|&(l, t, r, b)| x >= l && x < r && y >= t && y < b)
    }
    fn find_windows(&self, class: Option<&str>, title: Option<&str>) -> Option<Vec<(String, isize)>> {
        let Ok(pattern) = regex::Regex::new(class.or(title)?) else {
            return Some(vec![]);
        };
        Some(
            self.check(kwin::windows(PLUGIN))?
                .into_iter()
                .filter(|w| pattern.is_match(if class.is_some() { &w.class } else { &w.title }))
                .take(32)
                .map(|w| (w.title.clone(), w.wid() as isize))
                .collect(),
        )
    }
    fn window_state(&self, wid: i64) -> Option<String> {
        self.check(kwin::windows(PLUGIN))?
            .into_iter()
            .find(|w| w.wid() == wid as usize)
            .map(|w| w.state)
    }
    fn focus_window(&self, wid: i64) {
        if !activate(wid, |js| kwin::named_query(PLUGIN, js).ok()) {
            // Lua 的 pcall 不能绕过激活失败。先明确松开本脚本按住的键，再结束进程。
            drop(std::mem::take(&mut *self.input.lock().unwrap()));
            self.send(Notice::Log("Lua: focus_win failed".into()));
            std::process::exit(1);
        }
    }
    fn set_topmost(&self, wid: i64, top: bool) {
        self.window(wid, if top { "w.keepAbove=true;" } else { "w.keepAbove=false;" });
    }
    fn set_window_state(&self, wid: i64, state: &str) {
        self.window(
            wid,
            match state {
                "min" => "w.minimized=true;",
                "max" => "w.minimized=false; w.fullScreen=false; w.setMaximize(true,true);",
                "normal" | "norm" | "restore" => "w.minimized=false; w.fullScreen=false; w.setMaximize(false,false);",
                "fullscreen" => "w.minimized=false; w.fullScreen=true;",
                _ => return self.unsupported("set_win_state"),
            },
        );
    }
    fn send_keys(&self, seq: &KeySeq, phase: KeyPhase) {
        let layout = Layout::new(&self.keymap, self.layout);
        self.check(self.input.lock().unwrap().play(seq, phase, &layout, &self.events));
    }
}

#[derive(Default)]
struct Input {
    #[cfg(test)]
    trace: Option<Vec<RawEvent>>,
    keyboard: Option<Virtual>,
    mouse: Option<Virtual>,
    held: Vec<u16>,
}

impl Input {
    fn emit(&mut self, event: RawEvent) -> io::Result<()> {
        #[cfg(test)]
        if let Some(trace) = self.trace.as_mut() {
            trace.push(event);
            return Ok(());
        }
        let mouse = event.kind == 2 || event.code >= 0x110;
        let device = if mouse { &mut self.mouse } else { &mut self.keyboard };
        if device.is_none() {
            *device = Some(if mouse { Virtual::script_mouse()? } else { Virtual::keyboard()? });
            std::thread::sleep(Duration::from_millis(500));
        }
        device.as_mut().unwrap().emit(&[event])?;
        std::thread::sleep(Duration::from_millis(2));
        Ok(())
    }

    fn key(&mut self, code: u16, down: bool) -> io::Result<()> {
        if self.held.contains(&code) == down {
            return Ok(());
        }
        self.emit(RawEvent {
            kind: 1,
            code,
            value: down.into(),
        })?;
        if down {
            self.held.push(code);
        } else {
            self.held.retain(|k| *k != code);
        }
        Ok(())
    }

    fn play(&mut self, seq: &KeySeq, phase: KeyPhase, layout: &Layout, events: &UnixDatagram) -> io::Result<()> {
        let up = matches!(phase, KeyPhase::Up);
        let both = matches!(phase, KeyPhase::DownUp);
        for i in 0..seq.actions.len() {
            let action = &seq.actions[if up { seq.actions.len() - 1 - i } else { i }];
            match action {
                Action::SleepMs(ms) => std::thread::sleep(Duration::from_millis((*ms).into())),
                Action::Text(text) if both => {
                    if typing::type_text(text, &AtomicBool::new(true)).is_err() {
                        let paste = mousetroke_core::keyseq::parse("+{INSERT}", false).unwrap();
                        clipboard_request(events, BORROW, text)?;
                        let result = self.play(&paste, KeyPhase::DownUp, layout, events);
                        std::thread::sleep(Duration::from_millis(150));
                        clipboard_request(events, RESTORE, "")?;
                        result?;
                    }
                }
                Action::Key { key, mods, repeat } => {
                    let shift = mods.contains(&ModKey::Shift);
                    let (code, shift) = match key {
                        Key::Vk(vk) => layout.locate(*vk, shift).ok_or(io::ErrorKind::Unsupported)?,
                        Key::Mouse(button) => (
                            match button {
                                MouseKey::Left => 0x110,
                                MouseKey::Right => 0x111,
                                MouseKey::Middle => 0x112,
                                MouseKey::X1 => 0x113,
                                MouseKey::X2 => 0x114,
                                MouseKey::Wheel(_) | MouseKey::HWheel(_) => 0,
                            },
                            shift,
                        ),
                    };
                    let mut modifiers = mods
                        .iter()
                        .filter_map(|m| match m {
                            ModKey::Ctrl => Some(29),
                            ModKey::Alt => Some(56),
                            ModKey::Win => Some(125),
                            ModKey::Shift => None,
                        })
                        .chain(shift.then_some(42))
                        .collect::<Vec<_>>();
                    if both {
                        modifiers.retain(|k| !self.held.contains(k));
                    }
                    if !up {
                        for &k in &modifiers {
                            self.key(k, true)?;
                        }
                    }
                    if let Key::Mouse(MouseKey::Wheel(v) | MouseKey::HWheel(v)) = key {
                        if !up {
                            let axis = if matches!(key, Key::Mouse(MouseKey::Wheel(_))) { 8 } else { 6 };
                            self.emit(RawEvent {
                                kind: 2,
                                code: axis,
                                value: v / 120,
                            })?;
                        }
                    } else if both {
                        if !self.held.contains(&code) {
                            for _ in 0..*repeat {
                                self.key(code, true)?;
                                self.key(code, false)?;
                            }
                        }
                    } else {
                        self.key(code, !up)?;
                    }
                    if up || both {
                        for &k in modifiers.iter().rev() {
                            self.key(k, false)?;
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}

impl Drop for Input {
    fn drop(&mut self) {
        for code in std::mem::take(&mut self.held).into_iter().rev() {
            let _ = self.emit(RawEvent { kind: 1, code, value: 0 });
        }
        // 等 KWin 读完最后一组事件，再销毁设备。
        if self.keyboard.is_some() || self.mouse.is_some() {
            std::thread::sleep(Duration::from_millis(80));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(code: &str) -> Vec<Notice> {
        let (events, rx) = UnixDatagram::pair().unwrap();
        rx.set_nonblocking(true).unwrap();
        let host = Arc::new(Host {
            events,
            paused: AtomicBool::new(false),
            input: Mutex::default(),
            keymap: String::new(),
            layout: 0,
            pos: (3, 4),
        });
        let ctx = LuaCtx {
            wid: usize::MAX,
            pid: 42,
            pos: (3, 4),
            ..Default::default()
        };
        mousetroke_lua::run_lua(code, &ctx, host);
        let mut buf = [0; 4096];
        std::iter::from_fn(|| rx.recv(&mut buf).ok().map(|n| serde_json::from_slice(&buf[..n]).unwrap())).collect()
    }

    #[test]
    fn resume_never_revalidates_an_old_script() {
        let mut current = Ticket::default();
        let queued = current.clone();
        current.update(false);
        current.update(true);
        assert!(current.valid());
        assert!(!queued.valid());
        current.shutdown();
        assert!(!current.valid());
    }

    #[test]
    fn activation_needs_confirmation_and_never_retries_the_request() {
        assert!(!activate(0, |_| panic!()));
        assert!(!activate(1, |_| None));
        assert!(!activate(1, |_| Some("gone".into())));
        let mut replies = ["waiting", "waiting", "active"].into_iter();
        let mut count = 0;
        assert!(activate(-1, |js| {
            assert!(js.contains("ffffffffffffffff"));
            count += usize::from(js.contains("w.minimized=false"));
            replies.next().map(String::from)
        }));
        assert_eq!(count, 1);
        assert!(!activate(2, |_| Some("waiting".into())));
    }

    #[test]
    fn split_phases_wait_and_scroll_only_on_press() {
        let seq = mousetroke_core::keyseq::parse("{SHIFT}{SLEEP 120}{MOUSE_WHEEL -120}{MOUSE_HWHEEL 120}", false).unwrap();
        let layout = Layout::new("", 0);
        let (socket, _rx) = UnixDatagram::pair().unwrap();
        let mut input = Input::default();
        input.trace = Some(Vec::new());
        for phase in [KeyPhase::Down, KeyPhase::Up, KeyPhase::DownUp] {
            let start = Instant::now();
            input.play(&seq, phase, &layout, &socket).unwrap();
            assert!(start.elapsed() >= Duration::from_millis(120));
            let events: Vec<_> = input.trace.as_mut().unwrap().drain(..).map(|e| (e.kind, e.code, e.value)).collect();
            match phase {
                KeyPhase::Down => assert_eq!(events, [(1, 42, 1), (2, 8, -1), (2, 6, 1)]),
                KeyPhase::Up => assert_eq!(events, [(1, 42, 0)]),
                KeyPhase::DownUp => assert_eq!(events, [(1, 42, 1), (1, 42, 0), (2, 8, -1), (2, 6, 1)]),
            }
        }
        assert!(input.held.is_empty());
    }

    #[test]
    fn clipboard_text_can_cross_datagram_boundaries() {
        let (tx, rx) = UnixDatagram::pair().unwrap();
        let text = "测试".repeat(15000);
        let sender = text.clone();
        let thread = std::thread::spawn(move || clipboard_request(&tx, SET, &sender));
        let mut data = Vec::new();
        let mut buf = [0; 32768];
        rx.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
        loop {
            let n = rx.recv(&mut buf).unwrap();
            if buf[..n] == [SET] {
                break;
            }
            assert_eq!(buf[0], DATA);
            data.extend_from_slice(&buf[1..n]);
        }
        assert_eq!(data, text.as_bytes());
        rx.send(&[1]).unwrap();
        thread.join().unwrap().unwrap();
    }

    #[test]
    fn deadline_and_session_loss_stop_the_worker() {
        let allowed = AtomicBool::new(true);
        let sleep = || {
            let mut command = Command::new("/bin/sleep");
            command.arg("10");
            command
        };
        let start = Instant::now();
        let result = run_worker(sleep(), &[], Duration::from_millis(50), &allowed, |_| {});
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::TimedOut);
        allowed.store(false, Ordering::Release);
        run_worker(sleep(), &[], LIMIT, &allowed, |_| {}).unwrap();
        assert!(start.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn entry_context_and_restricted_calls() {
        for name in ["ms_action", "wgAction"] {
            let events = run(&format!(
                r#"function {name}(p,w,pid)
                assert(w==-1 and pid==42 and p.x==3 and p.y==4)
                assert(ms.is_keys_pressed("a")==nil)
                ms.set_paused(true)
                assert(ms.is_paused())
                ms.show_settings()
            end"#
            ));
            assert!(matches!(events.as_slice(),[Notice::Unsupported(n),Notice::Pause(true),Notice::Settings] if n=="is_keys_pressed"));
        }
    }

    #[test]
    fn errors_do_not_echo_user_data_or_contaminate_next_vm() {
        for code in [
            "function ms_action() error('secret') end",
            "function secret(",
            "secret=1",
            "function ms_action() string.rep('x',10000000) end",
        ] {
            assert!(matches!(run(code).as_slice(), [Notice::Log(line),Notice::Error] if !line.contains("secret")));
        }
        assert!(run("function ms_action() assert(secret==nil) end").is_empty());
    }
}
