//! 低级钩子安装与引擎线程消息循环。
//!
//! 关键事实：`WH_MOUSE_LL` / `WH_KEYBOARD_LL` 的回调在**安装钩子的线程**
//! 的消息循环中执行——因此回调与引擎通过 `thread_local!` 交互，无锁、零同步。
//! 托盘消息窗口也驻留本线程（见 [`crate::tray`]）。

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicU32, Ordering};

use mousetroke_core::schema::{Config, MouseButton};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetLastInputInfo, LASTINPUTINFO, VIRTUAL_KEY, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON, VK_XBUTTON1, VK_XBUTTON2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, GetSystemMetrics, SM_SWAPBUTTON, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, HHOOK,
    KBDLLHOOKSTRUCT, MSLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_RBUTTONDOWN, WM_RBUTTONUP, LLMHF_INJECTED, LLKHF_EXTENDED, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_KEYUP, WM_XBUTTONDOWN, WM_XBUTTONUP, XBUTTON1,
};

use mousetroke_engine::{InputEvent, Verdict};
use crate::input::INJECT_TAG;
use crate::tray::Tray;

/// 启动引擎线程并阻塞（进程退出即卸载钩子）。返回 Err 表示初始化失败。
pub fn run(cfg: Config, cfg_path: Option<std::path::PathBuf>, updated: bool) -> Result<(), String> {
    // 单实例：命名互斥体
    single_instance_guard()?;
    let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
    let handle = std::thread::Builder::new()
        .name("mousetroke-engine".into())
        .spawn(move || {
            let init = engine_main(cfg, cfg_path, updated);
            let _ = tx.send(init);
        })
        .map_err(|e| e.to_string())?;

    match rx.recv() {
        Ok(result) => {
            let _ = handle.join();
            result
        }
        Err(_) => Err(mousetroke_core::i18n::t(mousetroke_core::i18n::keys::CLI_THREAD_DIED).into()),
    }
}

/// 引擎是否在运行（检测单实例互斥体，任意进程可调用）。
pub fn engine_running() -> bool {
    use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
    let name: Vec<u16> = "Mousetroke::single-instance".encode_utf16().chain([0]).collect();
    unsafe {
        match OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, windows::core::PCWSTR(name.as_ptr())) {
            Ok(h) => {
                let _ = windows::Win32::Foundation::CloseHandle(h);
                true
            }
            Err(_) => false,
        }
    }
}

fn single_instance_guard() -> Result<(), String> {
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    let mut name: Vec<u16> = "Mousetroke::single-instance".encode_utf16().chain([0]).collect();
    unsafe {
        let _handle = CreateMutexW(None, false, windows::core::PCWSTR(name.as_mut_ptr()))
            .unwrap_or_default();
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Err(mousetroke_core::i18n::t(mousetroke_core::i18n::keys::CLI_SINGLE_INSTANCE).into());
        }
    }
    Ok(())
}

fn engine_main(cfg: Config, cfg_path: Option<std::path::PathBuf>, updated: bool) -> Result<(), String> {
    crate::log::init();
    crate::watchdog::install_crash_logging();
    crate::log!("Mousetroke {} 启动（pid {}）", env!("CARGO_PKG_VERSION"), std::process::id());
    // 每显示器 DPI 感知：钩子坐标与虚拟屏度量保持物理像素一致
    unsafe {
        let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
            windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        );
    }

    let pause_hotkey = cfg.settings.pause_hotkey.clone();
    let show_tray = cfg.settings.show_tray;
    let (update_check, update_notify) = (cfg.settings.update_check, cfg.settings.update_notify);
    let engine = crate::engine::new(cfg, cfg_path.clone()).ok_or_else(|| mousetroke_core::i18n::t(mousetroke_core::i18n::keys::CLI_OVERLAY_INIT_FAILED).to_string())?;
    mousetroke_engine::install(engine);
    if cfg_path.as_ref().is_some_and(|path| path.exists() && Config::load(path).is_err()) {
        crate::engine::push_toast(mousetroke_core::i18n::t("config.unreadable_notice").into(), 8000);
    }

    // 托盘 + 暂停热键
    let _tray = Tray::create(show_tray, &pause_hotkey, cfg_path.clone());
    if let Some(tray) = &_tray {
        crate::watchdog::start(tray.hwnd());
    }
    if let Some(path) = cfg_path { crate::update::start_automatic(path, update_check, update_notify); }

    install_hooks()?;
    crate::engine::with_engine(|e| crate::labs::configure(e.config(), crate::tray::cfg_path()));
    if let Some(cfg) = crate::engine::with_engine(|e| e.config().clone()) {
        crate::popup::configure(&cfg);
        crate::floater::configure(&cfg, crate::tray::cfg_path());
    }
    crate::log!("引擎已启动：钩子/托盘/热键就绪（托盘菜单或 Ctrl+C 退出）");
    crate::update::cleanup();
    if updated { crate::tray::open_updated(); }
    unsafe {
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    crate::labs::stop();
    crate::watchdog::stop();
    unhook();
    crate::log!("引擎退出");
    // 进程随后结束：把排队的日志写完
    mousetroke_engine::log::shutdown();
    Ok(())
}

/// 鼠标、键盘钩子各自最近一次收到事件的系统 tick。
/// 任意一个跟得上系统输入就不算缺口：只丢了鼠标钩子、而用户一直在打字时看不出来；
/// 停下打字、移动鼠标约 1 秒后重装。
static LAST_MOUSE_TICK: AtomicU32 = AtomicU32::new(0);
static LAST_KEY_TICK: AtomicU32 = AtomicU32::new(0);

thread_local! {
    /// 当前钩子句柄，只在引擎线程读写。
    static MOUSE_HOOK: Cell<Option<HHOOK>> = const { Cell::new(None) };
    static KEY_HOOK: Cell<Option<HHOOK>> = const { Cell::new(None) };
    static WATCH: Cell<HookWatch> = const { Cell::new(HookWatch::new()) };
}

thread_local! {
    /// 按下时被钩子链上其他软件吞掉、还没抬起的修饰键（物理键码），只在引擎线程读写。
    /// PowerToys 的拖动窗口功能会吞掉 Win / Alt，系统按键状态里查不到它们被按住（#249）。
    static HIDDEN_MODS: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
}

/// 按钩子链的返回值更新被吞的修饰键：没被吞的按下、任何抬起都清掉，之后以系统按键状态为准。
fn track_hidden(hidden: &mut Vec<u16>, vk: u16, down: bool, swallowed: bool) {
    if mousetroke_core::matcher::modifier_class(vk).is_none() {
        return;
    }
    hidden.retain(|k| *k != vk);
    if down && swallowed {
        hidden.push(vk);
    }
}

/// 某类修饰键是否按着、但按下被其他软件吞掉了；`class` 为不分左右的键码。
pub(crate) fn hidden_modifier_down(class: u16) -> bool {
    HIDDEN_MODS.with_borrow(|h| h.iter().any(|k| mousetroke_core::matcher::modifier_class(*k) == Some(class)))
}

/// 安装两个 LL 钩子；必须在跑消息循环的引擎线程调用。
fn install_hooks() -> Result<(), String> {
    use mousetroke_core::i18n::{keys, tf};
    unsafe {
        let mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), None, 0)
            .map_err(|e| tf(keys::CLI_HOOK_MOUSE_FAILED, &[("err", &e.to_string())]))?;
        MOUSE_HOOK.set(Some(mouse));
        if let Err(e) = install_key_hook() {
            unhook();
            return Err(e);
        }
        let now = GetTickCount();
        LAST_MOUSE_TICK.store(now, Ordering::Relaxed);
        WATCH.set(HookWatch { mouse_install: now, ..WATCH.get() });
    }
    Ok(())
}

fn install_key_hook() -> Result<(), String> {
    use mousetroke_core::i18n::{keys, tf};
    unsafe {
        let key = SetWindowsHookExW(WH_KEYBOARD_LL, Some(kbd_proc), None, 0)
            .map_err(|e| tf(keys::CLI_HOOK_KBD_FAILED, &[("err", &e.to_string())]))?;
        KEY_HOOK.set(Some(key));
        let now = GetTickCount();
        LAST_KEY_TICK.store(now, Ordering::Relaxed);
        WATCH.set(HookWatch { key_install: now, ..WATCH.get() });
    }
    Ok(())
}

fn unhook() {
    for hook in [MOUSE_HOOK.take(), KEY_HOOK.take()].into_iter().flatten() {
        let _ = unsafe { UnhookWindowsHookEx(hook) };
    }
}

/// "系统输入比钩子新"持续这么久 → 判定钩子已被系统摘除（短暂的回调排队不算）。
const HOOK_SETTLE_MS: u32 = 1000;
/// 同一个钩子两次重装的最小间隔。
const HOOK_RETRY_MS: u32 = 30_000;

/// 系统有比钩子更新的输入（钩子没见到）。tick 为 `GetTickCount` 的 u32 毫秒，按回绕差值比较。
fn input_unseen(last_hook: u32, last_input: u32) -> bool {
    (last_input.wrapping_sub(last_hook) as i32) > 0
}

/// 钩子是否已被系统摘除（回调超过 LowLevelHooksTimeout 时 Windows 会静默卸掉 LL 钩子）。
/// 从第一次发现缺口算起已过去足够久（钩子活着早该收到），并距上次安装够久。
/// 按缺口出现的时刻计时，而不是按最近一次输入：持续操作不会把重装一直往后推。
fn hooks_lost(gap_since: u32, now: u32, last_install: u32) -> bool {
    now.wrapping_sub(gap_since) >= HOOK_SETTLE_MS && now.wrapping_sub(last_install) >= HOOK_RETRY_MS
}

/// 判定为被系统摘除、需要重装的钩子。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Lost {
    /// 光标动过而鼠标钩子没见到：两个都重装。
    Mouse,
    /// 光标没动，没有鼠标钩子丢失的迹象：只重装键盘钩子。
    /// 重装会排到钩子链最前面，误动鼠标钩子会抢在其他鼠标软件前面收到右键（#273）。
    Key,
}

/// 一次定时检查读到的状态；`input`、`mouse`、`key` 为系统输入和两个钩子最近一次的 tick。
struct Sample {
    now: u32,
    input: u32,
    mouse: u32,
    key: u32,
    cursor: (i32, i32),
    elevated: bool,
}

/// 钩子丢失的判断状态。
#[derive(Clone, Copy)]
struct HookWatch {
    /// 第一次发现"系统输入比钩子新"的时刻；缺口消失时清空。
    gap_since: Option<u32>,
    /// 基准光标位置，以及记录时鼠标钩子的 tick。在定时检查里记，不在回调里记：
    /// 回调执行时光标可能还没移到新位置。
    cursor: (i32, i32),
    mouse_tick: u32,
    /// 上次检查时管理员窗口在前台。
    elevated: bool,
    mouse_install: u32,
    key_install: u32,
}

impl HookWatch {
    const fn new() -> Self {
        Self { gap_since: None, cursor: (0, 0), mouse_tick: 0, elevated: false, mouse_install: 0, key_install: 0 }
    }

    fn check(&mut self, s: &Sample) -> Option<Lost> {
        let ok = s.elevated || !input_unseen(s.mouse, s.input) || !input_unseen(s.key, s.input);
        // 管理员窗口在前台时，以及离开后的第一次检查，也更新基准：期间的移动钩子本来就收不到，不能算丢失
        if ok || self.elevated || s.mouse != self.mouse_tick {
            self.cursor = s.cursor;
            self.mouse_tick = s.mouse;
        }
        self.elevated = s.elevated;
        if ok {
            self.gap_since = None;
            return None;
        }
        let gap_since = *self.gap_since.get_or_insert(s.now);
        let (lost, last_install) =
            if s.cursor != self.cursor { (Lost::Mouse, self.mouse_install) } else { (Lost::Key, self.key_install) };
        if !hooks_lost(gap_since, s.now, last_install) {
            return None;
        }
        self.gap_since = None;
        Some(lost)
    }
}

/// 前台是管理员窗口（而本程序不是）时返回其进程号：系统不调用我们的钩子，钩子没见到输入是正常的。
pub(crate) fn elevated_foreground() -> Option<u32> {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
    (pid != 0 && crate::engine::elevated_beyond_us(pid)).then_some(pid)
}

/// 定时调用（引擎线程）：钩子被系统摘除时重新安装。
pub fn check_hooks() {
    let mut info = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    if unsafe { !GetLastInputInfo(&mut info).as_bool() } {
        return;
    }
    // 管理员窗口在前台时钩子收不到按键，手势无从触发：它到前台时提示原因（每个进程一次）
    let elevated = elevated_foreground();
    if let Some(pid) = elevated {
        crate::engine::warn_if_elevated(pid);
    }
    let sample = Sample {
        now: unsafe { GetTickCount() },
        input: info.dwTime,
        mouse: LAST_MOUSE_TICK.load(Ordering::Relaxed),
        key: LAST_KEY_TICK.load(Ordering::Relaxed),
        cursor: crate::input::get_cursor_pos(),
        elevated: elevated.is_some(),
    };
    let mut watch = WATCH.get();
    let lost = watch.check(&sample);
    WATCH.set(watch);
    match lost {
        Some(Lost::Mouse) => {
            unhook();
            match install_hooks() {
                Ok(()) => {
                    // 丢钩子时可能正在画手势（松开没收到）：清掉残留的捕获，下一次按下从头开始
                    crate::engine::with_engine(|e| e.cancel_capture());
                    crate::log!("鼠标钩子疑似被系统摘除（光标移动过，钩子 {}ms 未收到鼠标输入），已重新安装鼠标和键盘钩子", sample.now.wrapping_sub(sample.mouse));
                }
                Err(e) => {
                    WATCH.set(HookWatch { mouse_install: sample.now, key_install: sample.now, ..WATCH.get() });
                    crate::log!("鼠标钩子疑似被系统摘除，重新安装鼠标和键盘钩子失败：{e}");
                }
            }
        }
        Some(Lost::Key) => {
            if let Some(hook) = KEY_HOOK.take() {
                let _ = unsafe { UnhookWindowsHookEx(hook) };
            }
            match install_key_hook() {
                Ok(()) => crate::log!("键盘钩子疑似被系统摘除（系统有新输入但光标没动，钩子 {}ms 未收到按键），已重新安装键盘钩子", sample.now.wrapping_sub(sample.key)),
                Err(e) => {
                    WATCH.set(HookWatch { key_install: sample.now, ..WATCH.get() });
                    crate::log!("键盘钩子疑似被系统摘除，重新安装键盘钩子失败：{e}");
                }
            }
        }
        None => {}
    }
}

/// 写日志用的事件描述：键盘事件不带按键码。日志是明文落盘的，
/// 记下按了哪个键就等于键盘记录，排查问题也用不到具体是哪个键。
fn for_log(ev: &InputEvent) -> String {
    match ev {
        InputEvent::KeyDown(_) => "KeyDown".into(),
        InputEvent::KeyUp(_) => "KeyUp".into(),
        other => format!("{other:?}"),
    }
}

// 钩子报逻辑键，GetAsyncKeyState 查物理键。左键组合本来就会放行按下、延后补发抬起。
fn release_key(btn: MouseButton, swapped: bool) -> Option<VIRTUAL_KEY> {
    match btn {
        MouseButton::Left => None,
        MouseButton::Right => Some(if swapped { VK_LBUTTON } else { VK_RBUTTON }),
        MouseButton::Middle => Some(VK_MBUTTON),
        MouseButton::X1 => Some(VK_XBUTTON1),
        MouseButton::X2 => Some(VK_XBUTTON2),
    }
}

fn pressed(vk: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(vk.0 as i32) < 0 }
}

pub(crate) fn mouse_state() -> [bool; 6] {
    [
        pressed(VK_LBUTTON), pressed(VK_RBUTTON), pressed(VK_MBUTTON), pressed(VK_XBUTTON1), pressed(VK_XBUTTON2),
        unsafe { GetSystemMetrics(SM_SWAPBUTTON) != 0 },
    ]
}

/// 引擎事件转发（吞下 → 1，放行 → 链上）。
fn forward(ev: InputEvent, injected: bool, code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // try_borrow_mut：若在回调内被系统重入（如 SendInput 同步分发），
    // 直接放行该事件，绝不在 extern "system" 里 panic（会 abort 整个进程）。
    let t0 = std::time::Instant::now();
    let mut verdict = crate::popup::input(ev).or_else(|| crate::engine::with_engine(|e| e.handle_input(ev, injected)));
    // #340：按下回调超时时系统可能已放行按下。此时再吞抬起会使其他窗口点不动。
    if let (Some(Verdict::Swallow), InputEvent::MouseUp { btn, .. }) = (verdict, ev) {
        if release_key(btn, unsafe { GetSystemMetrics(SM_SWAPBUTTON) != 0 }).is_some_and(pressed) {
            crate::log!("{btn:?} 系统仍显示按下，放行抬起，物理键 [左,右,中,X1,X2,左右互换]={:?}", mouse_state());
            verdict = Some(Verdict::Pass);
        }
    }
    let swallow = verdict == Some(Verdict::Swallow);
    // The original injected argument is engine-specific. Labs reads the raw LL flags.
    crate::labs::observe(ev, swallow, injected, lparam);
    // 回调太慢会被系统判超时：事件不等我们的结果就放行（右键菜单/点击错乱的根源），记下来
    let ms = t0.elapsed().as_millis();
    if ms >= 20 {
        crate::log!("钩子回调耗时 {ms}ms：{} → {verdict:?}", for_log(&ev));
    }
    if verdict.is_none() {
        crate::log!("钩子重入，事件直接放行：{}", for_log(&ev));
    }
    if swallow {
        LRESULT(1)
    } else {
        let result = unsafe { CallNextHookEx(None, code, wparam, lparam) };
        if let InputEvent::KeyDown(vk) | InputEvent::KeyUp(vk) = ev {
            let down = matches!(ev, InputEvent::KeyDown(_));
            HIDDEN_MODS.with_borrow_mut(|h| track_hidden(h, vk, down, result.0 != 0));
        }
        result
    }
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    LAST_MOUSE_TICK.store(GetTickCount(), Ordering::Relaxed);
    if code < 0 {
        return CallNextHookEx(None, code, wparam, lparam);
    }
    let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
    if info.dwExtraInfo == INJECT_TAG {
        return CallNextHookEx(None, code, wparam, lparam);
    }
    let _stage = crate::watchdog::enter(crate::watchdog::Stage::MouseHook, wparam.0 as u32);

    use mousetroke_core::schema::MouseButton as B;
    let (x, y) = (info.pt.x, info.pt.y);
    // LL 钩子的 wparam 只是消息号；XBUTTON 编号与滚轮 delta 在 mouseData 高字
    let hi = (info.mouseData >> 16) as u16;
    let xbtn = || if hi == XBUTTON1 { B::X1 } else { B::X2 };
    let ev = match wparam.0 as u32 {
        WM_MOUSEMOVE => InputEvent::MouseMove { x, y },
        WM_LBUTTONDOWN => InputEvent::MouseDown { btn: B::Left, x, y },
        WM_LBUTTONUP => InputEvent::MouseUp { btn: B::Left, x, y },
        WM_RBUTTONDOWN => InputEvent::MouseDown { btn: B::Right, x, y },
        WM_RBUTTONUP => InputEvent::MouseUp { btn: B::Right, x, y },
        WM_MBUTTONDOWN => InputEvent::MouseDown { btn: B::Middle, x, y },
        WM_MBUTTONUP => InputEvent::MouseUp { btn: B::Middle, x, y },
        WM_XBUTTONDOWN => InputEvent::MouseDown { btn: xbtn(), x, y },
        WM_XBUTTONUP => InputEvent::MouseUp { btn: xbtn(), x, y },
        // 正值 = 向上滚（远离用户）；引擎约定 正=向下，故取反
        WM_MOUSEWHEEL => InputEvent::Wheel(-(hi as i16 as i32).signum()),
        _ => return CallNextHookEx(None, code, wparam, lparam),
    };
    // 落在悬浮按钮上的左键、右键由按钮窗口自己处理，不交给引擎（#215）
    if !crate::popup::covers(&ev) && crate::floater::claims(&ev) {
        if matches!(ev, InputEvent::MouseDown { .. }) {
            crate::popup::dismiss();
        }
        return CallNextHookEx(None, code, wparam, lparam);
    }
    if matches!(ev, InputEvent::MouseDown { .. }) {
        let _stage = crate::watchdog::enter(crate::watchdog::Stage::SyncDisplay, 0);
        crate::engine::sync_display();
    }
    forward(ev, info.flags & LLMHF_INJECTED != 0, code, wparam, lparam)
}

unsafe extern "system" fn kbd_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    LAST_KEY_TICK.store(GetTickCount(), Ordering::Relaxed);
    if code < 0 {
        return CallNextHookEx(None, code, wparam, lparam);
    }
    let info = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
    if info.dwExtraInfo == INJECT_TAG {
        return CallNextHookEx(None, code, wparam, lparam);
    }
    let msg = wparam.0 as u32;
    let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
    if down || msg == WM_KEYUP || msg == WM_SYSKEYUP {
        // 设置窗口正在录制快捷键：按键交给录制，不给手势（#202）
        if let Some(swallow) = crate::keycapture::on_key(info.vkCode, down, info.flags.0 & LLKHF_EXTENDED.0 != 0) {
            return if swallow { LRESULT(1) } else { CallNextHookEx(None, code, wparam, lparam) };
        }
    }
    let _stage = crate::watchdog::enter(crate::watchdog::Stage::KeyboardHook, wparam.0 as u32);
    if (wparam.0 as u32) == WM_KEYDOWN || (wparam.0 as u32) == WM_SYSKEYDOWN {
        return forward(
            InputEvent::KeyDown(info.vkCode as u16),
            false,
            code,
            wparam,
            lparam,
        );
    }
    if (wparam.0 as u32) == WM_KEYUP || (wparam.0 as u32) == WM_SYSKEYUP {
        return forward(InputEvent::KeyUp(info.vkCode as u16), false, code, wparam, lparam);
    }
    CallNextHookEx(None, code, wparam, lparam)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_check_uses_physical_buttons_and_skips_left_chords() {
        assert_eq!(release_key(MouseButton::Right, false), Some(VK_RBUTTON));
        assert_eq!(release_key(MouseButton::Right, true), Some(VK_LBUTTON));
        for swapped in [false, true] {
            assert_eq!(release_key(MouseButton::Left, swapped), None);
            assert_eq!(release_key(MouseButton::Middle, swapped), Some(VK_MBUTTON));
            assert_eq!(release_key(MouseButton::X1, swapped), Some(VK_XBUTTON1));
            assert_eq!(release_key(MouseButton::X2, swapped), Some(VK_XBUTTON2));
        }
    }

    #[test]
    fn input_unseen_compares_ticks_with_wraparound() {
        let t = 100_000;
        assert!(!input_unseen(t, t));
        assert!(!input_unseen(t + 10, t));
        assert!(input_unseen(t, t + 10));
        // 输入在回绕之后：仍判定为更新；钩子 tick 在回绕之后：钩子见到了
        assert!(input_unseen(u32::MAX - 100, 50));
        assert!(!input_unseen(50, u32::MAX - 100));
    }

    #[test]
    fn modifiers_swallowed_by_other_hooks_count_as_held() {
        let mut h = Vec::new();
        track_hidden(&mut h, 0x5B, true, true);
        track_hidden(&mut h, 0x5B, true, true); // 自动重复
        track_hidden(&mut h, b'A' as u16, true, true); // 普通键不记
        assert_eq!(h, [0x5B]);
        track_hidden(&mut h, 0x5B, false, true);
        assert!(h.is_empty());
        // 对方随后补发了按下（没被吞）：改以系统按键状态为准
        track_hidden(&mut h, 0xA4, true, true);
        track_hidden(&mut h, 0xA4, true, false);
        assert!(h.is_empty());
    }

    #[test]
    fn hooks_lost_counts_from_when_the_gap_started() {
        let t = 100_000;
        // 缺口刚出现：钩子回调可能还在排队
        assert!(!hooks_lost(t, t + 500, 0));
        // 缺口持续 1s 以上（期间是否还有新输入不影响）
        assert!(hooks_lost(t, t + 1000, 0));
        // 距上次安装不足 30s：限频
        assert!(!hooks_lost(t, t + 1000, t + 1000 - 29_999));
        assert!(hooks_lost(t, t + 1000, t + 1000 - 30_000));
        // 跨回绕
        assert!(hooks_lost(u32::MAX - 500, 600, u32::MAX - 40_000));
        assert!(!hooks_lost(u32::MAX - 500, 400, u32::MAX - 40_000));
    }

    const T: u32 = 100_000;

    /// 钩子在 T 时刻都收到过输入、光标在 (5, 5) 的状态；上次安装已过限频。
    fn watch() -> HookWatch {
        let mut w = HookWatch { mouse_install: T - 40_000, key_install: T - 40_000, ..HookWatch::new() };
        assert_eq!(w.check(&sample(0, 0, (5, 5))), None);
        w
    }

    /// T 之后 `now` 毫秒检查，系统最近输入在 T + `input`，两个钩子停在 T。
    fn sample(now: u32, input: u32, cursor: (i32, i32)) -> Sample {
        Sample { now: T + now, input: T + input, mouse: T, key: T, cursor, elevated: false }
    }

    #[test]
    fn a_still_cursor_leaves_the_mouse_hook_alone() {
        let mut w = watch();
        assert_eq!(w.check(&sample(250, 200, (5, 5))), None, "缺口刚出现");
        assert_eq!(w.check(&sample(1250, 1200, (5, 5))), Some(Lost::Key));
    }

    #[test]
    fn a_cursor_moved_behind_the_hook_means_the_mouse_hook_is_lost() {
        let mut w = watch();
        assert_eq!(w.check(&sample(250, 200, (9, 5))), None);
        assert_eq!(w.check(&sample(1250, 1200, (20, 5))), Some(Lost::Mouse));
    }

    #[test]
    fn moves_the_mouse_hook_saw_do_not_count_while_the_keyboard_hook_is_lost() {
        let mut w = watch();
        assert_eq!(w.check(&sample(250, 200, (5, 5))), None);
        // 鼠标钩子收到了移动，随后的按键没收到：缺口还在，但基准跟着更新
        assert_eq!(w.check(&Sample { mouse: T + 900, ..sample(1000, 950, (30, 5)) }), None);
        assert_eq!(w.check(&Sample { mouse: T + 900, ..sample(1250, 1200, (30, 5)) }), Some(Lost::Key));
    }

    #[test]
    fn either_hook_keeping_up_closes_the_gap() {
        let mut w = watch();
        assert_eq!(w.check(&sample(250, 200, (5, 5))), None);
        assert_eq!(w.check(&Sample { key: T + 1200, ..sample(1250, 1200, (5, 5)) }), None);
        assert_eq!(w.check(&sample(1500, 1400, (5, 5))), None, "缺口重新计时");
    }

    #[test]
    fn each_hook_is_reinstalled_at_most_every_30s() {
        let mut w = HookWatch { key_install: T, ..watch() };
        assert_eq!(w.check(&sample(250, 200, (5, 5))), None);
        assert_eq!(w.check(&sample(1250, 1200, (5, 5))), None, "键盘钩子刚装过");
        assert_eq!(w.check(&sample(1500, 1400, (9, 5))), Some(Lost::Mouse), "不耽误鼠标钩子恢复");
        let mut w = HookWatch { mouse_install: T, ..watch() };
        assert_eq!(w.check(&sample(250, 200, (9, 5))), None);
        assert_eq!(w.check(&sample(29_999, 29_900, (9, 5))), None);
        assert_eq!(w.check(&sample(30_000, 29_900, (9, 5))), Some(Lost::Mouse));
    }

    #[test]
    fn moves_over_an_elevated_window_do_not_count_after_leaving_it() {
        let mut w = watch();
        assert_eq!(w.check(&Sample { elevated: true, ..sample(5000, 4900, (300, 5)) }), None);
        // 上次检查之后又移动过，才离开管理员窗口
        assert_eq!(w.check(&sample(5250, 5100, (400, 5))), None);
        assert_eq!(w.check(&sample(6250, 5100, (400, 5))), Some(Lost::Key));
    }
}
