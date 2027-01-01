//! 托盘图标、隐藏控制窗口、暂停热键与托盘菜单。
//!
//! 控制窗口与钩子同线程：wndproc 通过 [`crate::engine::with_engine`] 直接访问引擎。
//! 它是隐藏的顶层窗口（不是 message-only），以便收到 `WM_DISPLAYCHANGE` 与
//! `TaskbarCreated` 广播（Explorer 重启后需重新添加托盘图标）。
//!
//! 交互：左键单击图标 → 打开设置；右键 → 菜单（暂停/设置/配置文件夹/开机自启/重启/退出）。
//! 暂停时图标变灰，提示文字同步更新。

use std::cell::RefCell;
use std::path::PathBuf;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::RemoteDesktop::{WTSRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW, NIN_BALLOONUSERCLICK,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    GetCursorPos, PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SetForegroundWindow,
    SetTimer, TrackPopupMenuEx, HICON, ICONINFO, MF_CHECKED, MF_SEPARATOR, MF_STRING, TPM_BOTTOMALIGN,
    TPM_RIGHTBUTTON, WM_APP, WM_COMMAND, WM_CONTEXTMENU, WM_DISPLAYCHANGE, WM_HOTKEY, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP,
    WM_TIMER, WM_WTSSESSION_CHANGE, WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
};

use crate::engine::with_engine;
use mousetroke_engine::Reload;
use mousetroke_core::i18n::{keys, t, tf};
use mousetroke_core::keyseq::{parse_hotkey, ModKey};

const WM_TRAY: u32 = WM_APP; // 托盘回调消息
const MENU_TOGGLE_PAUSE: u32 = 1;
const MENU_QUIT: u32 = 2;
const MENU_SETTINGS: u32 = 3;
const MENU_OPEN_DIR: u32 = 4;
const MENU_AUTOSTART: u32 = 5;
const MENU_UPDATE: u32 = 6;
const MENU_RESTART: u32 = 7;
const MENU_LABS: u32 = 8;
const MENU_MOVE_PET: u32 = 9;
const MENU_PET_VISIBILITY: u32 = 10;
const MENU_FLOATER: u32 = 11;
const WM_PET_MENU: u32 = WM_APP + 8;
use mousetroke_labs::controls;
const HOTKEY_PAUSE_ID: i32 = 1;
const TOAST_TIMER_ID: usize = 2;
const CONFIG_TIMER_ID: usize = 3;

/// 引擎命令消息（工作线程 → 引擎线程，Lua set_paused 等用）。
pub const WM_ENGINE_CMD: u32 = WM_APP + 7;
pub const CMD_TOGGLE_PAUSE: usize = 1;
pub const CMD_PAUSE_ON: usize = 2;
pub const CMD_PAUSE_OFF: usize = 3;
/// 设置进程上报录制画布的屏幕矩形，LPARAM 为 [`pack_rect`] 的结果；0 表示清除。
pub const CMD_SETTINGS_CANVAS: usize = 4;
/// 设置进程录制快捷键（#202）：LPARAM 非 0 开始、0 结束；开始时返回 1（旧版引擎不认识，返回 0）。
pub const CMD_KEYS_CAPTURE: usize = 5;
/// 取一个录到的按键，返回 [`crate::keycapture`] 打包的值，没有返回 0。
pub const CMD_KEYS_POLL: usize = 6;
/// 执行 [`request_engine_action`] 记下的动作。
const CMD_ENGINE_ACTION: usize = 7;
/// 悬浮按钮的显示、隐藏、切换（#215），见 [`crate::floater::request`]。
pub const CMD_FLOATER_SHOW: usize = 8;
pub const CMD_FLOATER_HIDE: usize = 9;
pub const CMD_FLOATER_TOGGLE: usize = 10;
const CMD_VOLUME: usize = 11;

/// 菜单里选中的、由引擎自己处理的动作：动作、目标、变量、位置。
type EngineActionRequest = (mousetroke_core::schema::Action, Option<mousetroke_engine::Target>, mousetroke_core::vars::Vars, (i32, i32));
/// 等引擎线程取走的 [`EngineActionRequest`]。
static ENGINE_ACTION: std::sync::Mutex<Option<EngineActionRequest>> = std::sync::Mutex::new(None);

/// 动作工作线程：请求引擎线程执行 [`mousetroke_engine::is_engine_action`] 的动作。
pub fn request_engine_action(action: mousetroke_core::schema::Action, target: Option<mousetroke_engine::Target>, vars: mousetroke_core::vars::Vars, pos: (i32, i32)) {
    if let Ok(mut slot) = ENGINE_ACTION.lock() {
        *slot = Some((action, target, vars, pos));
    }
    if !post_engine_cmd(CMD_ENGINE_ACTION) {
        crate::log!("引擎控制窗口不可用，未执行菜单里选中的动作");
    }
}

/// 把屏幕矩形（左、上、右、下，物理像素）按 4 个 i16 打包进 LPARAM。
pub fn pack_rect(rect: Option<(i32, i32, i32, i32)>) -> isize {
    let Some((l, t, r, b)) = rect else { return 0 };
    let p = |v: i32, shift: u32| (v.clamp(i16::MIN as i32, i16::MAX as i32) as i16 as u16 as u64) << shift;
    (p(l, 0) | p(t, 16) | p(r, 32) | p(b, 48)) as isize
}

pub fn unpack_rect(v: isize) -> Option<(i32, i32, i32, i32)> {
    let v = v as u64;
    let g = |shift: u32| (v >> shift) as u16 as i16 as i32;
    (v != 0).then(|| (g(0), g(16), g(32), g(48)))
}

/// 设置进程调用：把录制画布位置发给 [`engine_window`] 找到的引擎控制窗口。
pub fn send_settings_canvas(engine: isize, rect: Option<(i32, i32, i32, i32)>) -> bool {
    unsafe { PostMessageW(Some(HWND(engine as *mut core::ffi::c_void)), WM_ENGINE_CMD, WPARAM(CMD_SETTINGS_CANVAS), LPARAM(pack_rect(rect))).is_ok() }
}

/// 控制窗口句柄的全局镜像（跨线程 PostMessage 用）。
static TRAY_HWND_GLOBAL: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
static UPDATE_BALLOON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Track menus on the tray thread. The overlay keeps processing privacy changes.
pub fn request_pet_menu(pet: HWND) {
    let h = TRAY_HWND_GLOBAL.load(std::sync::atomic::Ordering::Relaxed);
    if h != 0 {
        unsafe { let _ = PostMessageW(Some(HWND(h as *mut _)), WM_PET_MENU, WPARAM(pet.0 as usize), LPARAM(0)); }
    }
}

/// 引擎线程的控制窗口（托盘窗口）；还没创建时为 None。
pub fn control_hwnd() -> Option<HWND> {
    let h = TRAY_HWND_GLOBAL.load(std::sync::atomic::Ordering::Relaxed);
    (h != 0).then_some(HWND(h as *mut core::ffi::c_void))
}

/// 把刚读到的系统音量交给引擎线程，立即更新手势提示（#315，任意线程）；None = 读不到。
pub fn post_volume(level: Option<u8>) {
    if let Some(hwnd) = control_hwnd() {
        let _ = unsafe { PostMessageW(Some(hwnd), WM_ENGINE_CMD, WPARAM(CMD_VOLUME), LPARAM(level.map_or(-1, isize::from))) };
    }
}

/// 从任意线程向引擎线程发命令。
pub fn post_engine_cmd(cmd: usize) -> bool {
    let h = TRAY_HWND_GLOBAL.load(std::sync::atomic::Ordering::Relaxed);
    if h == 0 {
        return false;
    }
    unsafe { PostMessageW(Some(HWND(h as *mut core::ffi::c_void)), WM_ENGINE_CMD, WPARAM(cmd), LPARAM(0)).is_ok() }
}

thread_local! {
    static STATE: RefCell<Option<TrayState>> = const { RefCell::new(None) };
}

struct TrayState {
    hwnd: HWND,
    show_icon: bool,
    icon_on: HICON,
    icon_paused: HICON,
    taskbar_created: u32,
}

/// 托盘句柄（drop 时移除图标）。
pub struct Tray;

impl Tray {
    /// 托盘的隐藏窗口（属于引擎线程）。
    pub fn hwnd(&self) -> HWND {
        HWND(TRAY_HWND_GLOBAL.load(std::sync::atomic::Ordering::Relaxed) as *mut _)
    }

    /// 创建托盘（含热键注册与定时器）。`pause_hotkey` 为 keyseq 语法（如 `#({ESC})`）。
    pub fn create(show_icon: bool, pause_hotkey: &str, cfg_path: Option<PathBuf>) -> Option<Self> {
        unsafe {
            let hinst = GetModuleHandleW(None).ok()?;
            let classname = wide("MousetrokeTray");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(tray_wndproc),
                hInstance: hinst.into(),
                lpszClassName: PCWSTR(classname.as_ptr()),
                ..Default::default()
            };
            RegisterClassW(&wc);
            // 隐藏顶层窗口：从不 ShowWindow，但能收到广播消息
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                PCWSTR(classname.as_ptr()),
                None,
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(hinst.into()),
                None,
            )
            .ok()?;
            TRAY_HWND_GLOBAL.store(hwnd.0 as isize, std::sync::atomic::Ordering::Relaxed);
            let _ = SetTimer(Some(hwnd), TOAST_TIMER_ID, 250, None);
            if cfg_path.is_some() {
                let _ = SetTimer(Some(hwnd), CONFIG_TIMER_ID, 1000, None);
            }
            let taskbar_created = RegisterWindowMessageW(PCWSTR(wide("TaskbarCreated").as_ptr()));

            if let Ok(mut g) = CFG_PATH.lock() {
                g.clone_from(&cfg_path);
            }
            STATE.with(|s| {
                *s.borrow_mut() = Some(TrayState {
                    hwnd,
                    show_icon,
                    icon_on: make_icon(false),
                    icon_paused: make_icon(true),
                    taskbar_created,
                })
            });
            register_pause_hotkey(hwnd, pause_hotkey);
            // 锁屏、切换用户时关闭弹出菜单
            let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
            if show_icon && !shell_icon(NIM_ADD, false) {
                crate::log!("托盘图标创建失败（继续无图标运行）");
            }
            Some(Self)
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        shell_icon(NIM_DELETE, false);
        STATE.with(|s| {
            if let Some(st) = s.borrow_mut().take() {
                unsafe {
                    let _ = DestroyIcon(st.icon_on);
                    let _ = DestroyIcon(st.icon_paused);
                }
            }
        });
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn copy_wide(dst: &mut [u16], s: &str) {
    let src: Vec<u16> = s.encode_utf16().take(dst.len() - 1).collect();
    dst[..src.len()].copy_from_slice(&src);
    dst[src.len()] = 0;
}

fn base_nid(st: &TrayState) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: st.hwnd,
        uID: 1,
        ..Default::default()
    }
}

/// 添加/更新/删除托盘图标（图标与提示随暂停状态变化）。
fn shell_icon(op: windows::Win32::UI::Shell::NOTIFY_ICON_MESSAGE, paused: bool) -> bool {
    STATE.with(|s| {
        let s = s.borrow();
        let Some(st) = s.as_ref() else { return false };
        if !st.show_icon {
            return true;
        }
        let mut nid = base_nid(st);
        if op != NIM_DELETE {
            nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.uCallbackMessage = WM_TRAY;
            nid.hIcon = if paused { st.icon_paused } else { st.icon_on };
            copy_wide(&mut nid.szTip, if paused { t(keys::TRAY_TIP_PAUSED) } else { t(keys::TRAY_TIP) });
        }
        unsafe { Shell_NotifyIconW(op, &nid).as_bool() }
    })
}

/// 语言（或暂停状态）变化后刷新托盘悬停提示；菜单每次弹出时现建，自然就是新语言。
pub fn refresh_texts() {
    shell_icon(NIM_MODIFY, is_paused());
}

/// 托盘气泡通知。
pub fn notify(text: &str) -> bool {
    UPDATE_BALLOON.store(false, std::sync::atomic::Ordering::Relaxed);
    STATE.with(|s| {
        let s = s.borrow();
        let Some(st) = s.as_ref() else { return false };
        if !st.show_icon {
            return false;
        }
        let mut nid = base_nid(st);
        nid.uFlags = NIF_INFO;
        copy_wide(&mut nid.szInfo, text);
        copy_wide(&mut nid.szInfoTitle, "Mousetroke");
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &nid).as_bool()
        }
    })
}

fn register_pause_hotkey(hwnd: HWND, hotkey: &str) {
    unsafe {
        let _ = UnregisterHotKey(Some(hwnd), HOTKEY_PAUSE_ID);
        let Some((mods, vk)) = parse_hotkey(hotkey) else {
            if !hotkey.is_empty() {
                crate::log!("暂停热键无法解析: {hotkey:?}");
            }
            return;
        };
        let mut flags = MOD_NOREPEAT;
        for m in &mods {
            flags |= match m {
                ModKey::Ctrl => MOD_CONTROL,
                ModKey::Alt => MOD_ALT,
                ModKey::Shift => MOD_SHIFT,
                ModKey::Win => MOD_WIN,
            };
        }
        let _: HOT_KEY_MODIFIERS = flags;
        if RegisterHotKey(Some(hwnd), HOTKEY_PAUSE_ID, flags, vk as u32).is_err() {
            crate::log!("暂停热键注册失败（可能被其他程序占用）: {hotkey}");
        }
    }
}

fn is_paused() -> bool {
    with_engine(|e| e.is_paused()).unwrap_or(false)
}

/// 暂停状态变化后同步图标与提示。
fn sync_pause_ui(announce: bool) {
    let paused = is_paused();
    if paused {
        crate::log!("暂停手势，物理键 [左,右,中,X1,X2,左右互换]={:?}", crate::hooks::mouse_state());
    }
    shell_icon(NIM_MODIFY, paused);
    if announce {
        // 日志保持中文（不翻译）；屏幕 toast 走词条
        if paused {
            crate::log!("已暂停（再次按暂停热键恢复）");
            crate::engine::push_toast(t(keys::TRAY_PAUSED_TOAST).into(), 1200);
        } else {
            crate::log!("已恢复");
            crate::engine::push_toast(t(keys::TRAY_RESUMED_TOAST).into(), 1200);
        }
    }
}

/// 配置路径的全局镜像（工作线程也能打开设置）。
static CFG_PATH: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

pub(crate) fn cfg_path() -> Option<PathBuf> {
    CFG_PATH.lock().ok().and_then(|g| g.clone())
}

/// 打开设置：以 `settings` 参数再启动一个自己（界面是独立进程，引擎进程里不放 WebView）。
/// 任意线程可调用（Lua ShowSettings 在工作线程）。
pub fn open_settings() {
    open_settings_page(false);
}

fn open_settings_page(about: bool) {
    open_settings_with(about.then_some("--about"));
}

/// 应用内更新重启后：打开关于页并提示已更新。
pub(crate) fn open_updated() {
    open_settings_with(Some("--updated"));
}

fn open_settings_with(flag: Option<&str>) {
    if let Err(error) = start_settings(flag) { crate::log!("打开设置失败: {error}"); }
}

pub(crate) fn try_open_settings() -> Result<(), String> { start_settings(None) }

fn start_settings(flag: Option<&str>) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|error| format!("Find settings executable: {error}"))?;
    // 直接创建进程：ShellExecute 会把整套外壳组件加载进常驻的引擎进程（实测工作集 +12MB）
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("settings").args(cfg_path()).args(flag);
    cmd.spawn().map(|_| ()).map_err(|error| format!("Open settings: {error}"))
}

fn open_config_dir() {
    if let Some(dir) = cfg_path().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
        let _ = std::process::Command::new(crate::input::system_exe("explorer.exe")).arg(dir).spawn(); // 同上：不用 ShellExecute
    }
}

fn poll_config(hwnd: HWND) {
    match with_engine(|e| e.poll_config()).flatten() {
        Some(Reload::Applied { scopes, bindings, hotkey_changed, quiet }) => {
            crate::log!("配置已热加载: {scopes} 作用域 / {bindings} 绑定");
            if let Some((enabled, popup)) = with_engine(|e| (e.config().settings.update_check, e.config().settings.update_notify)) {
                crate::update::set_automatic(enabled, popup);
            }
            with_engine(|e| crate::labs::configure(e.config(), cfg_path()));
            if let Some(cfg) = with_engine(|e| e.config().clone()) {
                crate::popup::configure(&cfg);
                crate::floater::configure(&cfg, cfg_path());
            }
            if !quiet {
                crate::engine::push_toast(t(keys::TOAST_CONFIG_UPDATED).into(), 1200);
            }
            if let Some(hk) = hotkey_changed {
                register_pause_hotkey(hwnd, &hk);
            }
        }
        Some(Reload::Failed(e)) => {
            crate::log!("配置热加载失败（保持旧配置）: {e}");
            notify(t(keys::TRAY_RELOAD_FAILED));
        }
        None => {}
    }
}

unsafe extern "system" fn tray_wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_PET_MENU => {
            show_pet_menu(hwnd, HWND(wparam.0 as *mut _));
            LRESULT(0)
        }
        WM_TRAY => {
            match (lparam.0 & 0xffff) as u32 {
                WM_LBUTTONUP => open_settings(),
                NIN_BALLOONUSERCLICK if UPDATE_BALLOON.swap(false, std::sync::atomic::Ordering::Relaxed) => open_settings_page(true),
                // WM_CONTEXTMENU：键盘选中托盘图标后按菜单键/Shift+F10
                WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(hwnd),
                _ => {}
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            match (wparam.0 & 0xffff) as u32 {
                MENU_TOGGLE_PAUSE => {
                    with_engine(|e| e.toggle_paused());
                    sync_pause_ui(true);
                }
                MENU_LABS => crate::labs::toggle(),
                MENU_MOVE_PET => crate::labs::request_move(),
                MENU_PET_VISIBILITY if controls::enabled() => controls::toggle_hidden(),
                MENU_FLOATER => crate::floater::apply(mousetroke_core::presets::native::FloaterOp::Toggle),
                MENU_SETTINGS => open_settings(),
                MENU_UPDATE => open_settings_page(true),
                MENU_OPEN_DIR => open_config_dir(),
                MENU_AUTOSTART => {
                    let on = !crate::autostart::is_enabled();
                    match crate::autostart::set(on) {
                        Ok(_) => { notify(t(if on { keys::TRAY_AUTOSTART_ON } else { keys::TRAY_AUTOSTART_OFF })); }
                        Err(e) => { notify(&tf(keys::ERROR_AUTOSTART, &[("err", &e)])); }
                    }
                }
                MENU_RESTART => match restart() {
                    Ok(()) => quit(),
                    Err(e) => {
                        crate::log!("重启失败: {e}");
                        notify(&tf(keys::TRAY_RESTART_FAILED, &[("err", &e)]));
                    }
                },
                MENU_QUIT => quit(),
                _ => {}
            }
            LRESULT(0)
        }
        WM_HOTKEY if wparam.0 as i32 == HOTKEY_PAUSE_ID => {
            with_engine(|e| e.toggle_paused());
            sync_pause_ui(true);
            LRESULT(0)
        }
        WM_ENGINE_CMD if wparam.0 == CMD_SETTINGS_CANVAS => {
            with_engine(|e| e.set_settings_canvas(unpack_rect(lparam.0)));
            LRESULT(0)
        }
        WM_ENGINE_CMD if wparam.0 == CMD_KEYS_CAPTURE => {
            crate::keycapture::set(lparam.0 != 0);
            LRESULT(1)
        }
        WM_ENGINE_CMD if wparam.0 == CMD_KEYS_POLL => LRESULT(crate::keycapture::poll()),
        WM_ENGINE_CMD if (CMD_FLOATER_SHOW..=CMD_FLOATER_TOGGLE).contains(&wparam.0) => {
            use mousetroke_core::presets::native::FloaterOp;
            crate::floater::apply([FloaterOp::Show, FloaterOp::Hide, FloaterOp::Toggle][wparam.0 - CMD_FLOATER_SHOW]);
            LRESULT(0)
        }
        WM_ENGINE_CMD if wparam.0 == CMD_VOLUME => {
            with_engine(|e| e.show_volume(u8::try_from(lparam.0).ok()));
            LRESULT(0)
        }
        WM_ENGINE_CMD if wparam.0 == CMD_ENGINE_ACTION => {
            if let Some((action, target, vars, pos)) = ENGINE_ACTION.lock().ok().and_then(|mut slot| slot.take()) {
                with_engine(|e| e.run_engine_action(&action, target, vars, pos));
            }
            LRESULT(0)
        }
        WM_ENGINE_CMD => {
            with_engine(|e| match wparam.0 {
                CMD_TOGGLE_PAUSE => e.toggle_paused(),
                CMD_PAUSE_ON => e.set_paused(true),
                CMD_PAUSE_OFF => e.set_paused(false),
                _ => {}
            });
            sync_pause_ui(false);
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == TOAST_TIMER_ID => {
            if let Some((version, ack)) = crate::update::take_notice() {
                // 系统通知（通知中心，按钮可查看或忽略）；不可用时回退到托盘气泡
                let shown = match crate::toast::show_update(&version, |choice| match choice {
                    crate::toast::Choice::View => open_settings_page(true),
                    crate::toast::Choice::Ignore(version) => crate::toast::ignore(cfg_path(), version),
                }) {
                    Ok(()) => true,
                    Err(e) => {
                        crate::log!("系统通知失败，改用托盘气泡: {e}");
                        let shown = notify(&tf(keys::UPDATE_AVAILABLE, &[("version", &version)]));
                        UPDATE_BALLOON.store(shown, std::sync::atomic::Ordering::Relaxed);
                        shown
                    }
                };
                let _ = ack.send(shown);
            }
            {
                let _stage = crate::watchdog::enter(crate::watchdog::Stage::TrayTimer, 0);
                with_engine(|e| e.toast_tick());
            }
            let _stage = crate::watchdog::enter(crate::watchdog::Stage::CheckHooks, 0);
            crate::hooks::check_hooks();
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == CONFIG_TIMER_ID => {
            let _stage = crate::watchdog::enter(crate::watchdog::Stage::ConfigTimer, 0);
            crate::engine::sync_display();
            poll_config(hwnd);
            LRESULT(0)
        }
        WM_DISPLAYCHANGE => {
            let _stage = crate::watchdog::enter(crate::watchdog::Stage::DisplayChange, 0);
            with_engine(|e| e.on_display_change());
            crate::popup::dismiss();
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_WTSSESSION_CHANGE => {
            crate::popup::dismiss();
            LRESULT(0)
        }
        _ if STATE.with(|s| s.borrow().as_ref().is_some_and(|st| st.taskbar_created == msg)) => {
            // Explorer 重启：重新添加图标
            shell_icon(NIM_ADD, is_paused());
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// 退出时设置程序一起关（它会先保存未写盘的修改）。
fn quit() {
    crate::targeting::close_app_windows(&crate::targeting::own_exe_name());
    crate::targeting::close_app_windows("mousetroke-settings.exe"); // 开发版的独立设置程序
    unsafe { PostQuitMessage(0) }
}

/// 沿用更新后的重启参数：新进程等本进程退出再接管单实例。直接创建进程，
/// 管理员身份运行时新进程仍是管理员（ShellExecute 会降权，见 `input::shell_execute`）。
fn restart() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut cmd = std::process::Command::new(exe);
    cmd.args(["--after-update", &std::process::id().to_string(), "0"]);
    if let Some(cfg) = cfg_path() {
        cmd.arg("--config").arg(cfg);
    }
    cmd.spawn().map_err(|e| e.to_string())?;
    crate::log!("从托盘菜单重启");
    Ok(())
}

/// 设置进程查找引擎控制窗口；窗口 PID 用于更新后的有界等待。
pub fn engine_window() -> Option<(HWND, u32)> {
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId};
    unsafe {
        let hwnd = FindWindowW(PCWSTR(wide("MousetrokeTray").as_ptr()), PCWSTR::null()).ok()?;
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        (pid != 0).then_some((hwnd, pid))
    }
}

/// 跨进程复用托盘「退出」，由消息循环卸载钩子并关闭设置窗口。
pub fn request_exit(hwnd: HWND) -> bool {
    unsafe { PostMessageW(Some(hwnd), WM_COMMAND, WPARAM(MENU_QUIT as usize), LPARAM(0)).is_ok() }
}

/// 以管理员身份重启：沿用更新后的重启参数，新进程等本进程退出再接管单实例。
/// 用户在 UAC 里取消时 ShellExecute 失败，本进程照常运行。
pub fn restart_elevated() {
    let Ok(exe) = std::env::current_exe() else { return };
    let mut params = format!("--after-update {} 0", std::process::id());
    if let Some(cfg) = cfg_path() {
        params.push_str(&format!(" --config \"{}\"", cfg.display()));
    }
    if !crate::input::shell_execute("runas", &exe.to_string_lossy(), &params) {
        crate::log!("以管理员身份重启未完成（UAC 取消或失败）");
        return;
    }
    crate::log!("以管理员身份重启");
    if let Some((hwnd, _)) = engine_window() {
        request_exit(hwnd);
    }
}

unsafe fn show_pet_menu(hwnd: HWND, pet: HWND) {
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, MF_POPUP, TPMPARAMS, TPM_RETURNCMD, TPM_NONOTIFY, TPM_VERTICAL};
    if !controls::enabled() || controls::hidden() { return; }
    let Some(path) = cfg_path() else { return };
    let Some(cfg) = with_engine(|e| e.config().settings.labs.pet.clone()) else { return };
    let items = controls::menu();
    let Ok(menu) = CreatePopupMenu() else { return };
    let mut target = menu;
    let mut last_group = None;
    for (i, choice) in items.iter().enumerate() {
        if choice.group != last_group {
            if let Some(title) = choice.group {
                let Ok(sub) = CreatePopupMenu() else { continue };
                // DestroyMenu(menu) releases successfully attached submenus.
                if AppendMenuW(menu, MF_POPUP | MF_STRING, sub.0 as usize, PCWSTR(wide(title).as_ptr())).is_err() {
                    let _ = DestroyMenu(sub);
                    continue;
                }
                target = sub;
            } else {
                target = menu;
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            }
            last_group = choice.group;
        }
        if choice.command == controls::Command::Hide {
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        }
        let flags = if choice.command.checked(&cfg) { MF_STRING | MF_CHECKED } else { MF_STRING };
        let _ = AppendMenuW(target, flags, i + 1, PCWSTR(wide(choice.label).as_ptr()));
    }
    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(hwnd);
    // A topmost pet must never cover its own menu, even after a focus change.
    let mut params = TPMPARAMS { cbSize: size_of::<TPMPARAMS>() as u32, ..Default::default() };
    let _ = GetWindowRect(pet, &mut params.rcExclude);
    let flags = TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY | TPM_VERTICAL;
    let selection = TrackPopupMenuEx(menu, flags.0, pt.x, pt.y, hwnd, Some(&params));
    let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
    let _ = DestroyMenu(menu);
    if let Some(choice) = items.get((selection.0 as usize).wrapping_sub(1)) {
        if choice.command.apply(&path).is_err() {
            notify(t(keys::TRAY_RELOAD_FAILED));
        } else {
            poll_config(hwnd);
        }
    }
}

unsafe fn show_menu(hwnd: HWND) {
    let paused = is_paused();
    let Ok(menu) = CreatePopupMenu() else { return };
    let item = |id: u32, text: &str, checked: bool| {
        let t = wide(text);
        let flags = if checked { MF_STRING | MF_CHECKED } else { MF_STRING };
        let _ = AppendMenuW(menu, flags, id as usize, PCWSTR(t.as_ptr()));
    };
    let sep = || {
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    };
    if let Some(version) = crate::update::pending() {
        item(MENU_UPDATE, &tf(keys::UPDATE_AVAILABLE, &[("version", &version)]), false);
        sep();
    }
    item(MENU_SETTINGS, t(keys::TRAY_MENU_SETTINGS), false);
    if crate::labs::enabled() {
        item(MENU_LABS, t(if crate::labs::paused() { "labs.resume" } else { "labs.pause" }), false);
        if controls::enabled() {
            item(MENU_PET_VISIBILITY, controls::visibility_label(), false);
            if !controls::hidden() { item(MENU_MOVE_PET, t("labs.move"), false); }
        }
    }
    if let Some(label) = crate::floater::tray_label() {
        item(MENU_FLOATER, label, false);
    }
    item(MENU_TOGGLE_PAUSE, t(if paused { keys::TRAY_MENU_RESUME } else { keys::TRAY_MENU_PAUSE }), false);
    sep();
    item(MENU_AUTOSTART, t(keys::TRAY_MENU_AUTOSTART), crate::autostart::is_enabled());
    item(MENU_OPEN_DIR, t(keys::TRAY_MENU_OPEN_DIR), false);
    sep();
    item(MENU_RESTART, t(keys::TRAY_MENU_RESTART), false);
    item(MENU_QUIT, t(keys::TRAY_MENU_QUIT), false);

    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(hwnd);
    let _ = TrackPopupMenuEx(menu, TPM_RIGHTBUTTON.0 | TPM_BOTTOMALIGN.0, pt.x, pt.y, hwnd, None);
    let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
    let _ = DestroyMenu(menu);
}

// ---------------------------------------------------------------- 图标绘制

/// 程序化绘制 32×32 托盘图标：圆角方块底 + 白色手势折线（↘↗ 形）。暂停态为灰色。
fn make_icon(paused: bool) -> HICON {
    const N: i32 = 32;
    let bg: (f32, f32, f32) = if paused { (0.55, 0.57, 0.60) } else { (0.0, 0.62, 0.95) };
    // 手势折线（像素坐标）
    let path = [(7.0f32, 11.0f32), (13.5, 21.0), (19.0, 13.0), (25.0, 21.0)];
    let mut px = vec![0u32; (N * N) as usize];
    for y in 0..N {
        for x in 0..N {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // 圆角矩形覆盖度（半径 7）
            let r = 7.0;
            let (cx, cy) = (fx.clamp(r, N as f32 - r), fy.clamp(r, N as f32 - r));
            let d_bg = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt() - r;
            let a_bg = (0.5 - d_bg).clamp(0.0, 1.0);
            // 折线覆盖度（半宽 1.8）
            let d_line = path
                .windows(2)
                .map(|w| seg_dist((fx, fy), w[0], w[1]))
                .fold(f32::MAX, f32::min);
            let a_line = (2.3 - d_line).clamp(0.0, 1.0) * a_bg;
            let (r_, g_, b_) = (
                bg.0 * (1.0 - a_line) + a_line,
                bg.1 * (1.0 - a_line) + a_line,
                bg.2 * (1.0 - a_line) + a_line,
            );
            // 预乘 BGRA
            let a = a_bg;
            let c = |v: f32| ((v * a) * 255.0).round() as u32;
            px[(y * N + x) as usize] = ((a * 255.0).round() as u32) << 24 | c(r_) << 16 | c(g_) << 8 | c(b_);
        }
    }
    unsafe {
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: N,
                biHeight: -N,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let Ok(color) = CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
            return HICON::default();
        };
        std::ptr::copy_nonoverlapping(px.as_ptr(), bits as *mut u32, px.len());
        let mask = CreateBitmap(N, N, 1, 1, None);
        let info = ICONINFO { fIcon: true.into(), xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
        let icon = CreateIconIndirect(&info).unwrap_or_default();
        let _ = DeleteObject(HGDIOBJ(color.0));
        let _ = DeleteObject(HGDIOBJ(mask.0));
        icon
    }
}

fn seg_dist(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (abx, aby) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * abx + (p.1 - a.1) * aby) / (abx * abx + aby * aby)).clamp(0.0, 1.0);
    let (qx, qy) = (a.0 + abx * t, a.1 + aby * t);
    ((p.0 - qx).powi(2) + (p.1 - qy).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::{pack_rect, unpack_rect};

    #[test]
    fn canvas_rect_round_trips_through_lparam() {
        for rect in [(10, 20, 300, 400), (-1920, -200, -1500, 100), (0, 0, 1, 1)] {
            assert_eq!(unpack_rect(pack_rect(Some(rect))), Some(rect));
        }
        assert_eq!(unpack_rect(pack_rect(None)), None);
    }
}
