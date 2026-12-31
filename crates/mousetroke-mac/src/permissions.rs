//! 轮询始终静默；只有用户点击对应授权按钮时才请求该项权限。
use mousetroke_core::i18n::{keys, t};
use objc2::MainThreadMarker;
use objc2_app_kit::NSWorkspace;
use objc2_core_foundation::{CFBoolean, CFDictionary, CFString};
use objc2_foundation::{NSBundle, NSProcessInfo, NSString, NSURL};
use std::ffi::{c_char, c_void};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::update_helpers::{bundle_root, Identity, BUNDLE_ID};

extern "C" {
    fn kill(pid: i32, signal: i32) -> i32;
}

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrustedWithOptions(options: &CFDictionary) -> u8;
    static kAXTrustedCheckOptionPrompt: &'static CFString;
    fn CGPreflightListenEventAccess() -> bool;
    fn CGRequestListenEventAccess() -> bool;
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRequestScreenCaptureAccess() -> bool;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Permissions {
    pub accessibility: bool,
    /// 监听访问的预检结果；辅助功能也能提供访问，不代表单独授予了输入监控。
    pub input_monitoring: bool,
}

impl Permissions {
    pub fn ready(self) -> bool {
        self.accessibility && self.input_monitoring
    }
}

pub fn check() -> Permissions {
    // 安全：系统常量有静态生命周期；类型化字典保留键和值，只在调用期间借用。
    let accessibility = unsafe {
        let options =
            CFDictionary::from_slices(&[kAXTrustedCheckOptionPrompt], &[CFBoolean::new(false)]);
        AXIsProcessTrustedWithOptions(options.as_opaque()) != 0
    };
    // 安全：这两个公开 C API 不接收指针；请求结果只做记录，下次轮询重新查询。
    let input_monitoring = unsafe { CGPreflightListenEventAccess() };
    Permissions {
        accessibility,
        input_monitoring,
    }
}

/// 引导、两秒轮询与 tap 禁用处理共用短命同 bundle 进程，绕过 TCC 的正／负进程缓存。
/// 不读取配置、不请求权限、不创建文件；调用者必须在 tap 回调外调用。
pub fn check_fresh() -> Option<Permissions> {
    let code = probe(PERMISSION_ARGUMENT)?;
    (0..=3).contains(&code).then_some(Permissions {
        accessibility: code & 1 != 0,
        input_monitoring: code & 2 != 0,
    })
}

const PERMISSION_ARGUMENT: &str = "--permission-status";
const SCREEN_RECORDING_ARGUMENT: &str = "--screen-recording-status";
const SCREEN_RECORDING_REQUEST_ARGUMENT: &str = "--request-screen-recording";

/// 辅助功能授权页随系统版本变化的样子，设置引导与系统设置旁小窗口共用这一套判断。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PermissionPage {
    /// 11–12：系统偏好设置，复选框，修改前可能要先解锁。
    Checkbox,
    /// 13–26：系统设置的“辅助功能”，开关。
    Accessibility,
    /// 27.0–27.2：同一页改名为“设备控制和数据访问”。
    DeviceControl,
    /// 27.3 起：可能要先点“＋”添加，再选允许控制的应用。
    AddApp,
}

impl PermissionPage {
    pub fn current() -> Self {
        let version = NSProcessInfo::processInfo().operatingSystemVersion();
        Self::for_version(version.majorVersion, version.minorVersion)
    }

    pub fn for_version(major: isize, minor: isize) -> Self {
        match (major, minor) {
            (..=12, _) => Self::Checkbox,
            (13..=26, _) => Self::Accessibility,
            (27, ..=2) => Self::DeviceControl,
            _ => Self::AddApp,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Checkbox => "checkbox",
            Self::Accessibility => "accessibility",
            Self::DeviceControl => "device_control",
            Self::AddApp => "add_app",
        }
    }
}

/// 当前正在运行的 `.app` 包路径；直接跑开发二进制或单元测试时返回 `None`。
pub fn app_bundle_path() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.canonicalize().ok().or(Some(exe)))
        .and_then(|exe| bundle_root(&exe).ok().map(Path::to_path_buf))
}

/// 在系统设置权限列表里显示的应用名称：正式版为 `Mousetroke`，副本为 `MousetrokeCircleDrill`。
pub fn app_name() -> String {
    let bundle = app_bundle_path();
    let (display_name, bundle_name) = if bundle.is_some() {
        let main = NSBundle::mainBundle();
        let read = |key: &str| {
            main.objectForInfoDictionaryKey(&NSString::from_str(key))
                .and_then(|obj| obj.downcast::<NSString>().ok())
                .map(|s| s.to_string())
        };
        (read("CFBundleDisplayName"), read("CFBundleName"))
    } else {
        (None, None)
    };
    resolve_app_name(display_name.as_deref(), bundle_name.as_deref(), bundle.as_deref())
}

fn resolve_app_name(display_name: Option<&str>, bundle_name: Option<&str>, bundle_path: Option<&Path>) -> String {
    fn clean(s: Option<&str>) -> Option<&str> {
        s.map(str::trim).filter(|s| !s.is_empty())
    }
    if let Some(name) = clean(display_name).or_else(|| clean(bundle_name)) {
        return name.to_string();
    }
    if let Some(stem) = bundle_path.and_then(|p| p.file_stem()).and_then(|s| s.to_str()).map(str::trim).filter(|s| !s.is_empty()) {
        return stem.to_string();
    }
    "Mousetroke".to_string()
}

/// 以本程序的另一个短命进程查询，返回它的退出码。
fn probe(argument: &str) -> Option<i32> {
    let mut child = Command::new(std::env::current_exe().ok()?)
        .arg(argument)
        .process_group(0)
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .spawn().ok()?;
    finish_within(&mut child, Duration::from_secs(2))?.code()
}

/// 屏幕录制权限。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ScreenRecording {
    Granted,
    /// 拒绝过，或者打开后又关掉了：系统不会再弹提示，只能去系统设置里打开。
    Denied,
    /// 从没申请过：申请时系统会弹提示。
    NotAsked,
}

/// 发起录屏权限申请后的结果；区分“已启动子进程（含超时）”与“启动失败回退”。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RequestOutcome {
    Completed,
    TimedOut,
    FallbackInProcess,
}

/// 打开系统设置隐私页的结果：只有确认到达目标页时，才适合直接贴上拖入列表的小窗口。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OpenedPane {
    Target,
    Fallback,
}

impl ScreenRecording {
    /// 三种状态的编号沿用 `TCCAccessPreflight` 的返回值，也用作探针进程的退出码。
    fn from_code(code: i32) -> Option<Self> {
        Some(match code {
            0 => Self::Granted,
            1 => Self::Denied,
            2 => Self::NotAsked,
            _ => return None,
        })
    }

    /// 在新进程里查，不弹窗。`CGPreflightScreenCaptureAccess` 在进程内有缓存，引擎启动后才打开的开关查不到。
    pub(crate) fn check_fresh() -> Result<Self, String> {
        probe(SCREEN_RECORDING_ARGUMENT).and_then(Self::from_code).ok_or_else(|| "Check screen recording access".into())
    }

    /// 仅启动 `--request-screen-recording` 短命同 bundle 子进程，不阻塞等待。
    /// 适合在主线程确认任务有效后立即返回，把限时等待和回收交给工作线程。
    pub(crate) fn spawn_request() -> Result<Child, String> {
        let exe = std::env::current_exe().map_err(|error| error.to_string())?;
        Command::new(exe)
            .arg(SCREEN_RECORDING_REQUEST_ARGUMENT)
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| error.to_string())
    }

    /// 在工作线程里限时等待并回收申请子进程；超时时杀掉整个进程组，不重复在父进程再申请。
    pub(crate) fn wait_request(mut child: Child) -> RequestOutcome {
        if finish_within(&mut child, Duration::from_secs(2)).is_some() {
            RequestOutcome::Completed
        } else {
            RequestOutcome::TimedOut
        }
    }

    /// 仅在子进程启动失败时使用的父进程公开接口回退。
    pub(crate) fn request_in_process() {
        // 安全：无参数的公开接口；返回值是申请前的状态，用不上。
        unsafe { CGRequestScreenCaptureAccess() };
    }

    /// 工作线程同步申请辅助（后台补申请用）：先启动子进程再等待，仅在启动失败时回退。
    pub(crate) fn request_on_worker() -> RequestOutcome {
        run_request(Self::spawn_request, Self::wait_request, Self::request_in_process)
    }
}

/// 区分“子进程启动失败”与“已启动但超时”：只有根本没启动成功才走父进程回退，避免超时后再触发一次重复申请。
fn run_request<C>(
    spawn: impl FnOnce() -> Result<C, String>,
    wait: impl FnOnce(C) -> RequestOutcome,
    fallback: impl FnOnce(),
) -> RequestOutcome {
    match spawn() {
        Ok(child) => wait(child),
        Err(error) => {
            crate::log!("启动录屏权限申请子进程失败，回退到本进程调用: {error}");
            fallback();
            RequestOutcome::FallbackInProcess
        }
    }
}

/// 公开接口只说有没有授权，分不清“没申请过”和“拒绝过”，所以先问系统的私有接口；
/// 以后的系统里没有它时退回公开接口，按没申请过处理：再申请一次没有坏处。
fn screen_recording_code() -> i32 {
    extern "C" {
        fn dlopen(path: *const c_char, mode: i32) -> *mut c_void;
        fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    // 安全：路径和名称是有效的 C 字符串；函数签名取自系统，两个参数是服务名和可以为空的选项。
    unsafe {
        let tcc = dlopen(c"/System/Library/PrivateFrameworks/TCC.framework/TCC".as_ptr(), 1);
        let preflight = if tcc.is_null() { tcc } else { dlsym(tcc, c"TCCAccessPreflight".as_ptr()) };
        if !preflight.is_null() {
            let preflight: extern "C" fn(&CFString, *const c_void) -> i32 = std::mem::transmute(preflight);
            return preflight(&CFString::from_static_str("kTCCServiceScreenCapture"), std::ptr::null());
        }
        if CGPreflightScreenCaptureAccess() { 0 } else { 2 }
    }
}

/// 限时等子进程结束；超时或查询失败时终止并回收，返回 None。
/// 子进程须以 `process_group(0)` 启动：它再启动的程序在同一组里，一并终止。
fn finish_within(child: &mut Child, limit: Duration) -> Option<ExitStatus> {
    let deadline = Instant::now() + limit;
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return Some(status);
        }
        if Instant::now() >= deadline {
            // 安全：子进程尚未回收，PID 和同号的进程组不会被复用；SIGKILL=9。
            unsafe { kill(-(child.id() as i32), 9) };
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

const CLEAR_ARGUMENT: &str = "--clear-stale-accessibility";
/// 查权限、核实签名和清除合计的上限；期间主线程在等，到点就直接请求授权。
const CLEAR_LIMIT: Duration = Duration::from_secs(2);

/// 两个可执行入口都先处理内部子进程参数，避免开发用设置程序意外递归打开窗口。
pub fn exit_if_probe() {
    crate::ocr::vision::exit_if_child();
    if std::env::args().skip(1).eq([SCREEN_RECORDING_ARGUMENT]) {
        std::process::exit(screen_recording_code());
    }
    if std::env::args().skip(1).eq([SCREEN_RECORDING_REQUEST_ARGUMENT]) {
        // 安全：无参数的公开接口；短命子进程拥有独立的一次性调用状态，归属沿责任链记到父进程 `.app`。
        let granted = unsafe { CGRequestScreenCaptureAccess() };
        std::process::exit(i32::from(!granted));
    }
    if std::env::args().skip(1).eq([PERMISSION_ARGUMENT]) {
        let status = check();
        std::process::exit(i32::from(status.accessibility) | (i32::from(status.input_monitoring) << 1));
    }
    if std::env::args().skip(1).eq([CLEAR_ARGUMENT]) {
        let result = clear_stale(check().accessibility, own_identity, || reset(&mut reset_command()));
        if let Err(error) = &result {
            println!("{error}");
        }
        std::process::exit(i32::from(result.is_err()));
    }
}

/// 清除本应用的辅助功能记录。标识必须给出：省略时 tccutil 会清掉所有应用的授权。
fn reset_command() -> Command {
    let mut command = Command::new("/usr/bin/tccutil");
    command.args(["reset", "Accessibility", BUNDLE_ID]);
    command
}

fn reset(command: &mut Command) -> Result<(), String> {
    let output = command.stdin(Stdio::null()).output().map_err(|error| error.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!("{}: {}", output.status, String::from_utf8_lossy(&output.stderr).trim()))
    }
}

/// 本应用经过核实的签名身份，与更新器用同一套规则。
fn own_identity() -> Result<Identity, String> {
    let exe = std::env::current_exe().and_then(|exe| exe.canonicalize()).map_err(|error| error.to_string())?;
    bundle_root(&exe).and_then(crate::update::identity).map_err(|error| format!("{error:?}"))
}

/// 在新进程里执行，`trusted` 因此是最新状态，不受引擎进程的缓存影响：刚打开的开关不会被清掉。
/// 只有 Developer ID 版本才清：需要修复的是从自签名换到它的那一次，而自签名、开发和临时签名的包
/// 与正式版同标识，清除会删掉正式版仍有效的授权。
fn clear_stale(
    trusted: bool,
    identity: impl FnOnce() -> Result<Identity, String>,
    reset: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    if trusted {
        return Err("already granted".into());
    }
    let identity = identity()?;
    if identity != Identity::DeveloperId {
        return Err(format!("not a Developer ID build: {identity:?}"));
    }
    reset()
}

/// 运行清除用的子进程，最多等 `limit`；失败时带上它输出的原因。
fn run_clear(command: &mut Command, limit: Duration) -> Result<(), String> {
    let mut child = command
        .process_group(0)
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null())
        .spawn().map_err(|error| error.to_string())?;
    let status = finish_within(&mut child, limit).ok_or("timed out")?;
    if status.success() {
        return Ok(());
    }
    let output = child.wait_with_output().map_err(|error| error.to_string())?;
    Err(format!("{status}: {}", String::from_utf8_lossy(&output.stdout).trim()))
}

fn clear_in_child() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    run_clear(Command::new(exe).arg(CLEAR_ARGUMENT), CLEAR_LIMIT)
}

/// 签名证书换过之后，系统设置里的旧条目仍显示已打开，却不再对应本应用，再请求授权也不会更新它。
/// 所以用户点授权时先清掉本应用的旧记录，再发起请求；没有清除或清除失败都不影响请求。
///
/// - `owner`：系统把授权记在哪个应用名下。从终端直接运行时是终端，查到的是终端有没有权限，
///   清本应用的记录会误删已安装的同一版本仍有效的授权。
/// - `trusted`：本进程已有权限，不必启动子进程，也就不会阻塞正在处理输入的主线程。
/// - `cleared`：本进程已经清过。之后的记录都是当前签名写的，再清只会删掉用户正要打开的条目。
fn request_accessibility(
    owner: Option<&str>,
    trusted: bool,
    cleared: &AtomicBool,
    clear: impl FnOnce() -> Result<(), String>,
    prompt: impl FnOnce() -> bool,
) -> bool {
    if owner == Some(BUNDLE_ID) && !trusted && !cleared.load(Ordering::Relaxed) {
        let started = Instant::now();
        let result = clear();
        crate::log!("清除本应用的辅助功能旧记录: {result:?}，耗时 {} ms", started.elapsed().as_millis());
        cleared.store(result.is_ok(), Ordering::Relaxed);
    }
    prompt()
}

/// 在短命子进程里查询当前是否已授录屏权限（绕过进程内预检缓存），供偏好设置展示状态。
pub fn screen_recording_granted() -> bool {
    ScreenRecording::check_fresh().map_or_else(
        |_| unsafe { CGPreflightScreenCaptureAccess() },
        |state| state == ScreenRecording::Granted,
    )
}

/// 从偏好设置发起录屏授权引导：必要时补登记，再打开录屏页并在系统接受目标页链接时显示共用拖动小窗。
pub fn request_screen_recording() {
    crate::ocr::access::request_from_settings();
}

/// 两种进程来自同一个已签名 bundle、同一个可执行文件，TCC 使用相同的 designated requirement。
/// 设置界面的原生命令和菜单回调均在主线程调用，系统弹窗不会在后台线程创建。
pub fn request(accessibility: bool) -> Result<(), String> {
    // 新的权限请求立即作废更早排队的录屏打开回调，避免迟到回调覆盖后开的辅助功能/输入监控小窗。
    let generation = crate::permission_helper::claim_generation();
    let pane = if accessibility {
        static CLEARED: AtomicBool = AtomicBool::new(false);
        // LaunchServices 启动应用时写入自己的标识，子进程继承，与系统记授权的归属一致。
        let owner = std::env::var("__CFBundleIdentifier").ok();
        let granted = request_accessibility(
            owner.as_deref(),
            check().accessibility,
            &CLEARED,
            clear_in_child,
            || unsafe {
                let options = CFDictionary::from_slices(&[kAXTrustedCheckOptionPrompt], &[CFBoolean::new(true)]);
                AXIsProcessTrustedWithOptions(options.as_opaque()) != 0
            },
        );
        crate::log!("用户请求辅助功能权限: {granted}");
        "Privacy_Accessibility"
    } else {
        let granted = unsafe { CGRequestListenEventAccess() };
        // 某些系统仅请求 API 不会登记列表；真实监听 tap 的创建也触发 TCC 登记。
        crate::events::register_input_monitoring();
        crate::log!("用户请求输入监控权限: {granted}");
        "Privacy_ListenEvent"
    };
    let opened = open_pane(pane)?;
    if opened == OpenedPane::Target {
        if let Some(mtm) = MainThreadMarker::new() {
            let kind = if accessibility {
                crate::permission_helper::Kind::Accessibility
            } else {
                crate::permission_helper::Kind::InputMonitoring
            };
            if let Err(error) = crate::permission_helper::show_for_generation(mtm, kind, generation) {
                crate::log!("显示权限拖动引导失败: {error}");
            }
        }
    }
    Ok(())
}

/// 打开系统设置里的一个隐私页面；区分精确目标页和通用隐私总页回退。
pub(crate) fn open_pane(pane: &str) -> Result<OpenedPane, String> {
    // 旧版安全性面板 URL 也由 macOS 13+ 的 System Settings 处理；拒绝 URL 时回退到隐私总页。
    for (url, opened) in [
        (format!("x-apple.systempreferences:com.apple.preference.security?{pane}"), OpenedPane::Target),
        ("x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension".into(), OpenedPane::Fallback),
        ("x-apple.systempreferences:com.apple.preference.security".into(), OpenedPane::Fallback),
    ] {
        if NSURL::URLWithString(&NSString::from_str(&url))
            .is_some_and(|url| NSWorkspace::sharedWorkspace().openURL(&url))
        {
            return Ok(opened);
        }
        crate::log!("打开权限面板失败: {url}");
    }
    Err(t(keys::MAC_SETTINGS_OPEN_FAILED).into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// 走一次点击，返回依次发生的步骤。
    fn click(owner: Option<&str>, trusted: bool, cleared: &AtomicBool, result: Result<(), String>) -> Vec<&'static str> {
        let steps = RefCell::new(Vec::new());
        let step = |name| steps.borrow_mut().push(name);
        let granted = request_accessibility(owner, trusted, cleared, || { step("clear"); result }, || { step("prompt"); true });
        assert!(granted);
        steps.into_inner()
    }

    #[test]
    fn a_successful_clear_happens_once_before_the_request() {
        let cleared = AtomicBool::new(false);
        // 失败可以在下次点击重试
        assert_eq!(click(Some(BUNDLE_ID), false, &cleared, Err("failed".into())), ["clear", "prompt"]);
        assert_eq!(click(Some(BUNDLE_ID), false, &cleared, Ok(())), ["clear", "prompt"]);
        // 连续点击：条目已是当前签名新建的，不能再清
        assert_eq!(click(Some(BUNDLE_ID), false, &cleared, Ok(())), ["prompt"]);
    }

    #[test]
    fn granted_or_differently_attributed_processes_never_clear() {
        for (owner, trusted) in [(Some(BUNDLE_ID), true), (None, false), (Some("com.apple.Terminal"), false), (Some("io.github.eiaao.mousetroke.other"), false)] {
            assert_eq!(click(owner, trusted, &AtomicBool::new(false), Ok(())), ["prompt"], "{owner:?}");
        }
    }

    #[test]
    fn only_a_verified_developer_id_build_without_access_resets() {
        let resets = |trusted, identity: Result<Identity, String>| {
            let reset = std::cell::Cell::new(false);
            let result = clear_stale(trusted, || identity, || { reset.set(true); Ok(()) });
            assert_eq!(result.is_ok(), reset.get());
            reset.get()
        };
        assert!(resets(false, Ok(Identity::DeveloperId)));
        assert!(!resets(true, Ok(Identity::DeveloperId)), "刚授权");
        assert!(!resets(false, Ok(Identity::SelfSigned("a".repeat(40)))), "自签名");
        assert!(!resets(false, Err("Signature".into())), "核实失败");
        // 测试程序不在应用包里，核实必须失败
        assert!(own_identity().is_err());
        assert!(clear_stale(false, || Ok(Identity::DeveloperId), || Err("failed".into())).is_err());
    }

    #[test]
    fn clearing_is_bounded_and_leaves_no_process_behind() {
        let shell = |script: &str, limit| run_clear(Command::new("/bin/sh").args(["-c", script]), limit);
        let long = Duration::from_secs(20);
        assert_eq!(shell("exit 0", long), Ok(()));
        assert!(shell("echo reason; exit 1", long).unwrap_err().ends_with("reason"));
        assert!(run_clear(&mut Command::new("/nonexistent"), long).is_err());
        // 子进程再启动的程序（codesign、tccutil）也要一起终止
        let file = std::env::temp_dir().join(format!("mousetroke-clear-{}", std::process::id()));
        let started = Instant::now();
        let result = shell(&format!("sleep 30 & echo $! > '{}'; wait", file.display()), Duration::from_millis(500));
        assert_eq!(result, Err("timed out".into()));
        assert!(started.elapsed() < Duration::from_secs(5));
        let pid: i32 = std::fs::read_to_string(&file).unwrap().trim().parse().unwrap();
        std::fs::remove_file(&file).unwrap();
        // 孙进程由系统回收，稍等片刻
        let gone = (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(20));
            unsafe { kill(pid, 0) != 0 }
        });
        assert!(gone, "{pid}");
    }

    #[test]
    fn screen_recording_states_come_from_the_probe_exit_code() {
        use ScreenRecording::*;
        assert_eq!([0, 1, 2].map(ScreenRecording::from_code), [Some(Granted), Some(Denied), Some(NotAsked)]);
        assert_eq!(ScreenRecording::from_code(101), None, "探针自己崩溃");
        // 只查询，不会弹窗
        assert!(ScreenRecording::from_code(screen_recording_code()).is_some());
    }

    #[test]
    fn a_failing_reset_is_reported() {
        assert!(reset(&mut Command::new("/usr/bin/false")).is_err());
        assert!(reset(&mut Command::new("/nonexistent")).is_err());
        assert_eq!(reset(&mut Command::new("/usr/bin/true")), Ok(()));
    }

    #[test]
    fn reset_names_the_service_and_this_app_only() {
        let command = reset_command();
        assert_eq!(command.get_program(), "/usr/bin/tccutil");
        assert_eq!(command.get_args().collect::<Vec<_>>(), ["reset", "Accessibility", "io.github.eiaao.mousetroke"]);
    }

    #[test]
    fn app_name_matches_bundle_display_name_for_formal_and_drill_builds() {
        assert_eq!(
            resolve_app_name(
                Some("MousetrokeCircleDrill"),
                Some("Mousetroke"),
                Some(Path::new("/tmp/MousetrokeCircleDrill.app")),
            ),
            "MousetrokeCircleDrill"
        );
        assert_eq!(
            resolve_app_name(None, Some("MousetrokeCircleDrill"), Some(Path::new("/tmp/Other.app"))),
            "MousetrokeCircleDrill"
        );
        assert_eq!(
            resolve_app_name(Some("  "), None, Some(Path::new("/Applications/MousetrokeCircleDrill.app"))),
            "MousetrokeCircleDrill"
        );
        assert_eq!(resolve_app_name(None, None, None), "Mousetroke");
        // 测试二进制不在 .app 包里，返回默认名且不泄露 cargo test 二进制名
        assert_eq!(app_bundle_path(), None);
        assert_eq!(app_name(), "Mousetroke");
    }

    #[test]
    fn permission_page_follows_the_system_version() {
        for (major, minor, page, name) in [
            (10, 16, PermissionPage::Checkbox, "checkbox"),
            (11, 0, PermissionPage::Checkbox, "checkbox"),
            (12, 7, PermissionPage::Checkbox, "checkbox"),
            (13, 0, PermissionPage::Accessibility, "accessibility"),
            (16, 3, PermissionPage::Accessibility, "accessibility"),
            (26, 4, PermissionPage::Accessibility, "accessibility"),
            (27, 0, PermissionPage::DeviceControl, "device_control"),
            (27, 2, PermissionPage::DeviceControl, "device_control"),
            (27, 3, PermissionPage::AddApp, "add_app"),
            (28, 0, PermissionPage::AddApp, "add_app"),
        ] {
            assert_eq!(PermissionPage::for_version(major, minor), page, "{major}.{minor}");
            assert_eq!(page.as_str(), name);
        }
    }

    #[test]
    fn screen_recording_request_falls_back_only_on_spawn_error_never_on_timeout() {
        let fallback_calls = std::cell::Cell::new(0);
        // 子进程正常结束：不触发父进程回退
        assert_eq!(
            run_request(|| Ok(()), |_| RequestOutcome::Completed, || fallback_calls.set(fallback_calls.get() + 1)),
            RequestOutcome::Completed
        );
        // 子进程已启动但超时：不触发父进程重复调用
        let outcome = run_request(
            || {
                Command::new("/bin/sleep")
                    .arg("10")
                    .process_group(0)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .map_err(|e| e.to_string())
            },
            |mut child| {
                if finish_within(&mut child, Duration::from_millis(80)).is_some() {
                    RequestOutcome::Completed
                } else {
                    RequestOutcome::TimedOut
                }
            },
            || fallback_calls.set(fallback_calls.get() + 1),
        );
        assert_eq!((outcome, fallback_calls.get()), (RequestOutcome::TimedOut, 0));

        // 只有启动失败才回退到本进程公开接口
        assert_eq!(
            run_request::<()>(|| Err("spawn failed".into()), |_| unreachable!(), || fallback_calls.set(fallback_calls.get() + 1)),
            RequestOutcome::FallbackInProcess
        );
        assert_eq!(fallback_calls.get(), 1);
    }
}
