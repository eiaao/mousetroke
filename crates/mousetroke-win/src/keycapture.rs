//! 设置窗口录制快捷键（#202）：由引擎的键盘钩子代录。
//!
//! 浏览器收到按键之前，系统快捷键（Win+Tab、Win+Ctrl+←）和其他程序的全局热键已被处理掉，
//! 设置页录不到。引擎的钩子一直在、被系统摘掉会自动重装：录制期间它把真实按键全部拦下、
//! 排队，设置进程通过引擎控制窗口的消息取走（见 [`crate::tray::CMD_KEYS_CAPTURE`]）。
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

/// 设置窗口这么久没来取按键（卡住、崩溃）→ 结束录制，不让键盘一直被拦。
const POLL_TIMEOUT_MS: u32 = 2000;
/// 结束后最多再等这么久让按着的键松开。
const RELEASE_WAIT_MS: u32 = 3000;
const QUEUE_CAP: usize = 32;

/// 取到的按键打包成一个整数（经窗口消息返回值跨进程传递）：
/// 低 8 位虚拟键码，之后依次为扩展键、Ctrl、Alt、Shift、Win，[`VALID`] 表示有键。
pub const EXTENDED: isize = 1 << 8;
pub const CTRL: isize = 1 << 9;
pub const ALT: isize = 1 << 10;
pub const SHIFT: isize = 1 << 11;
pub const WIN: isize = 1 << 12;
pub const VALID: isize = 1 << 16;

struct Capture {
    queue: VecDeque<isize>,
    /// Ctrl / Alt / Shift / Win 是否按着。被拦下的按键不更新系统按键状态，只能自己记。
    mods: [bool; 4],
    /// 拦下了按下、还没等到抬起的键。
    held: Vec<u32>,
    /// 已要求结束的时刻：等 `held` 都松开再退出，不把半截组合键漏给系统。
    stopping: Option<u32>,
    last_poll: u32,
    downs: u32,
    captured: u32,
}

static ACTIVE: AtomicBool = AtomicBool::new(false);
static CAPTURE: Mutex<Option<Capture>> = Mutex::new(None);

fn now() -> u32 {
    unsafe { GetTickCount() }
}

fn modifier_index(vk: u32) -> Option<usize> {
    match vk {
        0x11 | 0xA2 | 0xA3 => Some(0),
        0x12 | 0xA4 | 0xA5 => Some(1),
        0x10 | 0xA0 | 0xA1 => Some(2),
        0x5B | 0x5C => Some(3),
        _ => None,
    }
}

fn end(slot: &mut Option<Capture>, timed_out: bool) {
    if let Some(c) = slot.take() {
        if timed_out {
            crate::log!("录制快捷键：等按键松开超时，结束（收到 {} 次按下，录到 {} 组）", c.downs, c.captured);
        } else {
            crate::log!("录制快捷键：结束（收到 {} 次按下，录到 {} 组）", c.downs, c.captured);
        }
    }
    ACTIVE.store(false, Ordering::Release);
}

/// 开始 / 结束录制（引擎线程）。结束时还有按着的键，等它们松开再退出。
pub fn set(on: bool) {
    let mut slot = CAPTURE.lock().unwrap_or_else(|e| e.into_inner());
    if on {
        // 开始时已经按着的修饰键也算进去（这些键的按下系统见过，抬起照常放行）。
        let pressed = |vks: &[i32]| vks.iter().any(|&vk| unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000 != 0);
        let mods = [pressed(&[0x11]), pressed(&[0x12]), pressed(&[0x10]), pressed(&[0x5B, 0x5C])];
        *slot = Some(Capture { queue: VecDeque::new(), mods, held: Vec::new(), stopping: None, last_poll: now(), downs: 0, captured: 0 });
        ACTIVE.store(true, Ordering::Release);
        crate::log!("录制快捷键：开始");
    } else if let Some(c) = slot.as_mut() {
        if c.held.is_empty() {
            end(&mut slot, false);
        } else {
            c.stopping.get_or_insert(now());
        }
    }
}

/// 取一个录到的按键（引擎线程）；没有返回 0。
pub fn poll() -> isize {
    let mut slot = CAPTURE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(c) = slot.as_mut() else { return 0 };
    c.last_poll = now();
    c.queue.pop_front().unwrap_or(0)
}

/// 键盘钩子调用（Mousetroke 自己发出的按键已在此之前放行）。
/// 不在录制、或是录制前就按着的键的抬起，返回 None（照常处理）；否则返回是否拦下，此时不交给手势引擎。
pub fn on_key(vk: u32, down: bool, extended: bool) -> Option<bool> {
    if !ACTIVE.load(Ordering::Acquire) {
        return None;
    }
    let mut slot = CAPTURE.lock().unwrap_or_else(|e| e.into_inner());
    let c = slot.as_mut()?;
    let t = now();
    if c.stopping.is_none() && t.wrapping_sub(c.last_poll) > POLL_TIMEOUT_MS {
        crate::log!("录制快捷键：设置窗口超过 {}s 没来取按键", POLL_TIMEOUT_MS / 1000);
        c.stopping = Some(t);
    }
    if c.stopping.is_some_and(|since| t.wrapping_sub(since) > RELEASE_WAIT_MS) {
        end(&mut slot, true);
        // 录制已结束：这次按键照常交给引擎和系统（引擎可能在等它抬起）。
        return None;
    }
    if let Some(i) = modifier_index(vk) {
        c.mods[i] = down;
    }
    if !down {
        // 只拦自己拦下过按下的键的抬起。录制前就按着的键抬起照常交给引擎和系统：
        // 系统见过它的按下，引擎也可能在等它抬起（手势拦下过它的按下）。
        let i = c.held.iter().position(|&h| h == vk)?;
        c.held.remove(i);
        if c.stopping.is_some() && c.held.is_empty() {
            end(&mut slot, false);
        }
        return Some(true);
    }
    if c.stopping.is_some() {
        // 只等松开：拦下过的键按住不放的自动重复继续拦（抬起也会被拦），新按的键放行。
        return Some(c.held.contains(&vk));
    }
    c.downs += 1;
    if !c.held.contains(&vk) {
        c.held.push(vk);
    }
    if modifier_index(vk).is_none() && c.queue.len() < QUEUE_CAP {
        let [ctrl, alt, shift, win] = c.mods;
        let flag = |on: bool, bit: isize| if on { bit } else { 0 };
        c.queue.push_back(VALID | (vk as isize & 0xFF) | flag(extended, EXTENDED) | flag(ctrl, CTRL) | flag(alt, ALT) | flag(shift, SHIFT) | flag(win, WIN));
        c.captured += 1;
    }
    // 录制期间拦下：不让系统、其他程序和手势处理（Ctrl+Alt+Del、Win+L 系统不经过钩子）。
    Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 全局状态，放在一个测试里按顺序走完。
    #[test]
    fn capture_swallows_combos_and_releases_cleanly() {
        assert_eq!(on_key(0x41, true, false), None, "不在录制时不插手");
        set(true);
        // Win 按着时按 Tab：都拦下，录到 Win+Tab
        assert_eq!(on_key(0x5B, true, true), Some(true));
        assert_eq!(on_key(0x09, true, false), Some(true));
        let v = poll();
        assert_eq!(v & 0xFF, 0x09);
        assert!(v & VALID != 0 && v & WIN != 0 && v & CTRL == 0);
        assert_eq!(poll(), 0);
        // 录制前就按着的键（系统见过它的按下）：抬起照常交给引擎和系统
        assert_eq!(on_key(0x41, false, false), None);
        // 要求结束时 Win、Tab 还按着：继续拦它们的抬起，新按的键放行，全部松开后退出
        set(false);
        assert_eq!(on_key(0x42, true, false), Some(false));
        assert_eq!(on_key(0x09, true, false), Some(true), "拦下过的键自动重复继续拦");
        assert_eq!(on_key(0x09, false, false), Some(true));
        assert_eq!(on_key(0x5B, false, true), Some(true));
        assert_eq!(on_key(0x42, false, false), None, "已退出录制");
        assert_eq!(poll(), 0);
        // 等松开超时：结束录制，触发超时的这次按键照常交给引擎
        set(true);
        assert_eq!(on_key(0x43, true, false), Some(true));
        set(false);
        if let Some(c) = CAPTURE.lock().unwrap().as_mut() {
            c.stopping = Some(now().wrapping_sub(RELEASE_WAIT_MS + 1));
        }
        assert_eq!(on_key(0x11, false, false), None);
        assert_eq!(on_key(0x43, false, false), None, "已退出录制");
    }
}
