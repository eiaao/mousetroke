//! 动作只在下一轮主线程计时器执行；延时和重复均分片推进，不阻塞 tap 或 run loop。
pub(crate) mod preset_text;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::desktop::Ticket;
use mousetroke_core::{
    i18n::{keys, t},
    keymap::vk_to_kvk,
    keyseq::{self, Action as Step, Key, ModKey, MouseKey},
    schema::{Action, SendMode},
};
use objc2_app_kit::{NSEvent, NSWorkspace};
use objc2_core_foundation::{CFRetained, CGPoint};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags as Flags, CGEventTapLocation, CGEventType as Kind, CGScrollEventUnit,
};

const CAPACITY: usize = 64;
const MAX_KEYS_BYTES: usize = 16384;
const TICK_BUDGET: usize = 32;
thread_local! {
    static EXECUTOR: RefCell<Executor> = RefCell::new(Executor::default());
    /// 本线程上一次发出的鼠标按下（Lua 的 keys_down / keys_up 在各自的工作线程里成对使用）。
    static PRESS: Cell<Option<Press>> = const { Cell::new(None) };
}

#[derive(Clone, Copy)]
struct Press {
    button: u32,
    pos: CGPoint,
    at: Instant,
    clicks: i64,
    held: bool,
}

#[derive(Default)]
struct Executor {
    queue: VecDeque<Queued>,
    active: Option<Job>,
    dry_run: bool,
}

enum Queued { Action(Action, Option<OnlyTo>), Parsed(keyseq::KeySeq) }

/// 只发给访达的桌面。第一个键盘键或文字发出之前才激活访达、确认桌面焦点。
struct OnlyTo {
    ticket: Ticket,
    /// 激活访达的时刻。
    since: Option<Instant>,
    focusing: Option<mpsc::Receiver<Result<(), &'static str>>>,
    reached: bool,
}

/// 任务结束或被丢弃时，工作线程不再补点。
impl Drop for OnlyTo {
    fn drop(&mut self) {
        self.ticket.cancel();
    }
}

impl OnlyTo {
    /// 从激活访达到可以发键的总时限。
    const LIMIT: Duration = Duration::from_secs(1);

    /// 现在能不能投递这一组：`Ok(false)` 再等一拍，`Err` 丢弃余下的（照发会落到别处）。
    /// `typing`：这一组是键盘键或文字；鼠标和滚轮用不着桌面的焦点。
    fn ready(&mut self, now: Instant, typing: bool) -> Result<bool, &'static str> {
        if !self.ticket.valid() {
            return Err("the user pressed something else");
        }
        if !self.reached && !typing {
            return Ok(true);
        }
        let Some(since) = self.since else {
            crate::actions::activate(self.ticket.finder);
            self.since = Some(now);
            return Ok(false);
        };
        let front = front_pid() == Some(self.ticket.finder);
        if self.reached {
            return if front { Ok(true) } else { Err("Finder is no longer in front") };
        }
        let waited = now.saturating_duration_since(since);
        if waited >= Self::LIMIT {
            return Err("the desktop was not ready in time");
        }
        if !front {
            return if self.focusing.is_some() { Err("Finder is no longer in front") } else { Ok(false) };
        }
        if waited < Duration::from_millis(30) {
            return Ok(false);
        }
        let focusing = self.focusing.get_or_insert_with(|| crate::desktop::focus(self.ticket.clone(), since + Self::LIMIT));
        match focusing.try_recv() {
            Ok(result) => self.reached = result.map(|()| true)?,
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => return Err("the focus worker stopped"),
        }
        Ok(self.reached)
    }
}

struct Repeat {
    key: Key,
    mods: Vec<ModKey>,
    remaining: u32,
}

struct Job {
    steps: std::vec::IntoIter<Step>,
    repeat: Option<Repeat>,
    text: std::vec::IntoIter<char>,
    resume: Instant,
    warned_unsupported: bool,
    only_to: Option<OnlyTo>,
}

pub fn initialize(dry_run: bool) {
    crate::actions::initialize(dry_run);
    EXECUTOR.with(|slot| {
        *slot.borrow_mut() = Executor {
            dry_run,
            ..Executor::default()
        }
    });
}

pub fn enqueue(action: Action) {
    push(action, None);
}

/// 桌面手势的按键：桌面拿到焦点再发，凭据对不上或访达中途离开前台就丢弃余下的。
pub fn enqueue_to_desktop(action: Action, ticket: Ticket) {
    push(action, Some(OnlyTo { ticket, since: None, focusing: None, reached: false }));
}

fn push(action: Action, only_to: Option<OnlyTo>) {
    EXECUTOR.with(|slot| {
        let mut executor = slot.borrow_mut();
        if executor.queue.len() >= CAPACITY {
            crate::log!("动作队列已满，丢弃本次动作");
            return;
        }
        if matches!(&action, Action::KeySequence { keys, .. } if keys.len() > MAX_KEYS_BYTES) {
            crate::log!("按键序列过长，跳过动作");
            return;
        }
        executor.queue.push_back(Queued::Action(action, only_to));
    });
}

/// Lua 已按 text_by_default 解析，不能再经过字符串重解析丢失文本语义。
pub fn enqueue_parsed(sequence: keyseq::KeySeq) {
    EXECUTOR.with(|slot| {
        let mut executor = slot.borrow_mut();
        if executor.queue.len() >= CAPACITY || sequence.actions.len() > MAX_KEYS_BYTES
            || sequence.actions.iter().any(|s| matches!(s, Step::Text(t) if t.len() > MAX_KEYS_BYTES)) {
            crate::log!("Lua 按键队列已满或序列过长，跳过调用");
            return;
        }
        executor.queue.push_back(Queued::Parsed(sequence));
    });
}

/// 前台程序的进程。
pub(crate) fn front_pid() -> Option<u32> {
    #[cfg(test)]
    if let Some(pid) = tests::FRONT.get() {
        return Some(pid);
    }
    NSWorkspace::sharedWorkspace().frontmostApplication().map(|app| app.processIdentifier() as u32)
}

/// 此函数仅由 AppKit 主线程计时器调用，不能从事件 tap 调用。
pub fn tick() {
    EXECUTOR.with(|slot| slot.borrow_mut().tick(Instant::now()));
}

pub fn busy() -> bool {
    EXECUTOR.with(|s| {
        let s = s.borrow();
        s.active.is_some() || !s.queue.is_empty()
    })
}

impl Executor {
    fn tick(&mut self, now: Instant) {
        for _ in 0..TICK_BUDGET {
            if self.active.is_none() {
                let Some(action) = self.queue.pop_front() else {
                    break;
                };
                self.active = match action {
                    Queued::Action(action, only_to) => self.prepare(action, now).map(|job| Job { only_to, ..job }),
                    Queued::Parsed(sequence) => Some(Self::job(sequence, now)),
                };
                continue;
            }
            let job = self.active.as_mut().unwrap();
            // 已作废的不再等，余下的随即丢弃
            if now < job.resume && job.only_to.as_ref().is_none_or(|o| o.ticket.valid()) {
                break;
            }
            // 每组投递前核对。一组的按下和抬起总是一起发出。
            let text = !job.text.as_slice().is_empty();
            let typing = text || job.repeat.as_ref().is_some_and(|r| matches!(r.key, Key::Vk(_)));
            if let Some(only_to) = job.only_to.as_mut().filter(|_| text || job.repeat.is_some()) {
                match only_to.ready(now, typing) {
                    Ok(true) => {}
                    Ok(false) => break,
                    Err(error) => {
                        crate::log!("桌面手势的按键未发送或未发完: {error}");
                        mousetroke_engine::push_toast(t(keys::MAC_DESKTOP_CLICK_FIRST).into(), 2400);
                        self.active = None;
                        continue;
                    }
                }
            }
            if let Some(repeat) = job.repeat.as_mut() {
                if !post_chord(repeat.key, &repeat.mods, self.dry_run) {
                    crate::log!("创建按键事件失败，取消本次序列");
                    self.active = None;
                    continue;
                }
                repeat.remaining -= 1;
                if repeat.remaining == 0 {
                    job.repeat = None;
                }
                continue;
            }
            if let Some(ch) = job.text.next() {
                if !post_text(ch, self.dry_run) {
                    crate::log!("创建文字事件失败，取消本次序列");
                    self.active = None;
                }
                continue;
            }
            match job.steps.next() {
                Some(Step::SleepMs(ms)) => job.resume = now + Duration::from_millis(ms as u64),
                Some(Step::Text(text)) => job.text = text.chars().collect::<Vec<_>>().into_iter(),
                Some(Step::Key { key, mods, repeat }) if supported(key) => {
                    if repeat > 0 {
                        job.repeat = Some(Repeat {
                            key,
                            mods,
                            remaining: repeat,
                        });
                    }
                }
                Some(Step::Key { .. }) => {
                    if !job.warned_unsupported {
                        crate::log!("按键序列含未支持的项目，已跳过（不记录内容）");
                        job.warned_unsupported = true;
                    }
                }
                None => self.active = None,
            }
        }
    }

    fn prepare(&mut self, action: Action, now: Instant) -> Option<Job> {
        let Action::KeySequence { keys, mode, .. } = action else {
            crate::log!("非按键动作误入按键队列，已跳过");
            return None;
        };
        if mode != SendMode::DownUp {
            crate::log!("macOS 暂不支持此按键模式，已跳过（不记录内容）");
            return None;
        }
        let Ok(sequence) = keyseq::parse(&keys, false) else {
            crate::log!("按键序列解析失败，已跳过（不记录内容）");
            return None;
        };
        crate::selftest::key_sequence_dispatched(&keys, self.dry_run);
        crate::log!("按键动作已派发: dry_run={}", self.dry_run);
        Some(Self::job(sequence, now))
    }

    fn job(sequence: keyseq::KeySeq, now: Instant) -> Job {
        Job {
            steps: sequence.actions.into_iter(),
            repeat: None,
            text: Vec::new().into_iter(),
            resume: now,
            warned_unsupported: false,
            only_to: None,
        }
    }
}

fn modifier(m: ModKey) -> (u16, Flags) {
    match m {
        ModKey::Ctrl => (0x3B, Flags::MaskControl),
        ModKey::Shift => (0x38, Flags::MaskShift),
        ModKey::Alt => (0x3A, Flags::MaskAlternate),
        ModKey::Win => (0x37, Flags::MaskCommand),
    }
}

fn key_modifier(vk: u16) -> Flags {
    match vk {
        0x10 | 0xA0 | 0xA1 => Flags::MaskShift,
        0x11 | 0xA2 | 0xA3 => Flags::MaskControl,
        0x12 | 0xA4 | 0xA5 => Flags::MaskAlternate,
        0x5B | 0x5C => Flags::MaskCommand,
        0x14 => Flags::MaskAlphaShift,
        _ => Flags::empty(),
    }
}

/// 真实键盘上 F 键与导航键带 fn 位、方向键与小键盘另带 NumericPad 位；
/// 缺这些位时系统快捷键（如 ⌃↑ 调度中心、F11 显示桌面）不会匹配。
fn hardware_flags(vk: u16) -> Flags {
    match vk {
        0x25..=0x28 => Flags::MaskSecondaryFn | Flags::MaskNumericPad,
        0x70..=0x83 | 0x21..=0x24 | 0x2E | 0x2F => Flags::MaskSecondaryFn,
        0x60..=0x6F | 0x0C | 0x90 | 0x92 => Flags::MaskNumericPad,
        _ => Flags::empty(),
    }
}

fn supported(key: Key) -> bool {
    match key {
        Key::Vk(vk) => vk_to_kvk(vk).is_some(),
        Key::Mouse(_) => true,
    }
}

/// 一次按下或抬起的对象；键盘键已换成 macOS 键码。
#[derive(Debug, Clone, Copy, PartialEq)]
enum Input {
    Key(u16),
    Mouse(MouseKey),
}

/// 修饰键按下累加 flags，按相反顺序抬起时先去掉相应位；两侧通用键不重复注入。
/// 滚轮没有抬起，只有按下这一件。
fn chord(key: Key, mods: &[ModKey]) -> Option<Vec<(Input, bool, Flags)>> {
    let (input, own, hardware) = match key {
        Key::Vk(vk) => (Input::Key(vk_to_kvk(vk)?), key_modifier(vk), hardware_flags(vk)),
        Key::Mouse(mouse) => (Input::Mouse(mouse), Flags::empty(), Flags::empty()),
    };
    let mut result = Vec::with_capacity(10);
    let mut held = Vec::with_capacity(4);
    let mut flags = Flags::empty();
    for m in mods {
        let (code, flag) = modifier(*m);
        if !flags.contains(flag) && flag != own {
            flags.insert(flag);
            held.push((code, flag));
            result.push((Input::Key(code), true, flags));
        }
    }
    result.push((input, true, flags | own | hardware));
    if !matches!(input, Input::Mouse(MouseKey::Wheel(_) | MouseKey::HWheel(_))) {
        result.push((input, false, flags | hardware));
    }
    for (code, flag) in held.into_iter().rev() {
        flags.remove(flag);
        result.push((Input::Key(code), false, flags));
    }
    Some(result)
}

fn input_event(input: Input, down: bool, flags: Flags) -> Option<CFRetained<CGEvent>> {
    match input {
        Input::Key(code) => event(code, down, flags),
        // 与 Windows 一样落在鼠标当前位置，不移动鼠标
        Input::Mouse(mouse) => mouse_event(mouse, down, flags, crate::host::cursor_pos()?),
    }
}

fn mouse_event(mouse: MouseKey, down: bool, flags: Flags, pos: CGPoint) -> Option<CFRetained<CGEvent>> {
    let (kind, button) = match (mouse, down) {
        (MouseKey::Left, true) => (Kind::LeftMouseDown, 0),
        (MouseKey::Left, false) => (Kind::LeftMouseUp, 0),
        (MouseKey::Right, true) => (Kind::RightMouseDown, 1),
        (MouseKey::Right, false) => (Kind::RightMouseUp, 1),
        (MouseKey::Middle, true) => (Kind::OtherMouseDown, 2),
        (MouseKey::Middle, false) => (Kind::OtherMouseUp, 2),
        (MouseKey::X1, true) => (Kind::OtherMouseDown, 3),
        (MouseKey::X1, false) => (Kind::OtherMouseUp, 3),
        (MouseKey::X2, true) => (Kind::OtherMouseDown, 4),
        (MouseKey::X2, false) => (Kind::OtherMouseUp, 4),
        (MouseKey::Wheel(delta), _) => return wheel_event(wheel_lines(delta), 0, flags),
        // Windows 正值向右，macOS 正值向左
        (MouseKey::HWheel(delta), _) => return wheel_event(0, -wheel_lines(delta), flags),
    };
    let clicks = if down { press(button, pos, Instant::now()) } else { release() };
    let event = crate::host::mouse_event(kind, button, pos, crate::events::INJECT_TAG)?;
    CGEvent::set_integer_value_field(Some(&event), CGEventField::MouseEventClickState, clicks);
    CGEvent::set_flags(Some(&event), flags);
    Some(event)
}

/// macOS 不会把两次合成点击认成双击，要由发送方写明这是第几击；时间间隔用系统的双击设置。
fn press(button: u32, pos: CGPoint, now: Instant) -> i64 {
    let clicks = match PRESS.get() {
        Some(last)
            if last.button == button
                && now.duration_since(last.at).as_secs_f64() <= NSEvent::doubleClickInterval()
                && (last.pos.x - pos.x).abs().max((last.pos.y - pos.y).abs()) <= 4.0 =>
        {
            last.clicks + 1
        }
        _ => 1,
    };
    PRESS.set(Some(Press { button, pos, at: now, clicks, held: true }));
    clicks
}

fn release() -> i64 {
    let Some(last) = PRESS.get() else { return 1 };
    PRESS.set(Some(Press { held: false, ..last }));
    last.clicks
}

/// 本线程按住未松开的鼠标键：此时移动鼠标要发拖动事件，程序才认得出是拖动（Windows 不区分）。
pub fn held_button() -> Option<u32> {
    PRESS.get().filter(|p| p.held).map(|p| p.button)
}

/// 120 为一格，一格 3 行（Windows 的默认滚动量）；不足一行按一行算。
fn wheel_lines(delta: i32) -> i32 {
    delta.signum() * delta.unsigned_abs().div_ceil(40) as i32
}

fn wheel_event(vertical: i32, horizontal: i32, flags: Flags) -> Option<CFRetained<CGEvent>> {
    let event = CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Line, 2, vertical, horizontal, 0)?;
    CGEvent::set_integer_value_field(Some(&event), CGEventField::EventSourceUserData, crate::events::INJECT_TAG);
    CGEvent::set_flags(Some(&event), flags);
    Some(event)
}

fn event(code: u16, down: bool, flags: Flags) -> Option<CFRetained<CGEvent>> {
    let event = CGEvent::new_keyboard_event(None, code, down)?;
    CGEvent::set_flags(Some(&event), flags);
    CGEvent::set_integer_value_field(
        Some(&event),
        CGEventField::EventSourceUserData,
        crate::events::INJECT_TAG,
    );
    Some(event)
}

fn post_chord(key: Key, mods: &[ModKey], dry_run: bool) -> bool {
    let Some(chord) = chord(key, mods) else {
        return false;
    };
    if dry_run {
        #[cfg(test)]
        tests::SENT_TO.with(|sent| sent.borrow_mut().extend(front_pid()));
        crate::log!(
            "自测按键：将投递 {} 件带标记的 HID 事件（未实际投递）",
            chord.len()
        );
        return true;
    }
    // 先创建完整的按下/释放组，任何分配失败时都不投递，避免修饰键卡住。
    let Some(events) = chord
        .into_iter()
        .map(|(input, down, flags)| input_event(input, down, flags))
        .collect::<Option<Vec<_>>>()
    else {
        return false;
    };
    for event in events {
        CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
    }
    true
}

/// Lua KeysDown/KeysUp：在调用线程同步投递（CGEvent 可跨线程）。Up 逆序遍历，修饰键最后抬起。
pub fn post_phase(seq: &keyseq::KeySeq, down: bool) {
    let steps: Vec<&Step> = if down { seq.actions.iter().collect() } else { seq.actions.iter().rev().collect() };
    for step in steps {
        match step {
            Step::SleepMs(ms) => std::thread::sleep(Duration::from_millis(*ms as u64)),
            Step::Text(text) => {
                if down {
                    text.chars().for_each(|ch| {
                        post_text(ch, false);
                    });
                }
            }
            Step::Key { key, mods, .. } => {
                let Some(chord) = chord(*key, mods) else { continue };
                let part = chord.into_iter().filter(|&(_, d, _)| d == down);
                let Some(events) = part.map(|(input, d, flags)| input_event(input, d, flags)).collect::<Option<Vec<_>>>() else {
                    continue;
                };
                for event in events {
                    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
                }
            }
        }
    }
}

/// 仅由异步选区状态机调用，沿用普通按键的注入标记与完整释放组。
pub fn copy_selection() -> bool {
    post_chord(Key::Vk(0x43), &[ModKey::Win], false)
}

fn post_text(ch: char, dry_run: bool) -> bool {
    if dry_run {
        crate::log!("自测文字：将投递一对 Unicode HID 事件（未实际投递）");
        return true;
    }
    let Some(events) = unicode_events(ch) else {
        return false;
    };
    for event in events {
        CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
    }
    true
}

fn unicode_events(ch: char) -> Option<[CFRetained<CGEvent>; 2]> {
    let events = [
        event(0, true, Flags::empty())?,
        event(0, false, Flags::empty())?,
    ];
    let mut buffer = [0u16; 2];
    let units = ch.encode_utf16(&mut buffer);
    for event in &events {
        // 安全：UTF-16 切片包含完整标量（含代理对），调用期间指针有效，长度以 u16 为单位。
        unsafe {
            CGEvent::keyboard_set_unicode_string(Some(event), units.len() as _, units.as_ptr())
        };
    }
    Some(events)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    thread_local! {
        /// 假的前台程序。
        pub static FRONT: Cell<Option<u32>> = const { Cell::new(None) };
        /// dry_run 时每组按键“投递”那一刻的前台程序。
        pub static SENT_TO: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
    }
    use mousetroke_core::{schema::MouseButton, vars::Vars};
    use mousetroke_engine::Target;

    #[test]
    fn enqueue_defers_parsing_and_dispatch_to_tick() {
        initialize(true);
        enqueue(Action::KeySequence {
            keys: "#w".into(),
            mode: SendMode::DownUp,
            secured: false,
        });
        EXECUTOR.with(|slot| {
            let executor = slot.borrow();
            assert_eq!(executor.queue.len(), 1);
            assert!(executor.active.is_none());
        });
        tick();
        EXECUTOR.with(|slot| {
            let executor = slot.borrow();
            assert!(executor.queue.is_empty() && executor.active.is_none());
        });
    }

    #[test]
    fn keyboard_and_unicode_events_keep_flags_tag_and_surrogate_pairs() {
        let key = event(0x0D, true, Flags::MaskCommand).unwrap();
        assert_eq!(CGEvent::flags(Some(&key)), Flags::MaskCommand);
        for event in std::iter::once(key).chain(unicode_events('😀').unwrap()) {
            assert_eq!(
                CGEvent::integer_value_field(Some(&event), CGEventField::EventSourceUserData),
                crate::events::INJECT_TAG
            );
        }
        for event in unicode_events('😀').unwrap() {
            let mut buffer = [0u16; 2];
            let mut length = 0;
            // 安全：两个 UTF-16 单元的输出缓冲和长度指针在调用期间有效，不投递事件。
            unsafe {
                CGEvent::keyboard_get_unicode_string(
                    Some(&event),
                    2,
                    &mut length,
                    buffer.as_mut_ptr(),
                )
            };
            assert_eq!(length, 2);
            assert_eq!(String::from_utf16(&buffer).unwrap(), "😀");
        }
    }

    #[test]
    fn chords_use_mac_flags_and_release_modifiers_in_reverse_order() {
        let steps = chord(Key::Vk(0x57), &[ModKey::Win, ModKey::Shift, ModKey::Win]).unwrap();
        let both = Flags::MaskCommand | Flags::MaskShift;
        assert_eq!(
            steps,
            vec![
                (Input::Key(0x37), true, Flags::MaskCommand),
                (Input::Key(0x38), true, both),
                (Input::Key(0x0D), true, both),
                (Input::Key(0x0D), false, both),
                (Input::Key(0x38), false, Flags::MaskCommand),
                (Input::Key(0x37), false, Flags::empty()),
            ]
        );
        assert_eq!(modifier(ModKey::Ctrl), (0x3B, Flags::MaskControl));
        let up = chord(Key::Vk(0x26), &[ModKey::Ctrl]).unwrap();
        let arrow = Flags::MaskControl | Flags::MaskSecondaryFn | Flags::MaskNumericPad;
        assert_eq!(up[1], (Input::Key(0x7E), true, arrow));
        assert_eq!(up[2], (Input::Key(0x7E), false, arrow));
        assert_eq!(chord(Key::Vk(0x7A), &[]).unwrap()[0], (Input::Key(0x67), true, Flags::MaskSecondaryFn));
        assert_eq!(modifier(ModKey::Alt), (0x3A, Flags::MaskAlternate));
        assert!(chord(Key::Vk(0xB3), &[]).is_none());
        assert_eq!(chord(Key::Vk(0x11), &[ModKey::Ctrl]).unwrap().len(), 2);
    }

    fn events(keys: &str) -> Vec<CFRetained<CGEvent>> {
        let sequence = keyseq::parse(keys, false).unwrap();
        let mut result = Vec::new();
        for step in sequence.actions {
            let Step::Key { key, mods, repeat } = step else { panic!("{step:?}") };
            for _ in 0..repeat {
                result.extend(chord(key, &mods).unwrap().into_iter().map(|(i, down, flags)| input_event(i, down, flags).unwrap()));
            }
        }
        result
    }
    fn field(event: &CGEvent, field: CGEventField) -> i64 {
        CGEvent::integer_value_field(Some(event), field)
    }

    #[test]
    fn every_mouse_button_clicks_at_the_given_position() {
        let pos = CGPoint::new(321.0, 234.0);
        for (mouse, down, up, number) in [
            (MouseKey::Left, Kind::LeftMouseDown, Kind::LeftMouseUp, 0),
            (MouseKey::Right, Kind::RightMouseDown, Kind::RightMouseUp, 1),
            (MouseKey::Middle, Kind::OtherMouseDown, Kind::OtherMouseUp, 2),
            (MouseKey::X1, Kind::OtherMouseDown, Kind::OtherMouseUp, 3),
            (MouseKey::X2, Kind::OtherMouseDown, Kind::OtherMouseUp, 4),
        ] {
            for (pressed, kind) in [(true, down), (false, up)] {
                let event = mouse_event(mouse, pressed, Flags::empty(), pos).unwrap();
                assert_eq!(CGEvent::r#type(Some(&event)), kind, "{mouse:?}");
                assert_eq!(field(&event, CGEventField::MouseEventButtonNumber), number);
                assert_eq!(CGEvent::location(Some(&event)), pos);
            }
        }
    }

    #[test]
    fn repeated_clicks_count_up_and_modifiers_wrap_the_click() {
        PRESS.set(None);
        let clicks = |keys: &str| events(keys).iter().map(|e| field(e, CGEventField::MouseEventClickState)).collect::<Vec<_>>();
        assert_eq!(clicks("{MOUSE_LEFT 2}"), [1, 1, 2, 2]);
        assert_eq!(clicks("{MOUSE_RIGHT}"), [1, 1], "换了键重新计数");
        let held = events("^+({MOUSE_LEFT})");
        let both = Flags::MaskControl | Flags::MaskShift;
        assert_eq!(held.len(), 6);
        assert!(held[2..4].iter().all(|e| CGEvent::flags(Some(e)).contains(both)));
        assert!(CGEvent::flags(Some(&held[5])).is_empty());
    }

    #[test]
    fn wheel_follows_the_windows_sign_and_amount() {
        for (keys, vertical, horizontal) in [
            ("{MOUSE_WHEEL 120}", 3, 0),
            ("{MOUSE_WHEEL -240}", -6, 0),
            ("{MOUSE_WHEEL -30}", -1, 0),
            ("{MOUSE_HWHEEL 120}", 0, -3),
            ("{MOUSE_HWHEEL -120}", 0, 3),
        ] {
            let events = events(keys);
            assert_eq!(events.len(), 1, "{keys}");
            assert_eq!(
                (field(&events[0], CGEventField::ScrollWheelEventDeltaAxis1), field(&events[0], CGEventField::ScrollWheelEventDeltaAxis2)),
                (vertical, horizontal),
                "{keys}"
            );
        }
        let shifted = events("+{MOUSE_WHEEL 120}");
        assert_eq!(shifted.len(), 3);
        assert!(CGEvent::flags(Some(&shifted[1])).contains(Flags::MaskShift));
    }

    /// 任何位置都允许做手势、不执行动作的宿主。
    struct GestureHost;
    impl mousetroke_engine::Host for GestureHost {
        fn target_at(&self, _: i32, _: i32) -> Target {
            Target { wid: 1, pid: 1, exe: None, is_desktop: false, class: String::new(), keep_focus: false }
        }
        fn ignore_target(&self, _: &Target) -> bool { false }
        fn window_title(&self, _: usize) -> String { String::new() }
        fn fullscreen_target(&self) -> Option<Target> { None }
        fn replay(&self, _: MouseButton, _: bool) {}
        fn execute(&self, _: Action, _: Option<Target>, _: Vars, _: (i32, i32)) {}
        fn release_then_execute(&self, _: Option<Action>, _: Option<Target>, _: Vars, _: (i32, i32), _: MouseButton) {}
        fn label_anchor(&self, x: i32, y: i32) -> (i32, i32) { (x, y) }
        fn panel_area(&self, _: i32, _: i32) -> mousetroke_core::panel::Area { unreachable!() }
        fn show_panel(&self, _: &mousetroke_core::panel::Panel) {}
        fn hide_panel(&self) {}
        fn new_canvas(&self, _: &str, _: f64) -> Option<Box<dyn mousetroke_engine::Canvas>> {
            Some(Box::new(crate::canvas::tests::Probe::default()))
        }
        fn shape_sample(&self, _: Vec<i32>) {}
        fn cursor_pos(&self) -> (i32, i32) { (0, 0) }
        fn system_langs(&self) -> Vec<String> { Vec::new() }
        fn refresh_texts(&self) {}
    }

    /// 走真正的 tap 回调：自己发的点击不进手势引擎，滚轮不被反转。
    #[test]
    fn own_clicks_and_scrolls_skip_gestures_and_wheel_reversal() {
        use crate::events::tap_result;
        let config = mousetroke_core::schema::Config::builtin_for(mousetroke_core::caps::Platform::Macos);
        mousetroke_engine::install(mousetroke_engine::Engine::new(config, None, Box::new(GestureHost)).unwrap());
        crate::events::set_reverse_wheel(true);
        let lines = |event: &CGEvent| field(event, CGEventField::ScrollWheelEventDeltaAxis1);
        for event in events("{MOUSE_RIGHT}{MOUSE_MIDDLE}{MOUSE_X1}{MOUSE_X2}{MOUSE_LEFT 2}") {
            assert!(tap_result(&event), "自己发的点击照常交给程序");
        }
        // 反转还会放过来源进程号大于 0 的事件；清零后只剩标记起作用
        let set = |event: &CGEvent, field, value| CGEvent::set_integer_value_field(Some(event), field, value);
        let wheel = &events("{MOUSE_WHEEL 120}")[0];
        set(wheel, CGEventField::EventSourceUnixProcessID, 0);
        assert!(tap_result(wheel));
        assert_eq!(lines(wheel), 3);

        // 没有标记的同样事件照常处理
        let wheel = CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Line, 2, 3, 0, 0).unwrap();
        set(&wheel, CGEventField::EventSourceUnixProcessID, 0);
        tap_result(&wheel);
        assert_eq!(lines(&wheel), -3);
        let right = crate::host::mouse_event(Kind::RightMouseDown, 1, CGPoint::new(500.0, 500.0), 0).unwrap();
        assert!(!tap_result(&right), "用户的右键按下由手势接管");
        // 桌面补点靠这两项判断用户有没有松手、有没有接管：被手势吞掉的按键也要算
        assert!(crate::events::button_held());
        assert_eq!(crate::events::presses(), 1, "自己发的点击不算");
        let up = crate::host::mouse_event(Kind::RightMouseUp, 1, CGPoint::new(500.0, 500.0), 0).unwrap();
        tap_result(&up);
        assert!(!crate::events::button_held());
        crate::events::set_reverse_wheel(false);
        drop(mousetroke_engine::uninstall());
    }

    /// 主线程丢弃桌面按键后，手里还有凭据的工作线程要看得到。
    #[test]
    fn dropped_desktop_keys_void_the_ticket() {
        initialize(true);
        crate::events::tests::PRESSED.set(Some(1));
        crate::desktop::tests::RESULT.set(Some(Err("no focus")));
        FRONT.set(Some(u32::MAX));
        let vars = Vars::from([("MS_MOUSE_X".into(), "10".into()), ("MS_MOUSE_Y".into(), "20".into())]);
        let ticket = Ticket::new(u32::MAX, &vars);
        enqueue_to_desktop(Action::KeySequence { keys: "{ENTER}".into(), mode: SendMode::DownUp, secured: false }, ticket.clone());
        assert!(ticket.valid());
        while busy() {
            tick();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!ticket.valid());
    }

    #[test]
    fn delays_and_large_repeats_yield_to_the_run_loop() {
        let mut executor = Executor {
            dry_run: true,
            ..Executor::default()
        };
        let now = Instant::now();
        executor.queue.push_back(Queued::Action(Action::KeySequence {
            keys: format!("{{SLEEP 100}}{{MOUSE_LEFT {}}}", u32::MAX),
            mode: SendMode::DownUp,
            secured: false,
        }, None));
        executor.tick(now);
        assert_eq!(
            executor.active.as_ref().unwrap().resume,
            now + Duration::from_millis(100)
        );
        assert!(executor.active.as_ref().unwrap().repeat.is_none());
        executor.tick(now + Duration::from_millis(100));
        let remaining = executor
            .active
            .as_ref()
            .unwrap()
            .repeat
            .as_ref()
            .unwrap()
            .remaining;
        assert_eq!(remaining, u32::MAX - (TICK_BUDGET as u32 - 1));
    }
}
