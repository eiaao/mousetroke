use super::*;

/// 模拟 60fps 播放到结束，返回总时长；顺带检查像素是合法的预乘值（颜色分量不超过不透明度）。
fn run(name: &str, w: i32, h: i32, at: (f32, f32), capture: bool) -> f32 {
    let tex = capture.then(|| (0..w * h).map(|i| 0xFF00_0000 | (i as u32).wrapping_mul(2_654_435_761) >> 8).collect());
    let mut fx = create(name, w, h, at, tex).expect(name);
    let mut px = vec![0u32; (w * h) as usize];
    let dt = 1.0 / 60.0;
    let mut t = 0.0;
    let mut frame = 0;
    loop {
        let more = fx.frame(&mut Canvas { px: &mut px, w, h }, t, dt);
        if frame % 7 == 0 {
            for &p in &px {
                let a = p >> 24;
                assert!((p >> 16 & 255) <= a && (p >> 8 & 255) <= a && (p & 255) <= a, "{name}: pixel {p:08x} is not premultiplied (t={t:.2})");
            }
        }
        if !more {
            return t;
        }
        t += dt;
        frame += 1;
        assert!(t < 15.0, "{name} never finished");
    }
}

#[test]
fn every_effect_finishes_at_any_size_and_position() {
    for &name in ALL {
        for (w, h) in [(240, 150), (150, 240), (3, 2)] {
            let (wf, hf) = (w as f32, h as f32);
            for at in [(wf * 0.5, hf * 0.5), (0.0, 0.0), (wf - 1.0, hf - 1.0), (-50.0, hf * 2.0)] {
                for capture in [false, true] {
                    let t = run(name, w, h, at, capture);
                    assert!(t > 1.0, "{name} finished too early: {t}");
                }
            }
        }
    }
}

#[test]
fn unknown_name_and_bad_capture_are_rejected_safely() {
    assert!(create("nope", 100, 100, (0.0, 0.0), None).is_none());
    assert!(create("bomb", 0, 100, (0.0, 0.0), None).is_none());
    // 截图尺寸不符时当作没有截图，不越界
    run_with_bad_capture();
}

fn run_with_bad_capture() {
    let (w, h) = (64, 48);
    let mut fx = create("black_hole", w, h, (10.0, 10.0), Some(vec![0xFFFF_FFFF; 10])).unwrap();
    let mut px = vec![0u32; (w * h) as usize];
    let mut t = 0.0;
    while fx.frame(&mut Canvas { px: &mut px, w, h }, t, 1.0 / 30.0) {
        t += 1.0 / 30.0;
    }
}

#[test]
fn capture_list_matches_effects() {
    for &name in ALL {
        assert!(create(name, 10, 10, (5.0, 5.0), None).is_some(), "{name}");
    }
    assert!(wants_capture("bomb") && wants_capture("black_hole") && !wants_capture("crack"));
}

/// 音量提示的两个动画：第一帧与原提示完全重合，约 2.5 秒内播完，结束时全透明。
#[test]
fn volume_endings_start_from_the_hint_and_leave_nothing() {
    use volume::{create, Ending, Hint};
    for scale in [1.0, 1.25, 2.0] {
        // 仿真的提示：半透明阴影围着不透明的底板
        let (w, h) = ((252.0 * scale) as i32, (76.0 * scale) as i32);
        let m = (16.0 * scale) as i32;
        let hint = |i: i32| {
            let (x, y) = (i % w, i / w);
            if x >= m && y >= m && x < w - m && y < h - m { 0xFF2C_2C2C } else { 0x2000_0000 }
        };
        for ending in [Ending::Burn, Ending::Freeze] {
            let hint = Hint { px: (0..w * h).map(hint).collect(), w, h, scale };
            let (cw, ch, left, top) = hint.stage();
            let first = hint.px.clone();
            let mut fx = create(ending, hint);
            let mut px = vec![0u32; (cw * ch) as usize];
            let mut n = 0;
            while fx.frame(&mut Canvas { px: &mut px, w: cw, h: ch }, n as f32 / 60.0, 1.0 / 60.0) {
                if n == 0 {
                    let at = |i: i32| px[((i / w + top) * cw + i % w + left) as usize];
                    assert!((0..w * h).all(|i| at(i) == first[i as usize]), "{ending:?} {scale}: first frame differs from the hint");
                }
                for &p in &px {
                    let a = p >> 24;
                    assert!((p >> 16 & 255) <= a && (p >> 8 & 255) <= a && (p & 255) <= a, "{ending:?}: pixel {p:08x} is not premultiplied");
                }
                n += 1;
                assert!(n <= 150, "{ending:?} never finished");
            }
            assert!(n > 120 && px.iter().all(|p| *p == 0), "{ending:?} {scale}: {n}");
        }
    }
}
