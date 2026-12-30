//! 曲线手势：等距重采样与有界旋转的 Protractor 模板匹配。
//!
//! 保留起点、绘制方向和长宽比；只消除平移、等比缩放及少量旋转。
//! 模板保存归一化坐标的千分位整数，匹配时直接读取，不在样本循环内分配内存。

use std::f64::consts::FRAC_PI_2;

/// 每条笔画重采样后的点数。
pub const SAMPLE_POINTS: usize = 64;
/// 折线型输入的严格阈值；基于真实 G/C/O/Z/S/6、12 条实用 G、3 条实用直线及 2700 条合成折线。
/// 零误接受要求高于合成最高误匹配 0.800959；按千分位取最低安全值 0.801。
/// 即使用户把 Z/✓ 录为 Shape，也不能让相似直线借用曲线的宽松阈值。
pub const ACCEPT: f64 = 0.801;
/// 曲线型输入的阈值；在相同真实/合成数据上固定折线阈值后扫描，优先零误接受，
/// 再最大化实用 G、真实留一法与合成准确率。两档由输入几何决定，与模板类型无关。
/// 0.001 步长下取保持最优 12/12、30/30、1794/1800 的最高阈值 0.687；
/// 真实样本同时覆盖已归一化夹具及 match_chain_path 的原始路径入口。
/// 合成直线/折线 0/2700、实用直线 0/3、真实及合成错类均为 0。
pub const ACCEPT_CURVE: f64 = 0.687;
/// 最佳绑定必须领先其他绑定的分数。0.04 用于拒绝近似形状之间的歧义；
/// 同一绑定的多个样本不互相竞争。减小此值会增加相似绑定之间的误识别。
pub const MARGIN: f64 = 0.04;
/// 允许补偿的最大旋转（弧度），不做起始角度对齐。
pub const ROTATION_LIMIT: f64 = 20.0 * std::f64::consts::PI / 180.0;

/// 录制时的建议类型；用户仍可把同一笔画切换为另一种类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrokeKind {
    Polyline,
    Shape,
}

/// 同时检查几何折线与八方向量化结果，避免把圆角折线误当作曲线。
/// 先等距采样，使判断不依赖绘制速度、尺寸和鼠标事件密度；退化输入交给录制器报错。
pub fn classify_stroke(raw: &[(f64, f64)]) -> StrokeKind {
    let Some(path) = normalize(raw) else { return StrokeKind::Polyline };
    classify_normalized_stroke(&path)
}

/// 对已经归一化的 64 点路径分类，供低层钩子直接复用；不重复重采样。
/// RDP 最坏 O(64²)，其余检查与最多三次八方向量化均为 O(64)，临时存储也只随 64 点增长。
/// 点数错误、非有限值或退化向量按折线处理，匹配器另行拒绝这些输入。
pub fn classify_normalized_stroke(path: &[(f64, f64)]) -> StrokeKind {
    if energy(path).is_none() { return StrokeKind::Polyline; }
    let mut bounds = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for &(x, y) in path {
        bounds.0 = bounds.0.min(x);
        bounds.1 = bounds.1.max(x);
        bounds.2 = bounds.2.min(y);
        bounds.3 = bounds.3.max(y);
    }
    let diagonal = (bounds.1 - bounds.0).hypot(bounds.3 - bounds.2);
    let (a, b) = (path[0], path[SAMPLE_POINTS - 1]);
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let chord = dx.hypot(dy);
    // 近直线的独立抖动/收笔尾巴可能触发主干转弯检查。首尾弦覆盖整条笔画，
    // 且所有点都在弦宽 8% 的走廊内时仍是折线；回环和明显弯曲不走此捷径。
    if chord >= diagonal * 0.9 && path.iter().all(|p| ((p.0 - a.0) * dy - (p.1 - a.1) * dx).abs() <= chord * chord * 0.08) {
        return StrokeKind::Polyline;
    }
    // 固定 64 点，显式栈避免递归。
    let tolerance = diagonal * 0.06;
    let mut pending = vec![(0, path.len() - 1)];
    let mut vertices = vec![0];
    while let Some((start, end)) = pending.pop() {
        let (a, b) = (path[start], path[end]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length_sq = dx * dx + dy * dy;
        let furthest = (start + 1..end).map(|i| {
            let p = path[i];
            let t = if length_sq > 0.0 { ((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length_sq } else { 0.0 }.clamp(0.0, 1.0);
            (i, (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy))
        }).max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, _)) = furthest.filter(|(_, distance)| *distance > tolerance) {
            pending.extend([(start, i), (i, end)]);
        } else {
            vertices.push(end);
        }
    }
    vertices.sort_unstable();
    if vertices.len() > 5 {
        return StrokeKind::Shape;
    }
    // 折线的弯曲应集中在拐角；检查主干中部，识别被粗简化掩盖的缓慢转弯。
    let direction = |i: usize| {
        let (a, b) = (path[vertices[i]], path[vertices[i + 1]]);
        (b.0 - a.0, b.1 - a.1)
    };
    for (i, v) in vertices.windows(2).enumerate() {
        let u = direction(i);
        let sharp_corner = i.checked_sub(1).into_iter().chain((i + 2 < vertices.len()).then_some(i + 1)).any(|j| {
            let w = direction(j);
            let product = u.0.hypot(u.1) * w.0.hypot(w.1);
            product > 0.0 && (u.0 * w.0 + u.1 * w.1) / product < 75.0f64.to_radians().cos()
        });
        if sharp_corner { continue; }
        let span = v[1] - v[0];
        // 至少覆盖约六分之一笔长才检查主干方向，短圆角不参与。
        if span < SAMPLE_POINTS / 6 + 1 { continue; }
        let length: f64 = path[v[0]..=v[1]].windows(2).map(|p| (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1)).sum();
        let chord = (path[v[1]].0 - path[v[0]].0).hypot(path[v[1]].1 - path[v[0]].1);
        if chord < length * 0.85 { continue; }
        let (a, mid, b) = (path[v[0] + span / 5], path[v[0] + span / 2], path[v[1] - span / 5]);
        let (u, w) = ((mid.0 - a.0, mid.1 - a.1), (b.0 - mid.0, b.1 - mid.1));
        let product = u.0.hypot(u.1) * w.0.hypot(w.1);
        if product > 0.0 && (u.0 * w.0 + u.1 * w.1).abs() / product < 10.0f64.to_radians().cos() {
            return StrokeKind::Shape;
        }
    }
    let pixels: Vec<_> = path.iter().map(|&(x, y)| (x * 1000.0, y * 1000.0)).collect();
    // 邻近网格取最简结果，避免圆角恰好跨过量化边界而多出一格过渡。
    if [80.0, 100.0, 120.0].iter().any(|grid| crate::recognizer::record_points(&pixels, diagonal * grid).len() / 2 <= 5) {
        StrokeKind::Polyline
    } else {
        StrokeKind::Shape
    }
}

/// 只按绘制输入的几何选择接受阈值；设置提示和实际匹配共用此入口。
pub fn acceptance_threshold(path_norm: &[(f64, f64)]) -> f64 {
    match classify_normalized_stroke(path_norm) {
        StrokeKind::Shape => ACCEPT_CURVE,
        StrokeKind::Polyline => ACCEPT,
    }
}

/// 原始像素路径 → 64 个等距点 → 质心归零 → 按包围盒长边等比缩放。
/// 少于两点、总长不足一像素、非有限坐标或退化路径返回 `None`。
pub fn normalize(raw: &[(f64, f64)]) -> Option<Vec<(f64, f64)>> {
    if raw.len() < 2 || raw.iter().any(|(x, y)| !x.is_finite() || !y.is_finite()) {
        return None;
    }
    let length: f64 = raw.windows(2).map(|p| (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1)).sum();
    if !length.is_finite() || length < 1.0 {
        return None;
    }
    let origin = raw[0];
    let mut sampled = Vec::with_capacity(SAMPLE_POINTS);
    sampled.push((0.0, 0.0));
    let mut traversed = 0.0;
    for pair in raw.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let segment = (b.0 - a.0).hypot(b.1 - a.1);
        if segment == 0.0 {
            continue;
        }
        while sampled.len() < SAMPLE_POINTS - 1 {
            let target = length * (sampled.len() as f64 / (SAMPLE_POINTS - 1) as f64);
            if target > traversed + segment {
                break;
            }
            let t = ((target - traversed) / segment).clamp(0.0, 1.0);
            sampled.push((a.0 - origin.0 + t * (b.0 - a.0), a.1 - origin.1 + t * (b.1 - a.1)));
        }
        traversed += segment;
    }
    let last = raw.last()?;
    sampled.push((last.0 - origin.0, last.1 - origin.1));
    if sampled.len() != SAMPLE_POINTS {
        return None;
    }
    let (mut cx, mut cy) = (0.0, 0.0);
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for &(x, y) in &sampled {
        cx += x / SAMPLE_POINTS as f64;
        cy += y / SAMPLE_POINTS as f64;
        min_x = min_x.min(x);
        max_x = max_x.max(x);
        min_y = min_y.min(y);
        max_y = max_y.max(y);
    }
    let size = (max_x - min_x).max(max_y - min_y);
    if !size.is_finite() || size <= f64::EPSILON {
        return None;
    }
    for (x, y) in &mut sampled {
        *x = (*x - cx) / size;
        *y = (*y - cy) / size;
    }
    Some(sampled)
}

/// 将已归一化的模板编码为交替排列的 x/y 千分位整数。
pub fn encode(points: &[(f64, f64)]) -> Vec<i32> {
    points.iter().flat_map(|&(x, y)| [(x * 1000.0).round() as i32, (y * 1000.0).round() as i32]).collect()
}

/// 围成的面积和首尾的距离：以起点为原点算有向面积，收尾处按直线补上。
fn enclosed(path: &[(f64, f64)]) -> Option<(f64, f64)> {
    let (first, last) = (path.first()?, path.last()?);
    let area = path.windows(2).map(|p| (p[0].0 - first.0) * (p[1].1 - first.1) - (p[1].0 - first.0) * (p[0].1 - first.1)).sum::<f64>().abs() / 2.0;
    Some((area, (last.0 - first.0).hypot(last.1 - first.1)))
}

/// 沿 `(ax, ay)` 方向量的长度。
fn extent(path: &[(f64, f64)], ax: f64, ay: f64) -> f64 {
    let (lo, hi) = path.iter().map(|p| p.0 * ax + p.1 * ay).fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
    hi - lo
}

/// 画的是方框：转到某个角度时，几乎填满外框。手画的椭圆不到 0.8，方框在 0.85 以上。
pub fn is_box(path: &[(f64, f64)]) -> bool {
    const BOX_FILL: f64 = 0.84;
    let Some((area, _)) = enclosed(path) else { return false };
    (0..90).step_by(3).any(|degree| {
        let (sin, cos) = f64::from(degree).to_radians().sin_cos();
        area >= BOX_FILL * extent(path, cos, sin) * extent(path, -sin, cos)
    })
}

/// 画成一圈（圆、扁圈都算）：首尾靠近、围出的面积占外框一半以上。返回外框短边长度，单位同输入。
/// 椭圆占外框 0.785，三角形 0.5。外框顺着圈的长轴量：扁圈歪一点，正着量的外框会高出很多。
pub fn loop_size(path: &[(f64, f64)]) -> Option<f64> {
    const MAX_GAP: f64 = 0.35;
    const MIN_FILL: f64 = 0.55;
    let (area, gap) = enclosed(path)?;
    let n = path.len() as f64;
    let (cx, cy) = (path.iter().map(|p| p.0).sum::<f64>() / n, path.iter().map(|p| p.1).sum::<f64>() / n);
    let (xx, yy, xy) = path.iter().map(|p| (p.0 - cx, p.1 - cy)).fold((0.0, 0.0, 0.0), |s, (x, y)| (s.0 + x * x, s.1 + y * y, s.2 + x * y));
    let (sin, cos) = ((2.0 * xy).atan2(xx - yy) / 2.0).sin_cos();
    let (w, h) = (extent(path, cos, sin), extent(path, -sin, cos));
    (w > 0.0 && h > 0.0 && gap <= MAX_GAP * w.hypot(h) && area >= MIN_FILL * w * h).then_some(w.min(h))
}

fn valid_encoding(encoded: &[i32]) -> bool {
    encoded.len() == SAMPLE_POINTS * 2 && encoded.iter().all(|v| (-1000..=1000).contains(v))
}

/// 解码一个归一化模板；错误长度或超出归一化值域的坐标返回 `None`。
pub fn decode(encoded: &[i32]) -> Option<Vec<(f64, f64)>> {
    valid_encoding(encoded).then(|| encoded.as_chunks::<2>().0.iter().map(|p| (p[0] as f64 / 1000.0, p[1] as f64 / 1000.0)).collect())
}

fn energy(points: &[(f64, f64)]) -> Option<f64> {
    if points.len() != SAMPLE_POINTS || points.iter().any(|(x, y)| !x.is_finite() || !y.is_finite()) {
        return None;
    }
    let value: f64 = points.iter().map(|(x, y)| x * x + y * y).sum();
    (value.is_finite() && value > f64::EPSILON).then_some(value)
}

fn score(dot: f64, cross: f64, a_energy: f64, b_energy: f64) -> f64 {
    if !dot.is_finite() || !cross.is_finite() || !b_energy.is_finite() || b_energy <= f64::EPSILON {
        return 0.0;
    }
    // dot*cos(θ) + cross*sin(θ) 的极大值；atan2 保留象限，随后限制补偿角。
    let angle = cross.atan2(dot).clamp(-ROTATION_LIMIT, ROTATION_LIMIT);
    let (sin, cos) = angle.sin_cos();
    let cosine = ((dot * cos + cross * sin) / a_energy.sqrt() / b_energy.sqrt()).clamp(-1.0, 1.0);
    if cosine >= 1.0 - 1e-14 {
        1.0
    } else {
        (1.0 - cosine.acos() / FRAC_PI_2).clamp(0.0, 1.0)
    }
}

/// 两个归一化路径的相似度（0..=1），1 表示完全一致；只补偿 ±20° 的旋转。
/// 非有限值、退化向量或点数错误记为 0 分。
pub fn similarity(a: &[(f64, f64)], b: &[(f64, f64)]) -> f64 {
    let (Some(a_energy), Some(b_energy)) = (energy(a), energy(b)) else { return 0.0 };
    let (mut dot, mut cross) = (0.0, 0.0);
    for (&(ax, ay), &(bx, by)) in a.iter().zip(b) {
        dot += ax * bx + ay * by;
        cross += ax * by - ay * bx;
    }
    score(dot, cross, a_energy, b_energy)
}

/// 一组样本的一致度：两两相似度的最小值（与设置界面显示的"样本一致度"同口径）。
/// 有效样本少于两个时返回 `None`。
pub fn consistency(templates: &[Vec<i32>]) -> Option<f64> {
    let paths: Vec<_> = templates.iter().filter_map(|t| decode(t)).collect();
    let mut lowest: Option<f64> = None;
    for (i, a) in paths.iter().enumerate() {
        for b in &paths[i + 1..] {
            let s = similarity(a, b);
            lowest = Some(lowest.map_or(s, |l| l.min(s)));
        }
    }
    lowest
}

/// 两组样本的交叉相似度：A 的每个样本取它与 B 各样本的最高分求平均，B 对 A 同样计算，取较小者。
/// 含义是"用一方的样本去画，引擎能否认出另一方"，两个方向都要成立。任一方没有有效样本时为 0。
pub fn cross_similarity(a: &[Vec<i32>], b: &[Vec<i32>]) -> f64 {
    let a: Vec<_> = a.iter().filter_map(|t| decode(t)).collect();
    let b: Vec<_> = b.iter().filter_map(|t| decode(t)).collect();
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let directed = |from: &[Vec<(f64, f64)>], to: &[Vec<(f64, f64)>]| {
        from.iter().map(|p| to.iter().map(|q| similarity(p, q)).fold(0.0f64, f64::max)).sum::<f64>() / from.len() as f64
    };
    directed(&a, &b).min(directed(&b, &a))
}

/// 两组样本互相作为绘制输入时的接受阈值：取所有样本中最严格的一档（与引擎匹配同口径）。
pub fn pair_threshold(a: &[Vec<i32>], b: &[Vec<i32>]) -> f64 {
    a.iter().chain(b).filter_map(|t| decode(t)).map(|p| acceptance_threshold(&p)).fold(ACCEPT_CURVE, f64::max)
}

fn encoded_similarity(path: &[(f64, f64)], path_energy: f64, template: &[i32]) -> f64 {
    if !valid_encoding(template) {
        return 0.0;
    }
    let (mut dot, mut cross, mut template_energy) = (0.0, 0.0, 0.0);
    for (&(ax, ay), p) in path.iter().zip(template.as_chunks::<2>().0) {
        // 向量夹角不受统一倍数影响，因此无需解码或除以 1000。
        let (bx, by) = (p[0] as f64, p[1] as f64);
        dot += ax * bx + ay * by;
        cross += ax * by - ay * bx;
        template_energy += bx * bx + by * by;
    }
    score(dot, cross, path_energy, template_energy)
}

/// 每个绑定取其所有样本的最高分；达标且领先其他 id 至少 [`MARGIN`] 才接受。
/// id 可用绑定索引或稳定标识；同一 id 的样本即使分列多项也不参与歧义竞争。
/// 分类只检查已归一化的 64 点；时间复杂度 O(64² + 模板数 × 64)，样本循环不分配内存。
pub fn best_match<Id: Copy + Eq>(path_norm: &[(f64, f64)], candidates: &[(Id, &[Vec<i32>])]) -> Option<(Id, f64)> {
    let path_energy = energy(path_norm)?;
    let mut best = None;
    let mut runner_up = 0.0f64;
    for &(id, samples) in candidates {
        let candidate_score = samples.iter().map(|s| encoded_similarity(path_norm, path_energy, s)).fold(0.0f64, f64::max);
        match best {
            None => best = Some((id, candidate_score)),
            Some((best_id, best_score)) if id == best_id => best = Some((id, best_score.max(candidate_score))),
            Some((_, best_score)) if candidate_score > best_score => {
                runner_up = best_score;
                best = Some((id, candidate_score));
            }
            _ => runner_up = runner_up.max(candidate_score),
        }
    }
    let accept = acceptance_threshold(path_norm);
    best.filter(|&(_, value)| value >= accept && value - runner_up >= MARGIN)
}
