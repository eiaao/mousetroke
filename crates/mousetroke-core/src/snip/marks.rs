//! 标注：一笔的数据、点选与编辑（移动、改大小），以及撤销记录。

use super::{drag, Handle, Rect, Size, Tool};

/// 一笔标注。矩形、椭圆、箭头、模糊是起点和终点，画笔类是一串点，文字是左上角一个点。
#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    pub tool: Tool,
    pub pts: Vec<(i32, i32)>,
    pub text: String,
    pub color: u32,
    pub size: Size,
}

/// 选中图形上的手柄：矩形、椭圆是外框的边角，箭头是两端（点的下标）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grip {
    Box(Handle),
    Point(usize),
}

impl Mark {
    /// 从 `p` 开始画一笔。
    pub fn new(tool: Tool, p: (i32, i32), color: u32, size: Size) -> Mark {
        let pts = if matches!(tool, Tool::Rect | Tool::Ellipse | Tool::Arrow | Tool::Blur) { vec![p, p] } else { vec![p] };
        Mark { tool, pts, text: String::new(), color, size }
    }

    /// 拖到 `p`。`shift`：矩形、椭圆、模糊取正方形，箭头按 45° 吸附。
    pub fn update(&mut self, p: (i32, i32), shift: bool) {
        let a = self.pts[0];
        match self.tool {
            Tool::Rect | Tool::Ellipse | Tool::Blur => self.pts[1] = if shift { square(a, p) } else { p },
            Tool::Arrow => self.pts[1] = if shift { snap45(a, p) } else { p },
            Tool::Text => {}
            _ if self.pts.last() != Some(&p) => self.pts.push(p),
            _ => {}
        }
    }

    /// 太小、看不出来的一笔（单击）不保留；画笔类单击仍留下一个点；文字要有字。
    pub fn is_visible(&self) -> bool {
        let (a, b) = (self.pts[0], self.pts[self.pts.len() - 1]);
        match self.tool {
            Tool::Text => !self.text.trim().is_empty(),
            Tool::Pen | Tool::Marker | Tool::Mosaic => true,
            Tool::Arrow => (a.0 - b.0).abs() + (a.1 - b.1).abs() >= 4,
            _ => (a.0 - b.0).abs() >= 2 && (a.1 - b.1).abs() >= 2,
        }
    }

    /// 包住所有点的矩形（还没算线宽；文字的大小要量字形，由绘制端算）。
    pub fn bounds(&self) -> Rect {
        self.pts.iter().fold(Rect::default(), |r, p| r.union(&Rect::new(p.0, p.1, 1, 1)))
    }

    /// 点 `p` 是否落在矩形、椭圆、箭头的线上（`tol` 含半个线宽）。只认边线，框里面空白处可以再画新的。
    pub fn hit(&self, p: (i32, i32), tol: f64) -> bool {
        let r = self.bounds();
        let (x, y, l, t, rt, bt) = (p.0 as f64, p.1 as f64, r.x as f64, r.y as f64, (r.right() - 1) as f64, (r.bottom() - 1) as f64);
        match self.tool {
            Tool::Rect => x >= l - tol && x <= rt + tol && y >= t - tol && y <= bt + tol && !(x > l + tol && x < rt - tol && y > t + tol && y < bt - tol),
            Tool::Ellipse => {
                let (rx, ry) = (((rt - l) / 2.0).max(0.5), ((bt - t) / 2.0).max(0.5));
                let (dx, dy) = (x - l - rx, y - t - ry);
                let d = ((dx / rx).powi(2) + (dy / ry).powi(2)).sqrt();
                // 沿着圆心到这点的方向，离边线多远
                if d == 0.0 { rx.min(ry) <= tol } else { (d - 1.0).abs() * dx.hypot(dy) / d <= tol }
            }
            Tool::Arrow => {
                let ((ax, ay), (bx, by)) = ((self.pts[0].0 as f64, self.pts[0].1 as f64), (self.pts[1].0 as f64, self.pts[1].1 as f64));
                let (vx, vy) = (bx - ax, by - ay);
                let len2 = vx * vx + vy * vy;
                let k = if len2 == 0.0 { 0.0 } else { (((x - ax) * vx + (y - ay) * vy) / len2).clamp(0.0, 1.0) };
                (x - ax - k * vx).hypot(y - ay - k * vy) <= tol
            }
            _ => false,
        }
    }

    /// 手柄和位置。
    pub fn grips(&self) -> Vec<(Grip, (i32, i32))> {
        match self.tool {
            Tool::Rect | Tool::Ellipse => Handle::around(&self.bounds()).map(|(h, p)| (Grip::Box(h), p)).to_vec(),
            Tool::Arrow => self.pts.iter().enumerate().map(|(i, p)| (Grip::Point(i), *p)).collect(),
            _ => Vec::new(),
        }
    }

    /// 点中的手柄（`radius`：手柄半径）。
    pub fn grip_at(&self, p: (i32, i32), radius: i32) -> Option<Grip> {
        self.grips().into_iter().find(|(_, g)| (g.0 - p.0).abs() <= radius && (g.1 - p.1).abs() <= radius).map(|(g, _)| g)
    }

    /// 从 `start` 拖到 `now` 后的样子：`grip` 为 `None` 是整体移动（留在 `bounds` 里），
    /// 否则改大小（拖过对边自动翻转）或挪箭头一端（`shift` 按 45° 吸附）。
    pub fn edited(&self, grip: Option<Grip>, start: (i32, i32), now: (i32, i32), shift: bool, bounds: &Rect) -> Mark {
        let mut m = self.clone();
        let b = self.bounds();
        match grip {
            None => {
                let to = drag(&b, Handle::MOVE, start, now, bounds);
                m.pts.iter_mut().for_each(|p| *p = (p.0 + to.x - b.x, p.1 + to.y - b.y));
            }
            Some(Grip::Box(h)) => {
                let r = drag(&b, h, start, now, bounds);
                m.pts = vec![(r.x, r.y), (r.right() - 1, r.bottom() - 1)];
            }
            Some(Grip::Point(i)) => {
                let p = if shift { snap45(self.pts[1 - i], now) } else { now };
                m.pts[i] = bounds.clamp_point(p);
            }
        }
        m
    }
}

fn square(a: (i32, i32), p: (i32, i32)) -> (i32, i32) {
    let d = (p.0 - a.0).abs().max((p.1 - a.1).abs());
    // 横着或竖着拖时另一边没有方向：按向右、向下算，免得边长成 0
    let dir = |v: i32| if v < 0 { -1 } else { 1 };
    (a.0 + d * dir(p.0 - a.0), a.1 + d * dir(p.1 - a.1))
}

fn snap45(a: (i32, i32), p: (i32, i32)) -> (i32, i32) {
    let (dx, dy) = ((p.0 - a.0) as f64, (p.1 - a.1) as f64);
    let step = std::f64::consts::FRAC_PI_4;
    let angle = (dy.atan2(dx) / step).round() * step;
    let len = dx.hypot(dy);
    (a.0 + (len * angle.cos()).round() as i32, a.1 + (len * angle.sin()).round() as i32)
}

/// 一步可撤销的改动：第 `index` 笔从 `before` 变成 `after`（`None` 表示不存在：新加或删掉）。
#[derive(Debug, Clone, PartialEq)]
struct Change {
    index: usize,
    before: Option<Mark>,
    after: Option<Mark>,
}

impl Change {
    fn apply(&self, items: &mut Vec<Mark>, back: bool) {
        let (from, to) = if back { (&self.after, &self.before) } else { (&self.before, &self.after) };
        match (from, to) {
            (None, Some(m)) => items.insert(self.index, m.clone()),
            (Some(_), None) => drop(items.remove(self.index)),
            (Some(_), Some(m)) => items[self.index] = m.clone(),
            (None, None) => {}
        }
    }
}

/// 标注列表，带撤销和重做。可以新加一笔，也可以修改或删掉已有的；撤销、重做严格按相反顺序，下标总对得上。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Marks {
    pub items: Vec<Mark>,
    done: Vec<Change>,
    undone: Vec<Change>,
}

impl Marks {
    pub fn push(&mut self, m: Mark) {
        self.change(self.items.len(), Some(m));
    }

    /// 改掉第 `index` 笔，叠放顺序不变。
    pub fn replace(&mut self, index: usize, m: Mark) {
        self.change(index, Some(m));
    }

    pub fn remove(&mut self, index: usize) {
        self.change(index, None);
    }

    /// 没变化不记；记下后之前撤销的不能再重做。
    fn change(&mut self, index: usize, after: Option<Mark>) {
        let before = self.items.get(index).cloned();
        if before == after || (before.is_none() && index != self.items.len()) {
            return;
        }
        let c = Change { index, before, after };
        c.apply(&mut self.items, false);
        self.done.push(c);
        self.undone.clear();
    }

    pub fn undo(&mut self) -> bool {
        let Some(c) = self.done.pop() else { return false };
        c.apply(&mut self.items, true);
        self.undone.push(c);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(c) = self.undone.pop() else { return false };
        c.apply(&mut self.items, false);
        self.done.push(c);
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }
}
