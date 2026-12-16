//! 录制快捷键（#202）：请引擎的键盘钩子代录。
//!
//! 浏览器收到按键之前，系统快捷键（Win+Tab、Win+Ctrl+←）和其他程序注册的全局热键
//! 已经被处理掉，设置页录不到。设置进程自己装钩子在 WebView 窗口位于前台时常收不到按键，
//! 改由引擎（钩子一直在、被系统摘除会重装）拦下并排队，这里通过引擎控制窗口的消息开关和取键，
//! 再转成浏览器 `KeyboardEvent.code` 交给前端沿用同一套转换。
use std::time::{Duration, Instant};

use mousetroke_win::keycapture::{ALT, CTRL, EXTENDED, SHIFT, VALID, WIN};
use mousetroke_win::tray::{engine_window, CMD_KEYS_CAPTURE, CMD_KEYS_POLL, WM_ENGINE_CMD};
use serde::Serialize;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, SMTO_ABORTIFHUNG};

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

/// 给引擎发命令；引擎没运行或没响应返回 None。
fn send(cmd: usize, arg: isize) -> Option<isize> {
    let (hwnd, _) = engine_window()?;
    let mut result = 0usize;
    let ok = unsafe { SendMessageTimeoutW(hwnd, WM_ENGINE_CMD, WPARAM(cmd), LPARAM(arg), SMTO_ABORTIFHUNG, 300, Some(&mut result)) };
    (ok.0 != 0).then_some(result as isize)
}

/// 开始录制；引擎没运行或是旧版（不认识这个命令）时返回 false，前端退回浏览器按键。
pub fn start() -> bool {
    send(CMD_KEYS_CAPTURE, 1) == Some(1)
}

pub fn stop() {
    let _ = send(CMD_KEYS_CAPTURE, 0);
}

/// 等下一个按键（最多 `wait`）。引擎每 [`POLL`] 取一次；引擎超过 2 秒没被取会自己结束录制。
/// 引擎没运行或没响应返回错误，前端改用浏览器按键（#208）。
pub fn next(wait: Duration) -> Result<Option<CapturedKey>, String> {
    const POLL: Duration = Duration::from_millis(30);
    let deadline = Instant::now() + wait;
    loop {
        let Some(packed) = send(CMD_KEYS_POLL, 0) else {
            return Err("engine not reachable".into()); // i18n:allow 不显示给用户，前端据此改用浏览器按键
        };
        if let Some(key) = unpack(packed) {
            return Ok(Some(key));
        }
        if Instant::now() >= deadline {
            return Ok(None);
        }
        std::thread::sleep(POLL);
    }
}

/// 引擎打包的按键 → 前端格式；不在录制范围内的键丢弃。
pub(crate) fn unpack(v: isize) -> Option<CapturedKey> {
    if v & VALID == 0 {
        return None;
    }
    let code = dom_code((v & 0xFF) as u32, v & EXTENDED != 0)?;
    Some(CapturedKey { code, ctrl_key: v & CTRL != 0, alt_key: v & ALT != 0, shift_key: v & SHIFT != 0, meta_key: v & WIN != 0 })
}

/// 虚拟键码 → `KeyboardEvent.code`，只覆盖前端 `comboToKeyseq` 认识的键。
pub(crate) fn dom_code(vk: u32, extended: bool) -> Option<String> {
    let s = match vk {
        0x41..=0x5A => return Some(format!("Key{}", char::from(vk as u8))),
        0x30..=0x39 => return Some(format!("Digit{}", char::from(vk as u8))),
        0x70..=0x87 => return Some(format!("F{}", vk - 0x6F)),
        0x60..=0x69 => return Some(format!("Numpad{}", vk - 0x60)),
        0x08 => "Backspace",
        0x09 => "Tab",
        0x0D => if extended { "NumpadEnter" } else { "Enter" },
        0x1B => "Escape",
        0x20 => "Space",
        0x21 => "PageUp",
        0x22 => "PageDown",
        0x23 => "End",
        0x24 => "Home",
        0x25 => "ArrowLeft",
        0x26 => "ArrowUp",
        0x27 => "ArrowRight",
        0x28 => "ArrowDown",
        0x2C => "PrintScreen",
        0x2D => "Insert",
        0x2E => "Delete",
        0x14 => "CapsLock",
        0xBA => "Semicolon",
        0xBB => "Equal",
        0xBC => "Comma",
        0xBD => "Minus",
        0xBE => "Period",
        0xBF => "Slash",
        0xC0 => "Backquote",
        0xDB => "BracketLeft",
        0xDC => "Backslash",
        0xDD => "BracketRight",
        0xDE => "Quote",
        _ => return None,
    };
    Some(s.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_packed_keys_unpack_with_modifiers() {
        assert_eq!(unpack(0), None);
        let k = unpack(VALID | 0x25 | EXTENDED | CTRL | WIN).unwrap();
        assert_eq!((k.code.as_str(), k.ctrl_key, k.alt_key, k.shift_key, k.meta_key), ("ArrowLeft", true, false, false, true));
        let k = unpack(VALID | 0x09 | ALT).unwrap();
        assert_eq!((k.code.as_str(), k.alt_key), ("Tab", true));
        assert_eq!(unpack(VALID | 0xAD), None); // 静音键等不在录制范围
    }

    #[test]
    fn virtual_keys_map_to_browser_codes() {
        assert_eq!(dom_code(0x41, false).as_deref(), Some("KeyA"));
        assert_eq!(dom_code(0x37, false).as_deref(), Some("Digit7"));
        assert_eq!(dom_code(0x70, false).as_deref(), Some("F1"));
        assert_eq!(dom_code(0x87, false).as_deref(), Some("F24"));
        assert_eq!(dom_code(0x63, false).as_deref(), Some("Numpad3"));
        assert_eq!(dom_code(0x09, false).as_deref(), Some("Tab"));
        assert_eq!(dom_code(0x25, true).as_deref(), Some("ArrowLeft"));
        assert_eq!(dom_code(0x0D, true).as_deref(), Some("NumpadEnter"));
        assert_eq!(dom_code(0xDC, false).as_deref(), Some("Backslash"));
        assert_eq!(dom_code(0xAD, false), None); // 静音键等不在录制范围
    }
}
