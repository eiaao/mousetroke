//! 选区（全局逻辑点，主屏左上为原点）→ 每块屏要截的范围和拼图位置。纯函数，不碰系统接口。
use mousetroke_core::snip::Rect;

#[derive(Clone, Copy, Debug)]
pub struct Display {
    pub frame: Rect,
    /// 每个逻辑点多少像素。
    pub scale: f64,
}

/// 从一块屏截出的部分：`source` 是该屏内的逻辑点，`at` 是在成图里的位置（像素）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub display: usize,
    pub source: Rect,
    pub at: Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub size: (i32, i32),
    pub parts: Vec<Part>,
}

/// 选区不在任何屏幕上时返回 `None`。跨屏时按碰到的屏幕里最高的倍率输出，低倍率的部分由截图接口放大。
pub fn plan(sel: Rect, displays: &[Display]) -> Option<Plan> {
    let hits: Vec<_> = displays.iter().enumerate().filter_map(|(i, d)| Some((i, d, sel.intersect(&d.frame)?))).collect();
    let scale = hits.iter().map(|(_, d, _)| d.scale).reduce(f64::max)?;
    let all = hits.iter().map(|(_, _, r)| *r).reduce(|a, b| a.union(&b))?;
    // 相邻两部分用同一条边算同一个像素位置，拼起来不留缝也不重叠
    let px = |v: i32| (v as f64 * scale).round() as i32;
    let parts = hits
        .iter()
        .map(|&(display, d, r)| {
            let (x, y) = (px(r.x - all.x), px(r.y - all.y));
            Part {
                display,
                source: Rect::new(r.x - d.frame.x, r.y - d.frame.y, r.w, r.h),
                at: Rect::new(x, y, px(r.right() - all.x) - x, px(r.bottom() - all.y) - y),
            }
        })
        .collect();
    Some(Plan { size: (px(all.w), px(all.h)), parts })
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn r(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect::new(x, y, w, h)
    }
    const fn d(x: i32, y: i32, w: i32, h: i32, scale: f64) -> Display {
        Display { frame: r(x, y, w, h), scale }
    }

    #[test]
    fn retina_doubles_and_plain_keeps_size() {
        assert_eq!(plan(r(100, 50, 300, 100), &[d(0, 0, 1920, 1080, 1.0)]).unwrap().size, (300, 100));
        let p = plan(r(100, 50, 300, 100), &[d(0, 0, 1512, 982, 2.0)]).unwrap();
        assert_eq!(p, Plan { size: (600, 200), parts: vec![Part { display: 0, source: r(100, 50, 300, 100), at: r(0, 0, 600, 200) }] });
    }

    #[test]
    fn display_left_of_and_above_the_primary_uses_its_own_origin() {
        let displays = [d(0, 0, 1512, 982, 2.0), d(-1920, -98, 1920, 1080, 1.0), d(200, -1440, 2560, 1440, 1.0)];
        let left = plan(r(-1900, -90, 200, 80), &displays).unwrap();
        assert_eq!((left.size, left.parts), ((200, 80), vec![Part { display: 1, source: r(20, 8, 200, 80), at: r(0, 0, 200, 80) }]));
        let above = plan(r(300, -1000, 50, 40), &displays).unwrap();
        assert_eq!((above.parts[0].display, above.parts[0].source, above.size), (2, r(100, 440, 50, 40), (50, 40)));
    }

    #[test]
    fn crossing_mixed_scales_joins_without_gap() {
        // 左 1x 外接屏，右 2x 内屏
        let p = plan(r(-100, 100, 300, 50), &[d(0, 0, 1512, 982, 2.0), d(-1920, 0, 1920, 1080, 1.0)]).unwrap();
        assert_eq!(p.size, (600, 100));
        assert_eq!(p.parts, [
            Part { display: 0, source: r(0, 100, 200, 50), at: r(200, 0, 400, 100) },
            Part { display: 1, source: r(1820, 100, 100, 50), at: r(0, 0, 200, 100) },
        ]);
    }

    #[test]
    fn stacked_displays_and_offscreen_parts() {
        let displays = [d(0, 0, 1920, 1080, 1.0), d(100, 1080, 1512, 982, 2.0)];
        // 左边 50 点落在下屏之外：那一角留空，不报错
        let p = plan(r(50, 1000, 200, 200), &displays).unwrap();
        assert_eq!((p.size, p.parts[0].at, p.parts[1].at), ((400, 400), r(0, 0, 400, 160), r(100, 160, 300, 240)));
        assert_eq!(plan(r(5000, 0, 10, 10), &displays), None);
        assert_eq!(plan(r(-20, -20, 60, 60), &displays).unwrap().size, (40, 40));
    }

    /// 拿一批布局穷举：各部分恰好铺满成图、互不重叠。
    #[test]
    fn parts_tile_the_image_for_many_layouts() {
        for scales in [(1.0, 1.0), (1.0, 2.0), (2.0, 1.0), (2.0, 2.0), (1.5, 2.0)] {
            for second in [(-1440, 0), (1920, 0), (0, -900), (0, 1080)] {
                // 副屏和主屏在重叠的那条边上等长，选区全在屏内
                let (w, h) = if second.1 == 0 { (1440, 1080) } else { (1920, 900) };
                let displays = [d(0, 0, 1920, 1080, scales.0), d(second.0, second.1, w, h, scales.1)];
                let seam = (if second.0 != 0 { second.0.max(0) } else { 700 }, if second.1 != 0 { second.1.max(0) } else { 500 });
                for (dx, dy) in [(-37, -21), (-1, -1), (-150, -60)] {
                    let sel = r(seam.0 + dx, seam.1 + dy, 211, 97);
                    let p = plan(sel, &displays).unwrap();
                    assert_eq!(p.parts.iter().map(|a| a.at.w * a.at.h).sum::<i32>(), p.size.0 * p.size.1, "{sel:?} {displays:?} {p:?}");
                    assert!(p.parts.iter().all(|a| a.at.intersect(&r(0, 0, p.size.0, p.size.1)) == Some(a.at)));
                }
            }
        }
    }
}
