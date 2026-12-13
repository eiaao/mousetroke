//! #173：按拐点分段，原有识别失败后才用。
//!
//! 原有方式每移动一格判断一次方向，手一抖就多切出一段。这里先在整条原始轨迹上做
//! Douglas–Peucker 化简：偏离不到容差的抖动直接抹平，只留下真正的拐点；
//! 每段方向按首尾连线吸附到八方向，相邻同向的段合并，圆角和起笔、收笔顺手带偏的短段并掉。

use super::{direction, Segment};

type Point = (f64, f64);

/// 化简容差：手势外接框长边的这个比例，限制在 0.5～1.5 格之间。
const TOLERANCE: f64 = 0.12;
/// 短于最长段这个比例（且至少一格）的段视为手抖带出来的。
const SHORT: f64 = 0.3;

/// 原始轨迹（像素）→ 按拐点分好的段（格数，方向已吸附到八方向）。
pub fn segment_by_corners(path: &[Point], grid: f64) -> Vec<Segment> {
    let grid = grid.max(1.0);
    let Some(&first) = path.first() else { return Vec::new() };
    let (mut lo, mut hi) = (first, first);
    for &(x, y) in path {
        lo = (lo.0.min(x), lo.1.min(y));
        hi = (hi.0.max(x), hi.1.max(y));
    }
    let size = (hi.0 - lo.0).max(hi.1 - lo.1);
    if size < grid {
        return Vec::new();
    }
    let mut points = simplify(path, (size * TOLERANCE).clamp(grid * 0.5, grid * 1.5));
    loop {
        merge_same_direction(&mut points);
        let lens: Vec<f64> = points.windows(2).map(|w| distance(w[0], w[1])).collect();
        let longest = lens.iter().copied().fold(0.0, f64::max);
        let last = lens.len().saturating_sub(1);
        let heads: Vec<(i32, i32)> = points.windows(2).map(|w| heading(w[0], w[1])).collect();
        // 短段只有顺手带偏（与某个相邻段差 45°，如圆角带出的斜段）才算手抖；
        // 折返和直角是有意画的，去掉会把没绑定的形状猜成别的手势（←↘、←→← 变成后退），
        // 或把扁矩形的短边抹掉。不到一格的段原分段本来就看不见，一律算手抖
        let drift = |a: (i32, i32), b: (i32, i32)| a.0 * b.0 + a.1 * b.1 == 1 && a != b;
        let removable = |k: usize| (k > 0 && drift(heads[k], heads[k - 1])) || (k < last && drift(heads[k], heads[k + 1]));
        let short = (longest * SHORT).max(grid);
        let Some((k, _)) = lens.iter().enumerate()
            .filter(|&(k, &len)| last >= 1 && len < short && (len < grid || removable(k)))
            .min_by(|a, b| a.1.total_cmp(b.1)) else { break };
        // 起笔、收笔的短段直接去掉；中间的短段两端收成一点
        if k == 0 {
            points.remove(0);
        } else if k == last {
            points.pop();
        } else {
            let (a, b) = (points[k], points[k + 1]);
            points[k] = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            points.remove(k + 1);
        }
    }
    points.windows(2).map(|w| {
        let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
        let (x, y) = heading(w[0], w[1]);
        let steps = ((dx.abs().max(dy.abs()) / grid).round() as i32).max(1);
        Segment { x: x * steps, y: y * steps }
    }).collect()
}

fn heading(a: Point, b: Point) -> (i32, i32) {
    direction((b.0 - a.0).round() as i32, (b.1 - a.1).round() as i32)
}

fn distance(a: Point, b: Point) -> f64 {
    (b.0 - a.0).hypot(b.1 - a.1)
}

/// 点到线段的距离。
fn offset(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    if len2 == 0.0 {
        return distance(p, a);
    }
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0);
    distance(p, (a.0 + t * dx, a.1 + t * dy))
}

/// 沿首尾连线方向往回走超过 `eps` 时，返回往回走之前最远的点。
/// 折返点可能正好落在首尾连线上（如 ←→← 画在同一条线上），只看偏离会把它抹掉。
fn turnaround(path: &[Point], eps: f64) -> Option<usize> {
    let (a, b) = (path[0], path[path.len() - 1]);
    let len = distance(a, b);
    if len == 0.0 {
        return None;
    }
    let (ux, uy) = ((b.0 - a.0) / len, (b.1 - a.1) / len);
    let (mut far, mut at) = (0.0, 0);
    for (i, p) in path.iter().enumerate() {
        let along = (p.0 - a.0) * ux + (p.1 - a.1) * uy;
        if along > far {
            (far, at) = (along, i);
        } else if along < far - eps {
            return (at > 0).then_some(at);
        }
    }
    None
}

/// Douglas–Peucker：保留偏离超过 `eps` 的点和折返点（用栈代替递归）。
fn simplify(path: &[Point], eps: f64) -> Vec<Point> {
    let n = path.len();
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[n - 1] = true;
    let mut stack = vec![(0, n - 1)];
    while let Some((a, b)) = stack.pop() {
        let far = (a + 1..b).map(|i| (i, offset(path[i], path[a], path[b])))
            .max_by(|x, y| x.1.total_cmp(&y.1));
        let split = far.filter(|&(_, d)| d > eps).map(|(i, _)| i)
            .or_else(|| turnaround(&path[a..=b], eps).map(|i| a + i));
        if let Some(i) = split {
            keep[i] = true;
            stack.push((a, i));
            stack.push((i, b));
        }
    }
    path.iter().zip(keep).filter_map(|(p, k)| k.then_some(*p)).collect()
}

fn merge_same_direction(points: &mut Vec<Point>) {
    let mut i = 1;
    while i + 1 < points.len() {
        if heading(points[i - 1], points[i]) == heading(points[i], points[i + 1]) {
            points.remove(i);
        } else {
            i += 1;
        }
    }
}
