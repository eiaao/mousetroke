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

    /// 以 `(x, y)` 为中心、向外 `k` 像素的小方块。
    pub fn around((x, y): (i32, i32), k: i32) -> Rect {
        Rect::new(x, y, 1, 1).inflate(k)
    }

    /// 四条边各 `t` 像素宽的细条（上、下、左、右）。
    pub fn edges(&self, t: i32) -> [Rect; 4] {
        [Rect::new(self.x, self.y, self.w, t), Rect::new(self.x, self.bottom() - t, self.w, t), Rect::new(self.x, self.y, t, self.h), Rect::new(self.right() - t, self.y, t, self.h)]
    }

    /// 把点挪到矩形里最近的像素。
    pub fn clamp_point(&self, p: (i32, i32)) -> (i32, i32) {
        (p.0.clamp(self.x, self.right() - 1), p.1.clamp(self.y, self.bottom() - 1))
    }

    /// 整个挪进 `bounds`（比 `bounds` 大时贴住左上角）。
    pub fn clamp_into(&self, bounds: &Rect) -> Rect {
        let x = self.x.min(bounds.right() - self.w).max(bounds.x);
        let y = self.y.min(bounds.bottom() - self.h).max(bounds.y);
        Rect::new(x, y, self.w, self.h)
    }

    /// 减掉和 `o` 重叠的部分，剩下最多四块（上、下整条，中间左、右两段）。
    pub fn subtract(&self, o: &Rect) -> Vec<Rect> {
        let Some(i) = self.intersect(o) else { return if self.is_empty() { Vec::new() } else { vec![*self] } };
        [
            Rect::new(self.x, self.y, self.w, i.y - self.y),
            Rect::new(self.x, i.bottom(), self.w, self.bottom() - i.bottom()),
            Rect::new(self.x, i.y, i.x - self.x, i.h),
            Rect::new(i.right(), i.y, self.right() - i.right(), i.h),
        ]
        .into_iter()
        .filter(|r| !r.is_empty())
        .collect()
    }

    /// 从 `a` 变成 `b` 时状态变了的部分：只在其中一个里的区域（重叠处和两者之外都不变）。
    pub fn changed(a: &Rect, b: &Rect) -> Vec<Rect> {
        let mut out = a.subtract(b);
        out.extend(b.subtract(a));
        out
    }
}

// ---------------------------------------------------------------- 选区

/// 选区上能拖的部位：横、竖各取 -1、0、1，表示动左（上）边、不动、动右（下）边；都是 0 是整体移动。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Handle(pub i8, pub i8);

impl Handle {
    pub const MOVE: Handle = Handle(0, 0);

    /// 八个边角手柄和它们在 `r` 上的位置。
    pub fn around(r: &Rect) -> [(Handle, (i32, i32)); 8] {
        let at = |v: i8, lo: i32, hi: i32| [lo, (lo + hi) / 2, hi][(v + 1) as usize];
        [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)].map(|(x, y)| (Handle(x, y), (at(x, r.x, r.right() - 1), at(y, r.y, r.bottom() - 1))))
    }
}

/// 鼠标在选区的哪个部位：边框附近 `grip` 像素内算边或角（选区太小时取离得近的那边），里面算移动。
pub fn hit_handle(sel: &Rect, (x, y): (i32, i32), grip: i32) -> Option<Handle> {
    let side = |v: i32, lo: i32, hi: i32| {
        let (dl, dh) = ((v - lo).abs(), (hi - v).abs());
        if dl.min(dh) > grip { 0 } else if dl <= dh { -1 } else { 1 }
    };
    sel.inflate(grip).contains((x, y)).then(|| Handle(side(x, sel.x, sel.right() - 1), side(y, sel.y, sel.bottom() - 1)))
}

/// 从 `start` 拖到 `now`：移动时整体挪动并留在 `bounds` 里；拖边或角时可以拖过对边（自动翻转）。
pub fn drag(sel: &Rect, handle: Handle, start: (i32, i32), now: (i32, i32), bounds: &Rect) -> Rect {
    let (dx, dy) = (now.0 - start.0, now.1 - start.1);
    if handle == Handle::MOVE {
        return Rect::new(sel.x + dx, sel.y + dy, sel.w, sel.h).clamp_into(bounds);
    }
    // 按两端像素算，翻转后两端都还包含在内
    let (mut a, mut b) = ((sel.x, sel.y), (sel.right() - 1, sel.bottom() - 1));
    match handle.0 {
        -1 => a.0 += dx,
        1 => b.0 += dx,
        _ => {}
    }
    match handle.1 {
        -1 => a.1 += dy,
        1 => b.1 += dy,
        _ => {}
    }
    Rect::from_points(bounds.clamp_point(a), bounds.clamp_point(b))
}

/// 键盘微调：方向键移动，Ctrl 加方向键把那条边往外扩，Shift 加方向键把那条边往里收。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nudge {
    Move,
    Grow,
    Shrink,
}

/// `dir` 为 (-1,0)、(1,0)、(0,-1)、(0,1) 之一。扩、收的是 `dir` 指向的那条边；至少留 1 像素，不出 `bounds`。
pub fn nudge(sel: &Rect, kind: Nudge, dir: (i32, i32), bounds: &Rect) -> Rect {
    let edge = Handle(dir.0 as i8, dir.1 as i8);
    match kind {
        Nudge::Move => drag(sel, Handle::MOVE, (0, 0), dir, bounds),
        Nudge::Grow => drag(sel, edge, (0, 0), dir, bounds),
        Nudge::Shrink if (dir.0 != 0 && sel.w > 1) || (dir.1 != 0 && sel.h > 1) => drag(sel, edge, dir, (0, 0), bounds),
        Nudge::Shrink => *sel,
    }
}

/// 鼠标下的窗口：`windows` 按从前到后的顺序排列，取第一个包含光标的，裁到 `bounds` 里。
pub fn pick_window(windows: &[Rect], p: (i32, i32), bounds: &Rect) -> Option<Rect> {
    windows.iter().find(|w| w.contains(p)).and_then(|w| w.intersect(bounds))
}
