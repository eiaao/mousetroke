//! 桌面手势的按键要作用在起笔处。发第一个键之前确认桌面有焦点、起笔的图标已选中；不是这样就在起笔处补一次左击（见 README）。
//! 全程在工作线程，AX 查询和等待都不占主线程。
use crate::{ax, events, overlay::geometry::Rect, targeting};
use mousetroke_core::vars::Vars;
use objc2_core_foundation::{CFRetained, CGPoint};
use objc2_core_graphics::{
    CGEvent, CGEventFlags as Flags, CGEventSource, CGEventSourceStateID, CGEventTapLocation, CGEventType as Kind,
};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    time::{Duration, Instant},
};

/// 一次桌面手势的凭据，动作入队时记下。激活访达、补点、每组按键发出之前都核对它，对不上就整次作废。
#[derive(Clone)]
pub struct Ticket {
    pub finder: u32,
    start: (i32, i32),
    /// 当时用户一共按过多少次鼠标和键盘。
    presses: u32,
    void: Arc<AtomicBool>,
}

impl Ticket {
    /// `vars` 里有起笔点；动作的 `pos` 是收笔处。
    pub fn new(finder: u32, vars: &Vars) -> Self {
        let start = |name: &str| vars[name].parse().expect("mouse position variable");
        Self { finder, start: (start("MS_MOUSE_X"), start("MS_MOUSE_Y")), presses: events::presses(), void: Default::default() }
    }
    pub fn valid(&self) -> bool {
        !self.void.load(Ordering::Relaxed) && events::presses() == self.presses
    }
    /// 工作线程看到后不再补点。
    pub fn cancel(&self) {
        self.void.store(true, Ordering::Relaxed);
    }
}

struct Start {
    ticket: Ticket,
    screens: Vec<Rect>,
    deadline: Instant,
}

/// 在 `deadline` 前让按键能作用在起笔处；`Err` 时不能发键，内容只写日志。
pub fn focus(ticket: Ticket, deadline: Instant) -> mpsc::Receiver<Result<(), &'static str>> {
    let (tx, rx) = mpsc::sync_channel(1);
    #[cfg(test)]
    if let Some(result) = tests::RESULT.get() {
        tx.send(result).unwrap();
        return rx;
    }
    let start = Start { ticket, screens: targeting::screens(), deadline };
    std::thread::spawn(move || {
        let _ = tx.send(take(&start));
    });
    rx
}

trait Desk {
    type Spot;
    type Click;
    /// 作废或到了时限。
    fn over(&self) -> bool;
    /// 用户正按着鼠标键或修饰键。
    fn held(&self) -> bool;
    /// 离上一次左击太近，再点会变成双击、把图标打开。
    fn just_clicked(&self) -> bool;
    /// 起笔处现在是什么；不是桌面空白处或图标本体时为空。
    fn spot(&self) -> Option<Self::Spot>;
    /// 按键现在会作用在 `spot` 上；`only` 时图标还要是唯一选中的。暂时读不到时为空，再等一等。
    fn focused(&self, spot: &Self::Spot, only: bool) -> Option<bool>;
    /// 只创建事件。
    fn prepare(&self, spot: &Self::Spot) -> Option<Self::Click>;
    /// 访达在前台。
    fn front(&self) -> bool;
    fn click(&self, click: &Self::Click);
    fn restore(&self, click: &Self::Click);
}

fn take<D: Desk>(desk: &D) -> Result<(), &'static str> {
    const POLL: Duration = Duration::from_millis(5);
    // 刚画完时可能还没松手，弹出菜单也可能还没消失，等到时限为止
    let spot = loop {
        if desk.over() {
            return Err("interrupted, a key is still held, or the start point is not clearly on the desktop");
        }
        if !desk.held() {
            if let Some(spot) = desk.spot() {
                match desk.focused(&spot, false) {
                    Some(true) => return Ok(()),
                    Some(false) if !desk.just_clicked() => break spot,
                    _ => {}
                }
            }
        }
        std::thread::sleep(POLL);
    };
    let click = desk.prepare(&spot).ok_or("could not create the click")?;
    // 前面的查询都要时间，点之前最后核对一次
    if !desk.front() || desk.held() || desk.over() {
        return Err("interrupted before the click");
    }
    desk.click(&click);
    // 只点一次，不重试
    let focused = loop {
        if desk.over() {
            break false;
        }
        if desk.focused(&spot, true) == Some(true) {
            break true;
        }
        std::thread::sleep(POLL);
    };
    // 等访达处理完点击再归位
    desk.restore(&click);
    if focused { Ok(()) } else { Err("interrupted, or the desktop did not get focus") }
}

/// 按下、抬起、清标志三个事件，和鼠标原来的位置。
struct Click([CFRetained<CGEvent>; 3], CGPoint);

impl Desk for Start {
    type Spot = ax::DesktopSpot;
    type Click = Click;
    fn over(&self) -> bool {
        !self.ticket.valid() || Instant::now() >= self.deadline
    }
    fn held(&self) -> bool {
        let modifiers = Flags::MaskControl | Flags::MaskShift | Flags::MaskAlternate | Flags::MaskCommand;
        events::button_held() || CGEventSource::flags_state(CGEventSourceStateID::CombinedSessionState).intersects(modifiers)
    }
    fn just_clicked(&self) -> bool {
        // 实测刚满双击间隔时仍会被当成双击，多留 0.1 秒
        CGEventSource::seconds_since_last_event_type(CGEventSourceStateID::HIDSystemState, Kind::LeftMouseDown)
            <= objc2_app_kit::NSEvent::doubleClickInterval() + 0.1
    }
    fn spot(&self) -> Option<ax::DesktopSpot> {
        let (finder, (x, y)) = (self.ticket.finder, self.ticket.start);
        targeting::on_desktop(finder, x as f64, y as f64, &self.screens).then(|| ax::desktop_spot(finder, (x, y)))?
    }
    fn focused(&self, spot: &ax::DesktopSpot, only: bool) -> Option<bool> {
        ax::desktop_focused(self.ticket.finder, spot, only)
    }
    fn prepare(&self, spot: &ax::DesktopSpot) -> Option<Click> {
        Some(Click(click_events(self.ticket.start, spot.is_icon())?, crate::host::cursor_pos()?))
    }
    fn front(&self) -> bool {
        ax::frontmost(self.ticket.finder)
    }
    fn click(&self, click: &Click) {
        for event in &click.0 {
            CGEvent::post(CGEventTapLocation::HIDEventTap, Some(event));
        }
    }
    fn restore(&self, click: &Click) {
        // 用户已经自己移开就不拉回
        let (x, y) = self.ticket.start;
        if crate::host::cursor_pos() == Some(CGPoint::new(x as f64, y as f64)) {
            CGEvent::post(CGEventTapLocation::HIDEventTap, crate::host::mouse_event(Kind::MouseMoved, 0, click.1, events::INJECT_TAG).as_deref());
        }
    }
}

/// 按下、抬起、原地移动。空白处的按下和抬起都带 Shift 标志：少一个就会清空选择，或触发“点按墙纸以显示桌面”。
/// 系统按最后一个事件的标志记修饰键，所以紧跟一个不带标志的移动，否则它会一直以为 Shift 按着。
/// 三个一起发出，之后成功、超时或被用户打断都不会残留。
fn click_events((x, y): (i32, i32), icon: bool) -> Option<[CFRetained<CGEvent>; 3]> {
    let event = |kind, flags| {
        let event = crate::host::mouse_event(kind, 0, CGPoint::new(x as f64, y as f64), events::INJECT_TAG)?;
        CGEvent::set_flags(Some(&event), flags);
        Some(event)
    };
    let flags = if icon { Flags::empty() } else { Flags::MaskShift };
    Some([event(Kind::LeftMouseDown, flags)?, event(Kind::LeftMouseUp, flags)?, event(Kind::MouseMoved, Flags::empty())?])
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::cell::Cell;
    thread_local! {
        /// 测试里不碰真实桌面，`focus` 直接给出这个结果（派发按键的测试都要设）。
        pub static RESULT: Cell<Option<Result<(), &'static str>>> = const { Cell::new(None) };
    }

    /// 假桌面：各步从脚本里取值，记下点了几次。
    struct Fake {
        /// 按键现在会作用在起笔处。
        focused: Cell<bool>,
        /// 前几次读不到。
        unknown: Cell<u32>,
        /// 点击后能不能拿到焦点。
        works: bool,
        spot: bool,
        /// 还要按着多少次查询；离上一次左击太近还有多少次。
        held: Cell<u32>,
        just_clicked: Cell<u32>,
        over: Cell<bool>,
        /// 查完起笔处、还没点时作废；访达离开前台；点完作废。
        void_before_click: bool,
        front: bool,
        void_on_click: bool,
        clicks: Cell<u32>,
        /// 鼠标归位时桌面有没有焦点。
        restored: Cell<Option<bool>>,
        until: Cell<u32>,
    }
    const READY: Fake = Fake {
        focused: Cell::new(false), unknown: Cell::new(0), works: true, spot: true, held: Cell::new(0), just_clicked: Cell::new(0), over: Cell::new(false),
        void_before_click: false, front: true, void_on_click: false, clicks: Cell::new(0), restored: Cell::new(None), until: Cell::new(20),
    };
    fn count_down(left: &Cell<u32>) -> bool {
        let now = left.get();
        left.set(now.saturating_sub(1));
        now > 0
    }
    impl Desk for Fake {
        type Spot = ();
        type Click = ();
        fn over(&self) -> bool { self.over.get() || !count_down(&self.until) }
        fn held(&self) -> bool { count_down(&self.held) }
        fn just_clicked(&self) -> bool { count_down(&self.just_clicked) }
        fn spot(&self) -> Option<()> { self.spot.then_some(()) }
        fn focused(&self, _: &(), only: bool) -> Option<bool> {
            if count_down(&self.unknown) { return None; }
            // 点完第一次查询时还没有，之后才有
            let now = self.focused.get();
            self.focused.set(now || only && self.works);
            Some(now)
        }
        fn prepare(&self, _: &()) -> Option<()> {
            self.over.set(self.void_before_click);
            Some(())
        }
        fn front(&self) -> bool { self.front }
        fn click(&self, _: &()) {
            self.clicks.set(self.clicks.get() + 1);
            self.over.set(self.void_on_click);
        }
        fn restore(&self, _: &()) { self.restored.set(Some(self.focused.get())); }
    }
    /// (能不能发键, 点了几次)
    fn run(desk: Fake) -> (bool, u32) {
        let ok = take(&desk).is_ok();
        // 点过就一定归位；成功时，归位在桌面拿到焦点之后
        assert_eq!(desk.restored.get().is_some(), desk.clicks.get() > 0);
        assert!(!ok || desk.restored.get() != Some(false));
        (ok, desk.clicks.get())
    }

    #[test]
    fn clicks_once_only_when_keys_would_miss_the_start_point() {
        assert_eq!(run(READY), (true, 1));
        assert_eq!(run(Fake { focused: Cell::new(true), ..READY }), (true, 0), "按键已经会作用在起笔处");
        assert_eq!(run(Fake { focused: Cell::new(true), unknown: Cell::new(2), ..READY }), (true, 0), "一时读不到选中项，不能当成没选中去点");
        assert_eq!(run(Fake { unknown: Cell::new(u32::MAX), ..READY }), (false, 0), "一直读不到");
        assert_eq!(run(Fake { works: false, ..READY }), (false, 1), "点了也没拿到焦点，不重试");
    }

    /// 不用补点时，起笔处和松手照样要核对。
    #[test]
    fn start_point_and_released_keys_are_required_either_way() {
        for focused in [false, true] {
            let ready = || Fake { focused: Cell::new(focused), ..READY };
            assert_eq!(run(Fake { spot: false, ..ready() }), (false, 0), "起笔处认不清");
            assert_eq!(run(Fake { held: Cell::new(u32::MAX), ..ready() }), (false, 0), "一直按着");
            assert_eq!(run(Fake { held: Cell::new(3), ..ready() }), (true, !focused as u32), "松手之后");
            assert_eq!(run(Fake { over: Cell::new(true), ..ready() }), (false, 0), "已经作废");
        }
        assert_eq!(run(Fake { just_clicked: Cell::new(3), ..READY }), (true, 1), "过了双击间隔再点");
        assert_eq!(run(Fake { just_clicked: Cell::new(u32::MAX), ..READY }), (false, 0));
        assert_eq!(run(Fake { just_clicked: Cell::new(u32::MAX), focused: Cell::new(true), ..READY }), (true, 0), "不点就不用等");
    }

    #[test]
    fn never_clicks_once_void_and_always_finishes_a_started_click() {
        assert_eq!(run(Fake { void_before_click: true, ..READY }), (false, 0), "查完起笔处才作废");
        assert_eq!(run(Fake { front: false, ..READY }), (false, 0), "访达已离开前台");
        assert_eq!(run(Fake { void_on_click: true, ..READY }), (false, 1), "点完才作废：照样归位，不发键");
    }

    /// 只创建不投递。
    #[test]
    fn blank_click_carries_shift_and_clears_it_at_the_end() {
        for (icon, flags) in [(false, Flags::MaskShift), (true, Flags::empty())] {
            let events = click_events((321, 234), icon).unwrap();
            let kinds = events.each_ref().map(|e| CGEvent::r#type(Some(e)));
            assert_eq!(kinds, [Kind::LeftMouseDown, Kind::LeftMouseUp, Kind::MouseMoved]);
            let shift = events.each_ref().map(|e| CGEvent::flags(Some(e)) & Flags::MaskShift);
            assert_eq!(shift, [flags, flags, Flags::empty()], "最后一个事件带着 Shift，系统会一直以为它按着");
            for event in &events {
                assert_eq!(CGEvent::location(Some(event)), CGPoint::new(321.0, 234.0));
            }
        }
    }
}
