//! 录制快捷键（#202）：请引擎的事件 tap 代录，Cmd+Q 等菜单快捷键、其他程序的全局热键也录得到。
//!
//! 系统快捷键（Cmd+Tab、Ctrl+←、Cmd+空格）在事件到 tap 之前就被系统处理了：录制期间由设置窗口
//! 暂停它们（Carbon `PushSymbolicHotKeyMode`，只在本程序位于前台时生效，切走自动恢复）。
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde::Serialize;
use tauri::AppHandle;

/// 与前端 `comboToKeyseq` 的入参同形（`KeyboardEvent` 的子集）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CapturedKey {
    pub code: String,
    pub ctrl_key: bool,
    pub alt_key: bool,
    pub shift_key: bool,
    pub meta_key: bool,
}

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    fn PushSymbolicHotKeyMode(options: u32) -> *mut c_void;
    fn PopSymbolicHotKeyMode(token: *mut c_void);
}
/// kHIHotKeyModeAllDisabled
const ALL_DISABLED: u32 = 1;

static APP: OnceLock<AppHandle> = OnceLock::new();
/// PushSymbolicHotKeyMode 返回的令牌（只在主线程读写，存成整数以便跨线程传递）。
static HOTKEY_MODE: Mutex<Option<usize>> = Mutex::new(None);

/// 启动时调用一次：暂停系统快捷键要回到主线程执行。
pub fn init(app: &tauri::App) {
    let _ = APP.set(app.handle().clone());
}

/// 录制期间暂停 / 恢复系统快捷键（在主线程执行）。
fn system_hotkeys(paused: bool) {
    let Some(app) = APP.get() else { return };
    let _ = app.run_on_main_thread(move || {
        let mut mode = HOTKEY_MODE.lock().unwrap_or_else(|e| e.into_inner());
        match (paused, mode.take()) {
            // 安全：Carbon 函数在主线程调用；令牌来自 PushSymbolicHotKeyMode，只 Pop 一次。
            (true, None) => *mode = Some(unsafe { PushSymbolicHotKeyMode(ALL_DISABLED) } as usize),
            (true, Some(token)) => *mode = Some(token),
            (false, Some(token)) => unsafe { PopSymbolicHotKeyMode(token as *mut c_void) },
            (false, None) => {}
        }
    });
}

/// 开始录制；引擎没运行或是旧版时返回 false，前端退回浏览器按键。不能在主线程调用。
pub fn start() -> bool {
    let ok = mousetroke_mac::instance::keys_capture_start();
    if ok {
        system_hotkeys(true);
    }
    ok
}

pub fn stop() {
    mousetroke_mac::instance::keys_capture_stop();
    system_hotkeys(false);
}

/// 等下一个按键（最多 `wait`）；和引擎的连接断了返回错误。不能在主线程调用。
pub fn next(wait: Duration) -> Result<Option<CapturedKey>, String> {
    let combo = mousetroke_mac::instance::keys_capture_next(wait).map_err(|error| error.to_string())?;
    Ok(combo.map(|c| CapturedKey { code: c.code, ctrl_key: c.ctrl, alt_key: c.alt, shift_key: c.shift, meta_key: c.meta }))
}
