//! #173：用不同幅度、弧度和鼠标事件密度回放手势，不需要真实桌面。
use mousetroke_core::caps::Platform;
use mousetroke_core::matcher::{self, Trigger};
use mousetroke_core::recognizer::{arrows, segment_by_corners, PathTracker, Segment};
use mousetroke_core::schema::{Config, MouseButton};

type Point = (f64, f64);

fn replay(raw: &[Point], grid: f64) -> (Vec<Segment>, Vec<Point>) {
    let mut tracker = PathTracker::new(grid);
    tracker.start(raw[0].0, raw[0].1);
    let mut path = vec![raw[0]];
    for &(x, y) in &raw[1..] {
        tracker.add_point(x, y);
        let (a, b) = *path.last().unwrap();
        if (x - a).hypot(y - b) >= 2.0 {
            path.push((x, y));
        }
    }
    (tracker.strokes(), path)
}

/// 手腕带弧度地左划再水平返回：起笔先往下带 `drift × width`。
fn curved_return(width: usize, drift: f64, spacing: usize) -> Vec<Point> {
    let n = width.div_ceil(spacing);
    (0..=2 * n)
        .map(|i| {
            let t = i.min(2 * n - i) as f64 / n as f64;
            let y = if i <= n { 1.0 - (1.0 - t).powi(4) } else { 1.0 };
            (-(t * width as f64).round(), (drift * width as f64 * y).round())
        })
        .collect()
}

/// 折线逐像素插值，叠加垂直于前进方向的抖动（振幅 px，周期 px）。
fn wobbly(corners: &[Point], amplitude: f64, period: f64) -> Vec<Point> {
    let mut out = vec![corners[0]];
    let mut walked = 0.0;
    for w in corners.windows(2) {
        let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
        let len = dx.hypot(dy);
        for i in 1..=len as usize {
            let t = i as f64 / len;
            let wave = amplitude * ((walked + i as f64) / period * std::f64::consts::TAU).sin();
            out.push(((w[0].0 + dx * t - dy / len * wave).round(), (w[0].1 + dy * t + dx / len * wave).round()));
        }
        walked += len;
    }
    out
}

/// 先常规匹配，失败再按拐点分段；返回（原分段箭头，命中的内置手势名）。
fn recognize(raw: &[Point]) -> (String, Option<String>) {
    let config = Config::builtin_for(Platform::Windows);
    let scopes = matcher::resolve_scopes(&config, false, None);
    let steps = matcher::build_steps(Trigger::Button(MouseButton::Right), &[], Some(0));
    let (segs, path) = replay(raw, 30.0);
    let corners = segment_by_corners(&path, 30.0);
    let hit = matcher::match_chain(&scopes, &steps, &segs)
        .map(|(b, _)| b)
        .or_else(|| matcher::match_chain_corners(&scopes, std::slice::from_ref(&steps), &segs, &corners));
    (arrows(&segs), hit.and_then(|b| b.name_key.clone()))
}

#[test]
fn curved_return_is_backspace_across_widths_and_event_spacing() {
    for width in [120, 160, 200, 240, 280, 300, 320, 360] {
        for spacing in [1, 2, 4, 8, 16] {
            for drift in [0.10, 0.15, 0.20, 0.25] {
                let (seen, hit) = recognize(&curved_return(width, drift, spacing));
                assert_eq!(hit.as_deref(), Some("builtin.gesture.backspace"), "width={width} spacing={spacing} drift={drift} {seen}");
            }
        }
    }
}

#[test]
fn wobble_that_splits_many_segments_is_smoothed_out() {
    let mut rescued = 0;
    for (amplitude, period) in [(6., 40.), (8., 60.), (10., 80.), (12., 100.)] {
        for (name, shape) in [
            ("builtin.gesture.backspace", vec![(0., 0.), (-300., 0.), (0., 0.)]),
            ("builtin.gesture.close_tab", vec![(0., 0.), (0., 240.), (240., 240.)]),
            ("builtin.gesture.refresh", vec![(0., 0.), (-200., 0.), (-200., -200.), (0., -200.)]),
        ] {
            let (seen, hit) = recognize(&wobbly(&shape, amplitude, period));
            rescued += (seen.split(' ').count() != shape.len() - 1) as usize;
            assert_eq!(hit.as_deref(), Some(name), "amplitude={amplitude} period={period} {seen}");
        }
    }
    assert!(rescued > 0, "样本应包含原有分段方式认不出的抖动");
}

#[test]
fn hooks_in_the_middle_or_at_the_end_are_tolerated() {
    let (seen, hit) = recognize(&[(0., 0.), (-200., 0.), (-110., 0.), (-60., 50.), (100., 50.)]);
    assert_eq!((seen.as_str(), hit.as_deref()), ("← → ↘ →", Some("builtin.gesture.backspace")));
    let (seen, hit) = recognize(&[(0., 0.), (-200., 0.), (100., 0.), (160., -60.)]);
    assert_eq!((seen.as_str(), hit.as_deref()), ("← → ↗", Some("builtin.gesture.backspace")));
}

#[test]
fn corners_keep_real_turns() {
    let arrows_of = |raw: &[Point]| arrows(&segment_by_corners(&replay(raw, 30.0).1, 30.0));
    assert_eq!(arrows_of(&[(0., 0.), (0., 180.), (180., 180.)]), "↓ →");
    assert_eq!(arrows_of(&[(0., 0.), (-180., 180.)]), "↙");
    assert_eq!(arrows_of(&[(0., 0.), (-240., 0.), (0., 0.)]), "← →");
    assert_eq!(arrows_of(&[(0., 0.), (0., -150.), (150., -150.), (150., 0.), (0., 0.)]), "↑ → ↓ ←");
    // 直线不会被抖动拆成斜线（#73）
    assert_eq!(arrows_of(&wobbly(&[(0., 0.), (300., 0.)], 8., 60.)), "→");
}

