//! 设置窗口录制快捷键（#202）：由引擎的事件 tap 代录，与 Windows 版（mousetroke-win/src/keycapture.rs）同一套规则。
//!
//! 设置窗口自己收按键时，Cmd+Q 等菜单快捷键会先触发，其他程序的全局热键也录不到。
//! 录制期间引擎 tap 把真实按键全部拦下，每录到一组就用分布式通知推给设置进程（见 [`crate::control`]）。
//! 系统快捷键（Cmd+Tab、Ctrl+←、Cmd+空格）由设置窗口在录制期间暂停（`PushSymbolicHotKeyMode`），
//! 它们才会作为普通按键进到 tap。
//! 通知只能单向发，设置进程录制期间不断发“还在录”，超过 [`KEEPALIVE_TIMEOUT`] 没收到就结束，
//! 不让设置窗口卡住、崩溃时键盘一直被拦。
use std::cell::RefCell;
use std::time::{Duration, Instant};

use mousetroke_core::keymap::kvk_to_vk;

pub(crate) const KEEPALIVE_TIMEOUT: Duration = Duration::from_secs(2);
/// 结束后最多再等这么久让按着的键松开。
const RELEASE_WAIT: Duration = Duration::from_secs(3);

/// CGEventFlags 的修饰键位。
const SHIFT: u64 = 1 << 17;
const CONTROL: u64 = 1 << 18;
const OPTION: u64 = 1 << 19;
const COMMAND: u64 = 1 << 20;

/// 录到的一组按键：浏览器 `KeyboardEvent.code` 和修饰键，前端沿用同一套转换。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Combo {
    pub code: String,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}

impl Combo {
    /// 通知里的写法：`KeyA:cs`（c/a/s/m 依次为 Control、Option、Shift、Command）。
    pub(crate) fn encode(&self) -> String {
        let mods: String = [(self.ctrl, 'c'), (self.alt, 'a'), (self.shift, 's'), (self.meta, 'm')]
            .iter()
            .filter(|(on, _)| *on)
            .map(|(_, c)| c)
            .collect();
        format!("{}:{mods}", self.code)
    }

    pub(crate) fn decode(text: &str) -> Option<Self> {
        let (code, mods) = text.split_once(':')?;
        if code.is_empty() {
            return None;
        }
        Some(Self { code: code.into(), ctrl: mods.contains('c'), alt: mods.contains('a'), shift: mods.contains('s'), meta: mods.contains('m') })
    }
}

struct Capture {
    /// 发起录制的设置进程。
    settings: u32,
    /// 拦下了按下、还没等到抬起的键。
    held: Vec<u16>,
    /// 已要求结束的时刻：等 `held` 都松开再退出，不把半截组合键漏给系统。
    stopping: Option<Instant>,
    last_seen: Instant,
    downs: u32,
    captured: u32,
}

thread_local! {
    static CAPTURE: RefCell<Option<Capture>> = const { RefCell::new(None) };
}

fn end(slot: &mut Option<Capture>, timed_out: bool) {
    if let Some(c) = slot.take() {
        if timed_out {
            crate::log!("录制快捷键：等按键松开超时，结束（收到 {} 次按下，录到 {} 组）", c.downs, c.captured);
        } else {
            crate::log!("录制快捷键：结束（收到 {} 次按下，录到 {} 组）", c.downs, c.captured);
        }
    }
}

/// 只给位于前台的 Mousetroke 设置窗口代录：通知谁都能发，录到的键也是广播出去的，
/// 不限制的话没有输入监控权限的程序可以借引擎在后台读按键。`front` 为前台程序的（PID，bundle id）。
pub(crate) fn settings_in_front(settings: u32, front: Option<(u32, Option<&str>)>, own: Option<&str>) -> bool {
    front.is_some_and(|(pid, bundle)| pid == settings && own.is_some() && bundle == own)
}

/// 设置进程要求开始录制，或录制中的“还在录”（主线程）。
pub(crate) fn keep(settings: u32, now: Instant) {
    CAPTURE.with(|slot| {
        let mut slot = slot.borrow_mut();
        if let Some(c) = slot.as_mut().filter(|c| c.settings == settings && c.stopping.is_none()) {
            c.last_seen = now;
            return;
        }
        *slot = Some(Capture { settings, held: Vec::new(), stopping: None, last_seen: now, downs: 0, captured: 0 });
        crate::log!("录制快捷键：开始（设置进程 {settings}）");
    });
}

/// 设置进程要求结束录制（主线程）。还有按着的键，等它们松开再退出。
pub(crate) fn stop(settings: u32, now: Instant) {
    CAPTURE.with(|slot| {
        let mut slot = slot.borrow_mut();
        let Some(c) = slot.as_mut().filter(|c| c.settings == settings) else { return };
        if c.held.is_empty() {
            end(&mut slot, false);
        } else {
            c.stopping.get_or_insert(now);
        }
    });
}

fn is_modifier(kvk: u16) -> bool {
    matches!(kvk, 0x36..=0x3E)
}

/// 事件 tap 调用（Mousetroke 自己发出的按键已在此之前放行）。修饰键的按下 / 抬起由调用方从 FlagsChanged 判断。
/// 不在录制、或是录制前就按着的键的抬起，返回 None（照常处理）；
/// 否则返回（是否拦下，录到的组合和要推给的设置进程），拦下的不交给手势引擎。
pub(crate) fn on_key(kvk: u16, down: bool, flags: u64, now: Instant) -> Option<(bool, Option<(u32, Combo)>)> {
    CAPTURE.with(|slot| {
        let mut slot = slot.borrow_mut();
        let c = slot.as_mut()?;
        if c.stopping.is_none() && now.saturating_duration_since(c.last_seen) > KEEPALIVE_TIMEOUT {
            crate::log!("录制快捷键：设置窗口超过 {}s 没有回应", KEEPALIVE_TIMEOUT.as_secs());
            c.stopping = Some(now);
        }
        if c.stopping.is_some_and(|since| now.saturating_duration_since(since) > RELEASE_WAIT) {
            end(&mut slot, true);
            // 录制已结束：这次按键照常交给引擎和系统
            return None;
        }
        if !down {
            // 只拦自己拦下过按下的键的抬起；录制前就按着的键抬起照常交给引擎和系统
            let i = c.held.iter().position(|&h| h == kvk)?;
            c.held.remove(i);
            if c.stopping.is_some() && c.held.is_empty() {
                end(&mut slot, false);
            }
            return Some((true, None));
        }
        if c.stopping.is_some() {
            // 只等松开：拦下过的键按住不放的自动重复继续拦，新按的键放行
            return Some((c.held.contains(&kvk), None));
        }
        c.downs += 1;
        if !c.held.contains(&kvk) {
            c.held.push(kvk);
        }
        let combo = (!is_modifier(kvk)).then(|| dom_code(kvk)).flatten().map(|code| {
            c.captured += 1;
            let combo = Combo { code, ctrl: flags & CONTROL != 0, alt: flags & OPTION != 0, shift: flags & SHIFT != 0, meta: flags & COMMAND != 0 };
            (c.settings, combo)
        });
        // 录制期间拦下：不让系统、其他程序和手势处理
        Some((true, combo))
    })
}

/// kVK → 浏览器 `KeyboardEvent.code`，只覆盖前端 `comboToKeyseq` 认识的键。
pub(crate) fn dom_code(kvk: u16) -> Option<String> {
    if kvk == 0x4C {
        return Some("NumpadEnter".into());
    }
    let vk = kvk_to_vk(kvk)? as u32;
    let s = match vk {
        0x41..=0x5A => return Some(format!("Key{}", char::from(vk as u8))),
        0x30..=0x39 => return Some(format!("Digit{}", char::from(vk as u8))),
        0x70..=0x87 => return Some(format!("F{}", vk - 0x6F)),
        0x60..=0x69 => return Some(format!("Numpad{}", vk - 0x60)),
        0x08 => "Backspace",
        0x09 => "Tab",
        0x0D => "Enter",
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
        0x2E => "Delete",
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
    fn mac_keys_map_to_browser_codes() {
        for (kvk, code) in [
            (0x00, "KeyA"), (0x1D, "Digit0"), (0x7A, "F1"), (0x5A, "F20"), (0x52, "Numpad0"),
            (0x30, "Tab"), (0x31, "Space"), (0x33, "Backspace"), (0x75, "Delete"), (0x24, "Enter"),
            (0x4C, "NumpadEnter"), (0x7B, "ArrowLeft"), (0x2A, "Backslash"), (0x35, "Escape"),
        ] {
            assert_eq!(dom_code(kvk).as_deref(), Some(code), "kVK {kvk:#x}");
        }
        assert_eq!(dom_code(0x43), None, "小键盘乘号不在录制范围");
    }

    #[test]
    fn only_the_frontmost_settings_window_may_capture() {
        let own = Some("io.github.eiaao.mousetroke");
        assert!(settings_in_front(9, Some((9, own)), own));
        assert!(!settings_in_front(9, Some((9, Some("com.evil.app"))), own), "前台是别的程序，自己填了自己的 PID");
        assert!(!settings_in_front(9, Some((5, own)), own), "前台是另一个设置窗口");
        assert!(!settings_in_front(9, None, own));
        assert!(!settings_in_front(9, Some((9, None)), None), "没有 bundle id 的程序不放行");
    }

    #[test]
    fn combo_round_trips_through_notification_text() {
        let combo = Combo { code: "Tab".into(), ctrl: false, alt: true, shift: false, meta: true };
        assert_eq!(combo.encode(), "Tab:am");
        assert_eq!(Combo::decode(&combo.encode()), Some(combo));
        assert_eq!(Combo::decode("KeyA:"), Some(Combo { code: "KeyA".into(), ctrl: false, alt: false, shift: false, meta: false }));
        assert_eq!(Combo::decode(":cs"), None);
        assert_eq!(Combo::decode("garbage"), None);
    }

    /// 线程内状态，放在一个测试里按顺序走完。
    #[test]
    fn capture_swallows_combos_and_releases_cleanly() {
        let t0 = Instant::now();
        assert_eq!(on_key(0x00, true, 0, t0), None, "不在录制时不插手");
        keep(7, t0);
        // Command 按着时按 Tab：都拦下，录到 Cmd+Tab，推给设置进程 7
        assert_eq!(on_key(0x37, true, COMMAND, t0), Some((true, None)));
        let tab = Combo { code: "Tab".into(), ctrl: false, alt: false, shift: false, meta: true };
        assert_eq!(on_key(0x30, true, COMMAND, t0), Some((true, Some((7, tab)))));
        // 录制前就按着的键：抬起照常交给引擎和系统
        assert_eq!(on_key(0x00, false, 0, t0), None);
        // 别的设置进程要求结束：不理会
        stop(8, t0);
        assert_eq!(on_key(0x01, true, 0, t0).map(|(s, c)| (s, c.is_some())), Some((true, true)));
        assert_eq!(on_key(0x01, false, 0, t0), Some((true, None)));
        // 要求结束时 Command、Tab 还按着：继续拦它们的抬起，新按的键放行，全部松开后退出
        stop(7, t0);
        assert_eq!(on_key(0x0B, true, 0, t0), Some((false, None)));
        assert_eq!(on_key(0x30, true, COMMAND, t0), Some((true, None)), "拦下过的键自动重复继续拦");
        assert_eq!(on_key(0x30, false, COMMAND, t0), Some((true, None)));
        assert_eq!(on_key(0x37, false, 0, t0), Some((true, None)));
        assert_eq!(on_key(0x0B, false, 0, t0), None, "已退出录制");
        // 设置窗口不再回应：超时后不再拦新按的键，按着的键等松开
        keep(7, t0);
        assert_eq!(on_key(0x08, true, 0, t0).map(|(s, _)| s), Some(true));
        let late = t0 + KEEPALIVE_TIMEOUT + Duration::from_millis(1);
        assert_eq!(on_key(0x09, true, 0, late), Some((false, None)));
        assert_eq!(on_key(0x08, false, 0, late), Some((true, None)));
        assert_eq!(on_key(0x09, false, 0, late), None, "已退出录制");
        // 等松开超时：结束录制，这次按键照常交给引擎
        keep(7, t0);
        assert_eq!(on_key(0x08, true, 0, t0).map(|(s, _)| s), Some(true));
        stop(7, t0);
        assert_eq!(on_key(0x08, false, 0, t0 + RELEASE_WAIT + Duration::from_millis(1)), None);
        assert_eq!(on_key(0x00, true, 0, t0), None, "已退出录制");
    }
}
