//! 自己框选要识别的范围：每块屏盖一个窗口，拖出或点选一个窗口，调整后按回车、双击或点按钮确认。
//!
//! 底下是冻结的画面。选区的规则和 Windows 的截图界面一样
//! （放大镜、WASD、R 恢复上次区域还没有做）。坐标是全局逻辑点，左上原点。
use super::capture::Picture;
use super::Task;
use super::window::{add, board, primary_height, rect, Input, KeyPanel};
use mousetroke_core::i18n::{keys, t};
use mousetroke_core::snip::{drag, hit_handle, nudge, pick_window, Handle, Nudge, Rect};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSBox, NSButton, NSColor, NSCursor, NSEvent, NSEventModifierFlags, NSEventType, NSFont, NSScreenSaverWindowLevel, NSTextField, NSTrackingArea, NSTrackingAreaOptions, NSView};
use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{CGColor, CGImage, CGMutablePath, CGPath};
use objc2_foundation::{ns_string, NSString};
use objc2_quartz_core::{kCAFillRuleEvenOdd, CALayer, CAShapeLayer, CATransaction};
use std::cell::RefCell;
use std::sync::mpsc;

const READ: isize = 1;
const CLOSE: isize = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    /// 还没选，鼠标下的窗口亮着。
    Idle,
    /// 按下了还没拖开：原地松开就是选中那个窗口。
    Pending { start: (i32, i32) },
    Selecting { start: (i32, i32) },
    Adjust { handle: Handle, start: (i32, i32), from: Rect },
    Selected,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Outcome {
    Read(Rect),
    Cancel,
}

/// 选区和鼠标、键盘的规则，不涉及窗口。
struct Session {
    screens: Vec<Rect>,
    /// 全部屏幕的外框。
    bounds: Rect,
    /// 其他应用的窗口，从前到后。
    windows: Vec<Rect>,
    mode: Mode,
    sel: Option<Rect>,
    hover: Option<Rect>,
    cursor: (i32, i32),
}

impl Session {
    fn new(screens: Vec<Rect>, windows: Vec<Rect>, sel: Option<Rect>, cursor: (i32, i32)) -> Self {
        let bounds = screens.iter().fold(Rect::default(), |all, s| all.union(s));
        let sel = sel.and_then(|r| r.intersect(&bounds));
        let mut this = Self { screens, bounds, windows, mode: if sel.is_some() { Mode::Selected } else { Mode::Idle }, sel, hover: None, cursor };
        this.hover = this.pick(cursor);
        this
    }

    fn screen(&self) -> Rect {
        self.screens.iter().copied().find(|s| s.contains(self.cursor)).unwrap_or(self.screens[0])
    }

    fn pick(&self, p: (i32, i32)) -> Option<Rect> {
        pick_window(&self.windows, p, &self.screen()).or(Some(self.screen()))
    }

    /// 亮着的部分。
    fn lit(&self) -> Option<Rect> {
        if matches!(self.mode, Mode::Idle | Mode::Pending { .. }) { self.hover } else { self.sel }
    }

    fn on_move(&mut self, p: (i32, i32)) {
        self.cursor = p;
        match self.mode {
            Mode::Idle => self.hover = self.pick(p),
            Mode::Pending { start } if (p.0 - start.0).abs().max((p.1 - start.1).abs()) >= 3 => {
                self.mode = Mode::Selecting { start };
                self.sel = Some(Rect::from_points(start, self.bounds.clamp_point(p)));
            }
            Mode::Selecting { start } => self.sel = Some(Rect::from_points(start, self.bounds.clamp_point(p))),
            Mode::Adjust { handle, start, from } => self.sel = Some(drag(&from, handle, start, p, &self.bounds)),
            Mode::Pending { .. } | Mode::Selected => {}
        }
    }

    fn on_down(&mut self, p: (i32, i32)) {
        self.on_move(p);
        self.mode = match self.selected().and_then(|sel| Some((hit_handle(&sel, p, 6)?, sel))) {
            Some((handle, from)) => Mode::Adjust { handle, start: p, from },
            // 选区外按下：重新框选
            None => {
                self.sel = None;
                self.hover = self.pick(p);
                Mode::Pending { start: p }
            }
        };
    }

    fn on_up(&mut self, p: (i32, i32)) {
        self.on_move(p);
        if matches!(self.mode, Mode::Pending { .. }) {
            self.sel = self.hover;
        }
        self.mode = Mode::Selected;
    }

    /// 右键先取消选区，再退出。
    fn on_right(&mut self) -> Option<Outcome> {
        if matches!(self.mode, Mode::Idle | Mode::Pending { .. }) {
            return Some(Outcome::Cancel);
        }
        self.mode = Mode::Idle;
        self.sel = None;
        self.hover = self.pick(self.cursor);
        None
    }

    fn select_screen(&mut self) {
        self.sel = Some(self.screen());
        self.mode = Mode::Selected;
    }

    fn nudge(&mut self, kind: Nudge, dir: (i32, i32)) {
        if let Some(sel) = self.selected() {
            self.sel = Some(nudge(&sel, kind, dir, &self.bounds));
        }
    }

    fn selected(&self) -> Option<Rect> {
        self.sel.filter(|_| self.mode == Mode::Selected)
    }

    fn confirm(&self) -> Option<Outcome> {
        self.selected().map(Outcome::Read)
    }
}

/// 一块屏上的窗口。
struct Cover {
    window: Retained<KeyPanel>,
    screen: Rect,
    dim: Retained<CAShapeLayer>,
    border: Retained<CAShapeLayer>,
    handles: Retained<CAShapeLayer>,
}

struct Bar {
    board: Retained<NSBox>,
    size: Retained<NSTextField>,
    read: Retained<NSButton>,
    close: Retained<NSButton>,
}

struct State {
    session: Session,
    covers: Vec<Cover>,
    bar: Bar,
    primary: f64,
    /// 这次识别；用户在这里取消时作废。
    task: Task,
    done: mpsc::Sender<Option<Rect>>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|s| s.borrow_mut().as_mut().map(f))
}

/// 打开框选界面；选好后从 `done` 交出范围，取消时交出 `None`。
/// `frozen` 是各块屏冻结的画面。`sel` 是先选好的范围。
pub fn open(mtm: MainThreadMarker, frozen: Vec<(Rect, Picture)>, windows: Vec<Rect>, sel: Option<Rect>, label: &str, task: Task, done: mpsc::Sender<Option<Rect>>) -> Result<(), String> {
    close();
    // 之前开始的手势到此为止；之后的鼠标和键盘归框选，见 `events`
    crate::app::with_engine(mousetroke_engine::Engine::cancel_capture);
    let primary = primary_height(mtm);
    let to = |r: mousetroke_core::action_geometry::Rect| Rect::new(r.x as i32, r.y as i32, r.width as i32, r.height as i32);
    let screens: Vec<Rect> = crate::preset_actions::monitors(mtm)?.iter().map(|m| to(m.bounds)).collect();
    let session = Session::new(screens.clone(), windows, sel, global(NSEvent::mouseLocation(), primary));
    let front = session.sel.map_or(session.cursor, |r| (r.x + r.w / 2, r.y + r.h / 2));
    let main = screens.iter().position(|s| s.contains(front)).unwrap_or(0);
    let covers: Vec<Cover> = screens
        .iter()
        .enumerate()
        .map(|(i, screen)| cover(mtm, *screen, primary, frozen.iter().find(|(at, _)| at == screen).map(|(_, p)| p), i == main))
        .collect();
    let key = covers[main].window.clone();
    let bar = bar(mtm, &key, label);
    let windows: Vec<_> = covers.iter().map(|c| c.window.clone()).collect();
    STATE.with(|s| *s.borrow_mut() = Some(State { session, covers, bar, primary, task, done }));
    redraw();
    for window in windows {
        window.orderFrontRegardless();
    }
    key.makeKeyAndOrderFront(None);
    key.makeFirstResponder(None);
    NSCursor::crosshairCursor().set();
    Ok(())
}

/// 框选界面开着。正在改它的状态时也算。
pub fn is_open() -> bool {
    STATE.with(|s| s.try_borrow().map_or(true, |s| s.is_some()))
}

/// 关掉还开着的框选界面，交出 `None`。
pub fn close() {
    finish(None);
}

fn finish(area: Option<Rect>) {
    if let Some(state) = STATE.with(|s| s.borrow_mut().take()) {
        for cover in state.covers {
            KeyPanel::dismiss(cover.window);
        }
        NSCursor::arrowCursor().set();
        // 等结果的线程可能已经退出
        let _ = state.done.send(area);
    }
}

/// AppKit 的屏幕坐标换成左上原点的整数点。
fn global(p: CGPoint, primary: f64) -> (i32, i32) {
    (p.x.floor() as i32, (primary - p.y).floor() as i32)
}

fn cover(mtm: MainThreadMarker, screen: Rect, primary: f64, picture: Option<&Picture>, takes_keys: bool) -> Cover {
    let (w, h) = (screen.w as f64, screen.h as f64);
    let window = KeyPanel::new(mtm, rect(screen.x as f64, primary - screen.bottom() as f64, w, h), takes_keys, on_input);
    window.setLevel(NSScreenSaverWindowLevel);
    // 透明的地方也要收到鼠标
    window.setIgnoresMouseEvents(false);
    let full = rect(0.0, 0.0, w, h);
    // 画面和选区画在自己的图层里，工具条是控件，放在上面另一个视图里
    let content = NSView::initWithFrame(NSView::alloc(mtm), full);
    let view = NSView::initWithFrame(NSView::alloc(mtm), full);
    content.addSubview(&view);
    let root = CALayer::layer();
    view.setLayer(Some(&root));
    view.setWantsLayer(true);
    if let Some(Picture(image)) = picture {
        let back = CALayer::layer();
        back.setFrame(full);
        // 安全：CGImage 是 CF 对象，可作为 CALayer.contents。
        unsafe { back.setContents(Some(&*(&**image as *const CGImage as *const AnyObject))) };
        root.addSublayer(&back);
    }
    let shape = |fill: Option<&CGColor>, stroke: Option<&CGColor>| {
        let layer = CAShapeLayer::new();
        layer.setFrame(full);
        layer.setFillColor(fill);
        layer.setStrokeColor(stroke);
        layer.setLineWidth(1.5);
        root.addSublayer(&layer);
        layer
    };
    let accent = NSColor::controlAccentColor().CGColor();
    let dim = shape(Some(&CGColor::new_generic_rgb(0.0, 0.0, 0.0, 0.4)), None);
    dim.setFillRule(unsafe { kCAFillRuleEvenOdd });
    let border = shape(None, Some(&accent));
    let handles = shape(Some(&CGColor::new_generic_rgb(1.0, 1.0, 1.0, 1.0)), Some(&accent));
    // 其他屏上的窗口不接键盘，靠跟踪区才收得到鼠标移动
    let options = NSTrackingAreaOptions::MouseMoved | NSTrackingAreaOptions::ActiveAlways | NSTrackingAreaOptions::InVisibleRect;
    // 安全：所有者是视图自己，随它一起释放。
    let area = unsafe { NSTrackingArea::initWithRect_options_owner_userInfo(NSTrackingArea::alloc(), full, options, Some(&view), None) };
    view.addTrackingArea(&area);
    window.setContentView(Some(&content));
    window.setAcceptsMouseMovedEvents(true);
    Cover { window, screen, dim, border, handles }
}

fn bar(mtm: MainThreadMarker, window: &KeyPanel, label: &str) -> Bar {
    let read = window.button(label, READ);
    read.setKeyEquivalent(ns_string!("\r"));
    let close = window.close_button(t(keys::SNIP_CLOSE), CLOSE);
    let size = NSTextField::labelWithString(ns_string!(""), mtm);
    size.setFont(Some(&NSFont::systemFontOfSize(11.0)));
    size.setTextColor(Some(&NSColor::secondaryLabelColor()));
    let board = board(mtm);
    for view in [&*size as &NSView, &read, &close] {
        board.addSubview(view);
    }
    Bar { board, size, read, close }
}

/// 工具条放在选区右下方，放不下就放上面，再不行放在选区里面。
fn bar_at(sel: Rect, screen: Rect, (w, h): (i32, i32)) -> Rect {
    let y = if sel.bottom() + 8 + h <= screen.bottom() {
        sel.bottom() + 8
    } else if sel.y - 8 - h >= screen.y {
        sel.y - 8 - h
    } else {
        sel.bottom() - 8 - h
    };
    Rect::new(sel.right() - w, y, w, h).clamp_into(&screen)
}

fn redraw() {
    with(|s| {
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        let (lit, selected) = (s.session.lit(), s.session.selected());
        for cover in &s.covers {
            // 图层以左下为原点
            let local = |r: Rect| rect((r.x - cover.screen.x) as f64, (cover.screen.bottom() - r.bottom()) as f64, r.w as f64, r.h as f64);
            // 安全：路径只在本次创建时修改；矩形变换为空。
            unsafe {
                let dim = CGMutablePath::new();
                CGMutablePath::add_rect(Some(&dim), std::ptr::null(), rect(0.0, 0.0, cover.screen.w as f64, cover.screen.h as f64));
                let visible = lit.and_then(|r| r.intersect(&cover.screen));
                if let Some(r) = visible {
                    CGMutablePath::add_rect(Some(&dim), std::ptr::null(), local(r));
                }
                cover.dim.setPath(Some(&dim));
                let border = lit.filter(|_| visible.is_some()).map(|r| CGPath::with_rect(local(r), std::ptr::null()));
                cover.border.setPath(border.as_deref());
                let handles = selected.map(|r| {
                    let path = CGMutablePath::new();
                    for (_, (x, y)) in Handle::around(&r) {
                        CGMutablePath::add_rect(Some(&path), std::ptr::null(), local(Rect::new(x - 3, y - 3, 7, 7)));
                    }
                    path
                });
                cover.handles.setPath(handles.as_deref().map(|p| &**p));
            }
        }
        let Some(sel) = selected else {
            s.bar.board.removeFromSuperview();
            CATransaction::commit();
            return;
        };
        let (read, close) = (s.bar.read.frame().size, s.bar.close.frame().size);
        s.bar.size.setStringValue(&NSString::from_str(&format!("{} × {}", sel.w, sel.h)));
        s.bar.size.sizeToFit();
        let size = s.bar.size.frame().size;
        let h = read.height + 12.0;
        let w = 10.0 + size.width + 10.0 + read.width + 6.0 + close.width + 10.0;
        let center = (sel.x + sel.w / 2, sel.y + sel.h / 2);
        // 选区跨屏时放在中心所在的那块屏上
        let cover = s.covers.iter().find(|c| c.screen.contains(center)).unwrap_or(&s.covers[0]);
        let at = bar_at(sel, cover.screen, (w.ceil() as i32, h.ceil() as i32));
        if let Some(view) = cover.window.contentView() {
            let frame = rect((at.x - cover.screen.x) as f64, (cover.screen.bottom() - at.bottom()) as f64, at.w as f64, at.h as f64);
            add(&view, &s.bar.board, frame);
        }
        let middle = |height: f64| ((h - height) / 2.0).round();
        s.bar.size.setFrameOrigin(CGPoint::new(10.0, middle(size.height)));
        s.bar.read.setFrameOrigin(CGPoint::new(20.0 + size.width, middle(read.height)));
        s.bar.close.setFrameOrigin(CGPoint::new(26.0 + size.width + read.width, middle(close.height)));
        CATransaction::commit();
    });
}

fn on_input(input: Input) -> bool {
    let outcome = match input {
        Input::Command(READ) => with(|s| s.session.confirm()).flatten(),
        Input::Command(_) => Some(Outcome::Cancel),
        // 被系统提示、切换桌面等抢走的，由等结果的一方说明
        Input::LostKey => {
            close();
            return true;
        }
        Input::Event(event) => match on_event(event) {
            Some(outcome) => outcome,
            None => return false,
        },
    };
    match outcome {
        Some(Outcome::Read(area)) => finish(Some(area)),
        Some(Outcome::Cancel) => {
            with(|s| s.task.cancel());
            finish(None);
        }
        None => redraw(),
    }
    true
}

/// 没处理的返回 `None`，照常交给工具条的按钮。
fn on_event(event: &NSEvent) -> Option<Option<Outcome>> {
    with(|s| {
        // 用事件自己的位置：忙的时候积压几个事件，处理时鼠标早就到别处了
        let p = match event.window(s.covers[0].window.mtm()) {
            Some(window) if event.r#type() != NSEventType::KeyDown => global(window.convertPointToScreen(event.locationInWindow()), s.primary),
            _ => s.session.cursor,
        };
        let kind = event.r#type();
        let mouse_event = matches!(kind, NSEventType::LeftMouseDown | NSEventType::LeftMouseUp | NSEventType::MouseMoved | NSEventType::RightMouseDown);
        if mouse_event && matches!(s.session.mode, Mode::Selected) && over_bar(s, p) {
            NSCursor::arrowCursor().set();
            return None;
        }
        let outcome = match kind {
            NSEventType::MouseMoved | NSEventType::LeftMouseDragged => {
                s.session.on_move(p);
                None
            }
            NSEventType::LeftMouseDown if event.clickCount() == 2 && s.session.selected().is_some_and(|r| r.contains(p)) => s.session.confirm(),
            NSEventType::LeftMouseDown => {
                s.session.on_down(p);
                None
            }
            NSEventType::LeftMouseUp if s.session.mode != Mode::Idle => {
                s.session.on_up(p);
                None
            }
            NSEventType::RightMouseDown => s.session.on_right(),
            NSEventType::KeyDown => on_key(s, event)?,
            _ => return None,
        };
        cursor(&s.session, p).set();
        Some(outcome)
    })?
}

fn over_bar(s: &State, (x, y): (i32, i32)) -> bool {
    let Some(window) = s.bar.board.window() else { return false };
    let frame = window.convertRectToScreen(s.bar.board.frame());
    let y = s.primary - y as f64;
    (frame.origin.x..frame.origin.x + frame.size.width).contains(&(x as f64)) && (frame.origin.y..frame.origin.y + frame.size.height).contains(&y)
}

fn on_key(s: &mut State, event: &NSEvent) -> Option<Option<Outcome>> {
    let flags = event.modifierFlags();
    let dir = match event.keyCode() {
        123 => (-1, 0),
        124 => (1, 0),
        125 => (0, 1),
        126 => (0, -1),
        53 => return Some(Some(Outcome::Cancel)),
        36 | 76 => return Some(s.session.confirm()),
        _ if flags.contains(NSEventModifierFlags::Command) && event.charactersIgnoringModifiers().is_some_and(|k| k.to_string().eq_ignore_ascii_case("a")) => {
            s.session.select_screen();
            return Some(None);
        }
        // 其他按键没有用处；不交给系统，免得发出提示音
        _ => return if flags.contains(NSEventModifierFlags::Command) { None } else { Some(None) },
    };
    // ⌃ 加方向键在 Mac 上是切换桌面，往外扩改用 ⌥
    let kind = if flags.contains(NSEventModifierFlags::Option) {
        Nudge::Grow
    } else if flags.contains(NSEventModifierFlags::Shift) {
        Nudge::Shrink
    } else {
        Nudge::Move
    };
    s.session.nudge(kind, dir);
    Some(None)
}

/// 代替这两个光标的新接口要 macOS 15。
#[allow(deprecated)]
fn cursor(session: &Session, p: (i32, i32)) -> Retained<NSCursor> {
    let handle = match session.mode {
        Mode::Adjust { handle, .. } => Some(handle),
        _ => session.selected().and_then(|r| hit_handle(&r, p, 6)),
    };
    match handle {
        Some(Handle::MOVE) => NSCursor::openHandCursor(),
        Some(Handle(_, 0)) => NSCursor::resizeLeftRightCursor(),
        Some(Handle(0, _)) => NSCursor::resizeUpDownCursor(),
        _ => NSCursor::crosshairCursor(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: Rect = Rect::new(-1000, 100, 1000, 800);
    const MAIN: Rect = Rect::new(0, 0, 1440, 900);
    const WINDOW: Rect = Rect::new(100, 100, 400, 300);

    fn session(sel: Option<Rect>) -> Session {
        Session::new(vec![MAIN, LEFT], vec![WINDOW], sel, (0, 0))
    }

    #[test]
    fn a_click_picks_the_window_and_a_drag_draws_a_box() {
        let mut s = session(None);
        s.on_move((200, 200));
        assert_eq!((s.lit(), s.confirm()), (Some(WINDOW), None), "还没选好时回车没有用");
        s.on_down((200, 200));
        s.on_up((201, 201));
        assert_eq!(s.confirm(), Some(Outcome::Read(WINDOW)));

        let mut s = session(None);
        s.on_down((-20, 300));
        s.on_move((30, 320));
        s.on_up((49, 349));
        assert_eq!(s.selected(), Some(Rect::new(-20, 300, 70, 50)), "可以跨屏");
        // 拖右下角，再微调
        s.on_down((49, 349));
        s.on_up((59, 339));
        s.nudge(Nudge::Grow, (1, 0));
        assert_eq!(s.selected(), Some(Rect::new(-20, 300, 81, 40)));
    }

    #[test]
    fn the_circled_area_can_be_adjusted_or_dropped() {
        let area = Rect::new(10, 10, 100, 50);
        let mut s = session(Some(area));
        assert_eq!(s.confirm(), Some(Outcome::Read(area)));
        // 右键先回到没选的样子，再按才退出
        assert_eq!(s.on_right(), None);
        assert_eq!((s.selected(), s.lit()), (None, Some(MAIN)));
        assert_eq!(s.on_right(), Some(Outcome::Cancel));
        // 在选区外按下是重新框选
        let mut s = session(Some(area));
        s.on_down((600, 600));
        s.on_up((650, 640));
        assert_eq!(s.selected(), Some(Rect::new(600, 600, 51, 41)));
        // 圈在屏幕外的部分去掉
        assert_eq!(session(Some(Rect::new(1400, 880, 100, 100))).selected(), Some(Rect::new(1400, 880, 40, 20)));
    }

    #[test]
    fn the_toolbar_stays_on_screen_and_off_the_selection_when_possible() {
        let size = (200, 40);
        assert_eq!(bar_at(Rect::new(100, 100, 400, 300), MAIN, size), Rect::new(300, 408, 200, 40));
        assert_eq!(bar_at(Rect::new(100, 500, 400, 390), MAIN, size).bottom(), 492);
        assert_eq!(bar_at(MAIN, MAIN, size).bottom(), 892);
        assert_eq!(bar_at(Rect::new(0, 0, 20, 20), MAIN, size).x, 0);
    }
}
