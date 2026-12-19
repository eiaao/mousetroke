//! 自定义截图：选区、像素级控制、工具条布局和标注的数据模型。
//!
//! 只有纯逻辑；抓屏、绘制、输入和输出由平台层负责（目前只有 Windows）。
//! 坐标都是虚拟屏上的物理像素。

/// 屏幕上的矩形（物理像素，`w`、`h` 至少为 1 时才算非空）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    /// 两个像素点围成的矩形，两端的像素都包含在内。
    pub fn from_points(a: (i32, i32), b: (i32, i32)) -> Self {
        let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
        let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
        Self { x: x0, y: y0, w: x1 - x0 + 1, h: y1 - y0 + 1 }
    }

    pub fn right(&self) -> i32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }

    pub fn is_empty(&self) -> bool {
        self.w <= 0 || self.h <= 0
    }

    pub fn contains(&self, (x, y): (i32, i32)) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    pub fn intersect(&self, o: &Rect) -> Option<Rect> {
        let (x0, y0) = (self.x.max(o.x), self.y.max(o.y));
        let (x1, y1) = (self.right().min(o.right()), self.bottom().min(o.bottom()));
        (x1 > x0 && y1 > y0).then(|| Rect::new(x0, y0, x1 - x0, y1 - y0))
    }

    /// 包住两者的最小矩形；空矩形不参与。
    pub fn union(&self, o: &Rect) -> Rect {
        if self.is_empty() {
            return *o;
        }
        if o.is_empty() {
            return *self;
        }
        let (x0, y0) = (self.x.min(o.x), self.y.min(o.y));
        let (x1, y1) = (self.right().max(o.right()), self.bottom().max(o.bottom()));
        Rect::new(x0, y0, x1 - x0, y1 - y0)
    }

    pub fn inflate(&self, d: i32) -> Rect {
        Rect::new(self.x - d, self.y - d, self.w + 2 * d, self.h + 2 * d)
    }

    /// 整个挪进 `bounds`（比 `bounds` 大时贴住左上角）。
    pub fn clamp_into(&self, bounds: &Rect) -> Rect {
        let x = self.x.min(bounds.right() - self.w).max(bounds.x);
        let y = self.y.min(bounds.bottom() - self.h).max(bounds.y);
        Rect::new(x, y, self.w, self.h)
    }
}

// ---------------------------------------------------------------- 选区

/// 选区上能拖的部位：整体移动或某条边、某个角。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    Move,
    N,
    S,
    E,
    W,
    NE,
    NW,
    SE,
    SW,
}

impl Handle {
    /// (动左边, 动上边, 动右边, 动下边)
    fn edges(self) -> (bool, bool, bool, bool) {
        match self {
            Handle::Move => (true, true, true, true),
            Handle::N => (false, true, false, false),
            Handle::S => (false, false, false, true),
            Handle::E => (false, false, true, false),
            Handle::W => (true, false, false, false),
            Handle::NE => (false, true, true, false),
            Handle::NW => (true, true, false, false),
            Handle::SE => (false, false, true, true),
            Handle::SW => (true, false, false, true),
        }
    }
}

/// 鼠标在选区的哪个部位：边框附近 `grip` 像素内算边或角，里面算移动。
pub fn hit_handle(sel: &Rect, (x, y): (i32, i32), grip: i32) -> Option<Handle> {
    if !sel.inflate(grip).contains((x, y)) {
        return None;
    }
    let near = |v: i32, edge: i32| (v - edge).abs() <= grip;
    let (l, r) = (near(x, sel.x), near(x, sel.right() - 1));
    let (t, b) = (near(y, sel.y), near(y, sel.bottom() - 1));
    // 选区太小时左右（上下）都“靠近”：取离得更近的那边
    let horiz = if l && r { Some((x - sel.x).abs() <= (sel.right() - 1 - x).abs()) } else if l { Some(true) } else if r { Some(false) } else { None };
    let vert = if t && b { Some((y - sel.y).abs() <= (sel.bottom() - 1 - y).abs()) } else if t { Some(true) } else if b { Some(false) } else { None };
    Some(match (horiz, vert) {
        (Some(true), Some(true)) => Handle::NW,
        (Some(false), Some(true)) => Handle::NE,
        (Some(true), Some(false)) => Handle::SW,
        (Some(false), Some(false)) => Handle::SE,
        (Some(true), None) => Handle::W,
        (Some(false), None) => Handle::E,
        (None, Some(true)) => Handle::N,
        (None, Some(false)) => Handle::S,
        (None, None) => Handle::Move,
    })
}

/// 从 `start` 拖到 `now`：移动时整体挪动并留在 `bounds` 里；拖边或角时可以拖过对边（自动翻转）。
pub fn drag(sel: &Rect, handle: Handle, start: (i32, i32), now: (i32, i32), bounds: &Rect) -> Rect {
    let (dx, dy) = (now.0 - start.0, now.1 - start.1);
    if handle == Handle::Move {
        return Rect::new(sel.x + dx, sel.y + dy, sel.w, sel.h).clamp_into(bounds);
    }
    let (ml, mt, mr, mb) = handle.edges();
    // 按两端像素算，翻转后两端都还包含在内
    let mut a = (sel.x, sel.y);
    let mut b = (sel.right() - 1, sel.bottom() - 1);
    if ml { a.0 += dx; }
    if mt { a.1 += dy; }
    if mr { b.0 += dx; }
    if mb { b.1 += dy; }
    let clamp = |p: (i32, i32)| (p.0.clamp(bounds.x, bounds.right() - 1), p.1.clamp(bounds.y, bounds.bottom() - 1));
    Rect::from_points(clamp(a), clamp(b))
}

/// 键盘微调：方向键移动，Ctrl 加方向键把那条边往外扩，Shift 加方向键把那条边往里收。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nudge {
    Move,
    Grow,
    Shrink,
}

/// `dir` 为 (-1,0)、(1,0)、(0,-1)、(0,1) 之一。
pub fn nudge(sel: &Rect, kind: Nudge, dir: (i32, i32), bounds: &Rect) -> Rect {
    let (dx, dy) = dir;
    let r = match kind {
        Nudge::Move => return Rect::new(sel.x + dx, sel.y + dy, sel.w, sel.h).clamp_into(bounds),
        Nudge::Grow => match dir {
            (-1, 0) => Rect::new(sel.x - 1, sel.y, sel.w + 1, sel.h),
            (1, 0) => Rect::new(sel.x, sel.y, sel.w + 1, sel.h),
            (0, -1) => Rect::new(sel.x, sel.y - 1, sel.w, sel.h + 1),
            _ => Rect::new(sel.x, sel.y, sel.w, sel.h + 1),
        },
        Nudge::Shrink => match dir {
            (-1, 0) if sel.w > 1 => Rect::new(sel.x + 1, sel.y, sel.w - 1, sel.h),
            (1, 0) if sel.w > 1 => Rect::new(sel.x, sel.y, sel.w - 1, sel.h),
            (0, -1) if sel.h > 1 => Rect::new(sel.x, sel.y + 1, sel.w, sel.h - 1),
            (0, 1) if sel.h > 1 => Rect::new(sel.x, sel.y, sel.w, sel.h - 1),
            _ => *sel,
        },
    };
    r.intersect(bounds).unwrap_or(*sel)
}

/// 鼠标下的窗口：`windows` 按从前到后的顺序排列，取第一个包含光标的，裁到 `bounds` 里。
pub fn pick_window(windows: &[Rect], p: (i32, i32), bounds: &Rect) -> Option<Rect> {
    windows.iter().find(|w| w.contains(p)).and_then(|w| w.intersect(bounds))
}

// ---------------------------------------------------------------- 工具条

/// 标注工具。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Rect,
    Ellipse,
    Arrow,
    Pen,
    Marker,
    Mosaic,
    Blur,
}

/// 工具条上的按钮，从左到右；`None` 是分隔线。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Tool(Tool),
    Undo,
    Redo,
    Close,
    Save,
    Copy,
}

pub const TOOLBAR: [Option<Button>; 14] = [
    Some(Button::Tool(Tool::Rect)),
    Some(Button::Tool(Tool::Ellipse)),
    Some(Button::Tool(Tool::Arrow)),
    Some(Button::Tool(Tool::Pen)),
    Some(Button::Tool(Tool::Marker)),
    Some(Button::Tool(Tool::Mosaic)),
    Some(Button::Tool(Tool::Blur)),
    None,
    Some(Button::Undo),
    Some(Button::Redo),
    None,
    Some(Button::Close),
    Some(Button::Save),
    Some(Button::Copy),
];

/// 按钮边长、分隔线宽、内边距、与选区的间距（逻辑像素，按显示器缩放）。
const BUTTON: f64 = 32.0;
const SEPARATOR: f64 = 9.0;
const PADDING: f64 = 4.0;
const GAP: f64 = 6.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Toolbar {
    pub rect: Rect,
    pub buttons: Vec<(Button, Rect)>,
    /// 分隔线的 x（竖线，与工具条同高）。
    pub separators: Vec<i32>,
    /// 工具条在选区上方（下方放不下时）。
    pub above: bool,
}

/// 工具条位置：选区下方右对齐；下方放不下就放上方，都放不下就放在选区里面的底部。左右不超出显示器。
pub fn toolbar_layout(sel: &Rect, screen: &Rect, scale: f64) -> Toolbar {
    let px = |v: f64| (v * scale).round() as i32;
    let (button, sep, pad, gap) = (px(BUTTON), px(SEPARATOR), px(PADDING), px(GAP));
    let width = TOOLBAR.iter().map(|b| if b.is_some() { button } else { sep }).sum::<i32>() + 2 * pad;
    let height = button + 2 * pad;
    let x = (sel.right() - width).min(screen.right() - width).max(screen.x);
    let (y, above) = if sel.bottom() + gap + height <= screen.bottom() {
        (sel.bottom() + gap, false)
    } else if sel.y - gap - height >= screen.y {
        (sel.y - gap - height, true)
    } else {
        ((sel.bottom() - gap - height).max(screen.y), false)
    };
    let mut buttons = Vec::new();
    let mut separators = Vec::new();
    let mut cx = x + pad;
    for b in TOOLBAR {
        match b {
            Some(b) => {
                buttons.push((b, Rect::new(cx, y + pad, button, button)));
                cx += button;
            }
            None => {
                separators.push(cx + sep / 2);
                cx += sep;
            }
        }
    }
    Toolbar { rect: Rect::new(x, y, width, height), buttons, separators, above }
}

/// 标注的粗细档位。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Size {
    Small,
    #[default]
    Medium,
    Large,
}

impl Size {
    pub const ALL: [Size; 3] = [Size::Small, Size::Medium, Size::Large];

    /// 鼠标滚轮调粗细：向上（`up`）变粗。
    pub fn step(self, up: bool) -> Size {
        match (self, up) {
            (Size::Small, true) | (Size::Large, false) => Size::Medium,
            (Size::Medium, true) | (Size::Large, true) => Size::Large,
            (Size::Medium, false) | (Size::Small, false) => Size::Small,
        }
    }

    /// 线宽（逻辑像素）。记号笔、马赛克是粗笔，另有一套。
    pub fn width(self, tool: Tool) -> f64 {
        let i = Size::ALL.iter().position(|s| *s == self).unwrap_or(1);
        match tool {
            Tool::Marker => [12.0, 18.0, 26.0][i],
            Tool::Mosaic => [16.0, 26.0, 40.0][i],
            Tool::Blur => [6.0, 10.0, 16.0][i],
            _ => [2.0, 4.0, 7.0][i],
        }
    }
}

/// 调色板（0xRRGGBB），第一个是默认色。
pub const COLORS: [u32; 8] = [0xE53935, 0xFB8C00, 0xFDD835, 0x43A047, 0x1E88E5, 0x8E24AA, 0x212121, 0xFFFFFF];

/// 选中工具时，工具条旁边的粗细和颜色面板：三个粗细档位加调色板，排在工具条外侧。
#[derive(Debug, Clone, PartialEq)]
pub struct StylePanel {
    pub rect: Rect,
    pub sizes: Vec<(Size, Rect)>,
    pub colors: Vec<(u32, Rect)>,
}

pub fn style_layout(toolbar: &Toolbar, screen: &Rect, scale: f64, with_colors: bool) -> StylePanel {
    let px = |v: f64| (v * scale).round() as i32;
    let (cell, pad, gap) = (px(28.0), px(PADDING), px(4.0));
    let n = 3 + if with_colors { COLORS.len() } else { 0 };
    let width = n as i32 * cell + 2 * pad + if with_colors { px(SEPARATOR) } else { 0 };
    let height = cell + 2 * pad;
    let x = toolbar.rect.x.min(screen.right() - width).max(screen.x);
    // 工具条在上方时面板放在它上面，否则放下面；放不下就换另一边
    let below = toolbar.rect.bottom() + gap;
    let above = toolbar.rect.y - gap - height;
    let y = if toolbar.above { if above >= screen.y { above } else { below } } else if below + height <= screen.bottom() { below } else { above };
    let mut cx = x + pad;
    let mut sizes = Vec::new();
    for s in Size::ALL {
        sizes.push((s, Rect::new(cx, y + pad, cell, cell)));
        cx += cell;
    }
    let mut colors = Vec::new();
    if with_colors {
        cx += px(SEPARATOR);
        for c in COLORS {
            colors.push((c, Rect::new(cx, y + pad, cell, cell)));
            cx += cell;
        }
    }
    StylePanel { rect: Rect::new(x, y, width, height), sizes, colors }
}

// ---------------------------------------------------------------- 标注

#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    Rect { a: (i32, i32), b: (i32, i32) },
    Ellipse { a: (i32, i32), b: (i32, i32) },
    Arrow { a: (i32, i32), b: (i32, i32) },
    Pen(Vec<(i32, i32)>),
    Marker(Vec<(i32, i32)>),
    Mosaic(Vec<(i32, i32)>),
    Blur { a: (i32, i32), b: (i32, i32) },
}

impl Shape {
    /// 按工具新建一笔，起点 `p`。
    pub fn start(tool: Tool, p: (i32, i32)) -> Shape {
        match tool {
            Tool::Rect => Shape::Rect { a: p, b: p },
            Tool::Ellipse => Shape::Ellipse { a: p, b: p },
            Tool::Arrow => Shape::Arrow { a: p, b: p },
            Tool::Pen => Shape::Pen(vec![p]),
            Tool::Marker => Shape::Marker(vec![p]),
            Tool::Mosaic => Shape::Mosaic(vec![p]),
            Tool::Blur => Shape::Blur { a: p, b: p },
        }
    }

    /// 拖到 `p`。`shift`：矩形、椭圆、模糊取正方形，箭头按 45° 吸附。
    pub fn update(&mut self, p: (i32, i32), shift: bool) {
        match self {
            Shape::Rect { a, b } | Shape::Ellipse { a, b } | Shape::Blur { a, b } => *b = if shift { square(*a, p) } else { p },
            Shape::Arrow { a, b } => *b = if shift { snap45(*a, p) } else { p },
            Shape::Pen(pts) | Shape::Marker(pts) | Shape::Mosaic(pts) => {
                if pts.last() != Some(&p) {
                    pts.push(p);
                }
            }
        }
    }

    /// 太小、看不出来的一笔（单击）不保留；画笔类单击仍留下一个点。
    pub fn is_visible(&self) -> bool {
        match self {
            Shape::Rect { a, b } | Shape::Ellipse { a, b } | Shape::Blur { a, b } => (a.0 - b.0).abs() >= 2 && (a.1 - b.1).abs() >= 2,
            Shape::Arrow { a, b } => (a.0 - b.0).abs() + (a.1 - b.1).abs() >= 4,
            Shape::Pen(_) | Shape::Marker(_) | Shape::Mosaic(_) => true,
        }
    }

    /// 包围盒（还没算线宽）。
    pub fn bounds(&self) -> Rect {
        match self {
            Shape::Rect { a, b } | Shape::Ellipse { a, b } | Shape::Arrow { a, b } | Shape::Blur { a, b } => Rect::from_points(*a, *b),
            Shape::Pen(pts) | Shape::Marker(pts) | Shape::Mosaic(pts) => {
                pts.iter().fold(Rect::default(), |r, p| r.union(&Rect::new(p.0, p.1, 1, 1)))
            }
        }
    }
}

fn square(a: (i32, i32), p: (i32, i32)) -> (i32, i32) {
    let (dx, dy) = (p.0 - a.0, p.1 - a.1);
    let d = dx.abs().max(dy.abs());
    (a.0 + d * dx.signum(), a.1 + d * dy.signum())
}

fn snap45(a: (i32, i32), p: (i32, i32)) -> (i32, i32) {
    let (dx, dy) = ((p.0 - a.0) as f64, (p.1 - a.1) as f64);
    let len = dx.hypot(dy);
    let step = std::f64::consts::FRAC_PI_4;
    let angle = (dy.atan2(dx) / step).round() * step;
    (a.0 + (len * angle.cos()).round() as i32, a.1 + (len * angle.sin()).round() as i32)
}

/// 一笔标注：形状、颜色（0xRRGGBB）、粗细。
#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    pub shape: Shape,
    pub color: u32,
    pub size: Size,
}

/// 标注列表，带撤销和重做。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Marks {
    pub items: Vec<Mark>,
    undone: Vec<Mark>,
}

impl Marks {
    /// 新画一笔：之前撤销的不能再重做。
    pub fn push(&mut self, m: Mark) {
        self.items.push(m);
        self.undone.clear();
    }

    pub fn undo(&mut self) -> bool {
        self.items.pop().map(|m| self.undone.push(m)).is_some()
    }

    pub fn redo(&mut self) -> bool {
        self.undone.pop().map(|m| self.items.push(m)).is_some()
    }

    pub fn can_undo(&self) -> bool {
        !self.items.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }
}

// ---------------------------------------------------------------- 取色与文件名

/// 放大镜里显示和复制的颜色值：`#RRGGBB` 或 `RGB(r, g, b)`。
pub fn color_text(rgb: u32, hex: bool) -> String {
    let (r, g, b) = ((rgb >> 16) & 0xFF, (rgb >> 8) & 0xFF, rgb & 0xFF);
    if hex {
        format!("#{r:02X}{g:02X}{b:02X}")
    } else {
        format!("RGB({r}, {g}, {b})")
    }
}

/// 保存时的默认文件名，如 `Mousetroke_2026-12-19_15-30-12.png`。
pub fn file_name(now: crate::action_datetime::LocalDateTime) -> String {
    format!(
        "Mousetroke_{:04}-{:02}-{:02}_{:02}-{:02}-{:02}.png",
        now.year, now.month, now.day, now.hour, now.minute, now.second
    )
}

#[cfg(test)]
#[path = "snip_tests.rs"]
mod tests;
