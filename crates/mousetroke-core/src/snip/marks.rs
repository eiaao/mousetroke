//! 标注：形状、样式和撤销记录。

use super::{Rect, Size, Tool};

#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    Rect { a: (i32, i32), b: (i32, i32) },
    Ellipse { a: (i32, i32), b: (i32, i32) },
    Arrow { a: (i32, i32), b: (i32, i32) },
    Pen(Vec<(i32, i32)>),
    Marker(Vec<(i32, i32)>),
    Mosaic(Vec<(i32, i32)>),
    Blur { a: (i32, i32), b: (i32, i32) },
    /// 文字，`at` 是左上角；多行用 `\n` 分隔。
    Text { at: (i32, i32), text: String },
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
            Tool::Text => Shape::Text { at: p, text: String::new() },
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
            Shape::Text { .. } => {}
        }
    }

    /// 太小、看不出来的一笔（单击）不保留；画笔类单击仍留下一个点。
    pub fn is_visible(&self) -> bool {
        match self {
            Shape::Rect { a, b } | Shape::Ellipse { a, b } | Shape::Blur { a, b } => (a.0 - b.0).abs() >= 2 && (a.1 - b.1).abs() >= 2,
            Shape::Arrow { a, b } => (a.0 - b.0).abs() + (a.1 - b.1).abs() >= 4,
            Shape::Pen(_) | Shape::Marker(_) | Shape::Mosaic(_) => true,
            Shape::Text { text, .. } => !text.trim().is_empty(),
        }
    }

    /// 包围盒（还没算线宽）。
    pub fn bounds(&self) -> Rect {
        match self {
            Shape::Rect { a, b } | Shape::Ellipse { a, b } | Shape::Arrow { a, b } | Shape::Blur { a, b } => Rect::from_points(*a, *b),
            Shape::Pen(pts) | Shape::Marker(pts) | Shape::Mosaic(pts) => {
                pts.iter().fold(Rect::default(), |r, p| r.union(&Rect::new(p.0, p.1, 1, 1)))
            }
            // 文字大小要量字形，由绘制端算
            Shape::Text { at, .. } => Rect::new(at.0, at.1, 1, 1),
        }
    }
}

fn square(a: (i32, i32), p: (i32, i32)) -> (i32, i32) {
    let (dx, dy) = (p.0 - a.0, p.1 - a.1);
    let d = dx.abs().max(dy.abs());
    (a.0 + d * dx.signum(), a.1 + d * dy.signum())
}

pub(super) fn snap45(a: (i32, i32), p: (i32, i32)) -> (i32, i32) {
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

/// 一步可撤销的操作。下标是操作时在 `items` 里的位置；撤销、重做严格按相反顺序，位置总对得上。
#[derive(Debug, Clone, PartialEq)]
enum Op {
    Add(Mark),
    Replace { index: usize, before: Mark, after: Mark },
    Remove { index: usize, mark: Mark },
}

/// 标注列表，带撤销和重做。可以新加一笔，也可以修改或删掉已有的（编辑、移动文字）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Marks {
    pub items: Vec<Mark>,
    done: Vec<Op>,
    undone: Vec<Op>,
}

impl Marks {
    /// 新画一笔：之前撤销的不能再重做。
    pub fn push(&mut self, m: Mark) {
        self.items.push(m.clone());
        self.record(Op::Add(m));
    }

    /// 改掉第 `index` 笔（叠放顺序不变）；没变化不记。
    pub fn replace(&mut self, index: usize, after: Mark) {
        let Some(slot) = self.items.get_mut(index) else { return };
        if *slot == after {
            return;
        }
        let before = std::mem::replace(slot, after.clone());
        self.record(Op::Replace { index, before, after });
    }

    pub fn remove(&mut self, index: usize) {
        if index < self.items.len() {
            let mark = self.items.remove(index);
            self.record(Op::Remove { index, mark });
        }
    }

    fn record(&mut self, op: Op) {
        self.done.push(op);
        self.undone.clear();
    }

    pub fn undo(&mut self) -> bool {
        let Some(op) = self.done.pop() else { return false };
        match &op {
            Op::Add(_) => {
                self.items.pop();
            }
            Op::Replace { index, before, .. } => self.items[*index] = before.clone(),
            Op::Remove { index, mark } => self.items.insert(*index, mark.clone()),
        }
        self.undone.push(op);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(op) = self.undone.pop() else { return false };
        match &op {
            Op::Add(m) => self.items.push(m.clone()),
            Op::Replace { index, after, .. } => self.items[*index] = after.clone(),
            Op::Remove { index, .. } => {
                self.items.remove(*index);
            }
        }
        self.done.push(op);
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }
}
