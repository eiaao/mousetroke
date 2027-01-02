//! 在冻结的画面上框选、标注和取色。选区用全局逻辑点，左上原点；图像和放大镜保留物理像素。
mod bar;
mod draw;
mod edit;
mod magnifier;

use self::{bar::Bar, magnifier::Magnifier};
use super::capture::{Frozen, Image, Picture};
use super::window::{add, board, primary_height, rect, Input, KeyPanel};
use super::{
    output::{self, Output},
    Task,
};
use mousetroke_core::i18n::{keys, t, tf};
use mousetroke_core::snip::{drag, hit_handle, nudge, pick_window, Button, Edit, Handle, Mark, Nudge, Rect, Size, Tool, COLORS};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSBox, NSColor, NSCursor, NSEvent, NSEventModifierFlags as Flags, NSEventType, NSFont, NSScreenSaverWindowLevel, NSTextField, NSTextView, NSTrackingArea,
    NSTrackingAreaOptions, NSView,
};
use objc2_core_foundation::{CGPoint, CGRect};
use objc2_core_graphics::{CGColor, CGImage, CGMutablePath, CGPath};
use objc2_foundation::{ns_string, NSString};
use objc2_quartz_core::{kCAFillRuleEvenOdd, CALayer, CAShapeLayer, CATransaction};
use std::cell::RefCell;
use std::sync::mpsc;

type Point = (i32, i32);

pub(super) struct Options {
    pub label: Option<String>,
    pub folder: Option<String>,
    pub instant: Option<Quick>,
}

pub(super) enum Quick {
    Copy,
    Pin,
}

pub(super) enum Finish {
    Read,
    Pin,
    Export(Output),
}

pub(super) struct Selection {
    pub area: Rect,
    pub marked: Option<Image>,
    pub output: Finish,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    /// 还没选，鼠标下的窗口亮着。
    Idle,
    /// 按下了还没拖开：原地松开就是选中那个窗口。
    Pending {
        start: (i32, i32),
    },
    Selecting {
        start: (i32, i32),
    },
    Adjust {
        handle: Handle,
        start: (i32, i32),
        from: Rect,
    },
    Selected,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Outcome {
    Read(Rect),
    Copy(Rect),
    Pin(Rect),
    Save(Rect, bool),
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
        if matches!(self.mode, Mode::Idle | Mode::Pending { .. }) {
            self.hover
        } else {
            self.sel
        }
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
    paint: Retained<CALayer>,
}

impl Cover {
    fn local(&self, r: Rect) -> CGRect {
        rect((r.x - self.screen.x) as f64, (self.screen.bottom() - r.bottom()) as f64, r.w as f64, r.h as f64)
    }
}

struct State {
    session: Session,
    covers: Vec<Cover>,
    bar: Bar,
    primary: f64,
    /// 这次识别；用户在这里取消时作废。
    task: Task,
    done: mpsc::Sender<Option<Selection>>,
    options: Options,
    frozen: Frozen,
    edit: Edit,
    text: Option<Retained<NSTextView>>,
    marked: Option<Image>,
    lens: Magnifier,
    saving: bool,
    key: Retained<KeyPanel>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|s| s.try_borrow_mut().ok()?.as_mut().map(f))
}

/// 打开框选界面；选好后从 `done` 交出范围，取消时交出 `None`。
/// `frozen` 是各块屏冻结的画面。`sel` 是先选好的范围。
pub(super) fn open(
    mtm: MainThreadMarker,
    frozen: Frozen,
    windows: Vec<Rect>,
    sel: Option<Rect>,
    options: Options,
    task: Task,
    done: mpsc::Sender<Option<Selection>>,
) -> Result<(), String> {
    close();
    // 之前开始的手势到此为止；之后的鼠标和键盘归框选，见 `events`
    crate::app::with_engine(mousetroke_engine::Engine::cancel_capture);
    let primary = primary_height(mtm);
    let screens: Vec<Rect> = frozen.0.iter().map(|(d, _)| d.frame).collect();
    if screens.is_empty() {
        return Err("No display".into());
    }
    let mut mouse = NSEvent::mouseLocation();
    mouse.y = primary - mouse.y;
    let session = Session::new(screens.clone(), windows, sel, (mouse.x.floor() as i32, mouse.y.floor() as i32));
    let front = session.sel.map_or(session.cursor, |r| (r.x + r.w / 2, r.y + r.h / 2));
    let main = screens.iter().position(|s| s.contains(front)).unwrap_or(0);
    let covers: Vec<_> = frozen.0.iter().enumerate().map(|(i, (d, p))| cover(mtm, d.frame, primary, p, i == main)).collect();
    let key = covers[main].window.clone();
    let bar = Bar::new(&key, options.label.as_deref());
    let mut state = State {
        session,
        covers,
        bar,
        primary,
        task,
        done,
        options,
        frozen,
        edit: Edit::default(),
        text: None,
        marked: None,
        lens: Magnifier::new(mtm, mouse),
        saving: false,
        key: key.clone(),
    };
    state.redraw()?;
    let windows: Vec<_> = state.covers.iter().map(|c| c.window.clone()).collect();
    STATE.with(|s| *s.borrow_mut() = Some(state));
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

fn finish(result: Option<(Rect, Finish)>) {
    if let Some(state) = STATE.with(|s| s.borrow_mut().take()) {
        for cover in state.covers {
            KeyPanel::dismiss(cover.window);
        }
        NSCursor::arrowCursor().set();
        // 等结果的线程可能已经退出
        let _ = state.done.send(result.map(|(area, output)| Selection { area, output, marked: state.marked }));
    }
}

/// AppKit 的屏幕坐标换成左上原点的整数点。
fn global(p: CGPoint, primary: f64) -> (i32, i32) {
    (p.x.floor() as i32, (primary - p.y).floor() as i32)
}

fn cover(mtm: MainThreadMarker, screen: Rect, primary: f64, picture: &Picture, takes_keys: bool) -> Cover {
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
    let back = CALayer::layer();
    back.setFrame(full);
    contents(&back, Some(&picture.0));
    root.addSublayer(&back);
    let paint = CALayer::layer();
    root.addSublayer(&paint);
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
    Cover { window, screen, dim, border, handles, paint }
}

pub(super) fn contents(layer: &CALayer, image: Option<&CGImage>) {
    // 安全：CGImage 是 CF 对象，可作为 CALayer.contents，图层持有自己的引用。
    unsafe { layer.setContents(image.map(|image| &*(image as *const CGImage as *const AnyObject))) }
}

impl State {
    fn cover_at(&self, p: Point) -> &Cover {
        self.covers.iter().find(|c| c.screen.contains(p)).unwrap_or(&self.covers[0])
    }

    fn redraw(&mut self) -> Result<(), String> {
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        let result = self.draw();
        CATransaction::commit();
        result
    }

    fn draw(&mut self) -> Result<(), String> {
        let (lit, selected) = (self.session.lit(), self.session.selected());
        if self.edit.dirty {
            self.marked = match selected {
                Some(sel) => draw::render(&self.frozen, sel, &self.edit)?,
                None => None,
            };
            let picture = self.marked.as_ref().map(|m| crate::labs::image(&m.px, m.w, m.h).ok_or("Preview annotation")).transpose()?;
            for c in &self.covers {
                if let Some(r) = selected {
                    c.paint.setFrame(c.local(r));
                }
                contents(&c.paint, picture.as_deref());
            }
            self.edit.dirty = false;
        }
        for cover in &self.covers {
            let local = |r| cover.local(r);
            // 安全：路径只在本次创建时修改；矩形变换为空。
            unsafe {
                let dim = CGMutablePath::new();
                CGMutablePath::add_rect(Some(&dim), std::ptr::null(), local(cover.screen));
                let visible = lit.and_then(|r| r.intersect(&cover.screen));
                if let Some(r) = visible {
                    CGMutablePath::add_rect(Some(&dim), std::ptr::null(), local(r));
                }
                cover.dim.setPath(Some(&dim));
                let border = lit.filter(|_| visible.is_some()).map(|r| CGPath::with_rect(local(r), std::ptr::null()));
                cover.border.setPath(border.as_deref());
                let path = CGMutablePath::new();
                let handle = |p| CGMutablePath::add_rect(Some(&path), std::ptr::null(), local(Rect::around(p, 3)));
                if let Some(r) = selected.filter(|_| self.edit.adjustable()) {
                    for (_, p) in Handle::around(&r) {
                        handle(p);
                    }
                }
                if let Some(i) = self.edit.selected {
                    for (_, p) in self.edit.draft.as_ref().unwrap_or(&self.edit.marks.items[i]).grips() {
                        handle(p);
                    }
                }
                cover.handles.setPath(Some(&path));
            }
        }
        if let Some(sel) = selected {
            let cover = self.cover_at((sel.x + sel.w / 2, sel.bottom() - 1));
            self.bar.show(cover, sel, &self.edit, self.options.label.as_deref());
        } else {
            self.bar.hide();
        }
        let busy = match self.session.mode {
            Mode::Selected => false,
            Mode::Adjust { handle, .. } => handle != Handle::MOVE,
            _ => true,
        };
        let over = self.bar.contains(self.session.cursor, self.primary);
        let cover = self.covers.iter().find(|c| c.screen.contains(self.session.cursor)).unwrap_or(&self.covers[0]);
        self.lens.update(cover, &self.frozen, !over && (busy || self.lens.show))?;
        Ok(())
    }

    fn confirm(&self) -> Option<Outcome> {
        if matches!(self.options.instant, Some(Quick::Pin)) {
            self.session.selected().map(Outcome::Pin)
        } else if self.options.label.is_some() {
            self.session.confirm()
        } else {
            self.session.selected().map(Outcome::Copy)
        }
    }

    fn right(&mut self) -> Option<Outcome> {
        if self.text.is_some() {
            self.end_text(false);
        } else if self.edit.draft.is_some() || self.edit.drag.is_some() {
            self.edit.cancel();
        } else if self.edit.selected.take().is_none() && self.edit.tool.take().is_none() {
            self.edit = Edit::default();
            return self.session.on_right();
        }
        None
    }

    fn motion(&mut self, p: Point, shift: bool) {
        self.session.on_move(p);
        if self.text.is_none() && (self.edit.draft.is_some() || self.edit.drag.is_some()) {
            self.edit.update(p, shift, self.session.sel.unwrap());
        }
    }

    fn down(&mut self, p: Point, double: bool) -> Option<Outcome> {
        if self.text.is_some() {
            self.end_text(true);
            return None;
        }
        if let Some(sel) = self.session.selected() {
            if double && self.edit.tool.is_none() && self.edit.selected.is_none() && sel.contains(p) {
                return self.confirm();
            }
            if !self.edit.adjustable() {
                if sel.contains(p) {
                    self.edit.down(p, sel, draw::text_rect);
                    if self.edit.draft.is_some() {
                        self.start_text();
                    }
                }
                return None;
            }
        }
        self.session.on_down(p);
        None
    }

    fn up(&mut self, p: Point, shift: bool) -> Option<Outcome> {
        if self.text.is_some() {
            return None;
        }
        if self.edit.draft.is_some() || self.edit.drag.is_some() {
            self.edit.update(p, shift, self.session.sel.unwrap());
            self.edit.up();
            self.start_text();
        } else if !matches!(self.session.mode, Mode::Idle | Mode::Selected) {
            let before = self.session.mode;
            self.session.on_up(p);
            if !matches!(before, Mode::Adjust { from, .. } if Some(from) == self.session.sel) {
                self.edit = Edit::default();
            }
            if self.options.instant.is_some() {
                return self.confirm();
            }
        }
        None
    }

    fn key(&mut self, event: &NSEvent) -> Option<Outcome> {
        let flags = event.modifierFlags();
        let ctrl = flags.intersects(Flags::Command | Flags::Control);
        let shift = flags.contains(Flags::Shift);

        if self.text.is_some() {
            self.text_key(event);
            return None;
        }
        let code = crate::keycapture::dom_code(event.keyCode())?;
        let code = code.as_str();
        if self.edit.drag.is_some() || self.edit.draft.is_some() {
            return (code == "Escape").then_some(Outcome::Cancel);
        }
        let sel = self.session.selected();
        match code {
            "Escape" if self.edit.selected.take().is_none() => return Some(Outcome::Cancel),
            "Backspace" | "Delete" => {
                if let Some(i) = self.edit.selected.take() {
                    self.edit.marks.remove(i);
                    self.edit.dirty = true;
                }
            }
            "Enter" | "NumpadEnter" => return self.confirm(),
            "KeyC" if ctrl => return self.confirm(),
            "KeyT" if ctrl => return sel.map(Outcome::Read),
            "F3" if !flags.intersects(Flags::Command | Flags::Shift | Flags::Control | Flags::Option) => return sel.map(Outcome::Pin),
            "KeyS" if ctrl => return sel.map(|area| Outcome::Save(area, shift)),
            "KeyA" if ctrl => {
                self.edit = Edit::default();
                self.session.select_screen();
                if self.options.instant.is_some() {
                    return self.confirm();
                }
            }
            "KeyZ" | "KeyY" if ctrl => self.edit.undo(code == "KeyY" || shift),
            "KeyR" if !ctrl => {
                if let Some(r) = super::LAST_AREA.lock().unwrap().and_then(|r| r.intersect(&self.session.bounds)) {
                    self.edit = Edit::default();
                    self.session.sel = Some(r);
                    self.session.mode = Mode::Selected;
                    if self.options.instant.is_some() {
                        return self.confirm();
                    }
                }
            }
            "KeyC" if !ctrl => {
                if let Some(value) = self.lens.value.clone() {
                    crate::actions::with_clipboard(move || match crate::actions::set_clipboard(&value) {
                        Ok(()) => super::toast(tf(keys::SNIP_COLOR_COPIED, &[("color", &value)]), 1600),
                        Err(error) => super::toast(tf(keys::SNIP_FAILED, &[("error", &error)]), 3200),
                    });
                }
            }
            // W A S D 移动一个物理像素。定位接口不产生 MouseMoved，主动更新放大镜。
            "KeyW" | "KeyA" | "KeyS" | "KeyD" if !ctrl => {
                let step = 1.0 / self.frozen.0.iter().find(|(d, _)| d.frame.contains(self.session.cursor))?.0.scale;
                let mut at = self.lens.at;
                match code {
                    "KeyW" => at.y -= step,
                    "KeyA" => at.x -= step,
                    "KeyS" => at.y += step,
                    _ => at.x += step,
                }
                let p = (at.x.floor() as i32, at.y.floor() as i32);
                if self.session.screens.iter().any(|s| s.contains(p))
                    && objc2_core_graphics::CGWarpMouseCursorPosition(at) == objc2_core_graphics::CGError::Success
                {
                    self.lens.at = at;
                    self.motion(p, shift);
                }
            }
            "ArrowLeft" | "ArrowRight" | "ArrowDown" | "ArrowUp" if self.edit.adjustable() => {
                let dir = match code {
                    "ArrowLeft" => (-1, 0),
                    "ArrowRight" => (1, 0),
                    "ArrowDown" => (0, 1),
                    _ => (0, -1),
                };
                // ⌃ 加方向键可能被系统用于切桌面，保留已有的 ⌥ 用法。
                let kind = if ctrl || flags.contains(Flags::Option) {
                    Nudge::Grow
                } else if shift {
                    Nudge::Shrink
                } else {
                    Nudge::Move
                };
                self.session.nudge(kind, dir);
                if self.session.sel != sel {
                    self.edit = Edit::default();
                }
            }
            _ => {}
        }
        None
    }

    /// 未处理的事件交给原生控件，尤其是工具栏按钮的按下和松开。
    fn event(&mut self, event: &NSEvent) -> Option<Option<Outcome>> {
        let kind = event.r#type();
        let flags = event.modifierFlags();
        let shift = flags.contains(Flags::Shift);
        match kind {
            NSEventType::KeyDown => return Some(self.key(event)),
            NSEventType::FlagsChanged if self.text.is_none() => {
                match event.keyCode() {
                    58 | 61 if flags.contains(Flags::Option) => self.lens.show = !self.lens.show,
                    56 | 60 if shift && self.lens.value.is_some() => self.lens.hex = !self.lens.hex,
                    _ => return None,
                }
                return Some(None);
            }
            NSEventType::ScrollWheel => {
                if self.edit.current_tool().is_some() && self.edit.drag.is_none() && event.scrollingDeltaY() != 0.0 {
                    self.edit.size = self.edit.size.step(event.scrollingDeltaY() > 0.0);
                    self.style();
                }
                return Some(None);
            }
            NSEventType::LeftMouseDown | NSEventType::LeftMouseUp | NSEventType::LeftMouseDragged | NSEventType::MouseMoved | NSEventType::RightMouseDown => {}
            _ => return None,
        }
        let window = event.window(self.key.mtm())?;
        let at = window.convertPointToScreen(event.locationInWindow());
        let p = global(at, self.primary);
        self.lens.at = CGPoint::new(at.x, self.primary - at.y);
        self.session.cursor = p;
        if self.session.mode == Mode::Selected
            && self.edit.drag.is_none()
            && (self.edit.draft.is_none() || self.text.is_some())
            && self.bar.contains(p, self.primary)
        {
            NSCursor::arrowCursor().set();
            self.lens.value = None;
            self.lens.hide();
            return None;
        }
        let outcome = match kind {
            NSEventType::MouseMoved | NSEventType::LeftMouseDragged => {
                self.motion(p, shift);
                None
            }
            NSEventType::LeftMouseDown => self.down(p, event.clickCount() == 2),
            NSEventType::LeftMouseUp => self.up(p, shift),
            NSEventType::RightMouseDown => self.right(),
            _ => unreachable!(),
        };
        if self.edit.adjustable() {
            cursor(&self.session, p).set();
        } else if self.session.selected().is_some_and(|area| self.edit.hit(p, area, draw::text_rect).is_some()) {
            NSCursor::openHandCursor().set();
        } else if self.edit.tool == Some(Tool::Text) {
            NSCursor::IBeamCursor().set();
        } else {
            NSCursor::crosshairCursor().set();
        }
        Some(outcome)
    }
}

fn on_input(input: Input) -> bool {
    let outcome = match input {
        Input::Command(tag) => with(|s| s.command(tag, NSEvent::modifierFlags_class().contains(Flags::Shift))).flatten(),
        Input::LostKey => {
            if with(|s| !s.saving) == Some(true) {
                close();
            }
            return true;
        }
        Input::Event(event) => match with(|s| s.event(event)).flatten() {
            Some(outcome) => outcome,
            None => return false,
        },
    };
    if outcome == Some(Outcome::Cancel) {
        with(|s| s.task.cancel());
        close();
        return true;
    }
    // 正在输入文字时直接点复制/保存，也须先把文字画进图里。
    if let Some(Err(error)) = with(State::redraw) {
        with(|s| output::failed(&s.task, &error));
        close();
        return true;
    }
    match outcome {
        Some(Outcome::Read(area)) => finish(Some((area, Finish::Read))),
        Some(Outcome::Pin(area)) => finish(Some((area, Finish::Pin))),
        Some(Outcome::Copy(area)) => finish(Some((area, Finish::Export(Output::Copy)))),
        Some(Outcome::Save(area, quick)) => save(area, quick),
        _ => {}
    }
    true
}

/// 原生保存面板有自己的事件循环，弹出时让出焦点且不持有 STATE 的借用。
fn save(area: Rect, quick: bool) {
    let Some((key, windows, folder)) = with(|s| {
        s.saving = true;
        (s.key.clone(), s.covers.iter().map(|c| c.window.clone()).collect::<Vec<_>>(), s.options.folder.clone())
    }) else {
        return;
    };
    for window in &windows {
        window.orderOut(None);
    }
    let result = output::destination(key.mtm(), folder.as_deref(), quick);
    if with(|s| {
        s.saving = false;
        std::ptr::eq(&*s.key, &*key) && !s.task.cancelled()
    }) != Some(true)
    {
        return;
    }
    match result {
        Ok(Some(output)) => finish(Some((area, Finish::Export(output)))),
        Ok(None) => {
            for window in windows {
                window.orderFrontRegardless();
            }
            key.makeKeyAndOrderFront(None);
        }
        Err(error) => {
            with(|s| output::failed(&s.task, &error));
            close();
        }
    }
}

fn cursor(session: &Session, p: (i32, i32)) -> Retained<NSCursor> {
    let handle = match session.mode {
        Mode::Adjust { handle, .. } => Some(handle),
        _ => session.selected().and_then(|r| hit_handle(&r, p, 6)),
    };
    handle_cursor(handle)
}

/// 代替这两个光标的新接口要 macOS 15。
#[allow(deprecated)]
pub(super) fn handle_cursor(handle: Option<Handle>) -> Retained<NSCursor> {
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
        let toolbar = bar::layout(WINDOW, MAIN, &Edit::default()).0;
        assert!(toolbar.buttons.iter().any(|(b, _)| *b == Button::Pin));
        let at = |sel| bar::layout(sel, MAIN, &Edit::default()).0.rect;
        assert_eq!(at(Rect::new(100, 100, 400, 300)).y, 406);
        assert_eq!(at(Rect::new(100, 500, 400, 390)).bottom(), 494);
        assert_eq!(at(MAIN).bottom(), 894);
        assert_eq!(at(Rect::new(0, 0, 20, 20)).x, 0);
    }

    #[test]
    fn annotate_a_retina_crop_copy_and_save_the_same_png() {
        use super::super::coords::Display;
        use objc2_app_kit::{NSPasteboardTypePNG, NSPasteboardTypeTIFF};
        let area = Rect::new(-60, 10, 120, 80);
        let mut pixels = vec![0xffffffff; 240 * 160];
        pixels[61 * 240 + 51] = 0xff00ff00;
        let picture = Picture(crate::labs::image(&pixels, 240, 160).unwrap());
        let (_, rgb) = magnifier::sample(&picture, (51, 61)).unwrap();
        assert_eq!(mousetroke_core::snip::color_text(rgb, true), "#00FF00");
        let frozen = Frozen(vec![(Display { frame: area, scale: 2.0 }, picture)]);
        let mut edit = Edit { tool: Some(Tool::Rect), color: 0xff0000, ..Edit::default() };
        edit.down((-50, 20), area, draw::text_rect);
        edit.update((20, 60), false, area);
        edit.up();
        edit.undo(false);
        assert!(draw::render(&frozen, area, &edit).unwrap().is_none());
        edit.undo(true);
        edit.tool = Some(Tool::Text);
        edit.down((-14, 24), area, draw::text_rect);
        edit.draft.as_mut().unwrap().text = "A\nB".into();
        edit.commit();
        assert!(edit.hit((-10, 52), area, draw::text_rect).is_some());
        let image = draw::render(&frozen, area, &edit).unwrap().unwrap();
        assert_eq!(image.px[20 * 240 + 40], 0xffff0000);
        assert_eq!(image.px[61 * 240 + 51], 0xff00ff00);
        assert!((30..70).any(|row| image.px[row * 240 + 92..row * 240 + 120].iter().any(|&px| px != 0xffffffff)));
        output::send(&image, Output::Copy, &Task::default()).unwrap();
        crate::actions::tick();
        let board = crate::actions::pasteboard();
        let png = board.dataForType(unsafe { NSPasteboardTypePNG }).unwrap().to_vec();
        assert!(board.dataForType(unsafe { NSPasteboardTypeTIFF }).is_some());
        let path = std::env::temp_dir().join(format!("mousetroke-snip-{}.png", std::process::id()));
        output::send(&image, Output::Save { path: path.clone(), quick: true }, &Task::default()).unwrap();
        let saved = std::fs::read(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert!(saved.starts_with(b"\x89PNG") && saved == png);
    }

    #[test]
    fn filters_change_the_marked_pixels_only() {
        use super::super::coords::Display;
        let area = Rect::new(0, 0, 120, 60);
        let mut pixels = vec![0xffffffff; 120 * 60];
        for x in [20, 60, 100] {
            pixels[30 * 120 + x] = 0xff000000;
        }
        let picture = Picture(crate::labs::image(&pixels, 120, 60).unwrap());
        let frozen = Frozen(vec![(Display { frame: area, scale: 1.0 }, picture)]);
        let mut edit = Edit { tool: Some(Tool::Mosaic), ..Edit::default() };
        edit.down((10, 30), area, draw::text_rect);
        edit.update((30, 30), false, area);
        edit.up();
        edit.tool = Some(Tool::Blur);
        edit.down((40, 10), area, draw::text_rect);
        edit.update((80, 50), false, area);
        edit.up();
        let image = draw::render(&frozen, area, &edit).unwrap().unwrap();
        assert_ne!(image.px[30 * 120 + 20], 0xff000000);
        assert_ne!(image.px[30 * 120 + 60], 0xff000000);
        assert_eq!(image.px[30 * 120 + 100], 0xff000000);
    }

    /// 两行清晰文字的图：`top` 在上、`bottom` 在下，黑字白底。
    fn lines(top: &str, bottom: &str) -> (Rect, Frozen) {
        use super::super::coords::Display;
        use objc2_app_kit::{NSBitmapImageRep, NSColor, NSDeviceRGBColorSpace, NSFont, NSGraphicsContext, NSRectFill, NSStringDrawing};
        use objc2_core_foundation::{CGPoint, CGRect, CGSize};
        use objc2_foundation::{NSDictionary, NSString};
        let area = Rect::new(0, 0, 480, 140);
        let picture = unsafe {
            let rep = NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(), std::ptr::null_mut(), 480, 140, 8, 4, true, false, NSDeviceRGBColorSpace, 0, 0,
            )
            .unwrap();
            let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep).unwrap();
            NSGraphicsContext::setCurrentContext(Some(&context));
            NSColor::whiteColor().setFill();
            NSRectFill(CGRect::new(CGPoint::new(0., 0.), CGSize::new(480., 140.)));
            let attributes = NSDictionary::from_slices(&[objc2_app_kit::NSFontAttributeName], &[NSFont::systemFontOfSize(28.).as_ref()]);
            NSString::from_str(top).drawAtPoint_withAttributes(CGPoint::new(12., 102.), Some(&attributes));
            NSString::from_str(bottom).drawAtPoint_withAttributes(CGPoint::new(12., 24.), Some(&attributes));
            NSGraphicsContext::setCurrentContext(None);
            Picture(rep.CGImage().map(Into::into).unwrap())
        };
        (area, Frozen(vec![(Display { frame: area, scale: 1.0 }, picture)]))
    }

    fn read(image: &Image) -> String {
        let picture = crate::labs::image(&image.px, image.w, image.h).unwrap();
        super::super::vision::read(&picture).unwrap().to_lowercase()
    }

    /// 打码盖住的文字不被识别，没盖住的照常识别；钉图识别取的也是标注后的画面。
    #[test]
    #[ignore = "第一次运行要等系统编译识别模型"]
    fn local_ocr_reads_the_marked_up_picture() {
        use super::super::coords::Display;
        let (area, frozen) = lines("Fresh bread and water", "Secret code 481516");
        // 没有标注时和原来一样：两行都认得
        let plain = frozen.crop(area).unwrap();
        let text = read(&plain);
        assert!(text.contains("fresh") && text.contains("secret"), "无标注：{text:?}");
        // 马赛克盖住下面一行
        let mut edit = Edit { tool: Some(Tool::Mosaic), size: Size(2), ..Edit::default() };
        edit.down((8, 99), area, draw::text_rect);
        edit.update((472, 99), false, area);
        edit.up();
        let marked = draw::render(&frozen, area, &edit).unwrap().unwrap();
        let text = read(&marked);
        assert!(text.contains("fresh"), "盖住的行不影响另一行：{text:?}");
        assert!(!text.contains("secret") && !text.contains("481516"), "盖住的字也认出来了：{text:?}");
        // 钉图钉的是标注后的画面，识别再取它一遍
        let picture = Picture(crate::labs::image(&marked.px, marked.w, marked.h).unwrap());
        let view = Rect::new(0, 0, marked.w as i32, marked.h as i32);
        let pinned = Frozen(vec![(Display { frame: view, scale: 1.0 }, picture)]);
        let text = read(&pinned.crop(view).unwrap());
        assert!(text.contains("fresh") && !text.contains("secret"), "钉图：{text:?}");
    }
}
