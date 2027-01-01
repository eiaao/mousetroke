//! 轨迹覆盖层：有内容时在相应屏幕上建一个全屏、点击穿透的 layer-shell 窗口，内容清空稍后就销毁。
//! 空闲时没有窗口也没有缓冲，全屏程序仍能直接上屏。
//!
//! 坐标为 KWin 的全局逻辑坐标，绘制时按屏幕缩放换算成物理像素。只保存线段，每个缓冲区按需重画变化的区域。
pub mod paint;
mod wayland;

pub use wayland::{Display, Input};

use std::cell::RefCell;
use std::os::fd::RawFd;
use std::rc::Rc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mousetroke_core::gradient::{self, Palette};
use mousetroke_engine::Canvas;

use crate::kwin::Screen;
use crate::text::{Mask, Request};
use paint::{parse_color, Label, Pen, Rect};

const FADE_FRAMES: u8 = 5;
const FADE_INTERVAL: Duration = Duration::from_millis(16);
/// 清空后保留窗口这么久，连续画手势时不必反复创建。
const LINGER: Duration = Duration::from_secs(1);

/// 要画的内容，与 Wayland 无关。
#[derive(Default)]
struct Scene {
    /// 起点、终点，以及起点处已画的距离在颜色表里的位置。
    segments: Vec<((f64, f64), (f64, f64), u8)>,
    color: [u8; 4],
    /// 沿轨迹渐变的颜色（#276）；`None` 为纯色。
    gradient: Option<Box<Palette>>,
    /// 本次暂时换成了纯色（未识别时变灰）。
    flat: bool,
    width: f64,
    glow: bool,
    label: Option<Placed>,
}

struct Placed {
    label: Label,
    screen: String,
    /// 中心点。
    at: (i32, i32),
}

impl Scene {
    fn is_empty(&self) -> bool {
        self.segments.is_empty() && self.label.is_none()
    }

    /// 清空并重画 `clip`；`screen` 是缓冲区对应的屏幕。
    fn draw(&self, pixels: &mut [u32], (width, height): (usize, usize), screen: &Screen, clip: [usize; 4]) {
        let [l, t, r, b] = clip;
        if l >= r {
            return;
        }
        for y in t..b {
            pixels[y * width + l..y * width + r].fill(0);
        }
        let mut pen = Pen::new(self.width * screen.scale, self.glow, self.color);
        let local = |(x, y): (f64, f64)| ((x - screen.x) * screen.scale, (y - screen.y) * screen.scale);
        let palette = self.gradient.as_ref().filter(|_| !self.flat);
        for (from, to, position) in &self.segments {
            if let Some(palette) = palette {
                let [r, g, b] = palette[*position as usize];
                pen.color = [self.color[0], r, g, b];
            }
            pen.stroke(pixels, width, clip, local(*from), local(*to));
        }
        if let Some(placed) = self.label.as_ref().filter(|p| p.screen == screen.name) {
            placed.label.draw(pixels, width, clip, placed.origin(screen, (width, height)));
        }
    }
}

impl Placed {
    fn origin(&self, screen: &Screen, (width, height): (usize, usize)) -> (usize, usize) {
        let place = |center: i32, origin: f64, size: usize, limit: usize| {
            (((center as f64 - origin) * screen.scale) as i32 - size as i32 / 2).clamp(0, limit.saturating_sub(size) as i32) as usize
        };
        (place(self.at.0, screen.x, self.label.width, width), place(self.at.1, screen.y, self.label.height, height))
    }
}

struct Wanted {
    generation: u32,
    at: (i32, i32),
    color: [u8; 4],
    screen: Screen,
}

pub struct Overlay {
    scene: Scene,
    screens: Vec<Screen>,
    display: Option<wayland::Display>,
    keymap: Arc<Mutex<String>>,
    modifiers: Arc<AtomicU8>,
    text: Sender<Request>,
    generation: u32,
    /// 已交给文字线程、还没画好的标签。
    wanted: Option<Wanted>,
    font_size: u32,
    label_background: [u8; 4],
    label_outline: bool,
    /// 上一个输入点（平滑曲线的控制点）与已画到的位置。
    previous: Option<(f64, f64)>,
    middle: Option<(f64, f64)>,
    /// 本次已画的距离。
    distance: f64,
    fade: u8,
    fade_at: Instant,
    empty_since: Option<Instant>,
}

impl Overlay {
    pub fn new(text: Sender<Request>, keymap: Arc<Mutex<String>>, modifiers: Arc<AtomicU8>) -> Self {
        Self {
            scene: Scene::default(),
            screens: Vec::new(),
            display: None,
            keymap,
            modifiers,
            text,
            generation: 0,
            wanted: None,
            font_size: 24,
            label_background: parse_color("#14181CC8"),
            label_outline: true,
            previous: None,
            middle: None,
            distance: 0.0,
            fade: 0,
            fade_at: Instant::now(),
            empty_since: None,
        }
    }

    /// KWin 就绪后连接；KWin 重启后再次调用。
    pub fn connect(&mut self) {
        self.display = wayland::Display::connect(self.keymap.clone(), self.modifiers.clone()).map_err(|e| crate::log!("连接 Wayland 失败，不显示轨迹: {e}")).ok();
    }

    pub fn held_modifiers(&self) -> Vec<u16> {
        let bits = self.modifiers.load(Ordering::Relaxed);
        [(4, 0x11), (5, 0x10), (3, 0x12)].into_iter().filter_map(|(key, vk)| (bits & (1 << key) != 0).then_some(vk)).collect()
    }

    pub fn disconnect(&mut self) {
        self.modifiers.store(0, Ordering::Relaxed);
        self.display = None;
        self.clear();
    }

    pub fn set_screens(&mut self, screens: Vec<Screen>) {
        self.clear();
        if let Some(display) = &mut self.display {
            display.drop_surfaces();
            display.drop_popup();
        }
        self.screens = screens;
    }

    pub fn screens(&self) -> &[Screen] {
        &self.screens
    }

    /// 点所在的屏幕，不在任何屏幕上时取最近的。
    pub fn screen_at(&self, x: i32, y: i32) -> Option<&Screen> {
        let away = |s: &Screen| {
            let axis = |v: f64, start: f64, size: f64| (start - v).max(v - (start + size - 1.0)).max(0.0);
            axis(x as f64, s.x, s.width) + axis(y as f64, s.y, s.height)
        };
        self.screens.iter().min_by(|a, b| away(a).total_cmp(&away(b)))
    }

    pub fn fd(&self) -> Option<RawFd> {
        self.display.as_ref().map(|d| d.fd())
    }

    /// 处理 Wayland 事件、提交待画内容；返回下次最迟何时再调用。`readable` 表示 [`Self::fd`] 有数据。
    pub fn pump(&mut self, readable: bool, now: Instant) -> Option<Instant> {
        if !self.scene.is_empty() || !self.display.as_ref().is_some_and(|d| d.has_surfaces()) {
            self.empty_since = None;
        } else if now >= *self.empty_since.get_or_insert(now) + LINGER {
            self.empty_since = None;
            if let Some(display) = &mut self.display {
                display.drop_surfaces();
            }
        }
        if let Some(display) = &mut self.display {
            if let Err(e) = display.pump(readable, &self.scene, &self.screens) {
                crate::log!("与 Wayland 的连接断开: {e}");
                self.disconnect();
            }
        }
        let fade = (self.fade > 0).then_some(self.fade_at);
        fade.into_iter().chain(self.empty_since.map(|t| t + LINGER)).min()
    }

    /// 菜单或手势列表的浮层窗口；没有连接 Wayland 时为 None。
    pub fn popup(&mut self) -> Option<&mut wayland::Display> {
        self.display.as_mut()
    }

    pub fn fade_due(&self, now: Instant) -> bool {
        self.fade > 0 && now >= self.fade_at
    }

    /// 文字线程画好了标签。
    pub fn label_ready(&mut self, mask: Mask) {
        let Some(wanted) = self.wanted.take_if(|w| w.generation == mask.generation) else { return };
        self.remove_label();
        if mask.width == 0 {
            return;
        }
        let placed = Placed { label: Label::new(&mask, wanted.color, self.label_background, self.label_outline.then_some(self.font_size), wanted.screen.scale), screen: wanted.screen.name.clone(), at: wanted.at };
        self.damage_label(&placed);
        self.scene.label = Some(placed);
    }

    fn damage(&mut self, area: Rect) {
        if let Some(display) = &mut self.display {
            display.damage(area, &self.screens);
        }
    }

    fn damage_label(&mut self, placed: &Placed) {
        let Some(screen) = self.screens.iter().find(|s| s.name == placed.screen) else { return };
        let size = ((screen.width * screen.scale).round() as usize, (screen.height * screen.scale).round() as usize);
        let (x, y) = placed.origin(screen, size);
        let logical = |v: usize, origin: f64| v as f64 / screen.scale + origin;
        let area = Rect {
            left: logical(x, screen.x),
            top: logical(y, screen.y),
            right: logical(x + placed.label.width, screen.x),
            bottom: logical(y + placed.label.height, screen.y),
        };
        self.damage(area);
    }

    fn remove_label(&mut self) {
        if let Some(placed) = self.scene.label.take() {
            self.damage_label(&placed);
        }
    }

    fn trail_area(&self) -> Option<Rect> {
        self.scene.segments.iter().map(|(a, b, _)| self.segment_area(*a, *b)).reduce(Rect::union)
    }

    fn segment_area(&self, a: (f64, f64), b: (f64, f64)) -> Rect {
        // 细线在低缩放下有最小半宽，按物理像素另留两个
        let reach = Pen::new(self.scene.width, self.scene.glow, self.scene.color).reach() + 2.0;
        Rect { left: a.0.min(b.0) - reach, top: a.1.min(b.1) - reach, right: a.0.max(b.0) + reach, bottom: a.1.max(b.1) + reach }
    }

    pub fn clear(&mut self) {
        self.previous = None;
        self.middle = None;
        self.fade = 0;
        self.wanted = None;
        self.remove_label();
        if let Some(area) = self.trail_area() {
            self.scene.segments.clear();
            self.damage(area);
        }
    }

    fn start(&mut self, x: i32, y: i32, color: [u8; 4]) {
        self.clear();
        self.scene.color = color; // 上次淡出时减过透明度
        self.scene.flat = false;
        self.previous = Some((x as f64, y as f64));
        self.distance = 0.0;
    }

    /// 已画的轨迹和之后要画的都换成 `color`，或恢复渐变，立即重画。
    fn recolor(&mut self, color: [u8; 4], gradient: bool) {
        self.scene.color = color;
        self.scene.flat = !gradient;
        if let Some(area) = self.trail_area() {
            self.damage(area);
        }
    }

    /// 中点平滑加轻度指数平滑，与 Windows 覆盖层相同。
    fn line_to(&mut self, x: i32, y: i32) {
        let Some(c) = self.previous else { return };
        let p = (c.0 + (x as f64 - c.0) * 0.55, c.1 + (y as f64 - c.1) * 0.55);
        let from = self.middle.unwrap_or(c);
        let to = ((c.0 + p.0) / 2.0, (c.1 + p.1) / 2.0);
        self.previous = Some(p);
        self.middle = Some(to);
        let length = (c.0 - from.0).hypot(c.1 - from.1) + (to.0 - c.0).hypot(to.1 - c.1);
        let steps = (length / 3.0).ceil().clamp(1.0, 48.0) as i32;
        let mut a = from;
        for i in 1..=steps {
            let t = i as f64 / steps as f64;
            let curve = |from: f64, c: f64, to: f64| (1.0 - t) * (1.0 - t) * from + 2.0 * (1.0 - t) * t * c + t * t * to;
            let b = (curve(from.0, c.0, to.0), curve(from.1, c.1, to.1));
            self.scene.segments.push((a, b, gradient::position(self.distance)));
            self.distance += (b.0 - a.0).hypot(b.1 - a.1);
            self.damage(self.segment_area(a, b));
            a = b;
        }
    }

    fn fade_out(&mut self) {
        self.previous = None;
        self.middle = None;
        if !self.scene.segments.is_empty() {
            self.fade = FADE_FRAMES;
            self.fade_at = Instant::now() + FADE_INTERVAL;
        }
    }

    fn tick_fade(&mut self) {
        if self.fade == 0 {
            return;
        }
        self.fade -= 1;
        self.fade_at += FADE_INTERVAL;
        self.scene.color[0] = (self.scene.color[0] as u32 * 13 / 18) as u8;
        if let Some(area) = self.trail_area() {
            if self.fade == 0 {
                self.scene.segments.clear();
            }
            self.damage(area);
        }
    }

    fn draw_label(&mut self, text: &str, at: (i32, i32), color: &str) {
        if self.fade > 0 {
            self.clear();
        }
        let Some(screen) = self.screen_at(at.0, at.1).cloned() else { return };
        self.generation = self.generation.wrapping_add(1);
        let request = Request {
            generation: self.generation,
            text: text.to_owned(),
            size: (self.font_size as f64 * screen.scale) as f32,
            max_width: ((screen.width - 48.0) * screen.scale) as f32,
            lang: mousetroke_core::i18n::lang().tag(),
        };
        self.wanted = Some(Wanted { generation: self.generation, at, color: parse_color(color), screen });
        let _ = self.text.send(request);
    }

    pub fn virtual_rect(&self) -> (i32, i32, i32, i32) {
        let all = self.screens.iter().map(|s| Rect { left: s.x, top: s.y, right: s.x + s.width, bottom: s.y + s.height }).reduce(Rect::union);
        all.map_or((0, 0, 1, 1), |r| (r.left as i32, r.top as i32, (r.right - r.left) as i32, (r.bottom - r.top) as i32))
    }
}

/// 引擎持有的绘制面；覆盖层本身由主循环共用。
pub struct Handle {
    pub overlay: Rc<RefCell<Overlay>>,
    pub color: [u8; 4],
}

impl Handle {
    pub fn new(overlay: Rc<RefCell<Overlay>>, color: &str, width: f64) -> Self {
        overlay.borrow_mut().scene.width = width;
        Self { overlay, color: parse_color(color) }
    }
}

impl Canvas for Handle {
    fn set_color(&mut self, color: &str) {
        self.color = parse_color(color);
    }
    fn recolor(&mut self, color: &str, gradient: bool) {
        self.set_color(color);
        self.overlay.borrow_mut().recolor(self.color, gradient);
    }
    fn set_gradient(&mut self, palette: Option<Box<Palette>>, _: bool) {
        self.overlay.borrow_mut().scene.gradient = palette;
    }
    fn set_width(&mut self, width_px: f64) {
        self.overlay.borrow_mut().scene.width = width_px;
    }
    fn set_glow(&mut self, on: bool) {
        self.overlay.borrow_mut().scene.glow = on;
    }
    fn set_label_font_size(&mut self, size_px: u32) {
        self.overlay.borrow_mut().font_size = size_px.clamp(16, 96);
    }
    fn set_label_background(&mut self, color: &str, outline: bool) {
        let mut overlay = self.overlay.borrow_mut();
        overlay.label_background = parse_color(color);
        overlay.label_outline = outline;
    }
    fn start_session(&mut self, x: i32, y: i32) {
        self.overlay.borrow_mut().start(x, y, self.color);
    }
    fn line_to(&mut self, x: i32, y: i32) {
        self.overlay.borrow_mut().line_to(x, y);
    }
    fn finish(&mut self) {
        self.overlay.borrow_mut().clear();
    }
    fn fade_out(&mut self) {
        self.overlay.borrow_mut().fade_out();
    }
    fn tick_fade(&mut self) {
        self.overlay.borrow_mut().tick_fade();
    }
    fn draw_label(&mut self, text: &str, x: i32, y: i32, color: &str) {
        self.overlay.borrow_mut().draw_label(text, (x, y), color);
    }
    fn clear_label(&mut self) {
        let mut overlay = self.overlay.borrow_mut();
        overlay.wanted = None;
        overlay.remove_label();
    }
    fn virtual_rect(&self) -> (i32, i32, i32, i32) {
        self.overlay.borrow().virtual_rect()
    }
}
