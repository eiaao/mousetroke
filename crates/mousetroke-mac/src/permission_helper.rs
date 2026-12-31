//! 系统设置旁的共用授权小窗口：录屏、辅助功能、输入监控共用这一套窗口、定位与拖动交互。
//!
//! 打开系统设置权限页时显示在它旁边，提供可直接拖进列表的 `.app` 图标，不挡住列表和开关；
//! 跟随系统设置移动，切到其他应用时暂隐，授权成功或关闭系统设置后自动消失。
use crate::ocr::access::prompt_areas;
use crate::ocr::window::{add, board, clear_of, primary_height, rect, screen_of, Input, KeyPanel, LABEL_INSET};
use crate::permissions::{app_bundle_path, app_name, PermissionPage, ScreenRecording};
use block2::RcBlock;
use mousetroke_core::i18n::{keys, t, tf};
use mousetroke_core::snip::Rect;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{define_class, msg_send, AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSBox, NSBoxType, NSColor, NSCursor, NSDragOperation, NSDraggingContext, NSDraggingItem, NSDraggingSession, NSDraggingSource, NSEvent, NSEventType, NSFloatingWindowLevel, NSFont, NSImage,
    NSImageScaling, NSImageView, NSRunningApplication, NSTextField, NSTitlePosition, NSView, NSWorkspace,
};
use objc2_core_foundation::{CGPoint, CGSize};
use objc2_foundation::{ns_string, NSArray, NSObjectProtocol, NSPoint, NSRunLoop, NSRunLoopCommonModes, NSString, NSTimer, NSURL};
use std::cell::{Cell, RefCell};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const SETTINGS_BUNDLE_ID: &str = "com.apple.systempreferences";
const WIDTH: f64 = 296.0;
const PAD: f64 = 14.0;
const GAP: i32 = 12;
const TOP_ALIGN_OFFSET: i32 = 48;
const CARD_HEIGHT: f64 = 64.0;
const ICON_SIZE: f64 = 44.0;
const DRAG_THRESHOLD: f64 = 3.0;
const TICK_SECS: f64 = 0.125;
const PROBE_INTERVAL: Duration = Duration::from_millis(1500);
/// 等待系统设置首次出现的宽限拍数（60 × 125ms ≈ 7.5 秒）。
const APPEAR_GRACE_TICKS: usize = 60;
/// 系统设置消失后防抖拍数（3 × 125ms ≈ 375ms），避免切页瞬间误关。
const MISSING_DEBOUNCE_TICKS: usize = 3;

/// 单调递增的权限引导序号；用于让后发起的权限引导或新任务作废更早的异步回调。
pub(crate) struct GenerationClock(AtomicU64);

impl GenerationClock {
    pub(crate) const fn new() -> Self {
        Self(AtomicU64::new(0))
    }

    pub(crate) fn claim(&self) -> u64 {
        self.0.fetch_add(1, Ordering::AcqRel) + 1
    }

    pub(crate) fn invalidate(&self) {
        self.0.fetch_add(1, Ordering::AcqRel);
    }

    pub(crate) fn is_current(&self, generation: u64) -> bool {
        self.0.load(Ordering::Acquire) == generation
    }
}

static GENERATION: GenerationClock = GenerationClock::new();

/// 声明新一轮权限引导，使更早发起的异步回调失效。
pub(crate) fn claim_generation() -> u64 {
    GENERATION.claim()
}

/// 作废尚未落地的旧引导回调（不关闭已打开的小窗）。
pub(crate) fn invalidate_pending() {
    GENERATION.invalidate();
}

pub(crate) fn is_current_generation(generation: u64) -> bool {
    GENERATION.is_current(generation)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    ScreenRecording,
    Accessibility,
    InputMonitoring,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    /// 小窗口在系统设置右侧：列表在左边。
    Right,
    /// 小窗口在系统设置左侧：列表在右边。
    Left,
    /// 小窗口在系统设置上下或其他退避位置：列表在旁边。
    Beside,
}

#[derive(Debug, PartialEq, Eq)]
struct CopyText {
    title: String,
    body: &'static str,
    note: &'static str,
}

fn copy_for(kind: Kind, page: PermissionPage, side: Side, app: &str) -> CopyText {
    let title = match kind {
        Kind::ScreenRecording => tf(keys::MAC_PERMISSION_HELPER_TITLE_SCREEN, &[("app", app)]),
        Kind::Accessibility if page == PermissionPage::DeviceControl => tf(keys::MAC_PERMISSION_HELPER_TITLE_DEVICE_CONTROL, &[("app", app)]),
        Kind::Accessibility => tf(keys::MAC_PERMISSION_HELPER_TITLE_ACCESSIBILITY, &[("app", app)]),
        Kind::InputMonitoring => tf(keys::MAC_PERMISSION_HELPER_TITLE_INPUT_MONITORING, &[("app", app)]),
    };
    let checkbox = kind == Kind::Accessibility && page == PermissionPage::Checkbox;
    let body_key = match (side, checkbox) {
        (Side::Right, false) => keys::MAC_PERMISSION_HELPER_DRAG_LEFT,
        (Side::Left, false) => keys::MAC_PERMISSION_HELPER_DRAG_RIGHT,
        (Side::Beside, false) => keys::MAC_PERMISSION_HELPER_DRAG_BESIDE,
        (Side::Right, true) => keys::MAC_PERMISSION_HELPER_DRAG_LEFT_CHECKBOX,
        (Side::Left, true) => keys::MAC_PERMISSION_HELPER_DRAG_RIGHT_CHECKBOX,
        (Side::Beside, true) => keys::MAC_PERMISSION_HELPER_DRAG_BESIDE_CHECKBOX,
    };
    let note_key = match kind {
        Kind::ScreenRecording => keys::MAC_PERMISSION_HELPER_SCREEN_NOTE,
        Kind::Accessibility | Kind::InputMonitoring => keys::MAC_PERMISSION_HELPER_ACCESS_NOTE,
    };
    CopyText { title, body: t(body_key), note: t(note_key) }
}

/// 计算小窗口紧邻系统设置的位置：优先放右侧、其次左侧、再下/上方，尽量不压住系统设置与系统提示窗。
fn place_beside(settings: Rect, (w, h): (i32, i32), screen: Rect, prompts: &[Rect], user_offset: Option<(i32, i32)>) -> (Rect, Side) {
    if let Some((dx, dy)) = user_offset {
        let raw = Rect::new(settings.x + dx, settings.y + dy, w, h);
        let r = raw.clamp_into(&screen);
        // 偏移被夹回屏内后若压住系统设置，则放弃该偏移重新避让，避免盖住列表和开关。
        if r == raw || r.intersect(&settings).is_none() {
            let side = if r.x >= settings.right() - 20 {
                Side::Right
            } else if r.right() <= settings.x + 20 {
                Side::Left
            } else {
                Side::Beside
            };
            return (r, side);
        }
    }
    let inside = |r: Rect| r.x >= screen.x && r.y >= screen.y && r.right() <= screen.right() && r.bottom() <= screen.bottom();
    let free_of_prompts = |r: Rect| prompts.iter().all(|p| r.intersect(p).is_none());
    let max_y = (screen.bottom() - h - GAP).max(screen.y);
    let y = (settings.y + TOP_ALIGN_OFFSET).clamp(screen.y + GAP.min(max_y - screen.y), max_y);
    let align_right_x = (settings.right() - w).clamp(screen.x, (screen.right() - w).max(screen.x));
    let candidates = [
        (Rect::new(settings.right() + GAP, y, w, h), Side::Right),
        (Rect::new(settings.x - GAP - w, y, w, h), Side::Left),
        (Rect::new(align_right_x, settings.bottom() + GAP, w, h), Side::Beside),
        (Rect::new(align_right_x, settings.y - GAP - h, w, h), Side::Beside),
    ];
    // 先找既在屏内、不压系统设置、又不压系统提示窗的候选；左右两栏若被提示窗压到可沿竖直方向微调
    for (base, side) in candidates {
        if !inside(base) || base.intersect(&settings).is_some() {
            continue;
        }
        if free_of_prompts(base) {
            return (base, side);
        }
        if matches!(side, Side::Right | Side::Left) {
            let shifted = prompts
                .iter()
                .flat_map(|p| [p.bottom() + 8, p.y - 8 - h])
                .map(|sy| Rect::new(base.x, sy, w, h))
                .filter(|r| inside(*r) && r.intersect(&settings).is_none() && free_of_prompts(*r))
                .min_by_key(|r| (r.y - base.y).abs());
            if let Some(best) = shifted {
                return (best, side);
            }
        }
    }
    // 所有清晰位都压到系统提示窗时，仍优先不压系统设置本身
    for (base, side) in candidates {
        if inside(base) && base.intersect(&settings).is_none() {
            return (base, side);
        }
    }
    // 极端小屏（系统设置铺满宽高）：贴屏幕左下角（压侧边栏而非右侧应用列表与开关），并避让系统提示
    let fallback = Rect::new(screen.x + 16, (screen.bottom() - h - 16).max(screen.y), w, h).clamp_into(&screen);
    (clear_of(fallback, screen, prompts), Side::Beside)
}

#[derive(Debug, PartialEq, Eq)]
enum Action {
    Keep,
    Move { frame: Rect, side: Side, show: bool },
    Hide,
    Close { granted: bool },
}

#[derive(Default)]
struct Tracker {
    seen_settings: bool,
    waiting_ticks: usize,
    missing_ticks: usize,
    last_settings: Option<Rect>,
    last_placed: Option<Rect>,
    last_side: Option<Side>,
    user_offset: Option<(i32, i32)>,
}

impl Tracker {
    #[allow(clippy::too_many_arguments)]
    fn step(
        &mut self,
        granted: bool,
        settings: Option<Rect>,
        frontmost_relevant: bool,
        actual_window: Option<Rect>,
        size: (i32, i32),
        screen: Option<Rect>,
        prompts: &[Rect],
    ) -> Action {
        if granted {
            return Action::Close { granted: true };
        }
        if let Some(s) = settings {
            self.seen_settings = true;
            self.missing_ticks = 0;
            if let (Some(actual), Some(placed), Some(prev_s)) = (actual_window, self.last_placed, self.last_settings) {
                if (actual.x - placed.x).abs() > 2 || (actual.y - placed.y).abs() > 2 {
                    self.user_offset = Some((actual.x - prev_s.x, actual.y - prev_s.y));
                }
            }
            self.last_settings = Some(s);
            if !frontmost_relevant {
                return Action::Hide;
            }
            let Some(screen) = screen else { return Action::Keep };
            let (frame, side) = place_beside(s, size, screen, prompts, self.user_offset);
            let already_visible = actual_window.is_some();
            let unchanged = already_visible
                && self.last_placed == Some(frame)
                && self.last_side == Some(side)
                && actual_window.is_some_and(|a| (a.x - frame.x).abs() <= 2 && (a.y - frame.y).abs() <= 2 && a.w == frame.w && a.h == frame.h);
            self.last_placed = Some(frame);
            self.last_side = Some(side);
            if unchanged {
                return Action::Keep;
            }
            return Action::Move { frame, side, show: !already_visible };
        }
        if self.seen_settings {
            self.missing_ticks += 1;
            if self.missing_ticks >= MISSING_DEBOUNCE_TICKS {
                return Action::Close { granted: false };
            }
        } else {
            self.waiting_ticks += 1;
            if self.waiting_ticks >= APPEAR_GRACE_TICKS {
                return Action::Close { granted: false };
            }
        }
        Action::Keep
    }
}

struct DragIvars {
    bundle_url: Retained<NSURL>,
    icon: Retained<NSImage>,
    drag_start: Cell<Option<CGPoint>>,
    dragging: Cell<bool>,
}

define_class!(
    // 安全：NSView 子类仅在主线程创建和响应鼠标事件，并实现 NSDraggingSource 协议。
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = DragIvars]
    struct DragAppView;

    unsafe impl NSObjectProtocol for DragAppView {}

    unsafe impl NSDraggingSource for DragAppView {
        #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
        fn dragging_session_mask(&self, _session: &NSDraggingSession, _context: NSDraggingContext) -> NSDragOperation {
            NSDragOperation::Copy | NSDragOperation::Link | NSDragOperation::Generic
        }

        #[unsafe(method(ignoreModifierKeysForDraggingSession:))]
        fn ignore_modifiers(&self, _session: &NSDraggingSession) -> bool {
            true
        }

        #[unsafe(method(draggingSession:endedAtPoint:operation:))]
        fn dragging_ended(&self, _session: &NSDraggingSession, _point: NSPoint, _op: NSDragOperation) {
            self.ivars().dragging.set(false);
        }
    }

    impl DragAppView {
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseDownCanMoveWindow))]
        fn mouse_down_can_move_window(&self) -> bool {
            false
        }

        #[unsafe(method(hitTest:))]
        fn hit_test(&self, point: NSPoint) -> *mut NSView {
            // `point` 在父视图坐标系里；命中卡片任意位置都直接交给本视图处理拖拽，不让子图标或标签吃掉事件。
            let frame = self.frame();
            let inside = point.x >= frame.origin.x
                && point.x <= frame.origin.x + frame.size.width
                && point.y >= frame.origin.y
                && point.y <= frame.origin.y + frame.size.height;
            if inside {
                self as *const Self as *mut NSView
            } else {
                std::ptr::null_mut()
            }
        }

        #[unsafe(method(resetCursorRects))]
        fn reset_cursor_rects(&self) {
            self.addCursorRect_cursor(self.bounds(), &NSCursor::openHandCursor());
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            self.ivars().drag_start.set(Some(event.locationInWindow()));
            self.ivars().dragging.set(false);
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            if self.ivars().dragging.get() {
                return;
            }
            if let Some(start) = self.ivars().drag_start.get() {
                let now = event.locationInWindow();
                if (now.x - start.x).hypot(now.y - start.y) < DRAG_THRESHOLD {
                    return;
                }
            }
            let item = NSDraggingItem::initWithPasteboardWriter(
                NSDraggingItem::alloc(),
                ProtocolObject::from_ref(&*self.ivars().bundle_url),
            );
            let bounds = self.bounds();
            let icon_frame = rect(10.0, (bounds.size.height - ICON_SIZE) / 2.0, ICON_SIZE, ICON_SIZE);
            // 安全：NSImage 是 NSDraggingItem.setDraggingFrame:contents: 接受的标准内容对象。
            unsafe {
                let contents: &AnyObject = &*(&*self.ivars().icon as *const NSImage as *const AnyObject);
                item.setDraggingFrame_contents(icon_frame, Some(contents));
            }
            let items = NSArray::from_retained_slice(&[item]);
            self.ivars().dragging.set(true);
            let _ = self.beginDraggingSessionWithItems_event_source(&items, event, ProtocolObject::from_ref(self));
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _event: &NSEvent) {
            self.ivars().drag_start.set(None);
        }
    }
);

impl DragAppView {
    fn new(mtm: MainThreadMarker, bundle: &Path, app: &str, width: f64) -> Retained<Self> {
        let path_str = NSString::from_str(&bundle.to_string_lossy());
        let bundle_url = NSURL::fileURLWithPath(&path_str);
        let icon = NSWorkspace::sharedWorkspace().iconForFile(&path_str);
        icon.setSize(CGSize::new(ICON_SIZE, ICON_SIZE));
        let frame = rect(0.0, 0.0, width, CARD_HEIGHT);
        let this = Self::alloc(mtm).set_ivars(DragIvars {
            bundle_url,
            icon: icon.clone(),
            drag_start: Cell::new(None),
            dragging: Cell::new(false),
        });
        // 安全：NSView 的指定初始化器。
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };

        let card = NSBox::new(mtm);
        card.setBoxType(NSBoxType::Custom);
        card.setTitlePosition(NSTitlePosition::NoTitle);
        card.setContentViewMargins(CGSize::new(0.0, 0.0));
        card.setCornerRadius(8.0);
        card.setBorderWidth(1.0);
        card.setBorderColor(&NSColor::separatorColor());
        card.setFillColor(&NSColor::controlBackgroundColor());
        add(&view, &card, frame);

        let image = NSImageView::imageViewWithImage(&icon, mtm);
        image.setEditable(false);
        image.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
        add(&card, &image, rect(10.0, (CARD_HEIGHT - ICON_SIZE) / 2.0, ICON_SIZE, ICON_SIZE));

        let text_x = 10.0 + ICON_SIZE + 10.0 - LABEL_INSET;
        let text_w = (width - text_x - 10.0).max(80.0);
        let name_label = NSTextField::labelWithString(&NSString::from_str(app), mtm);
        name_label.setFont(Some(&NSFont::boldSystemFontOfSize(13.0)));
        name_label.setSelectable(false);
        let hint_label = NSTextField::labelWithString(&NSString::from_str(t(keys::MAC_PERMISSION_HELPER_DRAG_HINT)), mtm);
        hint_label.setFont(Some(&NSFont::systemFontOfSize(11.0)));
        hint_label.setTextColor(Some(&NSColor::secondaryLabelColor()));
        hint_label.setSelectable(false);
        add(&card, &name_label, rect(text_x, CARD_HEIGHT - 28.0, text_w, 18.0));
        add(&card, &hint_label, rect(text_x, 12.0, text_w, 16.0));
        view
    }

    fn is_dragging(&self) -> bool {
        self.ivars().dragging.get()
    }
}

struct Helper {
    kind: Kind,
    generation: u64,
    page: PermissionPage,
    app: String,
    side: Side,
    window: Retained<KeyPanel>,
    title: Retained<NSTextField>,
    drag: Option<Retained<DragAppView>>,
    body: Retained<NSTextField>,
    note: Retained<NSTextField>,
    tracker: Tracker,
    timer: Option<Retained<NSTimer>>,
    next_probe: Instant,
    probe: Option<mpsc::Receiver<bool>>,
}

thread_local! {
    static HELPER: RefCell<Option<Helper>> = const { RefCell::new(None) };
}

/// 系统设置当前是否为前台应用（用于判断本次新系统提示是否刚带出系统设置）。
pub(crate) fn settings_frontmost() -> bool {
    NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .and_then(|app| app.bundleIdentifier())
        .is_some_and(|id| id.to_string() == SETTINGS_BUNDLE_ID)
}

fn settings_window() -> Option<Rect> {
    let apps = NSRunningApplication::runningApplicationsWithBundleIdentifier(ns_string!(SETTINGS_BUNDLE_ID));
    let mut best: Option<(f64, Rect)> = None;
    for app in apps.iter() {
        let pid = app.processIdentifier();
        if pid <= 0 {
            continue;
        }
        for w in crate::targeting::windows_of_pid(pid as u32) {
            if w.layer == 0 && w.bounds.w >= 200.0 && w.bounds.h >= 200.0 {
                let area = w.bounds.w * w.bounds.h;
                let r = Rect::new(w.bounds.x as i32, w.bounds.y as i32, w.bounds.w as i32, w.bounds.h as i32);
                if best.is_none_or(|(best_area, _)| area > best_area) {
                    best = Some((area, r));
                }
            }
        }
    }
    best.map(|(_, r)| r)
}

fn is_relevant_frontmost_bundle(id: &str) -> bool {
    matches!(
        id,
        SETTINGS_BUNDLE_ID
            | "com.apple.SecurityAgent"
            | "com.apple.accessibility.universalAccessAuthWarn"
            | "com.apple.coreservices.uiagent"
            | crate::update_helpers::BUNDLE_ID
    )
}

fn frontmost_relevant(dragging: bool) -> bool {
    if dragging {
        return true;
    }
    let Some(app) = NSWorkspace::sharedWorkspace().frontmostApplication() else {
        return true;
    };
    if app.processIdentifier() == std::process::id() as i32 {
        return true;
    }
    let id = app.bundleIdentifier().map(|s| s.to_string()).unwrap_or_default();
    is_relevant_frontmost_bundle(&id)
}

/// 在系统设置旁边打开共用拖动授权小窗口，并声明新一轮权限引导。
#[allow(dead_code)]
pub(crate) fn show(mtm: MainThreadMarker, kind: Kind) -> Result<(), String> {
    let generation = claim_generation();
    show_for_generation(mtm, kind, generation)
}

/// 仅在 `generation` 仍是最新权限引导时打开小窗口，避免迟到回调覆盖后开的辅助功能小窗。
pub(crate) fn show_for_generation(mtm: MainThreadMarker, kind: Kind, generation: u64) -> Result<(), String> {
    if !is_current_generation(generation) {
        return Ok(());
    }
    close();
    let page = PermissionPage::current();
    let app = app_name();
    let bundle = app_bundle_path();
    let side = Side::Right;
    let copy = copy_for(kind, page, side, &app);

    let window = KeyPanel::new(mtm, rect(0.0, 0.0, 1.0, 1.0), false, on_input);
    window.setLevel(NSFloatingWindowLevel);
    window.setHasShadow(true);
    window.setMovableByWindowBackground(true);

    let title = NSTextField::wrappingLabelWithString(&NSString::from_str(&copy.title), mtm);
    title.setFont(Some(&NSFont::boldSystemFontOfSize(13.0)));
    title.setSelectable(false);

    let drag = bundle.as_deref().map(|path| DragAppView::new(mtm, path, &app, WIDTH - 2.0 * PAD));

    let body = NSTextField::wrappingLabelWithString(&NSString::from_str(copy.body), mtm);
    body.setFont(Some(&NSFont::systemFontOfSize(12.0)));
    body.setTextColor(Some(&NSColor::labelColor()));
    body.setSelectable(false);

    let note = NSTextField::wrappingLabelWithString(&NSString::from_str(copy.note), mtm);
    note.setFont(Some(&NSFont::systemFontOfSize(11.0)));
    note.setTextColor(Some(&NSColor::secondaryLabelColor()));
    note.setSelectable(false);

    let mut helper = Helper {
        kind,
        generation,
        page,
        app,
        side,
        window,
        title,
        drag,
        body,
        note,
        tracker: Tracker::default(),
        timer: None,
        next_probe: Instant::now() + PROBE_INTERVAL,
        probe: None,
    };
    let size = layout(&helper, mtm);
    place_initial(&mut helper, size, mtm)?;
    helper.window.orderFrontRegardless();

    let block = RcBlock::new(move |_timer: std::ptr::NonNull<NSTimer>| {
        let _ = catch_unwind(AssertUnwindSafe(|| tick(mtm)));
    });
    // 安全：定时器只在主线程 common modes 触发；close() 时会 invalidate 并清除。
    let timer: Retained<NSTimer> = unsafe { NSTimer::timerWithTimeInterval_repeats_block(TICK_SECS, true, &block) };
    unsafe { NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes) };
    helper.timer = Some(timer);

    HELPER.with(|slot| *slot.borrow_mut() = Some(helper));
    Ok(())
}

fn layout(helper: &Helper, mtm: MainThreadMarker) -> (i32, i32) {
    let board: Retained<NSBox> = board(mtm);
    let close = helper.window.close_button(t(keys::SNIP_CLOSE), 0);
    let close_size = close.frame().size;
    let title_w = WIDTH - 2.0 * PAD - close_size.width - 8.0 + LABEL_INSET;
    let text_w = WIDTH - 2.0 * PAD + LABEL_INSET;
    let measure = |label: &NSTextField, width: f64| {
        label.setPreferredMaxLayoutWidth(width);
        label.sizeThatFits(CGSize::new(width, f64::MAX)).height.ceil()
    };
    let title_h = measure(&helper.title, title_w).max(close_size.height);
    let card_block = if helper.drag.is_some() { CARD_HEIGHT + 10.0 } else { 0.0 };
    let body_h = measure(&helper.body, text_w);
    let note_h = measure(&helper.note, text_w);
    let total = 2.0 * PAD + title_h + 10.0 + card_block + body_h + 8.0 + note_h;

    helper.window.setContentView(Some(&board));
    let mut y = PAD;
    add(&board, &helper.note, rect(PAD - LABEL_INSET, y, text_w, note_h));
    y += note_h + 8.0;
    add(&board, &helper.body, rect(PAD - LABEL_INSET, y, text_w, body_h));
    y += body_h + 10.0;
    if let Some(drag) = &helper.drag {
        add(&board, drag, rect(PAD, y, WIDTH - 2.0 * PAD, CARD_HEIGHT));
    }
    add(&board, &helper.title, rect(PAD - LABEL_INSET, total - PAD - title_h, title_w, title_h));
    add(&board, &close, rect(WIDTH - PAD - close_size.width, total - PAD - close_size.height, close_size.width, close_size.height));
    (WIDTH as i32, total.ceil() as i32)
}

fn place_initial(helper: &mut Helper, size: (i32, i32), mtm: MainThreadMarker) -> Result<(), String> {
    let monitors = crate::preset_actions::monitors(mtm)?;
    let primary = primary_height(mtm);
    let prompts = prompt_areas();
    if let Some(settings) = settings_window() {
        if let Some(screen) = screen_of(settings, &monitors) {
            let (mut target, side) = place_beside(settings, size, screen, &prompts, None);
            if helper.side != side {
                let size = apply_side(helper, side, mtm);
                target = place_beside(settings, size, screen, &prompts, None).0;
            }
            helper.tracker.seen_settings = true;
            helper.tracker.last_settings = Some(settings);
            helper.tracker.last_placed = Some(target);
            helper.tracker.last_side = Some(helper.side);
            helper.window.setFrame_display(rect(target.x as f64, primary - target.bottom() as f64, target.w as f64, target.h as f64), true);
            return Ok(());
        }
    }
    let mouse = objc2_app_kit::NSEvent::mouseLocation();
    let at = Rect::new(mouse.x as i32, (primary - mouse.y) as i32, 1, 1);
    let screen = screen_of(at, &monitors).ok_or("No screens available")?;
    let corner = Rect::new(screen.right() - size.0 - 16, screen.y + 48, size.0, size.1);
    let at = clear_of(corner, screen, &prompts);
    helper.window.setFrame_display(rect(at.x as f64, primary - at.bottom() as f64, size.0 as f64, size.1 as f64), true);
    Ok(())
}

fn apply_side(helper: &mut Helper, side: Side, mtm: MainThreadMarker) -> (i32, i32) {
    helper.side = side;
    let copy = copy_for(helper.kind, helper.page, side, &helper.app);
    helper.body.setStringValue(&NSString::from_str(copy.body));
    layout(helper, mtm)
}

/// 输入监控兜底在预检为真但事件 tap 仍未装好时不能提前认为已就绪：有引擎运行状态时以实际监听为准。
fn input_monitoring_granted(preflight: bool, engine_active: Option<bool>) -> bool {
    match engine_active {
        Some(active) => active,
        None => preflight,
    }
}

fn spawn_probe(kind: Kind, taps_active: bool) -> Option<mpsc::Receiver<bool>> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("perm-helper-probe".into())
        .spawn(move || {
            let granted = match kind {
                Kind::ScreenRecording => ScreenRecording::check_fresh() == Ok(ScreenRecording::Granted),
                Kind::Accessibility => crate::permissions::check_fresh().is_some_and(|p| p.accessibility),
                Kind::InputMonitoring => {
                    let engine_active = if taps_active {
                        Some(true)
                    } else if crate::instance::engine_pid() == Some(std::process::id()) {
                        Some(false)
                    } else {
                        crate::instance::input_state().map(|(_, active)| active)
                    };
                    let preflight = engine_active.is_none()
                        && crate::permissions::check_fresh().is_some_and(|p| p.input_monitoring);
                    input_monitoring_granted(preflight, engine_active)
                }
            };
            let _ = tx.send(granted);
        })
        .ok()
        .map(|_| rx)
}

fn finish_close_with(
    kind: Kind,
    granted: bool,
    still_current: impl Fn() -> bool,
    final_screen_check: impl FnOnce() -> bool,
    notify: impl FnOnce(String),
) {
    if kind != Kind::ScreenRecording || !still_current() {
        return;
    }
    if granted || (final_screen_check() && still_current()) {
        crate::log!("录屏权限已允许，关闭拖动引导");
        notify(t(keys::OCR_ACCESS_READY).into());
    }
}

fn tick(mtm: MainThreadMarker) {
    let outcome = HELPER.with(|slot| {
        let mut borrow = slot.borrow_mut();
        let helper = borrow.as_mut()?;
        let mut granted = false;
        if let Some(rx) = &helper.probe {
            match rx.try_recv() {
                Ok(v) => {
                    granted = v;
                    helper.probe = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => helper.probe = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let now = Instant::now();
        if !granted && helper.probe.is_none() && now >= helper.next_probe {
            helper.next_probe = now + PROBE_INTERVAL;
            let taps_active = crate::events::active();
            helper.probe = spawn_probe(helper.kind, taps_active);
        }
        let dragging = helper.drag.as_ref().is_some_and(|d| d.is_dragging());
        if dragging && !granted {
            return None;
        }
        let settings = settings_window();
        let primary = primary_height(mtm);
        let frame = helper.window.frame();
        let actual = if helper.window.isVisible() {
            Some(Rect::new(
                frame.origin.x as i32,
                (primary - frame.origin.y - frame.size.height) as i32,
                frame.size.width.round() as i32,
                frame.size.height.round() as i32,
            ))
        } else {
            None
        };
        let size = (frame.size.width.round() as i32, frame.size.height.round() as i32);
        let screen = settings.and_then(|s| crate::preset_actions::monitors(mtm).ok().and_then(|m| screen_of(s, &m)));
        let prompts = prompt_areas();
        let action = helper.tracker.step(granted, settings, frontmost_relevant(dragging), actual, size, screen, &prompts);
        match action {
            Action::Keep => None,
            Action::Hide => {
                if helper.window.isVisible() {
                    helper.window.orderOut(None);
                }
                None
            }
            Action::Move { frame: target, side, show } => {
                // 方向和内容不变时绝不重建内容视图与拖动源，仅改窗口位置，避免打断拖动。
                let target = if helper.side != side {
                    let new_size = apply_side(helper, side, mtm);
                    if new_size != size {
                        if let (Some(s), Some(sc)) = (settings, screen) {
                            let (t, _) = place_beside(s, new_size, sc, &prompts, helper.tracker.user_offset);
                            helper.tracker.last_placed = Some(t);
                            t
                        } else {
                            Rect::new(target.x, target.y, new_size.0, new_size.1)
                        }
                    } else {
                        target
                    }
                } else {
                    target
                };
                let desired = rect(target.x as f64, primary - target.bottom() as f64, target.w as f64, target.h as f64);
                let cur = helper.window.frame();
                if (cur.origin.x - desired.origin.x).abs() > 0.5
                    || (cur.origin.y - desired.origin.y).abs() > 0.5
                    || (cur.size.width - desired.size.width).abs() > 0.5
                    || (cur.size.height - desired.size.height).abs() > 0.5
                {
                    helper.window.setFrame_display(desired, true);
                    helper.window.invalidateShadow();
                }
                if show && !helper.window.isVisible() {
                    helper.window.orderFrontRegardless();
                }
                None
            }
            Action::Close { granted } => Some((helper.kind, helper.generation, granted)),
        }
    });
    if let Some((kind, generation, granted)) = outcome {
        close();
        if kind == Kind::ScreenRecording {
            if granted {
                finish_close_with(kind, true, || is_current_generation(generation), || false, |msg| crate::ocr::toast(msg, 3500));
            } else {
                // 用户打开开关后若立即关闭系统设置，375ms 关窗可能早于 1.5s 探针：后台核对一次最终状态，并在提示前复核引导序号。
                let _ = std::thread::Builder::new().name("perm-helper-final-check".into()).spawn(move || {
                    finish_close_with(
                        kind,
                        false,
                        || is_current_generation(generation),
                        || ScreenRecording::check_fresh() == Ok(ScreenRecording::Granted),
                        |msg| crate::ocr::toast(msg, 3500),
                    );
                });
            }
        }
    }
}

pub(crate) fn close() {
    if let Some(mut helper) = HELPER.with(|slot| slot.borrow_mut().take()) {
        if let Some(timer) = helper.timer.take() {
            timer.invalidate();
        }
        KeyPanel::dismiss(helper.window);
    }
}

fn on_input(input: Input) -> bool {
    match input {
        Input::Command(_) => close(),
        Input::Event(event) => return event.r#type() == NSEventType::RightMouseDown,
        Input::LostKey => {}
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect::new(0, 25, 1440, 875);
    const HELPER_SIZE: (i32, i32) = (296, 220);

    #[test]
    fn helper_places_right_of_settings_by_default_and_flips_when_cramped() {
        // 系统设置居中：默认放右侧，列表在左边，完全不重叠
        let centered = Rect::new(360, 120, 715, 620);
        let (pos, side) = place_beside(centered, HELPER_SIZE, SCREEN, &[], None);
        assert_eq!(side, Side::Right);
        assert_eq!(pos.x, centered.right() + GAP);
        assert!(pos.intersect(&centered).is_none());
        assert_eq!(pos.intersect(&SCREEN), Some(pos));

        // 系统设置贴着屏幕右边：右侧放不下，自动切到左侧（列表在右边），仍不重叠
        let right_edge = Rect::new(720, 120, 715, 620);
        let (pos, side) = place_beside(right_edge, HELPER_SIZE, SCREEN, &[], None);
        assert_eq!(side, Side::Left);
        assert_eq!(pos.right(), right_edge.x - GAP);
        assert!(pos.intersect(&right_edge).is_none());

        // 系统设置几乎占满宽度，但下面有空：放到下方，不挡住列表和开关
        let wide = Rect::new(100, 80, 1240, 500);
        let (pos, side) = place_beside(wide, HELPER_SIZE, SCREEN, &[], None);
        assert_eq!(side, Side::Beside);
        assert_eq!(pos.y, wide.bottom() + GAP);
        assert!(pos.intersect(&wide).is_none());
    }

    #[test]
    fn helper_avoids_system_prompts_and_respects_user_drag_offset() {
        let settings = Rect::new(360, 120, 715, 620);
        // 右侧正好被系统提示窗挡住：竖直挪开，仍在系统设置右侧且不压提示窗
        let prompt = Rect::new(1080, 140, 320, 180);
        let (pos, side) = place_beside(settings, HELPER_SIZE, SCREEN, &[prompt], None);
        assert_eq!(side, Side::Right);
        assert!(pos.intersect(&prompt).is_none());
        assert!(pos.intersect(&settings).is_none());

        // 用户手动把小窗口拖到某个偏移，系统设置再移动时保持相对偏移跟随，且不超出屏幕
        let moved_settings = Rect::new(380, 160, 715, 620);
        let (pos, side) = place_beside(moved_settings, HELPER_SIZE, SCREEN, &[], Some((730, 80)));
        assert_eq!(side, Side::Right);
        assert_eq!((pos.x, pos.y), (380 + 730, 160 + 80));
        let near_edge = Rect::new(420, 160, 715, 620);
        let (clamped, _) = place_beside(near_edge, HELPER_SIZE, SCREEN, &[], Some((730, 80)));
        assert_eq!(clamped.right(), SCREEN.right());
    }

    #[test]
    fn tracker_follows_hides_and_closes_on_grant_or_settings_close() {
        let mut tracker = Tracker::default();
        let settings = Rect::new(360, 120, 715, 620);
        // 系统设置尚未打开时宽限等待
        assert_eq!(tracker.step(false, None, true, None, HELPER_SIZE, Some(SCREEN), &[]), Action::Keep);
        // 系统设置出现：紧邻其右侧
        let Action::Move { frame: first, side, show } = tracker.step(false, Some(settings), true, None, HELPER_SIZE, Some(SCREEN), &[]) else {
            panic!("expected Move");
        };
        assert_eq!((side, show), (Side::Right, true));
        // 系统设置右移：小窗口同步右移
        let shifted = Rect::new(400, 140, 715, 620);
        let Action::Move { frame: second, .. } = tracker.step(false, Some(shifted), true, Some(first), HELPER_SIZE, Some(SCREEN), &[]) else {
            panic!("expected Move");
        };
        assert_eq!((second.x - first.x, second.y - first.y), (40, 20));
        // 切到无关应用：暂隐
        assert_eq!(tracker.step(false, Some(shifted), false, Some(second), HELPER_SIZE, Some(SCREEN), &[]), Action::Hide);
        // 切回系统设置：重现
        assert!(matches!(tracker.step(false, Some(shifted), true, None, HELPER_SIZE, Some(SCREEN), &[]), Action::Move { show: true, .. }));
        // 系统设置关闭：防抖后自动消失，不弹已就绪提示
        for _ in 0..MISSING_DEBOUNCE_TICKS - 1 {
            assert_eq!(tracker.step(false, None, true, Some(second), HELPER_SIZE, Some(SCREEN), &[]), Action::Keep);
        }
        assert_eq!(tracker.step(false, None, true, Some(second), HELPER_SIZE, Some(SCREEN), &[]), Action::Close { granted: false });

        // 授权成功：立即关闭并通知已就绪
        let mut tracker2 = Tracker::default();
        assert_eq!(tracker2.step(true, Some(settings), true, None, HELPER_SIZE, Some(SCREEN), &[]), Action::Close { granted: true });
    }

    #[test]
    fn copy_uses_actual_app_name_direction_and_os_version() {
        let screen_right = copy_for(Kind::ScreenRecording, PermissionPage::DeviceControl, Side::Right, "MousetrokeCircleDrill");
        assert!(screen_right.title.contains("MousetrokeCircleDrill"));
        assert!(!screen_right.title.contains("{app}"));
        assert_eq!(screen_right.body, t(keys::MAC_PERMISSION_HELPER_DRAG_LEFT));
        assert_eq!(screen_right.note, t(keys::MAC_PERMISSION_HELPER_SCREEN_NOTE));

        let screen_left = copy_for(Kind::ScreenRecording, PermissionPage::DeviceControl, Side::Left, "MousetrokeCircleDrill");
        assert_eq!(screen_left.body, t(keys::MAC_PERMISSION_HELPER_DRAG_RIGHT));

        let old_ax = copy_for(Kind::Accessibility, PermissionPage::Checkbox, Side::Right, "Mousetroke");
        assert_eq!(old_ax.body, t(keys::MAC_PERMISSION_HELPER_DRAG_LEFT_CHECKBOX));
        assert_eq!(old_ax.note, t(keys::MAC_PERMISSION_HELPER_ACCESS_NOTE));

        let dev_ctrl = copy_for(Kind::Accessibility, PermissionPage::DeviceControl, Side::Beside, "MousetrokeCircleDrill");
        assert!(dev_ctrl.title.contains("MousetrokeCircleDrill"));
        assert_eq!(dev_ctrl.body, t(keys::MAC_PERMISSION_HELPER_DRAG_BESIDE));
    }

    #[test]
    fn stationary_helper_keeps_view_intact_instead_of_rebuilding_each_tick() {
        let mut tracker = Tracker::default();
        let settings = Rect::new(360, 120, 715, 620);
        let Action::Move { frame: first, .. } = tracker.step(false, Some(settings), true, None, HELPER_SIZE, Some(SCREEN), &[]) else {
            panic!("first tick should place window");
        };
        // 静止不动时下一拍应返回 Keep，不能每拍重建视图打断拖动
        assert_eq!(
            tracker.step(false, Some(settings), true, Some(first), HELPER_SIZE, Some(SCREEN), &[]),
            Action::Keep,
        );
    }

    #[test]
    fn clamped_user_offset_re_avoids_settings_instead_of_covering_switches() {
        // 用户手动移窗后再把系统设置拖到屏幕右缘：偏移被夹回屏内会盖住设置右侧开关，应切回左侧避让
        let right_edge = Rect::new(720, 120, 715, 620);
        let (pos, side) = place_beside(right_edge, HELPER_SIZE, SCREEN, &[], Some((730, 80)));
        assert_eq!(side, Side::Left);
        assert!(pos.intersect(&right_edge).is_none(), "不能压住系统设置列表和开关: {pos:?}");
    }

    #[test]
    fn frontmost_whitelist_matches_actual_macos_system_agent_bundle_ids() {
        assert!(is_relevant_frontmost_bundle("com.apple.systempreferences"));
        assert!(is_relevant_frontmost_bundle("com.apple.SecurityAgent"));
        assert!(is_relevant_frontmost_bundle("com.apple.accessibility.universalAccessAuthWarn"));
        assert!(is_relevant_frontmost_bundle("com.apple.coreservices.uiagent"));
        assert!(!is_relevant_frontmost_bundle("com.apple.universalaccessAuthWarn"));
        assert!(!is_relevant_frontmost_bundle("com.apple.CoreServicesUIAgent"));
        assert!(!is_relevant_frontmost_bundle("com.apple.Safari"));
    }

    #[test]
    fn closing_when_settings_disappears_checks_final_screen_grant_and_respects_tap_state() {
        let mut toasts = Vec::new();
        // 授权后很快关闭系统设置（granted=false 但最终核对已授权且序号仍有效）：仍要弹出就绪提示
        finish_close_with(Kind::ScreenRecording, false, || true, || true, |msg| toasts.push(msg));
        assert_eq!(toasts, vec![t(keys::OCR_ACCESS_READY)]);

        // 补查期间若已被新一轮识别或权限请求替代（序号失效）：不得补发旧就绪提示
        toasts.clear();
        let current = Cell::new(true);
        finish_close_with(
            Kind::ScreenRecording,
            false,
            || current.get(),
            || {
                current.set(false);
                true
            },
            |msg| toasts.push(msg),
        );
        assert!(toasts.is_empty());

        // 未授权就关闭系统设置：不弹就绪提示
        finish_close_with(Kind::ScreenRecording, false, || true, || false, |msg| toasts.push(msg));
        assert!(toasts.is_empty());

        // 辅助功能小窗关闭不走录屏就绪提示
        finish_close_with(Kind::Accessibility, false, || true, || true, |msg| toasts.push(msg));
        assert!(toasts.is_empty());

        // 输入监控兜底：预检为真但实际事件 tap 未启用时不能提前认为已就绪
        assert!(!input_monitoring_granted(true, Some(false)));
        assert!(input_monitoring_granted(false, Some(true)));
        assert!(input_monitoring_granted(true, None));
        assert!(!input_monitoring_granted(false, None));
    }

    #[test]
    fn generation_clock_invalidates_earlier_helpers() {
        let clock = GenerationClock::new();
        let first = clock.claim();
        assert!(clock.is_current(first));
        let second = clock.claim();
        assert!(!clock.is_current(first));
        assert!(clock.is_current(second));
        clock.invalidate();
        assert!(!clock.is_current(second));
    }
}
