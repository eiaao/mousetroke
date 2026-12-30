//! 圈一行字画出来是扁圈：录过圈就该认成圈，不能落到默认的“删除”（→←）；方框仍是方框。
use mousetroke_core::caps::Platform;
use mousetroke_core::matcher::{self, Trigger};
use mousetroke_core::recognizer::{segment_by_corners, PathTracker};
use mousetroke_core::schema::{Binding, Config, MouseButton, Step};
use mousetroke_core::shape;

type Point = (f64, f64);

struct Rng(u64);
impl Rng {
    /// -1..1
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as f64 / (1u64 << 30) as f64 - 1.0
    }
}

/// 手画的椭圆：起笔角度 `start`，收笔多画或少画一点，半径慢慢晃动。
fn oval(w: f64, h: f64, start: f64, clockwise: bool, rng: &mut Rng) -> Vec<Point> {
    let (sweep, tilt, phase, wave) = (std::f64::consts::TAU * (1.0 + rng.next() * 0.06), rng.next() * 0.04, rng.next() * 3.0, 0.05 + rng.next() * 0.03);
    let steps = ((w + h) / 6.0) as usize;
    (0..=steps).map(|i| {
        let t = i as f64 / steps as f64;
        let a = start + sweep * if clockwise { t } else { -t };
        let r = 1.0 + wave * (t * 7.0 + phase).sin();
        let (x, y) = (w / 2.0 * r * a.cos(), h / 2.0 * r * a.sin());
        ((x - y * tilt + 600.0 + rng.next()).round(), (y + x * tilt + 400.0 + rng.next()).round())
    }).collect()
}

/// 手画的方框（逆时针或顺时针），四角略歪。
fn wobbly_box(w: f64, h: f64, rng: &mut Rng) -> Vec<Point> {
    let mut at = |x: f64, y: f64| (600.0 + x * w + rng.next() * 8.0, 400.0 + y * h + rng.next() * 8.0);
    let corners = [at(0.0, 1.0), at(0.0, 0.0), at(1.0, 0.0), at(1.0, 1.0), at(0.0, 1.0)];
    corners.windows(2).flat_map(|c| (0..40).map(move |i| {
        let t = i as f64 / 40.0;
        ((c[0].0 + (c[1].0 - c[0].0) * t).round(), (c[0].1 + (c[1].1 - c[0].1) * t).round())
    })).collect()
}

fn with_circles(names: &[&str]) -> Config {
    let round: Vec<Point> = (0..=64).map(|i| { let a = i as f64 / 64.0 * std::f64::consts::TAU; (200.0 + 100.0 * a.sin(), 200.0 - 100.0 * a.cos()) }).collect();
    with_shape(names, &round)
}

/// 默认配置加上录成 `path` 的手势。
fn with_shape(names: &[&str], path: &[Point]) -> Config {
    let mut config = Config::builtin_for(Platform::Windows);
    let template = shape::encode(&shape::normalize(path).unwrap());
    let scope = config.scopes.iter_mut().find(|s| s.id == "general").unwrap();
    for name in names {
        let base = scope.bindings.iter().find(|b| b.name_key.as_deref() == Some("builtin.gesture.delete")).unwrap().clone();
        let pattern = base.pattern.iter().map(|s| if matches!(s, Step::Trace { .. }) { Step::Shape { templates: vec![template.clone()] } } else { s.clone() }).collect();
        scope.bindings.push(Binding { id: (*name).into(), name: (*name).into(), name_key: None, pattern, ..base });
    }
    config
}

/// 与引擎同样的顺序：常规匹配 → 按拐点重新分段 → 圈形。
fn recognize(config: &Config, raw: &[Point]) -> Option<String> {
    let scopes = matcher::resolve_scopes(config, false, None);
    let steps = vec![matcher::build_steps(Trigger::Button(MouseButton::Right), &[], Some(0))];
    let mut tracker = PathTracker::new(30.0);
    tracker.start(raw[0].0, raw[0].1);
    raw[1..].iter().for_each(|p| tracker.add_point(p.0, p.1));
    let segs = tracker.strokes();
    let found = matcher::match_chain_path(&scopes, &steps[0], &segs, Some(raw)).map(|(b, _)| b)
        .or_else(|| matcher::match_chain_corners(&scopes, &steps, &segs, &segment_by_corners(raw, 30.0)));
    matcher::prefer_loop(&scopes, &steps, raw, found).map(|b| b.name_key.clone().unwrap_or_else(|| b.name.clone()))
}

/// (认成圈的比例, 误触“删除”的比例, 认成其他手势的比例)
fn rates(config: &Config, w: f64, h: f64) -> (f64, f64, f64) {
    let mut rng = Rng(w as u64 * 31 + h as u64);
    let (mut circle, mut delete, mut other) = (0, 0, 0);
    for i in 0..400 {
        let start = [0.0, 0.5, 1.0, 1.25, 1.5][i % 5] * std::f64::consts::PI;
        match recognize(config, &oval(w, h, start, i % 2 == 0, &mut rng)).as_deref() {
            Some("circle") => circle += 1,
            Some("builtin.gesture.delete") => delete += 1,
            Some(_) => other += 1,
            None => {}
        }
    }
    (circle as f64 / 4.0, delete as f64 / 4.0, other as f64 / 4.0)
}

#[test]
fn flat_ovals_are_circles_not_delete() {
    let config = with_circles(&["circle"]);
    let old = with_circles(&[]);
    for (w, h) in [(200.0, 200.0), (300.0, 150.0), (450.0, 150.0), (500.0, 80.0), (700.0, 60.0), (900.0, 50.0), (150.0, 60.0), (120.0, 45.0)] {
        let (circle, delete, other) = rates(&config, w, h);
        let before = rates(&old, w, h);
        println!("{w}×{h}：认成圈 {circle}%，误触删除 {delete}%，其他 {other}%；没录圈时删除 {}%，其他 {}%", before.1, before.2);
        assert!(circle >= 95.0 && delete == 0.0, "{w}×{h}: {circle}% / {delete}%");
    }
}

/// 手画的“删除”：右划再左划，往返错开 `gap` 像素，回程可能斜着。
fn back_and_forth(width: f64, gap: f64, rng: &mut Rng) -> Vec<Point> {
    let slant = rng.next() * gap / 2.0;
    let turn = [(0.0, 0.0), (width, rng.next() * 6.0), (width, gap), (rng.next() * 30.0, gap + slant)];
    turn.windows(2).flat_map(|c| (0..30).map(move |i| {
        let t = i as f64 / 30.0;
        (300.0 + c[0].0 + (c[1].0 - c[0].0) * t, 300.0 + c[0].1 + (c[1].1 - c[0].1) * t)
    })).collect()
}

#[test]
fn drawn_delete_is_still_delete_after_recording_a_circle() {
    let (one, none) = (with_circles(&["circle"]), with_circles(&[]));
    let mut rng = Rng(3);
    for (width, gap) in [(150.0, 0.0), (200.0, 10.0), (300.0, 20.0), (500.0, 25.0)] {
        for _ in 0..200 {
            let raw = back_and_forth(width, gap, &mut rng);
            let before = recognize(&none, &raw);
            if before.is_some() {
                assert_eq!(before, recognize(&one, &raw), "{width}/{gap}");
            }
        }
    }
}

#[test]
fn boxes_and_ambiguous_loops_keep_their_result() {
    let (one, two, none) = (with_circles(&["circle"]), with_circles(&["circle", "circle2"]), with_circles(&[]));
    let mut rng = Rng(7);
    let (mut same, total) = (0, 200);
    for i in 0..total {
        let raw = wobbly_box(200.0 + (i % 4) as f64 * 120.0, 160.0, &mut rng);
        let before = recognize(&none, &raw);
        same += (before == recognize(&one, &raw)) as usize;
        assert_eq!(before, recognize(&two, &raw), "有两个圈形手势时不猜");
    }
    println!("方框结果不变 {same}/{total}");
    assert!(same * 100 >= total * 98);
}

#[test]
fn a_recorded_box_is_not_a_circle() {
    let mut rng = Rng(11);
    for i in 0..200 {
        let (w, h) = [(200.0, 160.0), (200.0, 200.0), (400.0, 120.0), (150.0, 300.0)][i % 4];
        let config = with_shape(&["box"], &wobbly_box(w, h, &mut rng));
        let raw = oval(900.0, 50.0, (i % 5) as f64, i % 2 == 0, &mut rng);
        assert_ne!(recognize(&config, &raw).as_deref(), Some("box"), "{w}×{h}");
    }
    let square: Vec<Point> = [(0.0, 0.0), (200.0, 0.0), (200.0, 160.0), (0.0, 160.0), (0.0, 0.0)].windows(2).flat_map(|c| (0..40).map(move |i| (c[0].0 + (c[1].0 - c[0].0) * i as f64 / 40.0, c[0].1 + (c[1].1 - c[0].1) * i as f64 / 40.0))).collect();
    assert!(shape::is_box(&square));
}

#[test]
fn hand_drawn_templates_still_count_as_circles() {
    let mut rng = Rng(13);
    for (w, h) in [(200.0, 200.0), (300.0, 150.0), (500.0, 80.0), (150.0, 60.0)] {
        let known = (0..100).filter(|i| {
            let config = with_shape(&["circle"], &oval(w, h, *i as f64, i % 2 == 0, &mut rng));
            recognize(&config, &oval(700.0, 60.0, 1.0, true, &mut rng)).as_deref() == Some("circle")
        }).count();
        println!("{w}×{h} 的模板：{known}%");
        assert!(known >= 95, "{w}×{h}: {known}%");
    }
}
