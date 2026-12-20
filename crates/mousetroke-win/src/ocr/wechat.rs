//! 本机微信的识别组件（微信 4.x）。
//!
//! 识别组件 `wxocr.dll` 是微信下载的插件，不能直接调用：微信把自己的主程序以 `--type=wxocr` 再启动一份当识别进程，
//! 通过 `mmmojo_64.dll`（微信对 Chromium Mojo 进程通信的封装）收发消息。这里照着做同样的握手；
//! 协议参考社区项目 wechat_ocr_sdk（MIT）。不打包、不分发微信的任何文件，只用用户本机已有的。
//!
//! 识别进程启动约 0.5 秒，之后每次识别约 0.4 秒；所以识别完先留着，空闲几分钟再关掉。
//! 识别组件只收图片文件，图片先写到临时文件，识别完删掉。

use super::Unavailable;
use mousetroke_core::ocr::{wechat as msg, Line};
use std::ffi::{c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::{PCSTR, PCWSTR};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
/// 空闲这么久就关掉识别进程。
const IDLE: Duration = Duration::from_secs(180);

/// 本机微信：运行库目录（含 `mmmojo_64.dll`）、主程序、识别组件目录（含 `wxocr.dll`）。
struct Install {
    runtime: PathBuf,
    exe: PathBuf,
    plugin: PathBuf,
}

/// 目录下名字是版本号、并且含 `file` 的子目录里，版本最高的那个。
fn newest(dir: &Path, file: &str) -> Option<PathBuf> {
    let version = |p: &Path| p.file_name().map(|n| n.to_string_lossy().split('.').map(|v| v.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>());
    std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.join(file).is_file()).max_by_key(|p| version(p))
}

fn find() -> Option<Install> {
    let appdata = PathBuf::from(std::env::var_os("APPDATA")?);
    let plugin = newest(&appdata.join(r"Tencent\xwechat\XPlugin\Plugins\WeChatOcr"), r"extracted\wxocr.dll")?.join("extracted");
    let program_files = std::env::var_os("ProgramFiles").map(|p| PathBuf::from(p).join(r"Tencent\Weixin"));
    let root = install_path().into_iter().chain(program_files).find(|r| r.join("Weixin.exe").is_file())?;
    Some(Install { runtime: newest(&root, "mmmojo_64.dll")?, exe: root.join("Weixin.exe"), plugin })
}

/// 注册表里记的微信安装位置。
fn install_path() -> Option<PathBuf> {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|root| {
        let mut buf = [0u16; 520];
        let mut size = (buf.len() * 2) as u32;
        let ok = unsafe { RegGetValueW(root, windows::core::w!(r"Software\Tencent\Weixin"), windows::core::w!("InstallPath"), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut size)) }.is_ok();
        let len = (size as usize / 2).saturating_sub(1).min(buf.len());
        (ok && len > 0).then(|| PathBuf::from(String::from_utf16_lossy(&buf[..len])))
    })
}

pub(super) fn available() -> bool {
    find().is_some()
}

/// `mmmojo_64.dll` 的导出函数。加载后不再卸载：它开的通信线程停不干净，卸载会出错。
/// 设置环境参数的两个函数是 C 可变参数函数，只带一个参数时在 x64 上和三参数的普通函数一样调用。
#[allow(non_snake_case)]
struct Mojo {
    CreateMMMojoEnvironment: unsafe extern "C" fn() -> *mut c_void,
    SetCallback: unsafe extern "C" fn(*mut c_void, c_int, *const c_void),
    SetParamInt: unsafe extern "C" fn(*mut c_void, c_int, c_int),
    SetParamStr: unsafe extern "C" fn(*mut c_void, c_int, *const u16),
    AppendMMSubProcessSwitchNative: unsafe extern "C" fn(*mut c_void, *const c_char, *const u16),
    StartMMMojoEnvironment: unsafe extern "C" fn(*mut c_void),
    StopMMMojoEnvironment: unsafe extern "C" fn(*mut c_void),
    RemoveMMMojoEnvironment: unsafe extern "C" fn(*mut c_void),
    CreateMMMojoWriteInfo: unsafe extern "C" fn(c_int, bool, u32) -> *mut c_void,
    GetMMMojoWriteInfoRequest: unsafe extern "C" fn(*mut c_void, usize) -> *mut c_void,
    SendMMMojoWriteInfo: unsafe extern "C" fn(*mut c_void, *mut c_void) -> bool,
    RemoveMMMojoWriteInfo: unsafe extern "C" fn(*mut c_void),
    GetMMMojoReadInfoRequest: unsafe extern "C" fn(*const c_void, *mut u32) -> *const c_void,
    RemoveMMMojoReadInfo: unsafe extern "C" fn(*const c_void),
}

static MOJO: OnceLock<Result<Mojo, String>> = OnceLock::new();

// 导出函数按字段的类型转换，类型写在 `Mojo` 里
#[allow(clippy::missing_transmute_annotations)]
fn mojo(runtime: &Path) -> Result<&'static Mojo, String> {
    let load = || unsafe {
        let path: Vec<u16> = runtime.join("mmmojo_64.dll").to_string_lossy().encode_utf16().chain([0]).collect();
        let lib = LoadLibraryW(PCWSTR(path.as_ptr())).map_err(|e| format!("Load mmmojo_64.dll: {e}"))?;
        macro_rules! f {
            ($name:literal) => {
                std::mem::transmute(GetProcAddress(lib, PCSTR(concat!($name, "\0").as_ptr())).ok_or(concat!("mmmojo_64.dll has no ", $name))?)
            };
        }
        let init: unsafe extern "C" fn(c_int, *const *const c_char) = f!("InitializeMMMojo");
        init(0, std::ptr::null());
        Ok(Mojo {
            CreateMMMojoEnvironment: f!("CreateMMMojoEnvironment"),
            SetCallback: f!("SetMMMojoEnvironmentCallbacks"),
            SetParamInt: f!("SetMMMojoEnvironmentInitParams"),
            SetParamStr: f!("SetMMMojoEnvironmentInitParams"),
            AppendMMSubProcessSwitchNative: f!("AppendMMSubProcessSwitchNative"),
            StartMMMojoEnvironment: f!("StartMMMojoEnvironment"),
            StopMMMojoEnvironment: f!("StopMMMojoEnvironment"),
            RemoveMMMojoEnvironment: f!("RemoveMMMojoEnvironment"),
            CreateMMMojoWriteInfo: f!("CreateMMMojoWriteInfo"),
            GetMMMojoWriteInfoRequest: f!("GetMMMojoWriteInfoRequest"),
            SendMMMojoWriteInfo: f!("SendMMMojoWriteInfo"),
            RemoveMMMojoWriteInfo: f!("RemoveMMMojoWriteInfo"),
            GetMMMojoReadInfoRequest: f!("GetMMMojoReadInfoRequest"),
            RemoveMMMojoReadInfo: f!("RemoveMMMojoReadInfo"),
        })
    };
    MOJO.get_or_init(load).as_ref().map_err(Clone::clone)
}

// ---------------------------------------------------------------- 回调

/// 识别进程的状态：`ready` 是握手结果（`None` 还在等），`reply` 是最近一次的识别结果。
struct Conn {
    ready: Option<bool>,
    reply: Option<(u64, Result<Vec<Line>, i32>)>,
}

static CONN: Mutex<Conn> = Mutex::new(Conn { ready: None, reply: None });
static CHANGED: Condvar = Condvar::new();

fn update(f: impl FnOnce(&mut Conn)) {
    if let Ok(mut c) = CONN.lock() {
        f(&mut c);
    }
    CHANGED.notify_all();
}

unsafe extern "C" fn on_read(kind: u32, info: *const c_void, _: *mut c_void) {
    let Some(Ok(m)) = MOJO.get() else { return };
    if info.is_null() {
        return;
    }
    let mut size = 0u32;
    let data = (m.GetMMMojoReadInfoRequest)(info, &mut size);
    if !data.is_null() && size > 0 {
        let data = std::slice::from_raw_parts(data.cast::<u8>(), size as usize);
        match kind {
            msg::HANDSHAKE => update(|c| c.ready = Some(msg::handshake_ok(data))),
            msg::RESPONSE => update(|c| c.reply = Some(msg::response(data))),
            _ => {}
        }
    }
    (m.RemoveMMMojoReadInfo)(info);
}

unsafe extern "C" fn on_connect(connected: bool, _: *mut c_void) {
    if !connected {
        update(|c| c.ready = Some(false));
    }
}

unsafe extern "C" fn on_lost(_: *mut c_void) {
    update(|c| c.ready = Some(false));
}

unsafe extern "C" fn on_launch_failed(_: c_int, _: *mut c_void) {
    update(|c| c.ready = Some(false));
}

unsafe extern "C" fn ignore(_: *mut c_void) {}

unsafe extern "C" fn ignore_error(_: *const c_void, _: c_int, _: *mut c_void) {}

// ---------------------------------------------------------------- 识别进程

/// 开着的识别进程（通信环境）和上次使用的时间。
struct Session {
    env: *mut c_void,
    used: Instant,
}

// SAFETY: 通信环境只在持有 SESSION 锁时使用。
unsafe impl Send for Session {}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);
static TASK: AtomicU64 = AtomicU64::new(1);

impl Session {
    unsafe fn start(m: &Mojo, install: &Install) -> Result<Session, String> {
        update(|c| *c = Conn { ready: None, reply: None });
        let env = (m.CreateMMMojoEnvironment)();
        if env.is_null() {
            return Err("CreateMMMojoEnvironment failed".into());
        }
        let callbacks: [(c_int, *const c_void); 9] = [
            (0, (&CONN as *const Mutex<Conn>).cast()),
            (1, on_read as *const c_void),
            (2, on_read as *const c_void),
            (3, on_read as *const c_void),
            (4, on_connect as *const c_void),
            (5, on_lost as *const c_void),
            (6, ignore as *const c_void),
            (7, on_launch_failed as *const c_void),
            (8, ignore_error as *const c_void),
        ];
        for (kind, f) in callbacks {
            (m.SetCallback)(env, kind, f);
        }
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        (m.SetParamInt)(env, 0, 1);
        let exe = wide(&install.exe.to_string_lossy());
        (m.SetParamStr)(env, 2, exe.as_ptr());
        for (name, value) in [(c"no-sandbox", String::new()), (c"user-lib-dir", install.runtime.to_string_lossy().into()), (c"app-path", install.plugin.to_string_lossy().into()), (c"type", "wxocr".into())] {
            (m.AppendMMSubProcessSwitchNative)(env, name.as_ptr(), wide(&value).as_ptr());
        }
        (m.StartMMMojoEnvironment)(env);
        let session = Session { env, used: Instant::now() };
        match wait(CONNECT_TIMEOUT, |c| c.ready) {
            Some(true) => Ok(session),
            ready => {
                session.stop(m);
                Err(if ready.is_some() { "WeChat OCR failed to start".into() } else { "WeChat OCR start timed out".into() })
            }
        }
    }

    unsafe fn stop(self, m: &Mojo) {
        (m.StopMMMojoEnvironment)(self.env);
        (m.RemoveMMMojoEnvironment)(self.env);
    }

    unsafe fn send(&self, m: &Mojo, data: &[u8]) -> bool {
        let info = (m.CreateMMMojoWriteInfo)(1, false, msg::REQUEST);
        if info.is_null() {
            return false;
        }
        let dst = (m.GetMMMojoWriteInfoRequest)(info, data.len());
        if dst.is_null() {
            (m.RemoveMMMojoWriteInfo)(info);
            return false;
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), dst.cast::<u8>(), data.len());
        (m.SendMMMojoWriteInfo)(self.env, info)
    }
}

/// 等到 `pick` 从状态里取出结果，最多等 `timeout`。
fn wait<T>(timeout: Duration, mut pick: impl FnMut(&mut Conn) -> Option<T>) -> Option<T> {
    let deadline = Instant::now() + timeout;
    let mut conn = CONN.lock().ok()?;
    loop {
        if let Some(v) = pick(&mut conn) {
            return Some(v);
        }
        let left = deadline.checked_duration_since(Instant::now())?;
        conn = CHANGED.wait_timeout(conn, left).ok()?.0;
    }
}

/// 空闲久了关掉识别进程。
fn watch_idle() {
    let _ = std::thread::Builder::new().name("wechat-ocr-idle".into()).spawn(|| loop {
        std::thread::sleep(Duration::from_secs(30));
        let Ok(mut session) = SESSION.lock() else { return };
        match session.as_ref() {
            Some(s) if s.used.elapsed() >= IDLE => {
                if let (Some(s), Some(Ok(m))) = (session.take(), MOJO.get()) {
                    unsafe { s.stop(m) };
                }
                return;
            }
            Some(_) => {}
            None => return,
        }
    });
}

pub(super) fn recognize(bgra: &[u8], w: u32, h: u32) -> Result<Vec<Line>, String> {
    let install = find().ok_or_else(|| Unavailable::WeChat.message())?;
    let m = mojo(&install.runtime)?;
    let mut session = SESSION.lock().map_err(|e| e.to_string())?;
    // 识别进程退出了（比如微信升级）就重新开
    if CONN.lock().is_ok_and(|c| c.ready == Some(false)) {
        if let Some(s) = session.take() {
            unsafe { s.stop(m) };
        }
    }
    if session.is_none() {
        *session = Some(unsafe { Session::start(m, &install)? });
        watch_idle();
    }
    let s = session.as_mut().ok_or("No session")?;
    let task = TASK.fetch_add(1, Ordering::Relaxed);
    let file = std::env::temp_dir().join(format!("mousetroke-ocr-{}-{task}.png", std::process::id()));
    std::fs::write(&file, super::png(bgra, w, h)?).map_err(|e| format!("{}: {e}", file.display()))?;
    update(|c| c.reply = None);
    let sent = unsafe { s.send(m, &msg::request(task, &file.to_string_lossy())) };
    let reply = if sent { wait(REQUEST_TIMEOUT, |c| c.reply.take_if(|(t, _)| *t == task).map(|(_, r)| r)) } else { None };
    let _ = std::fs::remove_file(&file);
    s.used = Instant::now();
    match reply {
        Some(Ok(lines)) => Ok(lines),
        Some(Err(code)) => Err(format!("WeChat OCR error {code}")),
        None if sent => Err("WeChat OCR timed out".into()),
        None => Err("WeChat OCR send failed".into()),
    }
}
