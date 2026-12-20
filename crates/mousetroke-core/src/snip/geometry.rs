//! 选区几何：矩形、拖动手柄、像素微调、点选窗口。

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
