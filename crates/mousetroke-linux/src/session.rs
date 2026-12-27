//! 一次按住的过程：守护报告按下 → 向 KWin 问光标和窗口 → 交给引擎裁决 → 松开后取最后位置再交给引擎。
//!
//! 每次询问带一个序号，KWin 的答复必须与当前序号相同才算数：取消之后才到的答复因此自然作废。
use std::collections::VecDeque;
use std::time::{Duration, Instant};

use mousetroke_core::schema::MouseButton;
use mousetroke_engine::{InputEvent, Verdict};

/// 松开后等这么久再取最后位置：移动经虚拟鼠标到达 KWin，询问经 D-Bus，后者可能先到。
pub const SETTLE: Duration = Duration::from_millis(5);
/// 引擎在移动事件里判断“按住不动”，到时补一次移动。
const HOLD_SLACK: Duration = Duration::from_millis(5);

/// 会话要做的事，由主循环实现。
pub trait Port {
    fn begin(&mut self, number: u32);
    fn end(&mut self, number: u32);
    fn verdict(&mut self, seq: u32, swallow: bool);
    fn engine(&mut self, event: InputEvent) -> Verdict;
    /// 取消引擎里进行中的手势。
    fn cancel(&mut self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Guarded {
    Down { seq: u32, button: MouseButton },
    Up(MouseButton),
    /// 120 = 一格，正 = 向上/向右。
    Wheel { seq: u32, horizontal: bool, delta: i32 },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Idle,
    /// 等 KWin 答复起点。
    Asking { seq: u32, button: MouseButton },
    Tracking,
    /// 最后一个键已松开，到时询问终点。
    Settling { button: MouseButton, at: Instant },
    /// 等 KWin 答复终点。
    Ending { button: MouseButton },
    /// 这次按住已交还系统，等所有键松开。
    Passing,
}

pub struct Session {
    phase: Phase,
    number: u32,
    /// 等 KWin 答复期间到达的事件，保持先后顺序。
    queue: VecDeque<Guarded>,
    held: Vec<MouseButton>,
    at: (i32, i32),
    wheel: i32,
    /// 按着左键时，当前这一格滚轮的裁决。
    wheel_swallowed: bool,
    hold_check: Option<Instant>,
}

impl Default for Session {
    fn default() -> Self {
        Self { phase: Phase::Idle, number: 0, queue: VecDeque::new(), held: Vec::new(), at: (0, 0), wheel: 0, wheel_swallowed: false, hold_check: None }
    }
}

impl Session {
    pub fn idle(&self) -> bool {
        self.phase == Phase::Idle
    }

    /// 最近的光标位置。
    pub fn cursor(&self) -> (i32, i32) {
        self.at
    }

    pub fn deadline(&self) -> Option<Instant> {
        match self.phase {
            Phase::Settling { at, .. } => Some(at),
            Phase::Tracking => self.hold_check,
            _ => None,
        }
    }

    pub fn guarded(&mut self, event: Guarded, now: Instant, port: &mut impl Port) {
        self.queue.push_back(event);
        self.drain(now, port);
    }

    /// 起点答复。`hold` 是引擎的“按住不动”时长。
    pub fn begun(&mut self, number: u32, at: (i32, i32), hold: Duration, now: Instant, port: &mut impl Port) {
        let Phase::Asking { seq, button } = self.phase else { return };
        if number != self.number {
            return;
        }
        self.at = at;
        self.phase = Phase::Tracking;
        self.hold_check = Some(now + hold + HOLD_SLACK);
        let swallow = port.engine(InputEvent::MouseDown { btn: button, x: at.0, y: at.1 }) == Verdict::Swallow;
        if button != MouseButton::Left {
            port.verdict(seq, swallow);
            if !swallow {
                self.pass(port);
            }
        }
        self.drain(now, port);
    }

    pub fn moved(&mut self, at: (i32, i32), port: &mut impl Port) {
        if self.phase == Phase::Tracking {
            self.at = at;
            port.engine(InputEvent::MouseMove { x: at.0, y: at.1 });
        }
    }

    pub fn ended(&mut self, number: u32, at: (i32, i32), now: Instant, port: &mut impl Port) {
        let Phase::Ending { button } = self.phase else { return };
        if number != self.number {
            return;
        }
        self.at = at;
        self.phase = Phase::Idle;
        port.engine(InputEvent::MouseMove { x: at.0, y: at.1 });
        port.engine(InputEvent::MouseUp { btn: button, x: at.0, y: at.1 });
        self.drain(now, port);
    }

    pub fn tick(&mut self, now: Instant, port: &mut impl Port) {
        match self.phase {
            Phase::Settling { button, at } if now >= at => {
                self.phase = Phase::Ending { button };
                port.end(self.number);
            }
            Phase::Tracking if self.hold_check.is_some_and(|t| now >= t) => {
                self.hold_check = None;
                port.engine(InputEvent::MouseMove { x: self.at.0, y: self.at.1 });
            }
            _ => {}
        }
    }

    /// 引擎把这次按住交还系统（按住不动超时）：不再需要光标。
    pub fn handed_back(&mut self, port: &mut impl Port) {
        if self.phase == Phase::Tracking {
            self.pass(port);
        }
    }

    /// 守护已放行或重启、KWin 退出：丢弃进行中的一切。
    pub fn reset(&mut self, port: &mut impl Port) {
        if !matches!(self.phase, Phase::Idle | Phase::Passing | Phase::Ending { .. }) {
            port.end(self.number);
        }
        self.phase = Phase::Idle;
        self.queue.clear();
        port.cancel();
        // 引擎还记着按住左键时吞下的其他键，替它们补上抬起
        for button in std::mem::take(&mut self.held) {
            if button != MouseButton::Left {
                port.engine(InputEvent::MouseUp { btn: button, x: self.at.0, y: self.at.1 });
            }
        }
    }

    fn pass(&mut self, port: &mut impl Port) {
        port.end(self.number);
        self.phase = if self.held.is_empty() { Phase::Idle } else { Phase::Passing };
    }

    fn ask(&mut self, seq: u32, button: MouseButton, port: &mut impl Port) {
        if button == MouseButton::Left {
            port.verdict(seq, false); // 引擎从不拦左键，点击和拖选不用等
        }
        self.number = self.number.wrapping_add(1);
        self.wheel = 0;
        self.phase = Phase::Asking { seq, button };
        port.begin(self.number);
    }

    fn drain(&mut self, now: Instant, port: &mut impl Port) {
        while matches!(self.phase, Phase::Idle | Phase::Tracking | Phase::Passing) {
            let Some(event) = self.queue.pop_front() else { return };
            match event {
                Guarded::Down { seq, button } => {
                    self.held.retain(|b| *b != button);
                    // 只按着左键时再按别的键，可能开始新的手势：光标早已离开原处，重新询问
                    let fresh = self.held.iter().all(|b| *b == MouseButton::Left) && button != MouseButton::Left;
                    self.held.push(button);
                    match self.phase {
                        Phase::Passing => port.verdict(seq, false),
                        Phase::Tracking if !fresh => {
                            let verdict = port.engine(InputEvent::MouseDown { btn: button, x: self.at.0, y: self.at.1 });
                            port.verdict(seq, verdict == Verdict::Swallow);
                        }
                        _ => self.ask(seq, button, port),
                    }
                }
                Guarded::Up(button) => {
                    // 取消之前按下的键，抬起已与引擎无关
                    let Some(index) = self.held.iter().position(|b| *b == button) else { continue };
                    self.held.remove(index);
                    match self.phase {
                        Phase::Tracking if self.held.is_empty() => self.phase = Phase::Settling { button, at: now + SETTLE },
                        phase => {
                            port.engine(InputEvent::MouseUp { btn: button, x: self.at.0, y: self.at.1 });
                            if phase == Phase::Passing && self.held.is_empty() {
                                self.phase = Phase::Idle;
                            }
                        }
                    }
                }
                Guarded::Wheel { seq, horizontal, delta } => {
                    let mut swallow = self.phase == Phase::Tracking && !horizontal;
                    if self.phase == Phase::Tracking && !horizontal {
                        // 高精度滚轮一格分多次到达，攒够一格再交给引擎；引擎以向下为正。
                        // 按着左键时没命中的滚轮要交给程序，所以每格开头就问，整格同一结果，不会既滚动又执行
                        if self.held.first() == Some(&MouseButton::Left) {
                            let notch = delta.signum();
                            let from = if self.wheel.signum() == notch { self.wheel.abs() } else { 0 };
                            let to = from + delta.abs();
                            let begun = |amount: i32| (amount + 119) / 120; // 已开头的格数
                            for _ in begun(from)..begun(to) {
                                self.wheel_swallowed = port.engine(InputEvent::Wheel(-notch)) == Verdict::Swallow;
                            }
                            self.wheel = notch * (to % 120);
                            port.verdict(seq, self.wheel_swallowed);
                            continue;
                        }
                        self.wheel += delta;
                        while self.wheel.abs() >= 120 {
                            let notch = self.wheel.signum();
                            self.wheel -= notch * 120;
                            swallow = port.engine(InputEvent::Wheel(-notch)) == Verdict::Swallow;
                        }
                    }
                    port.verdict(seq, swallow);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use MouseButton::{Left, Right};

    #[derive(Default)]
    struct Fake {
        log: Vec<String>,
        pass: bool,
    }
    impl Port for Fake {
        fn begin(&mut self, n: u32) { self.log.push(format!("begin {n}")); }
        fn end(&mut self, n: u32) { self.log.push(format!("end {n}")); }
        fn verdict(&mut self, seq: u32, swallow: bool) { self.log.push(format!("verdict {seq} {swallow}")); }
        fn engine(&mut self, event: InputEvent) -> Verdict {
            self.log.push(match event {
                InputEvent::MouseDown { btn, x, y } => format!("down {btn:?} {x},{y}"),
                InputEvent::MouseUp { btn, .. } => format!("up {btn:?}"),
                InputEvent::MouseMove { x, y } => format!("move {x},{y}"),
                InputEvent::Wheel(d) => format!("wheel {d}"),
                _ => unreachable!(),
            });
            if self.pass { Verdict::Pass } else { Verdict::Swallow }
        }
        fn cancel(&mut self) { self.log.push("cancel".into()); }
    }
    impl Fake {
        fn take(&mut self) -> String { std::mem::take(&mut self.log).join("; ") }
    }

    const HOLD: Duration = Duration::from_millis(500);
    fn down(seq: u32, button: MouseButton) -> Guarded { Guarded::Down { seq, button } }

    #[test]
    fn stroke_ends_at_the_position_read_after_release() {
        let (mut s, mut p, t) = (Session::default(), Fake::default(), Instant::now());
        s.guarded(down(7, Right), t, &mut p);
        s.begun(1, (10, 10), HOLD, t, &mut p);
        s.moved((40, 10), &mut p);
        s.guarded(Guarded::Up(Right), t, &mut p);
        assert_eq!(p.take(), "begin 1; down Right 10,10; verdict 7 true; move 40,10");
        s.tick(s.deadline().unwrap(), &mut p);
        s.ended(1, (90, 10), t, &mut p);
        assert_eq!(p.take(), "end 1; move 90,10; up Right");
        assert!(s.idle());
    }

    /// 守护超时放行后 KWin 的答复才到：不能开始手势，也不能算到下一次按下头上。
    #[test]
    fn late_replies_after_a_reset_are_dropped() {
        let (mut s, mut p, t) = (Session::default(), Fake::default(), Instant::now());
        s.guarded(down(1, Right), t, &mut p);
        s.reset(&mut p);
        assert_eq!(p.take(), "begin 1; end 1; cancel; up Right");
        s.begun(1, (5, 5), HOLD, t, &mut p);
        s.moved((6, 6), &mut p);
        s.ended(1, (6, 6), t, &mut p);
        assert_eq!(p.take(), "");
        // 新的按下已在等答复，旧答复此时才到
        s.guarded(down(2, Right), t, &mut p);
        s.begun(1, (5, 5), HOLD, t, &mut p);
        assert_eq!(p.take(), "begin 2");
        s.begun(2, (50, 50), HOLD, t, &mut p);
        assert_eq!(p.take(), "down Right 50,50; verdict 2 true");
    }

    #[test]
    fn click_faster_than_the_reply_keeps_its_order() {
        let (mut s, mut p, t) = (Session::default(), Fake::default(), Instant::now());
        s.guarded(down(1, Right), t, &mut p);
        s.guarded(Guarded::Up(Right), t, &mut p);
        s.guarded(down(2, Right), t, &mut p);
        s.begun(1, (5, 5), HOLD, t, &mut p);
        s.tick(s.deadline().unwrap(), &mut p);
        s.ended(1, (5, 5), t, &mut p);
        assert_eq!(p.take(), "begin 1; down Right 5,5; verdict 1 true; end 1; move 5,5; up Right; begin 2");
    }

    #[test]
    fn handed_back_press_passes_until_every_button_is_up() {
        let (mut s, mut p, t) = (Session::default(), Fake::default(), Instant::now());
        s.guarded(down(1, Right), t, &mut p);
        s.begun(1, (5, 5), HOLD, t, &mut p);
        p.take();
        s.tick(t + HOLD + HOLD_SLACK, &mut p);
        s.handed_back(&mut p);
        s.guarded(down(2, Left), t, &mut p);
        s.guarded(Guarded::Up(Right), t, &mut p);
        assert!(!s.idle());
        s.guarded(Guarded::Up(Left), t, &mut p);
        assert!(s.idle());
        assert_eq!(p.take(), "move 5,5; end 1; verdict 2 false; up Right; up Left");
    }

    #[test]
    fn left_press_never_waits_and_fine_wheel_steps_add_up() {
        let (mut s, mut p, t) = (Session::default(), Fake { pass: true, ..Default::default() }, Instant::now());
        s.guarded(down(1, Left), t, &mut p);
        assert_eq!(p.take(), "verdict 1 false; begin 1");
        s.begun(1, (5, 5), HOLD, t, &mut p);
        for seq in 2..=5 {
            s.guarded(Guarded::Wheel { seq, horizontal: false, delta: 30 }, t, &mut p);
        }
        assert_eq!(p.take(), "down Left 5,5; wheel -1; verdict 2 false; verdict 3 false; verdict 4 false; verdict 5 false");
        // 一次报两格要执行两次
        s.guarded(Guarded::Wheel { seq: 6, horizontal: false, delta: 240 }, t, &mut p);
        assert_eq!(p.take(), "wheel -1; wheel -1; verdict 6 false");
        // 按着左键再按右键：重新询问位置
        s.guarded(down(6, Right), t, &mut p);
        assert_eq!(p.take(), "begin 2");
        // 取消之后才到的抬起不能再交给引擎，否则会执行已经取消的“左键 + 右键”
        s.reset(&mut p);
        s.guarded(Guarded::Up(Left), t, &mut p);
        s.guarded(Guarded::Up(Right), t, &mut p);
        assert_eq!(p.take(), "end 2; cancel; up Right");
        // 右键按着时攒够一格才算
        s.guarded(down(7, Right), t, &mut p);
        p.pass = false;
        s.begun(3, (5, 5), HOLD, t, &mut p);
        p.take();
        for seq in 8..=9 {
            s.guarded(Guarded::Wheel { seq, horizontal: false, delta: 60 }, t, &mut p);
        }
        assert_eq!(p.take(), "verdict 8 true; wheel -1; verdict 9 true");
    }
}
