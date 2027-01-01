//! 钉图。每个面板独立持有画面和显示范围，新截图不会关掉旧的钉图。
//! PinView 用屏幕逻辑点，导出时再让 Frozen 从原图取对应的物理像素。
use super::capture::{Frozen, Image, Picture};
use super::coords::Display;
use super::output::{self, Output};
use super::window::{add, primary_height, rect, Input, KeyPanel};
use super::Task;
use mousetroke_core::i18n::{keys, t};
use mousetroke_core::snip::{pin_handle, Handle, PinView, Rect};
use objc2::{rc::Retained, sel, AnyThread, MainThreadOnly};
use objc2_app_kit::{
    NSColor, NSCursor, NSEvent, NSEventModifierFlags as Flags, NSEventType, NSFloatingWindowLevel, NSFont, NSImage, NSMenu, NSMenuItem, NSSlider,
    NSTextField, NSTrackingArea, NSTrackingAreaOptions, NSView,
};
use objc2_core_foundation::CGRect;
use objc2_foundation::{ns_string, NSString};
use objc2_quartz_core::{CALayer, CATransaction};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

type Point = (i32, i32);
const COPY: isize = 1;
const SAVE: isize = 2;
const OCR: isize = 3;
const ACTUAL: isize = 4;
const ADJUST: isize = 5;
const FULL: isize = 6;
const CLOSE: isize = 7;
const OPACITY: isize = 8;
const MIN_ALPHA: f64 = 0.16;

thread_local! {
    static PINS: RefCell<Vec<Rc<Pin>>> = const { RefCell::new(Vec::new()) };
}

/// 在主线程读取钉图的窗口编号，供截图线程匹配 SCWindow.windowID。
pub(super) fn window_ids() -> Vec<u32> {
    PINS.with_borrow(|pins| pins.iter().map(|pin| pin.window.windowNumber() as u32).collect())
}

/// 窗口快照可能还没跟上新建或移动的钉图。只让钉图接收落在它上面的按下和滚轮。
pub(crate) fn contains(p: Point) -> bool {
    PINS.with_borrow(|pins| pins.iter().any(|pin| pin.state.get().1.contains(p)))
}

struct Pin {
    window: Retained<KeyPanel>,
    original: Frozen,
    marked: Option<Frozen>,
    state: Cell<(PinView, Rect)>,
    adjusting: Cell<bool>,
    drag: Cell<Option<Drag>>,
    root: Retained<CALayer>,
    photo: Retained<CALayer>,
    handles: Vec<Retained<CALayer>>,
    slider: Retained<NSSlider>,
    percent: Retained<NSTextField>,
}

#[derive(Clone, Copy)]
struct Drag {
    from: (PinView, Rect),
    handle: Handle,
    start: Point,
    crop: bool,
}

fn frame(win: Rect) -> CGRect {
    rect(win.x as f64, primary_height(super::main_thread()) - win.bottom() as f64, win.w as f64, win.h as f64)
}

fn picture(image: Image, area: Rect) -> Result<Frozen, String> {
    let display = Display { frame: Rect::new(0, 0, area.w, area.h), scale: image.w as f64 / area.w as f64 };
    let picture = crate::labs::image(&image.px, image.w, image.h).ok_or("Create pinned image")?;
    Ok(Frozen(vec![(display, Picture(picture))]))
}

pub(super) fn show(area: Rect, image: Image, marked: Option<Image>) -> Result<(), String> {
    let mtm = super::main_thread();
    let original = picture(image, area)?;
    let marked = marked.map(|m| picture(m, area)).transpose()?;
    let pin = Rc::new_cyclic(|weak: &Weak<Pin>| {
        // 注册表持有钉图，钉图持有面板，面板回调只弱引用钉图。
        let weak = weak.clone();
        let window = KeyPanel::new(mtm, frame(area), true, move |input| weak.upgrade().is_some_and(|pin| pin.input(input)));
        window.setLevel(NSFloatingWindowLevel);
        window.setHasShadow(true);
        window.setIgnoresMouseEvents(false);
        window.setAcceptsMouseMovedEvents(true);
        let bounds = rect(0., 0., area.w as f64, area.h as f64);
        let view = NSView::initWithFrame(NSView::alloc(mtm), bounds);
        let options = NSTrackingAreaOptions::MouseMoved | NSTrackingAreaOptions::ActiveAlways | NSTrackingAreaOptions::InVisibleRect;
        // 安全：跟踪区和视图同寿命。
        let tracking = unsafe { NSTrackingArea::initWithRect_options_owner_userInfo(NSTrackingArea::alloc(), bounds, options, Some(&view), None) };
        view.addTrackingArea(&tracking);
        let root = CALayer::layer();
        view.setLayer(Some(&root));
        view.setWantsLayer(true);
        root.setMasksToBounds(true);
        root.setCornerRadius(8.);
        let photo = CALayer::layer();
        let image = &marked.as_ref().unwrap_or(&original).0[0].1;
        super::select::contents(&photo, Some(&image.0));
        root.addSublayer(&photo);
        let handles = (0..8).map(|_| {
            let layer = CALayer::layer();
            layer.setBackgroundColor(Some(&NSColor::whiteColor().CGColor()));
            layer.setCornerRadius(3.5);
            layer.setBorderWidth(1.5);
            layer.setBorderColor(Some(&NSColor::controlAccentColor().CGColor()));
            root.addSublayer(&layer);
            layer
        }).collect();
        window.setContentView(Some(&view));
        // 安全：command: 接收 NSControl，面板与滑块同寿命。
        let slider = unsafe { NSSlider::sliderWithValue_minValue_maxValue_target_action(1., MIN_ALPHA, 1., Some(&window), Some(sel!(command:)), mtm) };
        slider.setTag(OPACITY);
        slider.setContinuous(true);
        slider.setToolTip(Some(&NSString::from_str(t(keys::UI_PREFS_OPACITY))));
        let percent = NSTextField::labelWithString(ns_string!("100%"), mtm);
        percent.setFont(Some(&NSFont::monospacedDigitSystemFontOfSize_weight(12., 0.)));
        percent.setTextColor(Some(&NSColor::secondaryLabelColor()));
        Pin {
            window, original, marked, state: Cell::new((PinView::new(area.w, area.h), area)), adjusting: Cell::new(false),
            drag: Cell::new(None), root, photo, handles, slider, percent,
        }
    });
    PINS.with_borrow_mut(|pins| pins.push(pin.clone()));
    pin.draw();
    pin.window.orderFrontRegardless();
    pin.window.makeKeyAndOrderFront(None);
    pin.draw();
    Ok(())
}

impl Pin {
    fn close(&self) {
        PINS.with_borrow_mut(|pins| pins.retain(|p| !std::ptr::eq(p.as_ref(), self)));
        KeyPanel::dismiss(self.window.clone());
    }

    fn apply(&self, (view, mut win): (PinView, Rect)) {
        let old = self.state.get().1;
        let resized = (win.w, win.h) != (old.w, old.h);
        self.window.setFrame_display(frame(win), resized);
        // AppKit 可能把窗口限制在菜单栏下方，命中和下次拖动都用实际位置。
        let actual = self.window.frame();
        win.x = actual.origin.x.round() as i32;
        win.y = (primary_height(self.window.mtm()) - actual.origin.y - actual.size.height).round() as i32;
        self.state.set((view, win));
        self.draw();
        if resized {
            self.window.invalidateShadow();
        }
    }

    fn draw(&self) {
        let (view, win) = self.state.get();
        let crop = view.shown();
        let (w, h) = view.full_size();
        let adjusting = self.adjusting.get();
        let active = self.window.isKeyWindow();
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        // 始终缩放整图，收缩时只移动裁切窗口，图内的内容保持原位。
        self.root.setFrame(rect(0., 0., win.w as f64, win.h as f64));
        self.photo.setFrame(rect(-crop.x as f64, (crop.bottom() - h) as f64, w as f64, h as f64));
        let color = if active { NSColor::controlAccentColor() } else { NSColor::separatorColor() };
        self.root.setBorderColor(Some(&color.CGColor()));
        self.root.setBorderWidth(if adjusting { 2. } else if active { 1.5 } else { 1. });
        let bounds = Rect::new(0, 0, win.w, win.h);
        for (layer, (_, p)) in self.handles.iter().zip(Handle::around(&bounds)) {
            layer.setHidden(!adjusting);
            if adjusting {
                let r = Rect::around(p, 3).clamp_into(&bounds.inflate(-2));
                layer.setFrame(rect(r.x as f64, r.y as f64, 7., 7.));
            }
        }
        CATransaction::commit();
    }

    fn input(&self, input: Input) -> bool {
        let event = match input {
            Input::Event(event) => event,
            Input::LostKey => {
                self.drag.set(None);
                self.adjusting.set(false);
                self.draw();
                return true;
            }
            Input::Command(tag) => {
                self.command(tag);
                return true;
            }
        };
        let kind = event.r#type();
        if kind == NSEventType::KeyDown {
            return self.key(event);
        }
        let (view, win) = self.state.get();
        let point = NSEvent::mouseLocation();
        let p = (point.x.floor() as i32, (primary_height(self.window.mtm()) - point.y).floor() as i32);
        let handle = || pin_handle((win.w, win.h), (p.0 - win.x, p.1 - win.y), 1.);
        match kind {
            NSEventType::LeftMouseDown | NSEventType::RightMouseDown => {
                self.window.makeKeyAndOrderFront(None);
                self.draw();
                let flags = event.modifierFlags();
                if kind == NSEventType::RightMouseDown || flags.contains(Flags::Control) {
                    NSMenu::popUpContextMenu_withEvent_forView(&self.menu(), event, &self.window.contentView().unwrap());
                } else if event.clickCount() == 2 {
                    self.close();
                } else {
                    let crop = self.adjusting.get() || flags.contains(Flags::Shift);
                    let handle = handle();
                    self.drag.set(Some(Drag { from: (view, win), handle, start: p, crop }));
                    if handle == Handle::MOVE {
                        NSCursor::closedHandCursor().set();
                    }
                }
            }
            NSEventType::LeftMouseDragged => {
                if let Some(d) = self.drag.get() {
                    let ((view, win), delta) = (d.from, (p.0 - d.start.0, p.1 - d.start.1));
                    self.apply(if d.handle == Handle::MOVE {
                        (view, Rect::new(win.x + delta.0, win.y + delta.1, win.w, win.h))
                    } else if d.crop {
                        view.crop(&win, d.handle, delta, 1.)
                    } else {
                        view.scale(&win, d.handle, delta)
                    });
                }
            }
            NSEventType::LeftMouseUp | NSEventType::MouseMoved => {
                if kind == NSEventType::LeftMouseUp {
                    self.drag.set(None);
                }
                super::select::handle_cursor(Some(handle())).set();
            }
            NSEventType::ScrollWheel if self.drag.get().is_none() => {
                let dy = event.scrollingDeltaY();
                if dy == 0. {
                    return true;
                }
                let steps = if event.hasPreciseScrollingDeltas() { dy / 30. } else { dy.signum() };
                if event.modifierFlags().contains(Flags::Command) {
                    self.opacity(self.window.alphaValue() + steps * 0.1);
                } else {
                    self.apply(view.zoom_at(&win, view.zoom * 1.1_f64.powf(steps), p));
                }
            }
            _ => return false,
        }
        true
    }

    fn key(&self, event: &NSEvent) -> bool {
        let modifiers = event.modifierFlags() & (Flags::Command | Flags::Shift | Flags::Control | Flags::Option);
        match crate::keycapture::dom_code(event.keyCode()).as_deref() {
            Some("Escape") => {
                if !event.isARepeat() {
                    if let Some(drag) = self.drag.take() {
                        self.apply(drag.from);
                    } else if self.adjusting.get() {
                        self.command(ADJUST);
                    } else {
                        self.close();
                    }
                }
            }
            Some("Enter" | "NumpadEnter") if self.adjusting.get() => self.command(ADJUST),
            Some("KeyC") if modifiers == Flags::Command => {
                if !event.isARepeat() {
                    self.command(COPY);
                }
            }
            _ => return false,
        }
        true
    }

    fn opacity(&self, alpha: f64) {
        let alpha = alpha.clamp(MIN_ALPHA, 1.);
        self.window.setAlphaValue(alpha);
        self.slider.setDoubleValue(alpha);
        self.percent.setStringValue(&NSString::from_str(&format!("{:.0}%", alpha * 100.)));
    }

    fn command(&self, tag: isize) {
        let (view, win) = self.state.get();
        match tag {
            COPY => self.export(Some(Output::Copy)),
            SAVE => match output::destination(self.window.mtm(), None, false) {
                Ok(Some(out)) => self.export(Some(out)),
                Ok(None) => {}
                Err(error) => output::failed(&Task::default(), &error),
            },
            OCR => self.export(None),
            ACTUAL => self.apply(view.zoom_at(&win, 1., (win.x + win.w / 2, win.y + win.h / 2))),
            ADJUST => {
                self.adjusting.set(!self.adjusting.get());
                self.draw();
            }
            FULL => self.apply(view.uncrop(&win)),
            OPACITY => self.opacity(self.slider.doubleValue()),
            CLOSE => self.close(),
            _ => unreachable!(),
        }
    }

    /// 只取露出的部分，缩放、透明度和边框都不影响输出。本机识别取不带标注的原图。
    fn export(&self, out: Option<Output>) {
        let (view, win) = self.state.get();
        let (source, task) = match out {
            Some(_) => (self.marked.as_ref().unwrap_or(&self.original).clone(), Task::default()),
            None => (self.original.clone(), super::accept().0),
        };
        std::thread::spawn(move || {
            let image = match source.crop(view.view) {
                Ok(image) => image,
                Err(error) => return output::failed(&task, &format!("{error:?}")),
            };
            if let Some(out) = out {
                if let Err(error) = output::send(&image, out, &task) {
                    output::failed(&task, &error);
                }
            } else if let Err(error) = super::recognize(image, None, win, &task) {
                super::failed(&task, &error);
            }
        });
    }

    fn menu(&self) -> Retained<NSMenu> {
        let mtm = self.window.mtm();
        let menu = NSMenu::new(mtm);
        menu.setAutoenablesItems(false);
        let item = |tag, label, symbol: &str, key: &str| {
            // 安全：menuItem: 接收 NSMenuItem，菜单跟踪期间回调持有钉图。
            let entry = unsafe {
                let item = NSMenuItem::initWithTitle_action_keyEquivalent(
                    NSMenuItem::alloc(mtm), &NSString::from_str(t(label)), Some(sel!(menuItem:)), &NSString::from_str(key),
                );
                item.setTarget(Some(&self.window));
                item
            };
            entry.setTag(tag);
            entry.setImage(NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(symbol), None).as_deref());
            if tag == ADJUST {
                entry.setState(self.adjusting.get() as isize);
            } else if tag == CLOSE {
                entry.setKeyEquivalentModifierMask(Flags::empty());
            }
            menu.addItem(&entry);
        };
        item(COPY, keys::PIN_COPY, "doc.on.doc", "c");
        item(SAVE, keys::PIN_SAVE, "square.and.arrow.down", "");
        item(OCR, keys::PIN_OCR, "text.viewfinder", "");
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        item(ACTUAL, keys::PIN_ACTUAL_SIZE, "1.magnifyingglass", "");
        item(ADJUST, keys::PIN_ADJUST, "crop", "");
        if self.state.get().0.cropped() {
            item(FULL, keys::PIN_SHOW_FULL, "arrow.up.left.and.arrow.down.right", "");
        }
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        let row = NSView::initWithFrame(NSView::alloc(mtm), rect(0., 0., 222., 50.));
        let name = NSTextField::labelWithString(&NSString::from_str(t(keys::UI_PREFS_OPACITY)), mtm);
        name.setFont(Some(&NSFont::systemFontOfSize(12.)));
        add(&row, &name, rect(15., 27., 143., 17.));
        add(&row, &self.percent, rect(165., 27., 46., 17.));
        add(&row, &self.slider, rect(14., 3., 194., 22.));
        let opacity = NSMenuItem::new(mtm);
        opacity.setView(Some(&row));
        menu.addItem(&opacity);
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        item(CLOSE, keys::PIN_CLOSE, "xmark", "\u{1b}");
        menu
    }
}
