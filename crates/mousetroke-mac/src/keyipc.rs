//! 录制快捷键的进程间通道（#202、#208）：设置进程连到引擎的 unix socket，双方都核实对方的代码签名。
//!
//! 分布式通知谁都能发、谁都能收：没有输入监控权限的程序可以冒充设置窗口让引擎开始录，再收听录到的键。
//! 这里改成一对一的连接：引擎用系统给出的对方 audit token 核实签名满足自己的签名要求（同一个可执行文件），
//! 不认对方自报的 PID；录到的键只写回这条连接。设置进程也核实引擎，免得别人抢先占了 socket 冒充引擎。
//!
//! 协议是一行一条的文本。设置 → 引擎：`on`（开始，录制中反复发作为“还在录”）。
//! 引擎 → 设置：`ok`（在录）、`no`（不在前台，不代录）、`key <组合>`（见 [`Combo::encode`]）。
//! 结束录制就是断开连接。
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::ffi::c_void;
use std::io::{self, BufRead, BufReader, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use objc2_app_kit::{NSRunningApplication, NSWorkspace};
use objc2_foundation::{NSData, NSDictionary, NSString};

use crate::keycapture::{self, Combo};

/// 当前用户私有的临时目录（`$TMPDIR`），设置进程是引擎的子进程，两边一致。
fn socket_path() -> PathBuf {
    std::env::temp_dir().join("mousetroke-keys.sock")
}

// ---------- 核实对方的代码签名 ----------

type AuditToken = [u32; 8];
const SOL_LOCAL: i32 = 0;
const LOCAL_PEERTOKEN: i32 = 0x006;

extern "C" {
    fn getsockopt(fd: i32, level: i32, name: i32, value: *mut c_void, len: *mut u32) -> i32;
}

#[link(name = "Security", kind = "framework")]
extern "C" {
    fn SecCodeCopySelf(flags: u32, code: *mut *const c_void) -> i32;
    fn SecCodeCopyDesignatedRequirement(code: *const c_void, flags: u32, requirement: *mut *const c_void) -> i32;
    fn SecCodeCopyGuestWithAttributes(host: *const c_void, attributes: *const c_void, flags: u32, guest: *mut *const c_void) -> i32;
    fn SecCodeCheckValidity(code: *const c_void, flags: u32, requirement: *const c_void) -> i32;
    static kSecGuestAttributeAudit: *const c_void;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(object: *const c_void);
}

/// 连接对方进程的 audit token（系统给出，对方改不了；PID 复用也冒充不了）。
fn peer_token(stream: &UnixStream) -> io::Result<AuditToken> {
    let mut token: AuditToken = [0; 8];
    let mut len = std::mem::size_of::<AuditToken>() as u32;
    // 安全：缓冲区大小与 len 一致，fd 在 stream 存活期间有效。
    let rc = unsafe { getsockopt(stream.as_raw_fd(), SOL_LOCAL, LOCAL_PEERTOKEN, token.as_mut_ptr().cast(), &mut len) };
    if rc != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(token)
}

fn token_pid(token: &AuditToken) -> u32 {
    token[5]
}

/// 本进程的签名要求（指定要求）：正式版是 bundle id 加证书，临时签名是 cdhash。
fn own_requirement() -> Option<usize> {
    static REQUIREMENT: OnceLock<Option<usize>> = OnceLock::new();
    *REQUIREMENT.get_or_init(|| {
        let mut me = std::ptr::null();
        let mut requirement = std::ptr::null();
        // 安全：输出参数由系统填写，成功时返回需要释放的对象；要求对象留到进程结束。
        unsafe {
            if SecCodeCopySelf(0, &mut me) != 0 {
                return None;
            }
            let rc = SecCodeCopyDesignatedRequirement(me, 0, &mut requirement);
            CFRelease(me);
            (rc == 0).then_some(requirement as usize)
        }
    })
}

/// 对方是否和本进程是同一份已签名的代码：引擎和设置进程是同一个可执行文件。
fn trusted(token: &AuditToken) -> bool {
    let Some(requirement) = own_requirement() else { return false };
    let bytes: Vec<u8> = token.iter().flat_map(|v| v.to_ne_bytes()).collect();
    let data = NSData::with_bytes(&bytes);
    // 安全：kSecGuestAttributeAudit 是 CFString 常量，与 NSString 免费桥接。
    let key: &NSString = unsafe { &*kSecGuestAttributeAudit.cast() };
    let attributes = NSDictionary::from_slices(&[key], &[&*data]);
    let mut guest = std::ptr::null();
    // 安全：attributes 在调用期间存活；成功时 guest 需要释放。
    unsafe {
        if SecCodeCopyGuestWithAttributes(std::ptr::null(), objc2::rc::Retained::as_ptr(&attributes).cast(), 0, &mut guest) != 0 {
            return false;
        }
        let ok = SecCodeCheckValidity(guest, 0, requirement as *const c_void) == 0;
        CFRelease(guest);
        ok
    }
}

// ---------- 引擎 ----------

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    /// 已核实的连接（主线程）：写回录制结果用。
    static CLIENTS: RefCell<HashMap<u64, UnixStream>> = RefCell::new(HashMap::new());
}

/// 在主线程执行（录制状态、前台判断都在主线程）。
fn on_main(f: impl FnOnce() + Send + 'static) {
    type Job = Box<dyn FnOnce() + Send>;
    extern "C" fn run(context: *mut c_void) {
        // 安全：context 是下面 Box::into_raw 交出的，只取回一次。
        let job = unsafe { Box::from_raw(context.cast::<Job>()) };
        if catch_unwind(AssertUnwindSafe(job)).is_err() {
            crate::log!("录制快捷键：主线程处理出错");
        }
    }
    extern "C" {
        static _dispatch_main_q: u8;
        fn dispatch_async_f(queue: *const u8, context: *mut c_void, work: extern "C" fn(*mut c_void));
    }
    let job: Box<Job> = Box::new(Box::new(f));
    // 安全：主队列是进程生命周期内的全局对象；context 由 run 取回释放。
    unsafe { dispatch_async_f(&raw const _dispatch_main_q, Box::into_raw(job).cast(), run) };
}

/// 引擎启动时调用一次：开始接受设置进程的连接。
pub(crate) fn serve() {
    let path = socket_path();
    // 上次引擎异常退出留下的 socket 文件；单实例锁已保证没有别的引擎在用
    let _ = std::fs::remove_file(&path);
    let listener = match UnixListener::bind(&path) {
        Ok(listener) => listener,
        Err(error) => {
            crate::log!("录制快捷键：无法监听 {}：{error}，设置窗口将用浏览器按键录制", path.display());
            return;
        }
    };
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            match stream {
                Ok(stream) => {
                    std::thread::spawn(move || client(stream));
                }
                Err(error) => crate::log!("录制快捷键：接受连接失败：{error}"),
            }
        }
    });
}

/// 一条连接（工作线程）：先核实签名，再把请求交给主线程，断开时结束录制。
fn client(stream: UnixStream) {
    let token = match peer_token(&stream) {
        Ok(token) => token,
        Err(error) => {
            crate::log!("录制快捷键：取不到连接对方的身份：{error}");
            return;
        }
    };
    let pid = token_pid(&token);
    if !trusted(&token) {
        crate::log!("录制快捷键：拒绝连接，进程 {pid} 不是 Mousetroke");
        return;
    }
    let writer = match stream.try_clone().and_then(|w| w.set_write_timeout(Some(Duration::from_millis(50))).map(|()| w)) {
        Ok(writer) => writer,
        Err(error) => {
            crate::log!("录制快捷键：连接出错：{error}");
            return;
        }
    };
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    on_main(move || {
        CLIENTS.with(|c| c.borrow_mut().insert(id, writer));
    });
    for line in BufReader::new(stream).lines() {
        match line.as_deref() {
            Ok("on") => on_main(move || request(id, pid)),
            Ok(_) => {}
            Err(_) => break,
        }
    }
    on_main(move || {
        keycapture::stop(id, Instant::now());
        CLIENTS.with(|c| c.borrow_mut().remove(&id));
    });
}

/// 开始录制或“还在录”（主线程）：对方必须是位于前台的设置窗口。
fn request(id: u64, pid: u32) {
    let front = NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .map(|app| (app.processIdentifier() as u32, app.bundleIdentifier().map(|id| id.to_string())));
    let own = NSRunningApplication::currentApplication().bundleIdentifier().map(|id| id.to_string());
    let front = front.as_ref().map(|(pid, id)| (*pid, id.as_deref()));
    if keycapture::settings_in_front(pid, front, own.as_deref()) {
        keycapture::keep(id, pid, Instant::now());
        reply(id, "ok");
    } else {
        crate::log!("录制快捷键：进程 {pid} 不是前台的设置窗口，不代录");
        keycapture::stop(id, Instant::now());
        reply(id, "no");
    }
}

/// 把录到的一组键写回发起录制的连接（主线程，事件 tap 调用）。
pub(crate) fn send_key(id: u64, combo: &Combo) {
    reply(id, &format!("key {}", combo.encode()));
}

fn reply(id: u64, line: &str) {
    CLIENTS.with(|c| {
        if let Some(writer) = c.borrow_mut().get_mut(&id) {
            // 写不进去（设置窗口卡住、已退出）：录制会因超时或断开结束，这里记一笔
            if let Err(error) = writer.write_all(format!("{line}\n").as_bytes()) {
                crate::log!("录制快捷键：写回设置窗口失败：{error}");
            }
        }
    });
}

// ---------- 设置进程 ----------

struct Session {
    /// 每次开始录制加一：旧连接的读线程不再改状态。
    generation: u64,
    stream: Option<UnixStream>,
    /// 引擎对最近一次 `on` 的回答。
    answer: Option<bool>,
    queue: VecDeque<Combo>,
}
static SESSION: Mutex<Session> = Mutex::new(Session { generation: 0, stream: None, answer: None, queue: VecDeque::new() });
static CHANGED: Condvar = Condvar::new();

fn session() -> std::sync::MutexGuard<'static, Session> {
    SESSION.lock().unwrap_or_else(|e| e.into_inner())
}

/// 引擎 → 设置的一行。
#[derive(Debug, PartialEq, Eq)]
enum Message {
    Ok,
    No,
    Key(Combo),
}

fn parse(line: &str) -> Option<Message> {
    match line {
        "ok" => Some(Message::Ok),
        "no" => Some(Message::No),
        _ => Combo::decode(line.strip_prefix("key ")?).map(Message::Key),
    }
}

/// 设置进程开始录制：连上引擎、核实它的签名、等它答应。引擎没运行、是旧版或不答应时返回 false。
pub(crate) fn start(wait: Duration) -> bool {
    stop();
    let stream = match UnixStream::connect(socket_path()) {
        Ok(stream) => stream,
        Err(error) => {
            crate::log!("录制快捷键：连不上引擎：{error}");
            return false;
        }
    };
    match peer_token(&stream) {
        Ok(token) if trusted(&token) => {}
        Ok(token) => {
            crate::log!("录制快捷键：监听者（进程 {}）不是 Mousetroke，不连", token_pid(&token));
            return false;
        }
        Err(error) => {
            crate::log!("录制快捷键：取不到引擎的身份：{error}");
            return false;
        }
    }
    let Ok(reader) = stream.try_clone() else { return false };
    let generation = {
        let mut s = session();
        s.generation += 1;
        s.stream = Some(stream);
        s.answer = None;
        s.queue.clear();
        s.generation
    };
    std::thread::spawn(move || {
        for line in BufReader::new(reader).lines() {
            let Ok(line) = line else { break };
            let mut s = session();
            if s.generation != generation {
                return;
            }
            match parse(&line) {
                Some(Message::Ok) => s.answer = Some(true),
                Some(Message::No) => s.answer = Some(false),
                Some(Message::Key(combo)) => s.queue.push_back(combo),
                None => {}
            }
            CHANGED.notify_all();
        }
        // 引擎退出或断开：这次录制结束
        let mut s = session();
        if s.generation == generation {
            s.stream = None;
            CHANGED.notify_all();
        }
    });
    let mut s = session();
    if !send_on(&mut s) {
        return false;
    }
    let deadline = Instant::now() + wait;
    while s.answer.is_none() && s.stream.is_some() {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        s = CHANGED.wait_timeout(s, left).unwrap_or_else(|e| e.into_inner()).0;
    }
    if s.answer == Some(true) {
        return true;
    }
    // 没答应：断开，引擎那边如果已经开始录也随之结束
    drop(s);
    stop();
    false
}

fn send_on(s: &mut Session) -> bool {
    let Some(stream) = s.stream.as_mut() else { return false };
    if stream.write_all(b"on\n").is_ok() {
        return true;
    }
    s.stream = None;
    false
}

/// 结束录制：断开连接。
pub(crate) fn stop() {
    let mut s = session();
    s.generation += 1;
    if let Some(stream) = s.stream.take() {
        let _ = stream.shutdown(std::net::Shutdown::Both);
    }
    s.queue.clear();
    CHANGED.notify_all();
}

/// 取下一组录到的键，最多等 `wait`；顺带告诉引擎还在录。连接已断开（引擎退出、没在录）返回错误，
/// 调用方改用浏览器按键，不要接着要。
pub(crate) fn next(wait: Duration) -> io::Result<Option<Combo>> {
    let mut s = session();
    if !send_on(&mut s) {
        return Err(io::ErrorKind::NotConnected.into());
    }
    let deadline = Instant::now() + wait;
    loop {
        if let Some(combo) = s.queue.pop_front() {
            return Ok(Some(combo));
        }
        if s.stream.is_none() {
            return Err(io::ErrorKind::NotConnected.into());
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(None);
        }
        s = CHANGED.wait_timeout(s, left).unwrap_or_else(|e| e.into_inner()).0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_reports_a_lost_connection_instead_of_no_key() {
        stop();
        assert_eq!(next(Duration::from_millis(10)).unwrap_err().kind(), io::ErrorKind::NotConnected);
    }

    #[test]
    fn engine_lines_parse() {
        assert_eq!(parse("ok"), Some(Message::Ok));
        assert_eq!(parse("no"), Some(Message::No));
        let tab = Combo { code: "Tab".into(), ctrl: false, alt: false, shift: false, meta: true };
        assert_eq!(parse(&format!("key {}", tab.encode())), Some(Message::Key(tab)));
        assert_eq!(parse("key :m"), None);
        assert_eq!(parse("Tab:m"), None);
    }

    /// 同一份代码（本测试进程自己）通过；系统自带的 nc 签名不同，被拒绝。
    #[test]
    fn only_peers_signed_like_us_are_trusted() {
        let dir = std::env::temp_dir().join(format!("mousetroke-keyipc-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("s.sock");
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).unwrap();

        let me = UnixStream::connect(&path).unwrap();
        let (accepted, _) = listener.accept().unwrap();
        let token = peer_token(&accepted).unwrap();
        assert_eq!(token_pid(&token), std::process::id());
        assert!(trusted(&token), "同一个进程");
        assert!(trusted(&peer_token(&me).unwrap()));

        let mut nc = std::process::Command::new("/usr/bin/nc")
            .arg("-U")
            .arg(&path)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let (accepted, _) = listener.accept().unwrap();
        let token = peer_token(&accepted).unwrap();
        assert_eq!(token_pid(&token), nc.id());
        assert!(!trusted(&token), "nc 不是 Mousetroke");
        nc.kill().unwrap();
        nc.wait().unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
