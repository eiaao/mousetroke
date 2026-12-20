//! 编辑已画好的矩形、椭圆、箭头：点选（按边线判定）、手柄、移动和改大小。

use super::{drag, snap45, Handle, Rect, Shape};

/// 选中图形上的手柄：矩形、椭圆是外框的 8 个，箭头是起点和终点。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeHandle {
    Box(Handle),
    Start,
    End,
}

/// 能再编辑的图形。
pub fn is_editable(shape: &Shape) -> bool {
    matches!(shape, Shape::Rect { .. } | Shape::Ellipse { .. } | Shape::Arrow { .. })
}

/// 点 `p` 是否落在图形的线上（`tol`：容差，含半个线宽）。只认边线，框里面空白处可以再画新的。
pub fn hit_shape(shape: &Shape, p: (i32, i32), tol: f64) -> bool {
    let (x, y) = (p.0 as f64, p.1 as f64);
    match shape {
        Shape::Rect { a, b } => {
            let r = Rect::from_points(*a, *b);
            let (l, t, rt, bt) = (r.x as f64, r.y as f64, (r.right() - 1) as f64, (r.bottom() - 1) as f64);
            let inside_outer = x >= l - tol && x <= rt + tol && y >= t - tol && y <= bt + tol;
            let inside_inner = x > l + tol && x < rt - tol && y > t + tol && y < bt - tol;
            inside_outer && !inside_inner
        }
        Shape::Ellipse { a, b } => {
            let r = Rect::from_points(*a, *b);
            let (rx, ry) = (((r.w - 1) as f64 / 2.0).max(0.5), ((r.h - 1) as f64 / 2.0).max(0.5));
            let (dx, dy) = (x - (r.x as f64 + rx), y - (r.y as f64 + ry));
            let d = ((dx / rx).powi(2) + (dy / ry).powi(2)).sqrt();
            if d == 0.0 {
                return rx.min(ry) <= tol;
            }
            // 沿着圆心到这点的方向，离边线多远
            (d - 1.0).abs() * dx.hypot(dy) / d <= tol
        }
        Shape::Arrow { a, b } => segment_distance((x, y), (a.0 as f64, a.1 as f64), (b.0 as f64, b.1 as f64)) <= tol,
        _ => false,
    }
}

fn segment_distance(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (vx, vy) = (b.0 - a.0, b.1 - a.1);
    let len2 = vx * vx + vy * vy;
    let t = if len2 == 0.0 { 0.0 } else { (((p.0 - a.0) * vx + (p.1 - a.1) * vy) / len2).clamp(0.0, 1.0) };
    (p.0 - (a.0 + t * vx)).hypot(p.1 - (a.1 + t * vy))
}

/// 手柄位置。
pub fn shape_handles(shape: &Shape) -> Vec<(ShapeHandle, (i32, i32))> {
    match shape {
        Shape::Rect { a, b } | Shape::Ellipse { a, b } => {
            let r = Rect::from_points(*a, *b);
            let (l, t, rt, bt) = (r.x, r.y, r.right() - 1, r.bottom() - 1);
            let (cx, cy) = ((l + rt) / 2, (t + bt) / 2);
            [(Handle::NW, (l, t)), (Handle::N, (cx, t)), (Handle::NE, (rt, t)), (Handle::W, (l, cy)), (Handle::E, (rt, cy)), (Handle::SW, (l, bt)), (Handle::S, (cx, bt)), (Handle::SE, (rt, bt))]
                .into_iter()
                .map(|(h, p)| (ShapeHandle::Box(h), p))
                .collect()
        }
        Shape::Arrow { a, b } => vec![(ShapeHandle::Start, *a), (ShapeHandle::End, *b)],
        _ => Vec::new(),
    }
}

/// 点中的手柄（`grip`：手柄半径）。
pub fn hit_shape_handle(shape: &Shape, p: (i32, i32), grip: i32) -> Option<ShapeHandle> {
    shape_handles(shape).into_iter().find(|(_, h)| (h.0 - p.0).abs() <= grip && (h.1 - p.1).abs() <= grip).map(|(h, _)| h)
}

/// 从 `start` 拖到 `now`：`handle` 为 `None` 是整体移动（留在 `bounds` 里），否则改大小或挪箭头一端。
/// `shift`：箭头一端按 45° 吸附。`from` 是开始拖时的图形。
pub fn edit_shape(from: &Shape, handle: Option<ShapeHandle>, start: (i32, i32), now: (i32, i32), shift: bool, bounds: &Rect) -> Shape {
    let clamp = |p: (i32, i32)| (p.0.clamp(bounds.x, bounds.right() - 1), p.1.clamp(bounds.y, bounds.bottom() - 1));
    let corners = |r: Rect| ((r.x, r.y), (r.right() - 1, r.bottom() - 1));
    match (from, handle) {
        (Shape::Rect { a, b } | Shape::Ellipse { a, b }, h) => {
            let h = match h {
                Some(ShapeHandle::Box(h)) => h,
                _ => Handle::Move,
            };
            let (a, b) = corners(drag(&Rect::from_points(*a, *b), h, start, now, bounds));
            match from {
                Shape::Rect { .. } => Shape::Rect { a, b },
                _ => Shape::Ellipse { a, b },
            }
        }
        (Shape::Arrow { b, .. }, Some(ShapeHandle::Start)) => Shape::Arrow { a: clamp(if shift { snap45(*b, now) } else { now }), b: *b },
        (Shape::Arrow { a, .. }, Some(ShapeHandle::End)) => Shape::Arrow { a: *a, b: clamp(if shift { snap45(*a, now) } else { now }) },
        (Shape::Arrow { a, b }, _) => {
            // 整体挪：两端一起，外框留在范围里
            let moved = drag(&Rect::from_points(*a, *b), Handle::Move, start, now, bounds);
            let r = Rect::from_points(*a, *b);
            let (dx, dy) = (moved.x - r.x, moved.y - r.y);
            Shape::Arrow { a: (a.0 + dx, a.1 + dy), b: (b.0 + dx, b.1 + dy) }
        }
        _ => from.clone(),
    }
}
