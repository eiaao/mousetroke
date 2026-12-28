//! #173：用不同幅度、弧度和鼠标事件密度回放手势，不需要真实桌面。
use mousetroke_core::caps::Platform;
use mousetroke_core::matcher::{self, Trigger};
use mousetroke_core::recognizer::{arrows, match_polyline, segment_by_corners, PathTracker, Segment, ACCEPT_MAX};
use mousetroke_core::schema::{Action, Binding, Config, MouseButton, PatternKey, Scope, ScopeKind, Step, WindowOpKind};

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
    // 扁矩形较短的竖边是真实的边，不是手抖（#188 实测：↑→↓← 被并成 ↑→←）
    assert_eq!(arrows_of(&[(0., 0.), (0., -330.), (900., -330.), (900., -90.), (450., -90.)]), "↑ → ↓ ←");
    // 直线中途一格的台阶是手抖，不算拐弯
    assert_eq!(arrows_of(&[(0., 0.), (300., 0.), (300., 30.), (600., 30.)]), "→");
    // 直线不会被抖动拆成斜线（#73）
    assert_eq!(arrows_of(&wobbly(&[(0., 0.), (300., 0.)], 8., 60.)), "→");
}


/// 实测轨迹（#173 验证日志）：快速甩出的 ←→，回程很短。
fn logged(coords: &str) -> Vec<Point> {
    coords.split(' ').map(|p| {
        let (x, y) = p.split_once(',').unwrap();
        (x.parse().unwrap(), y.parse().unwrap())
    }).collect()
}

#[test]
fn short_reversals_are_kept_not_guessed_as_single_strokes() {
    // CodeRabbit 的例子：←10 后拐回 ↘ 85px，不能变成后退
    let (seen, hit) = recognize(&[(960., 540.), (660., 540.), (720., 600.)]);
    assert_eq!(hit, None, "{seen}");
    // CodeRabbit 的例子：同一条线上 ←→←，折返点落在首尾连线上也要保留，不能变成后退
    let raw = [(960., 540.), (660., 540.), (900., 540.), (360., 540.)];
    assert_eq!(arrows(&segment_by_corners(&replay(&raw, 30.0).1, 30.0)), "← → ←");
    let (seen, hit) = recognize(&raw);
    assert_eq!(hit, None, "{seen}");
    // CodeRabbit 的例子：中间的折返很短（不到最长段 30%），也不能并掉变成后退
    let raw = [(960., 540.), (660., 540.), (750., 540.), (150., 540.)];
    assert_eq!(arrows(&segment_by_corners(&replay(&raw, 30.0).1, 30.0)), "← → ←");
    let (seen, hit) = recognize(&raw);
    assert_eq!(hit, None, "{seen}");
    // 实测：回程只有去程 20%～30% 的 ←→，以前被当成收笔钩去掉，触发了最小化、后退
    for coords in [
        "1567,693 1475,731 1268,821 1185,857 1088,899 1062,910 1066,908 1080,900 1098,890 1123,876 1194,850 1212,847",
        "1842,622 1767,649 1675,684 1327,822 1238,863 1179,889 1147,904 1155,904 1159,902 1173,899 1191,894 1232,881 1254,874 1284,865",
    ] {
        let (seen, hit) = recognize(&logged(coords));
        assert!(matches!(hit.as_deref(), None | Some("builtin.gesture.backspace")), "{seen} → {hit:?}");
    }
    // 顺手带偏的收笔钩仍然去掉
    assert_eq!(arrows(&segment_by_corners(&replay(&[(0., 0.), (300., 0.), (360., -60.)], 30.0).1, 30.0)), "→");
}

#[test]
fn same_gesture_with_skewed_or_short_return_is_recovered() {
    // 实测：原分段方向就是 ←→，但带上下偏移或回程偏短，比例超限；按拐点重新分段后能认，且只能认成同一个手势
    for coords in [
        "1897,659 1662,683 1588,688 1510,690 1408,694 1372,696 1323,701 1311,704 1317,705 1320,705 1344,708 1366,711 1388,713 1409,716 1427,720 1455,726 1462,727 1465,728",
        "1837,691 1485,691 1320,691 1280,691 1256,691 1258,691 1275,691 1281,691 1288,691 1290,691 1292,691 1294,691 1303,690 1307,690 1316,690 1348,690 1366,690 1404,690 1417,690 1420,691",
        "1839,697 1749,721 1576,768 1477,799 1335,843 1297,856 1273,863 1274,861 1278,860 1287,858 1305,853 1329,844 1413,818 1438,809 1460,804 1496,798 1506,795 1514,794",
        "1898,664 1896,665 1858,674 1820,683 1772,695 1552,747 1314,792 1294,799 1302,798 1312,795 1350,789 1373,787 1397,784 1467,779 1484,779 1496,779 1498,779 1501,779 1503,779",
        "2015,610 1943,634 1860,665 1756,698 1517,767 1296,827 1298,827 1316,827 1340,827 1411,821 1451,814 1489,807 1580,791 1594,788",
    ] {
        let (seen, hit) = recognize(&logged(coords));
        assert_eq!(hit.as_deref(), Some("builtin.gesture.backspace"), "{seen}");
    }
}

#[test]
fn rounded_corner_with_hook_still_matches_the_rectangle() {
    // #188 截图：↑→↓← 四边都斜，右下角圆弧带出一段 ↖，原分段多出一段对不上
    let corners = [(208., 492.), (200., 400.), (190., 250.), (187., 120.), (195., 127.), (400., 95.), (600., 72.),
        (958., 66.), (960., 300.), (958., 550.), (945., 632.), (920., 598.), (870., 575.), (700., 553.), (450., 538.), (226., 524.)];
    let raw = wobbly(&corners, 0.0, 1.0);
    let (segs, path) = replay(&raw, 30.0);
    let rect = [0, 50, 0, 0, 50, 0, 50, 50, 0, 50];
    assert_eq!(match_polyline(&rect, &segs), None, "{}", arrows(&segs));
    let corners = segment_by_corners(&path, 30.0);
    assert_eq!(arrows(&corners), "↑ → ↓ ←");
    assert!(match_polyline(&rect, &corners).is_some_and(|s| s <= ACCEPT_MAX));
}

fn binding(name: &str, points: Vec<i32>) -> Binding {
    Binding { id: name.into(), name: name.into(), name_key: None, gesture: None,
        pattern: vec![Step::Press { key: PatternKey::Mouse(MouseButton::Right) }, Step::Trace { points }],
        action: Action::WindowOp { op: WindowOpKind::Close, allow_child: false },
        execute_on_match: false, hide_label: false, secured: false, disabled: false, draft: false, added_at: None }
}

fn scope(bindings: Vec<Binding>) -> Scope {
    Scope { id: "test".into(), name: "test".into(), name_key: None, kind: ScopeKind::Global,
        app: None, special: None, members: Vec::new(), icon: None, inherit_global: true, fullscreen_policy: Default::default(), disabled: false, disabled_buttons: Vec::new(), order: None, bindings }
}

/// 与引擎相同：先按原分段匹配，失败再按拐点分段；返回命中的绑定名。
fn recognize_in(scope: &Scope, raw: &[Point]) -> Option<String> {
    let steps = matcher::build_steps(Trigger::Button(MouseButton::Right), &[], Some(0));
    let (segs, path) = replay(raw, 30.0);
    let corners = segment_by_corners(&path, 30.0);
    matcher::match_chain(&[scope], &steps, &segs).map(|(b, _)| b)
        .or_else(|| matcher::match_chain_corners(&[scope], std::slice::from_ref(&steps), &segs, &corners))
        .map(|b| b.name.clone())
}

const RECT: [i32; 10] = [0, 50, 0, 0, 50, 0, 50, 50, 0, 50];

#[test]
fn wide_rectangle_matches_a_square_recording() {
    // 录制的手势每段一格，不带长短；画成 3:1 的扁矩形也是这个手势（#188 实测）
    let rect = scope(vec![binding("rect", RECT.to_vec())]);
    let steps = matcher::build_steps(Trigger::Button(MouseButton::Right), &[], Some(0));
    let seg = |x, y| Segment { x, y };
    for segs in [
        [seg(0, -10), seg(29, 0), seg(0, 9), seg(-26, 0)], // 实测原分段
        [seg(0, -11), seg(30, 0), seg(0, 8), seg(-15, 0)],
        [seg(0, -12), seg(28, 0), seg(0, 10), seg(-22, 0)], // 实测拐点分段
        [seg(0, -9), seg(27, 0), seg(0, 11), seg(-22, 0)],
    ] {
        assert!(matcher::match_chain(&[&rect], &steps, &segs).is_some(), "{}", arrows(&segs));
    }
    assert_eq!(recognize_in(&rect, &wobbly(&[(0., 0.), (0., -300.), (870., -300.), (870., -30.), (90., -30.)], 0.0, 1.0)).as_deref(), Some("rect"));
    // 最短边不到最长边 23%：太扁，不认
    assert!(matcher::match_chain(&[&rect], &steps, &[seg(0, -6), seg(30, 0), seg(0, 6), seg(-30, 0)]).is_none());
}

#[test]
fn short_finishing_stroke_does_not_turn_into_another_gesture() {
    // 同时绑了 ↑→↓ 和 ↑→↓←：收笔的 ← 一格是手抖；不到最长段 23% 不猜；够长才算 ↑→↓←
    let both = scope(vec![binding("urd", vec![0, 50, 0, 0, 50, 0, 50, 50]), binding("urdl", RECT.to_vec())]);
    let draw = |tail: f64| wobbly(&[(0., 0.), (0., -300.), (300., -300.), (300., 0.), (300. - tail, 0.)], 0.0, 1.0);
    assert_eq!(recognize_in(&both, &draw(30.)).as_deref(), Some("urd"));
    assert_eq!(recognize_in(&both, &draw(60.)), None);
    assert_eq!(recognize_in(&both, &draw(90.)).as_deref(), Some("urdl"));
}
