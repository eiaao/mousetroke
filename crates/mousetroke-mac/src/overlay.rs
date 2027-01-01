//! 主线程覆盖层：输入只追加有界路径，主 run loop 合并提交到 Core Animation。
use std::cell::Cell;
use std::ptr;
use std::time::{Duration, Instant};

use mousetroke_core::gradient::{self, Palette};
use mousetroke_core::label;
use mousetroke_engine::Canvas;
use objc2::{
    define_class, msg_send, rc::Retained, runtime::{AnyObject, Bool}, MainThreadMarker, MainThreadOnly,
};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSFont, NSFontAttributeName, NSScreen, NSScreenSaverWindowLevel,
    NSStringDrawing, NSStrokeColorAttributeName, NSStrokeWidthAttributeName, NSView, NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_core_foundation::{CFRetained, CFString, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGColor, CGMutablePath};
use objc2_foundation::{ns_string, NSAttributedString, NSDictionary, NSNumber, NSObjectProtocol, NSString};
use objc2_quartz_core::{
    CABasicAnimation, CALayer, CAMediaTiming, CAShapeLayer, CATextLayer, CATransaction,
};

pub(crate) mod geometry;
use geometry::{rgba, Rect};

const FADE: Duration = Duration::from_millis(200);
const MAX_SEGMENTS: usize = 8192;
/// 渐变时一圈颜色分成多少组，每组一个图层。
const GROUPS: usize = 96;
thread_local! {
    static STARTS: Cell<usize> = const { Cell::new(0) };
    static LINES: Cell<usize> = const { Cell::new(0) };
    /// 正在绘制或淡出；主循环据此决定是否保持快节奏。
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
}

pub fn busy() -> bool {
    ACTIVE.with(Cell::get)
}

pub fn counters() -> (usize, usize) {
    (STARTS.with(Cell::get), LINES.with(Cell::get))
}

define_class!(
    // 安全：不添加 ivar，所有实例及重写方法均只在 AppKit 主线程使用。
    #[unsafe(super(NSWindow))]
    #[thread_kind = MainThreadOnly]
    struct OverlayWindow;
    impl OverlayWindow {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> Bool { Bool::NO }
        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main(&self) -> Bool { Bool::NO }
    }
    unsafe impl NSObjectProtocol for OverlayWindow {}
);

/// 每次属性更新都关闭隐式动画；显式 opacity 动画另行添加。
struct Transaction;
impl Transaction {
    fn new() -> Self {
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        Self
    }
}
impl Drop for Transaction {
    fn drop(&mut self) {
        CATransaction::commit();
    }
}

pub fn rect(frame: CGRect) -> Rect {
    Rect {
        x: frame.origin.x,
        y: frame.origin.y,
        w: frame.size.width,
        h: frame.size.height,
    }
}

fn color(value: &str) -> CFRetained<CGColor> {
    let [r, g, b, a] = rgba(value);
    CGColor::new_generic_rgb(r, g, b, a)
}

/// 一块屏幕上的轨迹。纯色只有一个图层；渐变（#276）按颜色分组，每组一个图层，
/// 各层画成不透明、由外层统一设不透明度，接头和自交处才不会叠深。
struct Trail {
    group: Retained<CALayer>,
    layers: Vec<(Retained<CAShapeLayer>, CFRetained<CGMutablePath>)>,
}

impl Trail {
    fn new(bounds: CGRect) -> Self {
        let group = CALayer::layer();
        group.setFrame(bounds);
        let mut trail = Self { group, layers: Vec::new() };
        trail.split(1, 1.0);
        trail
    }

    /// 换成 `count` 个图层；颜色由之后的 [`Self::paint`] 设置。
    fn split(&mut self, count: usize, scale: f64) {
        for (layer, _) in self.layers.drain(..) {
            layer.removeFromSuperlayer();
        }
        for _ in 0..count {
            let layer = CAShapeLayer::layer();
            layer.setFrame(self.group.bounds());
            layer.setFillColor(None);
            layer.setLineCap(ns_string!("round"));
            layer.setLineJoin(ns_string!("round"));
            layer.setContentsScale(scale);
            self.group.addSublayer(&layer);
            self.layers.push((layer, CGMutablePath::new()));
        }
    }

    /// `palette` 为 `None` 时整条都用 `value` 的颜色；不透明度总是取自 `value`。
    fn paint(&self, value: &str, palette: Option<&Palette>) {
        let [r, g, b, a] = rgba(value);
        let grouped = self.layers.len() > 1;
        self.group.setOpacity(if grouped { a as f32 } else { 1.0 });
        for (i, (layer, _)) in self.layers.iter().enumerate() {
            let [r, g, b] = palette.map_or([r, g, b], |p| p[(i * 256 + 128) / GROUPS].map(|v| v as f64 / 255.0));
            layer.setStrokeColor(Some(&CGColor::new_generic_rgb(r, g, b, if grouped { 1.0 } else { a })));
        }
    }

    fn clear(&mut self) {
        for (layer, path) in &mut self.layers {
            layer.setPath(None);
            *path = CGMutablePath::new();
        }
    }
}

struct ScreenWindow {
    window: Retained<OverlayWindow>,
    frame: Rect,
    root: Retained<CALayer>,
    trail: Trail,
    pill: Retained<CALayer>,
    label: Retained<CATextLayer>,
    /// 垫在文字下面的描边（#331），底板够深或关掉描边时隐藏。
    edge: Retained<CATextLayer>,
    visible: bool,
}

impl ScreenWindow {
    fn new(mtm: MainThreadMarker, screen: &NSScreen, primary_height: f64) -> Option<Self> {
        let frame = screen.frame();
        // 安全：由 NSWindow 的指定初始化器初始化无 ivar 的子类，使用有效的屏幕点矩形。
        let window: Option<Retained<OverlayWindow>> = unsafe {
            msg_send![OverlayWindow::alloc(mtm), initWithContentRect: frame,
                styleMask: NSWindowStyleMask::Borderless, backing: NSBackingStoreType::Buffered,
                defer: false]
        };
        let window = window?;
        // 安全：窗口由 Retained 管理，close 时不能再由 AppKit 额外 release。
        unsafe { window.setReleasedWhenClosed(false) };
        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::clearColor()));
        window.setIgnoresMouseEvents(true);
        window.setHasShadow(false);
        window.setHidesOnDeactivate(false);
        // 公开的屏保级别 1000 高于菜单栏 24；配合全屏辅助空间可覆盖普通全屏应用。
        // 不使用私有 shielding 级别，也不抢占键盘焦点。
        window.setLevel(NSScreenSaverWindowLevel);
        window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        let bounds = CGRect::new(CGPoint::new(0.0, 0.0), frame.size);
        let view = NSView::initWithFrame(NSView::alloc(mtm), bounds);
        let root = CALayer::layer();
        root.setFrame(bounds);
        root.setMasksToBounds(true);
        // 先设自定义 layer 再 wantsLayer，使用 layer-hosting view，子层完全归我们管理。
        view.setLayer(Some(&root));
        view.setWantsLayer(true);
        window.setContentView(Some(&view));
        let mut trail = Trail::new(bounds);
        root.addSublayer(&trail.group);
        let pill = CALayer::layer();
        pill.setBackgroundColor(Some(&color("#14181cc8")));
        pill.setCornerRadius(9.0);
        pill.setMasksToBounds(true);
        pill.setHidden(true);
        root.addSublayer(&pill);
        let label = CATextLayer::layer();
        let font = NSFont::systemFontOfSize(24.0);
        let name = CFString::from_str(&font.fontName().to_string());
        // 安全：CATextLayer.font 文档允许 CFString 字体名；这里取系统字体的 PostScript 名。
        unsafe { label.setFont(Some(name.as_ref())) };
        label.setFontSize(24.0);
        label.setAlignmentMode(ns_string!("center"));
        label.setTruncationMode(ns_string!("end"));
        let edge = CATextLayer::layer();
        edge.setAlignmentMode(ns_string!("center"));
        edge.setTruncationMode(ns_string!("end"));
        edge.setHidden(true);
        pill.addSublayer(&edge);
        pill.addSublayer(&label);
        let scale = screen.backingScaleFactor();
        for layer in [&*root, &*trail.group, &*pill, &*edge, &*label] {
            layer.setContentsScale(scale);
        }
        trail.split(1, scale);
        window.orderOut(None);
        Some(Self {
            window,
            frame: rect(frame).quartz(primary_height),
            root,
            trail,
            pill,
            label,
            edge,
            visible: false,
        })
    }

    fn show(&mut self) {
        if !self.visible {
            self.window.orderFrontRegardless();
            self.visible = true;
        }
    }

    /// 只清内容，窗口留到 [`Overlay::hide_idle`] 再收起。
    fn clear(&mut self) {
        clear_layers(&self.root, &mut self.trail, &self.pill);
    }
}

fn clear_layers(root: &CALayer, trail: &mut Trail, pill: &CALayer) {
    root.removeAllAnimations();
    root.setOpacity(1.0);
    trail.clear();
    pill.setHidden(true);
}

impl Drop for ScreenWindow {
    fn drop(&mut self) {
        self.window.orderOut(None);
        self.window.close();
    }
}

pub struct Overlay {
    windows: Vec<ScreenWindow>,
    virtual_rect: (i32, i32, i32, i32),
    previous: Option<(f64, f64)>,
    /// 已画到的位置（上一段的中点）。
    middle: Option<(f64, f64)>,
    /// 沿轨迹渐变的颜色（#276）；`None` 为纯色。
    gradient: Option<Box<Palette>>,
    width: f64,
    /// 本次已画的距离，及正在画的颜色组。
    distance: f64,
    group: usize,
    segments: usize,
    /// 有新内容待提交的颜色组。
    changed: [bool; GROUPS],
    dirty: bool,
    fade_pending: bool,
    fade_deadline: Option<Instant>,
    /// 清过内容，本轮命令执行完后收起空窗口。不立即收起：命中时“清掉轨迹 → 重画手势名”
    /// 在同一轮里，立即收起再弹出，名称会闪一下（#209）。
    hide_pending: bool,
    label_font_size: f64,
    label_background_alpha: u8,
    label_outline: bool,
}

impl Overlay {
    /// 背景太淡时垫在文字下面的描边文字（#331）：只描轮廓，一半被上面的文字盖住，所以线宽是两倍。
    fn edge_text(&self, text: &NSString, font: &NSFont, value: &str) -> Option<Retained<NSAttributedString>> {
        let [r, g, b, a] = rgba(value).map(|v| (v * 255.0).round() as u8);
        let edge = label::outline_color([a, r, g, b], self.label_background_alpha).filter(|_| self.label_outline)?;
        let [a, r, g, b] = edge.map(|v| v as f64 / 255.0);
        let color = NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, a);
        // NSStrokeWidth 是字号的百分比
        let width = label::outline_width(self.label_font_size) * 2.0 / self.label_font_size * 100.0;
        let width = NSNumber::new_f64(width);
        // 安全：三个键分别对应 NSFont、NSColor、NSNumber，与 AppKit 文档一致。
        unsafe {
            let attributes = NSDictionary::<NSString, AnyObject>::from_slices(
                &[NSFontAttributeName, NSStrokeColorAttributeName, NSStrokeWidthAttributeName],
                &[font.as_ref(), color.as_ref(), width.as_ref()],
            );
            Some(NSAttributedString::new_with_attributes(text, &attributes))
        }
    }

    pub fn new(mtm: MainThreadMarker, color: &str, width: f64) -> Option<Self> {
        let screens = NSScreen::screens(mtm);
        let primary_height = screens.firstObject()?.frame().size.height;
        let _tx = Transaction::new();
        let windows: Vec<_> = screens
            .iter()
            .map(|s| ScreenWindow::new(mtm, &s, primary_height))
            .collect::<Option<_>>()?;
        let union = windows.iter().map(|s| s.frame).reduce(Rect::union)?;
        let mut overlay = Self {
            windows,
            virtual_rect: (
                union.x as i32,
                union.y as i32,
                union.w as i32,
                union.h as i32,
            ),
            previous: None,
            middle: None,
            gradient: None,
            width,
            distance: 0.0,
            group: 0,
            segments: 0,
            changed: [false; GROUPS],
            dirty: false,
            fade_pending: false,
            fade_deadline: None,
            hide_pending: false,
            label_font_size: 24.0,
            label_background_alpha: 0xC8,
            label_outline: true,
        };
        overlay.set_color(color);
        overlay.set_width(width);
        Some(overlay)
    }

    fn reset(&mut self) {
        self.previous = None;
        self.middle = None;
        self.distance = 0.0;
        self.group = 0;
        self.segments = 0;
        self.changed = [false; GROUPS];
        self.dirty = false;
        self.fade_pending = false;
        self.fade_deadline = None;
        self.hide_pending = true;
        for screen in &mut self.windows {
            screen.clear();
        }
        self.note_activity();
    }

    /// 渐变时把一段曲线切成约 3 点长的小段，各进所属颜色组的路径；分段与 Windows 相同。
    fn add_colored(&mut self, from: (f64, f64), control: (f64, f64), to: (f64, f64)) {
        let length = (control.0 - from.0).hypot(control.1 - from.1) + (to.0 - control.0).hypot(to.1 - control.1);
        let steps = (length / 3.0).ceil().clamp(1.0, 48.0) as i32;
        let mut a = from;
        for i in 1..=steps {
            let t = i as f64 / steps as f64;
            let curve = |from: f64, control: f64, to: f64| {
                (1.0 - t) * (1.0 - t) * from + 2.0 * (1.0 - t) * t * control + t * t * to
            };
            let b = (curve(from.0, control.0, to.0), curve(from.1, control.1, to.1));
            let group = gradient::position(self.distance) as usize * GROUPS / 256;
            for screen in &self.windows {
                let path = Some(&*screen.trail.layers[group].1);
                let (a, b) = (screen.frame.layer_point(a.0, a.1), screen.frame.layer_point(b.0, b.1));
                // 安全：path 仅由主线程持有；null 表示不附加变换。
                unsafe {
                    if group != self.group {
                        CGMutablePath::move_to_point(path, ptr::null(), a.0, a.1);
                    }
                    CGMutablePath::add_line_to_point(path, ptr::null(), b.0, b.1);
                }
            }
            self.group = group;
            self.changed[group] = true;
            self.distance += (b.0 - a.0).hypot(b.1 - a.1);
            a = b;
        }
    }

    fn note_activity(&self) {
        let active = self.previous.is_some()
            || self.dirty
            || self.fade_pending
            || self.fade_deadline.is_some()
            || self.hide_pending;
        ACTIVE.with(|slot| slot.set(active));
    }

    /// 收起既没有轨迹、也没有标签的窗口；淡出中的等淡出结束。
    fn hide_idle(&mut self) {
        if !self.hide_pending || self.fade_pending || self.fade_deadline.is_some() {
            return;
        }
        self.hide_pending = false;
        for screen in &mut self.windows {
            if screen.visible && self.segments == 0 && screen.pill.isHidden() {
                screen.window.orderOut(None);
                screen.visible = false;
            }
        }
    }
}

impl Canvas for Overlay {
    fn set_color(&mut self, value: &str) {
        self.recolor(value, true);
    }

    fn recolor(&mut self, value: &str, gradient: bool) {
        let _tx = Transaction::new();
        let palette = self.gradient.as_deref().filter(|_| gradient);
        for screen in &self.windows {
            screen.trail.paint(value, palette);
        }
    }

    /// 新图层的颜色由下次手势开始时的 [`Self::set_color`] 设置。
    fn set_gradient(&mut self, palette: Option<Box<Palette>>, _: bool) {
        {
            let _tx = Transaction::new();
            let count = if palette.is_some() { GROUPS } else { 1 };
            // 图层数没变就留着：热加载时可能还在淡出
            for screen in self.windows.iter_mut().filter(|s| s.trail.layers.len() != count) {
                screen.trail.split(count, screen.root.contentsScale());
            }
        }
        self.gradient = palette;
        self.set_width(self.width);
    }

    fn set_width(&mut self, width: f64) {
        let _tx = Transaction::new();
        let width = if width.is_finite() {
            width.clamp(1.0, 200.0)
        } else {
            3.0
        };
        self.width = width;
        for (layer, _) in self.windows.iter().flat_map(|s| &s.trail.layers) {
            layer.setLineWidth(width);
        }
    }

    fn set_label_font_size(&mut self, size: u32) {
        let _tx = Transaction::new();
        self.label_font_size = size.clamp(16, 96) as f64;
        for screen in &self.windows {
            screen.label.setFontSize(self.label_font_size);
        }
    }

    fn set_label_background(&mut self, value: &str, outline: bool) {
        let _tx = Transaction::new();
        self.label_outline = outline;
        self.label_background_alpha = (rgba(value)[3] * 255.0).round() as u8;
        for screen in &self.windows {
            screen.pill.setBackgroundColor(Some(&color(value)));
        }
    }

    fn start_session(&mut self, x: i32, y: i32) {
        STARTS.with(|n| n.set(n.get().saturating_add(1)));
        let _tx = Transaction::new();
        // 即使上一轮尚在淡出也立即移除动画和旧 path，不依赖旧动画的 completion。
        self.reset();
        self.previous = Some((x as f64, y as f64));
        self.note_activity();
        for screen in &self.windows {
            let (x, y) = screen.frame.layer_point(x as f64, y as f64);
            // 安全：path 仅由主线程持有；null 表示不附加变换。
            unsafe { CGMutablePath::move_to_point(Some(&screen.trail.layers[0].1), ptr::null(), x, y) };
        }
    }

    fn line_to(&mut self, x: i32, y: i32) {
        let Some(previous) = self.previous else {
            return;
        };
        if self.segments >= MAX_SEGMENTS {
            return;
        }
        LINES.with(|n| n.set(n.get().saturating_add(1)));
        // 与 Windows 相同：0.55 指数平滑，再以旧点为控制点连接到新中点。
        let point = (
            previous.0 + (x as f64 - previous.0) * 0.55,
            previous.1 + (y as f64 - previous.1) * 0.55,
        );
        let midpoint = ((previous.0 + point.0) * 0.5, (previous.1 + point.1) * 0.5);
        let from = self.middle.unwrap_or(previous);
        if self.gradient.is_some() {
            self.add_colored(from, previous, midpoint);
        } else {
            self.changed[0] = true;
            for screen in &self.windows {
                let control = screen.frame.layer_point(previous.0, previous.1);
                let to = screen.frame.layer_point(midpoint.0, midpoint.1);
                // 安全：有效的独占主线程 path；控制点和终点均为窗口内逻辑坐标。
                unsafe {
                    CGMutablePath::add_quad_curve_to_point(
                        Some(&screen.trail.layers[0].1),
                        ptr::null(),
                        control.0,
                        control.1,
                        to.0,
                        to.1,
                    )
                };
            }
        }
        self.previous = Some(point);
        self.middle = Some(midpoint);
        self.segments += 1;
        self.dirty = true;
    }

    fn finish(&mut self) {
        let _tx = Transaction::new();
        self.reset();
    }

    fn fade_out(&mut self) {
        self.previous = None;
        self.fade_pending = true;
        self.note_activity();
    }

    fn tick_fade(&mut self) {
        if !self.dirty && !self.fade_pending && self.fade_deadline.is_none() && !self.hide_pending {
            return;
        }
        let _tx = Transaction::new();
        if self.dirty {
            for screen in &mut self.windows {
                for ((layer, path), _) in screen.trail.layers.iter().zip(self.changed).filter(|(_, changed)| *changed) {
                    layer.setPath(Some(path));
                }
                screen.show();
            }
            self.changed = [false; GROUPS];
            self.dirty = false;
        }
        if self.fade_pending {
            self.fade_pending = false;
            if self.windows.iter().any(|s| s.visible) {
                let animation = CABasicAnimation::animationWithKeyPath(Some(ns_string!("opacity")));
                // 安全：opacity 的动画值按 Apple 文档要求使用 NSNumber。
                unsafe {
                    animation.setFromValue(Some(&NSNumber::new_f32(1.0)));
                    animation.setToValue(Some(&NSNumber::new_f32(0.0)));
                }
                animation.setDuration(FADE.as_secs_f64());
                for screen in &self.windows {
                    screen.root.setOpacity(0.0);
                    screen
                        .root
                        .addAnimation_forKey(&animation, Some(ns_string!("fade")));
                }
                self.fade_deadline = Some(Instant::now() + FADE);
            }
        }
        if self
            .fade_deadline
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            self.reset();
        }
        self.hide_idle();
        self.note_activity();
    }

    fn draw_label(&mut self, text: &str, x: i32, y: i32, value: &str) {
        let _tx = Transaction::new();
        // 未识别提示在 end_visuals 之后绘制；取消旧淡出时必须同时移除旧轨迹。
        if self.fade_pending || self.fade_deadline.is_some() {
            self.reset();
        }
        let text = NSString::from_str(text);
        let font = NSFont::systemFontOfSize(self.label_font_size);
        // 安全：字典的 NSFontAttributeName 对应 NSFont，满足 NSStringDrawing 的类型约定。
        let attributes =
            unsafe { NSDictionary::from_slices(&[NSFontAttributeName], &[font.as_ref()]) };
        let size = unsafe { text.sizeWithAttributes(Some(&attributes)) };
        let edge = self.edge_text(&text, &font, value);
        for screen in &mut self.windows {
            screen.pill.setHidden(true);
            if !screen.frame.contains(x as f64, y as f64) {
                self.hide_pending = true;
                continue;
            }
            // 新 toast 可以在旧轨迹淡出后到来，先恢复不透明度，避免标签不可见。
            screen.root.removeAllAnimations();
            screen.root.setOpacity(1.0);
            let center = screen.frame.layer_point(x as f64, y as f64);
            let width = (size.width.ceil() + 24.0).min(screen.frame.w);
            let height = size.height.ceil() + 10.0;
            let origin = CGPoint::new(
                (center.0 - width * 0.5).clamp(0.0, screen.frame.w - width),
                (center.1 - height * 0.5).clamp(0.0, (screen.frame.h - height).max(0.0)),
            );
            screen
                .pill
                .setFrame(CGRect::new(origin, CGSize::new(width, height)));
            screen.label.setFrame(CGRect::new(
                CGPoint::new(12.0, 5.0),
                CGSize::new((width - 24.0).max(0.0), height - 10.0),
            ));
            // 安全：CATextLayer.string 接受 NSString，setter 会复制字符串。
            unsafe { screen.label.setString(Some(&text)) };
            screen.label.setForegroundColor(Some(&color(value)));
            screen.edge.setHidden(edge.is_none());
            if let Some(edge) = &edge {
                screen.edge.setFrame(screen.label.frame());
                // 安全：CATextLayer.string 接受 NSAttributedString，setter 会复制。
                unsafe { screen.edge.setString(Some(edge)) };
            }
            screen.pill.setHidden(false);
            screen.show();
        }
        self.fade_pending = false;
        self.fade_deadline = None;
    }

    fn clear_label(&mut self) {
        let _tx = Transaction::new();
        for screen in &mut self.windows {
            screen.pill.setHidden(true);
        }
        self.hide_pending = true;
        self.note_activity();
    }

    fn virtual_rect(&self) -> (i32, i32, i32, i32) {
        self.virtual_rect
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_session_clears_interrupted_fade() {
        let _tx = Transaction::new();
        let root = CALayer::layer();
        let mut trail = Trail::new(CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(10.0, 10.0)));
        let pill = CALayer::layer();
        let path = CGMutablePath::new();
        // 安全：只创建一段测试路径，空变换指针表示恒等变换。
        unsafe {
            CGMutablePath::move_to_point(Some(&path), ptr::null(), 1.0, 2.0);
            CGMutablePath::add_line_to_point(Some(&path), ptr::null(), 3.0, 4.0);
        }
        trail.layers[0].0.setPath(Some(&path));
        root.setOpacity(0.0);
        root.addAnimation_forKey(
            &CABasicAnimation::animationWithKeyPath(Some(ns_string!("opacity"))),
            Some(ns_string!("fade")),
        );
        pill.setHidden(false);
        clear_layers(&root, &mut trail, &pill);
        assert!(trail.layers[0].0.path().is_none());
        assert_eq!(root.opacity(), 1.0);
        assert!(root.animationKeys().is_none_or(|keys| keys.is_empty()));
        assert!(pill.isHidden());
        // 无窗口时仍执行真实 Canvas 生命周期，覆盖计时器待提交与已开始的淡出。
        for pending in [false, true] {
            let mut canvas = Overlay {
                windows: Vec::new(),
                virtual_rect: (0, 0, 1, 1),
                label_font_size: 24.0,
                label_background_alpha: 0xC8,
                label_outline: true,
                previous: None,
                middle: None,
                gradient: None,
                width: 3.0,
                distance: 0.0,
                group: 0,
                segments: 10,
                changed: [false; GROUPS],
                dirty: true,
                fade_pending: pending,
                fade_deadline: Some(Instant::now() + FADE),
                hide_pending: false,
            };
            canvas.start_session(10, 20);
            assert_eq!(canvas.previous, Some((10.0, 20.0)));
            assert_eq!(canvas.segments, 0);
            assert!(!canvas.dirty && !canvas.fade_pending);
            assert!(canvas.fade_deadline.is_none());
        }
    }
}
