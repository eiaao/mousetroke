//! 事件路由（纯逻辑）：哪些事件直接转发、哪些等裁决，以及虚拟键的按下状态。
//!
//! 核心约束：虚拟键按着，则对应的物理键一定按着。物理键抬起时，虚拟键按着就转发抬起，否则丢弃；
//! 抬起因此不需要裁决，主进程的任何错误或延迟都不会留下按住的键。
use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::protocol::{Button, ExitReason, FromGuard, Inject};

/// 单次裁决的等待上限，超过就放行。
pub const VERDICT_TIMEOUT: Duration = Duration::from_millis(100);
/// 连续超时这么多次，认定主进程失去响应。
const MAX_TIMEOUTS: u32 = 3;
/// 同时按住左右键这么久 → 紧急释放。
pub const EMERGENCY_HOLD: Duration = Duration::from_secs(3);

/// 鼠标编号，热插拔期间不重复使用。
pub type MouseId = u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    pub kind: u16,
    pub code: u16,
    pub value: i32,
}

pub const EV_KEY: u16 = 1;
pub const EV_REL: u16 = 2;

/// 一帧硬件事件拆成的最小处理单位。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    /// 移动等无需裁决的事件。
    Pass(Vec<Event>),
    Wheel { events: Vec<Event>, horizontal: bool, delta: i32 },
    Key { code: u16, down: bool },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Out {
    /// 向该鼠标的虚拟设备写一帧。
    Emit(MouseId, Vec<Event>),
    Tell(FromGuard),
    Quit(ExitReason),
}

struct Held {
    mouse: MouseId,
    code: u16,
    /// 按下经过裁决：抬起时要告诉主进程。
    asked: bool,
}

struct Pending {
    seq: u32,
    /// 事件到达的时刻：排过队的也从到达算起，积压不会让抬起一再推迟。
    since: Instant,
    mouse: MouseId,
    item: Item,
}

#[derive(Default)]
pub struct Router {
    watch: u32,
    seq: u32,
    pending: Option<Pending>,
    /// 等裁决期间到达的后续事件，保持先后顺序。
    queue: VecDeque<(MouseId, Item, Instant)>,
    /// 物理按着的键。
    held: Vec<Held>,
    /// 虚拟设备上按着的键。
    pressed: Vec<(MouseId, u16)>,
    /// 吞下后还没补发过的按下。每次吞下最多补发一次；超时放行的不能再补发，否则会变成两次单击。
    swallowed: Vec<(MouseId, u16)>,
    timeouts: u32,
    both_since: Option<Instant>,
    out: Vec<Out>,
}

fn key(code: u16, down: bool) -> Vec<Event> {
    vec![Event { kind: EV_KEY, code, value: down as i32 }]
}

impl Router {
    pub fn buttons_held(&self) -> bool {
        !self.held.is_empty()
    }

    pub fn take(&mut self) -> Vec<Out> {
        std::mem::take(&mut self.out)
    }

    pub fn set_watch(&mut self, mask: u32) {
        self.watch = mask;
    }

    /// 下一个需要唤醒的时刻；没有手势、没按键时为 None，守护完全休眠。
    pub fn deadline(&self) -> Option<Instant> {
        let verdict = self.pending.as_ref().map(|p| p.since + VERDICT_TIMEOUT);
        let emergency = self.both_since.map(|t| t + EMERGENCY_HOLD);
        verdict.into_iter().chain(emergency).min()
    }

    pub fn input(&mut self, mouse: MouseId, item: Item, now: Instant) {
        if self.pending.is_some() {
            self.queue.push_back((mouse, item, now));
        } else {
            self.handle(mouse, item, now, true);
        }
    }

    pub fn verdict(&mut self, seq: u32, swallow: bool, now: Instant) {
        if self.pending.as_ref().is_none_or(|p| p.seq != seq) {
            return; // 已超时放行，或设备已拔出
        }
        self.timeouts = 0;
        let pending = self.pending.take().unwrap();
        if !swallow {
            self.release_to(pending.mouse, pending.item);
        } else if let Item::Key { code, .. } = pending.item {
            self.forget_replay(code);
            self.swallowed.push((pending.mouse, code));
        }
        self.drain(now);
    }

    pub fn inject(&mut self, button: Button, how: Inject) {
        let code = button.0;
        if how == Inject::Up {
            if let Some((mouse, _)) = self.pressed.iter().find(|p| p.1 == code).copied() {
                self.lift(mouse, code);
            }
            return;
        }
        let Some(index) = self.swallowed.iter().position(|s| s.1 == code) else { return };
        let (mouse, _) = self.swallowed.remove(index);
        self.press(mouse, code);
        // 同一个键的下一次按下正在等裁决：补发的是上一次，它的物理键早已抬起
        let next = self.pending.as_ref().is_some_and(|p| p.mouse == mouse && p.item == Item::Key { code, down: true });
        if how == Inject::Click || next || !self.held.iter().any(|h| h.mouse == mouse && h.code == code) {
            self.lift(mouse, code);
        }
    }

    pub fn tick(&mut self, now: Instant) {
        if self.both_since.is_some_and(|t| now >= t + EMERGENCY_HOLD) {
            self.out.push(Out::Quit(ExitReason::Emergency));
            return;
        }
        if self.pending.as_ref().is_some_and(|p| now >= p.since + VERDICT_TIMEOUT) {
            let pending = self.pending.take().unwrap();
            self.timeouts += 1;
            self.release_to(pending.mouse, pending.item);
            self.out.push(Out::Tell(FromGuard::Reset));
            if self.timeouts >= MAX_TIMEOUTS {
                // 不再等裁决，把已经收到的事件按顺序放行后退出
                while let Some((mouse, item, _)) = self.queue.pop_front() {
                    self.handle(mouse, item, now, false);
                }
                self.out.push(Out::Quit(ExitReason::Unresponsive));
                return;
            }
            self.drain(now);
        }
    }

    /// 停止转发这个鼠标（拔出、停止独占）：松开它的虚拟键，丢弃未处理的事件。
    pub fn remove(&mut self, mouse: MouseId, now: Instant) {
        for (_, code) in self.pressed.iter().filter(|p| p.0 == mouse).copied().collect::<Vec<_>>() {
            self.lift(mouse, code);
        }
        let asked = self.held.iter().any(|h| h.mouse == mouse && h.asked);
        self.held.retain(|h| h.mouse != mouse);
        self.queue.retain(|q| q.0 != mouse);
        self.swallowed.retain(|s| s.0 != mouse);
        self.track_emergency(now);
        if asked {
            self.out.push(Out::Tell(FromGuard::Reset));
        }
        if self.pending.as_ref().is_some_and(|p| p.mouse == mouse) {
            self.pending = None;
            self.drain(now);
        }
    }

    fn drain(&mut self, now: Instant) {
        while self.pending.is_none() {
            let Some((mouse, item, arrived)) = self.queue.pop_front() else { return };
            // 排队时已经超过时限的直接放行；这属于同一次卡顿，不另计超时
            self.handle(mouse, item, arrived, now < arrived + VERDICT_TIMEOUT);
        }
    }

    /// `ask` 为 false 时不裁决，一律放行。
    fn handle(&mut self, mouse: MouseId, item: Item, now: Instant, ask: bool) {
        let engaged = ask && self.held.iter().any(|h| h.asked);
        match item {
            Item::Pass(events) => self.out.push(Out::Emit(mouse, events)),
            Item::Wheel { horizontal, delta, .. } if engaged => {
                let seq = self.ask(mouse, item, now);
                self.out.push(Out::Tell(FromGuard::Wheel { seq, horizontal, delta }));
            }
            Item::Wheel { events, .. } => self.out.push(Out::Emit(mouse, events)),
            Item::Key { code, down: true } => {
                let button = Button(code);
                let ask = ask && button.bit() != 0 && (engaged || self.watch & button.bit() != 0);
                self.held.retain(|h| (h.mouse, h.code) != (mouse, code));
                self.held.push(Held { mouse, code, asked: ask });
                self.track_emergency(now);
                if ask {
                    let seq = self.ask(mouse, item, now);
                    self.out.push(Out::Tell(FromGuard::Down { seq, button }));
                } else {
                    self.press(mouse, code);
                }
            }
            Item::Key { code, down: false } => {
                let asked = self.held.iter().any(|h| h.mouse == mouse && h.code == code && h.asked);
                self.held.retain(|h| (h.mouse, h.code) != (mouse, code));
                self.track_emergency(now);
                if self.pressed.contains(&(mouse, code)) {
                    self.lift(mouse, code);
                }
                if asked {
                    self.out.push(Out::Tell(FromGuard::Up(Button(code))));
                }
            }
        }
    }

    fn ask(&mut self, mouse: MouseId, item: Item, now: Instant) -> u32 {
        self.seq = self.seq.wrapping_add(1);
        self.pending = Some(Pending { seq: self.seq, since: now, mouse, item });
        self.seq
    }

    /// 放行一个等过裁决的事件。
    fn release_to(&mut self, mouse: MouseId, item: Item) {
        match item {
            Item::Key { code, .. } => self.press(mouse, code),
            Item::Wheel { events, .. } | Item::Pass(events) => self.out.push(Out::Emit(mouse, events)),
        }
    }

    /// 新的按下有了结果，上一次的补发机会才作废：快速连点时，上一次的补发会晚于这次按下到达。
    /// 不论是哪个鼠标：引擎不分鼠标，此后补发说的总是最近这一次。
    fn forget_replay(&mut self, code: u16) {
        self.swallowed.retain(|s| s.1 != code);
    }

    fn press(&mut self, mouse: MouseId, code: u16) {
        self.forget_replay(code);
        if !self.pressed.contains(&(mouse, code)) {
            self.pressed.push((mouse, code));
            self.out.push(Out::Emit(mouse, key(code, true)));
        }
    }

    fn lift(&mut self, mouse: MouseId, code: u16) {
        self.pressed.retain(|p| *p != (mouse, code));
        self.out.push(Out::Emit(mouse, key(code, false)));
    }

    fn track_emergency(&mut self, now: Instant) {
        let down = |b: Button| self.held.iter().any(|h| h.code == b.0);
        if down(Button::LEFT) && down(Button::RIGHT) {
            self.both_since.get_or_insert(now);
        } else {
            self.both_since = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const L: u16 = Button::LEFT.0;
    const R: u16 = Button::RIGHT.0;

    struct Rig {
        router: Router,
        now: Instant,
    }

    impl Rig {
        /// 右键是触发键。
        fn new() -> Self {
            let mut router = Router::default();
            router.set_watch(Button::RIGHT.bit());
            Self { router, now: Instant::now() }
        }
        fn key(&mut self, code: u16, down: bool) -> Vec<Out> {
            self.router.input(1, Item::Key { code, down }, self.now);
            self.router.take()
        }
        fn answer(&mut self, seq: u32, swallow: bool) -> Vec<Out> {
            self.router.verdict(seq, swallow, self.now);
            self.router.take()
        }
        fn inject(&mut self, code: u16, how: Inject) -> Vec<Out> {
            self.router.inject(Button(code), how);
            self.router.take()
        }
        fn wait(&mut self, time: Duration) -> Vec<Out> {
            self.now += time;
            self.router.tick(self.now);
            self.router.take()
        }
    }

    fn emit(code: u16, down: bool) -> Out {
        Out::Emit(1, key(code, down))
    }
    fn ask(seq: u32, code: u16) -> Out {
        Out::Tell(FromGuard::Down { seq, button: Button(code) })
    }
    fn up(code: u16) -> Out {
        Out::Tell(FromGuard::Up(Button(code)))
    }
    fn motion(x: i32) -> Item {
        Item::Pass(vec![Event { kind: EV_REL, code: 0, value: x }])
    }

    #[test]
    fn unwatched_button_passes_without_asking() {
        let mut rig = Rig::new();
        assert_eq!(rig.key(L, true), [emit(L, true)]);
        assert_eq!(rig.key(L, false), [emit(L, false)]);
        assert_eq!(rig.router.deadline(), None);
    }

    #[test]
    fn replay_belongs_to_the_latest_mouse() {
        let mut rig = Rig::new();
        rig.key(R, true);
        rig.answer(1, true);
        rig.key(R, false);
        rig.router.input(2, Item::Key { code: R, down: true }, rig.now);
        rig.router.take();
        rig.answer(2, true);
        assert_eq!(rig.inject(R, Inject::Down), [Out::Emit(2, key(R, true))]);
    }

    #[test]
    fn swallowed_press_swallows_release_and_click_can_be_replayed() {
        let mut rig = Rig::new();
        assert_eq!(rig.key(R, true), [ask(1, R)]);
        assert_eq!(rig.answer(1, true), []);
        // 手势进行中，其他键也要裁决
        assert_eq!(rig.key(L, true), [ask(2, L)]);
        assert_eq!(rig.answer(2, false), [emit(L, true)]);
        assert_eq!(rig.key(L, false), [emit(L, false), up(L)]);
        assert_eq!(rig.key(R, false), [up(R)]);
        assert_eq!(rig.inject(R, Inject::Click), [emit(R, true), emit(R, false)]);
    }

    #[test]
    fn events_after_a_pending_press_keep_their_order() {
        let mut rig = Rig::new();
        rig.key(R, true);
        rig.router.input(1, motion(5), rig.now);
        rig.router.input(1, Item::Key { code: R, down: false }, rig.now);
        assert_eq!(rig.router.take(), []);
        assert_eq!(rig.answer(1, false), [emit(R, true), Out::Emit(1, vec![Event { kind: EV_REL, code: 0, value: 5 }]), emit(R, false), up(R)]);
    }

    #[test]
    fn replayed_drag_is_released_with_the_physical_button() {
        let mut rig = Rig::new();
        rig.key(R, true);
        rig.answer(1, true);
        assert_eq!(rig.inject(R, Inject::Down), [emit(R, true)]);
        assert_eq!(rig.key(R, false), [emit(R, false), up(R)]);
    }

    /// 补发按下的命令晚于物理抬起：不能留下按住的键。
    #[test]
    fn late_replayed_press_becomes_a_click() {
        let mut rig = Rig::new();
        rig.key(R, true);
        rig.answer(1, true);
        rig.key(R, false);
        assert_eq!(rig.inject(R, Inject::Down), [emit(R, true), emit(R, false)]);
    }

    /// 快速连点：上一次的补发命令晚于下一次按下到达，两次单击都不能丢。
    #[test]
    fn late_replay_is_kept_while_the_next_press_waits() {
        for how in [Inject::Click, Inject::Down] {
            let mut rig = Rig::new();
            rig.key(R, true);
            rig.answer(1, true);
            rig.key(R, false);
            assert_eq!(rig.key(R, true), [ask(2, R)]);
            assert_eq!(rig.inject(R, how), [emit(R, true), emit(R, false)]);
            assert_eq!(rig.answer(2, true), []);
            rig.key(R, false);
            assert_eq!(rig.inject(R, Inject::Click), [emit(R, true), emit(R, false)]);
        }
    }

    /// 引擎提前松开左键（“按住左键 + 键”），之后的物理抬起不能再发一次。
    #[test]
    fn early_release_is_not_repeated() {
        let mut rig = Rig::new();
        rig.key(L, true);
        assert_eq!(rig.inject(L, Inject::Up), [emit(L, false)]);
        assert_eq!(rig.key(L, false), []);
    }

    #[test]
    fn verdict_timeout_passes_the_press_and_ignores_the_late_answer() {
        let mut rig = Rig::new();
        rig.key(R, true);
        assert_eq!(rig.wait(VERDICT_TIMEOUT), [emit(R, true), Out::Tell(FromGuard::Reset)]);
        assert_eq!(rig.answer(1, true), []);
        assert_eq!(rig.key(R, false), [emit(R, false), up(R)]);
    }

    #[test]
    fn three_timeouts_in_a_row_quit_but_an_answer_resets_the_count() {
        let mut rig = Rig::new();
        let mut quit = Vec::new();
        for answered in [false, false, true, false, false, false] {
            rig.key(R, true);
            if answered {
                rig.answer(rig.router.seq, false);
            }
            quit.push(rig.wait(VERDICT_TIMEOUT).contains(&Out::Quit(ExitReason::Unresponsive)));
            rig.key(R, false);
        }
        assert_eq!(quit, [false, false, false, false, false, true]);
    }

    /// 卡顿恢复后，引擎对已放行的单击再补发一次：不能变成双击。
    #[test]
    fn a_click_passed_by_timeout_is_not_replayed() {
        let mut rig = Rig::new();
        rig.key(R, true);
        rig.key(R, false);
        assert_eq!(rig.wait(VERDICT_TIMEOUT), [emit(R, true), Out::Tell(FromGuard::Reset), emit(R, false), up(R)]);
        assert_eq!(rig.inject(R, Inject::Click), []);
    }

    /// 一次卡顿期间积压多个事件：一起放行，只算一次超时，抬起不再逐个等待。
    #[test]
    fn a_backlog_is_released_at_once_and_counts_as_one_timeout() {
        let mut rig = Rig::new();
        for down in [true, false, true, false, true, false, true, false] {
            rig.key(R, down);
        }
        let out = rig.wait(VERDICT_TIMEOUT);
        assert_eq!(out.iter().filter(|o| **o == emit(R, false)).count(), 4);
        assert!(!out.contains(&Out::Quit(ExitReason::Unresponsive)) && rig.router.deadline().is_none());
    }

    #[test]
    fn unplugging_releases_keys_and_unblocks_other_mice() {
        let mut rig = Rig::new();
        rig.key(L, true);
        rig.key(R, true);
        rig.router.input(2, motion(3), rig.now);
        rig.router.remove(1, rig.now);
        assert_eq!(rig.router.take(), [emit(L, false), Out::Tell(FromGuard::Reset), Out::Emit(2, vec![Event { kind: EV_REL, code: 0, value: 3 }])]);
        assert_eq!(rig.inject(R, Inject::Click), []);
    }

    #[test]
    fn wheel_is_asked_only_while_a_trigger_is_held() {
        let mut rig = Rig::new();
        let events = vec![Event { kind: EV_REL, code: 8, value: 1 }];
        let wheel = Item::Wheel { events: events.clone(), horizontal: false, delta: 120 };
        rig.router.input(1, wheel.clone(), rig.now);
        assert_eq!(rig.router.take(), [Out::Emit(1, events)]);
        rig.key(R, true);
        rig.answer(1, true);
        rig.router.input(1, wheel, rig.now);
        assert_eq!(rig.router.take(), [Out::Tell(FromGuard::Wheel { seq: 2, horizontal: false, delta: 120 })]);
        assert_eq!(rig.answer(2, true), []);
    }

    #[test]
    fn holding_left_and_right_for_three_seconds_is_an_emergency() {
        let mut rig = Rig::new();
        rig.key(L, true);
        rig.key(R, true);
        rig.answer(1, true);
        assert_eq!(rig.wait(EMERGENCY_HOLD - Duration::from_millis(1)), []);
        assert_eq!(rig.wait(Duration::from_millis(1)), [Out::Quit(ExitReason::Emergency)]);
        // 中途松开重新计时
        let mut rig = Rig::new();
        rig.key(L, true);
        rig.key(R, true);
        rig.answer(1, true);
        rig.wait(Duration::from_secs(2));
        rig.key(L, false);
        rig.key(L, true);
        assert!(!rig.wait(Duration::from_secs(2)).contains(&Out::Quit(ExitReason::Emergency)));
    }
}
