use super::*;

const SCREEN: Rect = Rect::new(0, 0, 1920, 1080);

#[test]
fn rect_from_points_includes_both_ends_in_any_direction() {
    assert_eq!(Rect::from_points((10, 20), (12, 25)), Rect::new(10, 20, 3, 6));
    assert_eq!(Rect::from_points((12, 25), (10, 20)), Rect::new(10, 20, 3, 6));
    assert_eq!(Rect::from_points((5, 5), (5, 5)), Rect::new(5, 5, 1, 1));
    assert_eq!(Rect::new(0, 0, 10, 10).intersect(&Rect::new(5, 5, 10, 10)), Some(Rect::new(5, 5, 5, 5)));
    assert_eq!(Rect::new(0, 0, 10, 10).intersect(&Rect::new(10, 0, 5, 5)), None);
    assert_eq!(Rect::default().union(&Rect::new(1, 2, 3, 4)), Rect::new(1, 2, 3, 4));
}

#[test]
fn handles_are_found_on_edges_corners_and_inside() {
    let sel = Rect::new(100, 100, 200, 100);
    assert_eq!(hit_handle(&sel, (100, 100), 5), Some(Handle(-1, -1)));
    assert_eq!(hit_handle(&sel, (299, 199), 5), Some(Handle(1, 1)));
    assert_eq!(hit_handle(&sel, (200, 97), 5), Some(Handle(0, -1)));
    assert_eq!(hit_handle(&sel, (303, 150), 5), Some(Handle(1, 0)));
    assert_eq!(hit_handle(&sel, (200, 150), 5), Some(Handle::MOVE));
    assert_eq!(hit_handle(&sel, (50, 50), 5), None);
    // 很窄的选区：取离得近的那边
    let thin = Rect::new(100, 100, 4, 100);
    assert_eq!(hit_handle(&thin, (100, 150), 5), Some(Handle(-1, 0)));
    assert_eq!(hit_handle(&thin, (103, 150), 5), Some(Handle(1, 0)));
}

#[test]
fn dragging_moves_within_bounds_and_edges_can_flip() {
    let sel = Rect::new(100, 100, 200, 100);
    assert_eq!(drag(&sel, Handle::MOVE, (150, 150), (160, 140), &SCREEN), Rect::new(110, 90, 200, 100));
    assert_eq!(drag(&sel, Handle::MOVE, (150, 150), (-500, 150), &SCREEN), Rect::new(0, 100, 200, 100), "移动不出屏幕");
    assert_eq!(drag(&sel, Handle(1, 1), (299, 199), (309, 219), &SCREEN), Rect::new(100, 100, 210, 120));
    // 右边拖过左边：翻转，原来的左边成了右边
    assert_eq!(drag(&sel, Handle(1, 0), (299, 150), (49, 150), &SCREEN), Rect::new(49, 100, 52, 100));
    assert_eq!(drag(&sel, Handle(0, -1), (200, 100), (200, -50), &SCREEN), Rect::new(100, 0, 200, 200), "边拖不出屏幕");
}

#[test]
fn keyboard_nudges_move_grow_and_shrink_one_pixel() {
    let sel = Rect::new(100, 100, 10, 10);
    assert_eq!(nudge(&sel, Nudge::Move, (1, 0), &SCREEN), Rect::new(101, 100, 10, 10));
    assert_eq!(nudge(&sel, Nudge::Grow, (-1, 0), &SCREEN), Rect::new(99, 100, 11, 10));
    assert_eq!(nudge(&sel, Nudge::Grow, (0, 1), &SCREEN), Rect::new(100, 100, 10, 11));
    assert_eq!(nudge(&sel, Nudge::Shrink, (0, -1), &SCREEN), Rect::new(100, 101, 10, 9));
    assert_eq!(nudge(&sel, Nudge::Shrink, (1, 0), &SCREEN), Rect::new(100, 100, 9, 10));
    let one = Rect::new(0, 0, 1, 1);
    assert_eq!(nudge(&one, Nudge::Shrink, (1, 0), &SCREEN), one, "至少留 1 像素");
    assert_eq!(nudge(&one, Nudge::Move, (-1, 0), &SCREEN), one, "不出屏幕");
    assert_eq!(nudge(&one, Nudge::Grow, (-1, 0), &SCREEN), one, "边扩不出屏幕");
}

#[test]
fn picks_the_frontmost_window_under_the_cursor() {
    let front = Rect::new(100, 100, 300, 200);
    let back = Rect::new(0, 0, 800, 600);
    assert_eq!(pick_window(&[front, back], (150, 150), &SCREEN), Some(front));
    assert_eq!(pick_window(&[front, back], (500, 500), &SCREEN), Some(back));
    assert_eq!(pick_window(&[front, back], (900, 900), &SCREEN), None);
    // 超出屏幕的部分裁掉
    assert_eq!(pick_window(&[Rect::new(-8, -8, 1936, 1096)], (5, 5), &SCREEN), Some(SCREEN));
}

#[test]
fn toolbar_sits_below_then_above_then_inside_and_stays_on_screen() {
    let below = toolbar_layout(&Rect::new(500, 100, 600, 300), &SCREEN, 1.0);
    assert!(!below.above);
    assert_eq!(below.rect.y, 406);
    assert_eq!(below.rect.right(), 1100, "与选区右边对齐");
    assert_eq!(below.buttons.len(), 15);
    assert_eq!(below.separators.len(), 2);
    assert_eq!(below.buttons.last().map(|b| b.0), Some(Button::Copy));

    let above = toolbar_layout(&Rect::new(500, 600, 600, 470), &SCREEN, 1.0);
    assert!(above.above);
    assert_eq!(above.rect.bottom(), 594);

    let inside = toolbar_layout(&SCREEN, &SCREEN, 1.0);
    assert!(inside.rect.bottom() <= SCREEN.bottom() && inside.rect.y > 0);

    // 选区贴着左边：工具条不超出屏幕左边
    let left = toolbar_layout(&Rect::new(0, 100, 50, 50), &SCREEN, 1.0);
    assert_eq!(left.rect.x, 0);
    // 高分屏按比例放大
    let hi = toolbar_layout(&Rect::new(500, 100, 600, 300), &SCREEN, 1.5);
    assert_eq!(hi.buttons[0].1.w, 48);
}

#[test]
fn style_panel_goes_on_the_outer_side_of_the_toolbar() {
    let tb = toolbar_layout(&Rect::new(500, 100, 600, 300), &SCREEN, 1.0);
    let panel = style_layout(&tb, &SCREEN, 1.0, true);
    assert!(panel.rect.y >= tb.rect.bottom());
    assert_eq!((panel.sizes.len(), panel.colors.len()), (3, COLORS.len()));
    let tb_above = toolbar_layout(&Rect::new(500, 600, 600, 470), &SCREEN, 1.0);
    let panel = style_layout(&tb_above, &SCREEN, 1.0, false);
    assert!(panel.rect.bottom() <= tb_above.rect.y);
    assert!(panel.colors.is_empty(), "马赛克、模糊不选颜色");
}

#[test]
fn shapes_follow_the_mouse_and_shift_constrains() {
    let new = |tool, p| Mark::new(tool, p, COLORS[0], Size::MEDIUM);
    let mut r = new(Tool::Rect, (10, 10));
    r.update((40, 20), true);
    assert_eq!(r.pts, vec![(10, 10), (40, 40)]);
    r.update((40, 10), true);
    assert_eq!(r.pts, vec![(10, 10), (40, 40)], "横着拖也是正方形");
    r.update((10, -20), true);
    assert_eq!(r.pts, vec![(10, 10), (40, -20)], "竖着拖也是正方形");
    r.update((10, 10), true);
    assert!(!r.is_visible(), "原地不动仍是空的");
    let mut a = new(Tool::Arrow, (0, 0));
    a.update((100, 8), true);
    assert_eq!(a.pts, vec![(0, 0), (100, 0)]);
    a.update((70, 75), true);
    assert_eq!(a.pts, vec![(0, 0), (73, 73)]);
    let mut p = new(Tool::Pen, (1, 1));
    p.update((1, 1), false);
    p.update((3, 4), false);
    assert_eq!(p.pts, vec![(1, 1), (3, 4)]);
    assert_eq!(p.bounds(), Rect::new(1, 1, 3, 4));
    assert!(!new(Tool::Rect, (5, 5)).is_visible(), "单击不留下空矩形");
    assert!(new(Tool::Pen, (5, 5)).is_visible(), "画笔单击留一个点");
}

#[test]
fn undo_and_redo_and_new_marks_drop_the_redo_stack() {
    let mark = |x| Mark::new(Tool::Pen, (x, x), COLORS[0], Size::MEDIUM);
    let mut m = Marks::default();
    assert!(!m.undo());
    m.push(mark(1));
    m.push(mark(2));
    assert!(m.undo());
    assert_eq!(m.items.len(), 1);
    assert!(m.can_redo());
    assert!(m.redo());
    assert_eq!(m.items.len(), 2);
    m.undo();
    m.push(mark(3));
    assert!(!m.can_redo(), "新画一笔后不能再重做");
    assert_eq!(m.items.last().map(|x| x.pts.clone()), Some(vec![(3, 3)]));
}

#[test]
fn sizes_step_with_the_wheel_and_colors_and_names_format() {
    assert_eq!(Size(0).step(true), Size::MEDIUM);
    assert_eq!(Size(2).step(true), Size(2));
    assert_eq!(Size::MEDIUM.step(false), Size(0));
    assert_eq!(Size(0).step(false), Size(0));
    assert!(Size(2).width(Tool::Marker) > Size(2).width(Tool::Pen));
    assert_eq!(color_text(0x1E90FF, true), "#1E90FF");
    assert_eq!(color_text(0x1E90FF, false), "RGB(30, 144, 255)");
    let now = crate::action_datetime::LocalDateTime { year: 2026, month: 12, day: 9, hour: 7, minute: 5, second: 3 };
    assert_eq!(file_name(now), "Mousetroke_2026-12-09_07-05-03.png");
}

#[test]
fn text_typing_and_visibility() {
    let mut s = Mark::new(Tool::Text, (10, 20), COLORS[0], Size::MEDIUM);
    let mut caret = Caret::end_of(&s.text);
    for c in "截图\r ok\u{8}\u{1b}\t".chars() {
        caret.type_char(&mut s.text, c);
    }
    assert_eq!(s.text, "截图\n o");
    assert!(!Caret(0).backspace(&mut String::new()));
    assert!(s.is_visible());
    assert!(!Mark { text: " \n ".into(), ..s.clone() }.is_visible());
    s.update((99, 99), true);
    assert_eq!(s.bounds(), Rect::new(10, 20, 1, 1));
}

#[test]
fn caret_moves_edits_in_the_middle_and_pastes() {
    let mut text = String::from("截图\nab");
    let mut c = Caret::end_of(&text);
    assert_eq!(c.line(&text), 1);
    assert!(c.step(&text, CaretMove::Home));
    assert_eq!(c.0, "截图\n".len());
    assert!(c.step(&text, CaretMove::Left));
    assert!(c.step(&text, CaretMove::Left));
    assert_eq!(c.0, "截".len(), "左移按整个字走");
    c.type_char(&mut text, 'X');
    assert_eq!(text, "截X图\nab");
    assert!(c.delete(&mut text));
    assert_eq!(text, "截X\nab");
    assert!(!c.step(&text, CaretMove::End), "已在行尾");
    assert!(c.paste(&mut text, "1\r\n2\t3\u{7}"));
    assert_eq!(text, "截X1\n2    3\nab");
    assert_eq!(c.line(&text), 1);
    let mut end = Caret::end_of(&text);
    assert!(!end.step(&text, CaretMove::Right));
    assert!(!end.delete(&mut text));
    end.set(&text, 2);
    assert_eq!(end.0, 0, "不在字符边界时退到前一个边界");
    assert_eq!(&text[line_range(&text, 1)], "2    3");
    assert_eq!(&text[line_range(&text, 9)], "ab");
    assert_eq!(line_range("", 0), 0..0);
}

#[test]
fn replacing_and_removing_marks_can_be_undone_in_order() {
    let mark = |s: &str| Mark { text: s.into(), ..Mark::new(Tool::Text, (0, 0), COLORS[0], Size::MEDIUM) };
    let mut m = Marks::default();
    m.push(mark("a"));
    m.push(mark("b"));
    m.replace(0, mark("a2"));
    m.replace(0, mark("a2"));
    m.remove(1);
    assert_eq!(m.items, vec![mark("a2")]);
    assert!(m.undo());
    assert_eq!(m.items, vec![mark("a2"), mark("b")]);
    assert!(m.undo());
    assert_eq!(m.items, vec![mark("a"), mark("b")], "没变化的修改不记，一次撤销就回到原文");
    assert!(m.redo() && m.redo());
    assert_eq!(m.items, vec![mark("a2")]);
    while m.undo() {}
    assert!(m.items.is_empty() && !m.can_undo() && m.can_redo());
}

#[test]
fn shapes_are_hit_on_their_outline_only() {
    let shape = |tool, a, b| Mark { pts: vec![a, b], ..Mark::new(tool, a, COLORS[0], Size::MEDIUM) };
    let rect = shape(Tool::Rect, (100, 100), (200, 160));
    assert!(rect.hit((100, 130), 4.0));
    assert!(rect.hit((203, 130), 4.0));
    assert!(!rect.hit((150, 130), 4.0), "框里面空白处不算，可以在里面再画");
    let ellipse = shape(Tool::Ellipse, (100, 100), (200, 160));
    assert!(ellipse.hit((100, 130), 4.0));
    assert!(ellipse.hit((150, 101), 4.0));
    assert!(!ellipse.hit((150, 130), 4.0));
    assert!(!ellipse.hit((102, 102), 4.0), "外框角上不在椭圆线上");
    let arrow = shape(Tool::Arrow, (0, 0), (100, 100));
    assert!(arrow.hit((52, 48), 4.0));
    assert!(!arrow.hit((60, 40), 4.0));
    assert!(!arrow.hit((110, 110), 4.0), "线段外的延长线不算");
    assert!(!Tool::Pen.editable() && Tool::Arrow.editable());
}

#[test]
fn shapes_move_resize_and_keep_inside_the_selection() {
    let shape = |tool, a, b| Mark { pts: vec![a, b], ..Mark::new(tool, a, COLORS[0], Size::MEDIUM) };
    let bounds = Rect::new(0, 0, 300, 200);
    let rect = shape(Tool::Rect, (100, 100), (200, 160));
    assert_eq!(rect.grip_at((201, 159), 3), Some(Grip::Box(Handle(1, 1))));
    assert_eq!(rect.grip_at((150, 130), 3), None);
    assert_eq!(rect.edited(None, (100, 100), (400, 110), false, &bounds).pts, vec![(199, 110), (299, 170)], "整体挪到右边为止");
    assert_eq!(rect.edited(Some(Grip::Box(Handle(1, 0))), (200, 130), (50, 130), false, &bounds).pts, vec![(50, 100), (100, 160)], "拖过对边自动翻转");
    let ellipse = shape(Tool::Ellipse, (10, 10), (20, 20));
    assert_eq!(ellipse.edited(Some(Grip::Box(Handle(1, 1))), (20, 20), (30, 25), false, &bounds).pts[1], (30, 25));
    let arrow = shape(Tool::Arrow, (10, 10), (50, 50));
    assert_eq!(arrow.grip_at((49, 51), 3), Some(Grip::Point(1)));
    assert_eq!(arrow.edited(Some(Grip::Point(1)), (50, 50), (90, 14), true, &bounds).pts, vec![(10, 10), (90, 10)], "Shift 吸附到水平");
    assert_eq!(arrow.edited(Some(Grip::Point(0)), (10, 10), (-20, 5), false, &bounds).pts, vec![(0, 5), (50, 50)]);
    assert_eq!(arrow.edited(None, (30, 30), (0, 0), false, &bounds).pts, vec![(0, 0), (40, 40)]);
    // 文字只有一个点：整体移动时留在范围里
    let text = Mark::new(Tool::Text, (10, 10), COLORS[0], Size::MEDIUM);
    assert_eq!(text.edited(None, (10, 10), (500, 20), false, &bounds).pts, vec![(299, 20)]);
}

#[test]
fn subtract_and_changed_cover_exactly_the_difference() {
    let area = |rs: &[Rect]| rs.iter().map(|r| r.w * r.h).sum::<i32>();
    let a = Rect::new(0, 0, 100, 80);
    let b = Rect::new(10, 20, 100, 80);
    let left = a.subtract(&b);
    assert_eq!(area(&left), 100 * 80 - 90 * 60);
    assert!(left.iter().all(|r| r.intersect(&b).is_none()));
    assert_eq!(a.subtract(&Rect::new(500, 500, 5, 5)), vec![a]);
    assert!(a.subtract(&Rect::new(-5, -5, 200, 200)).is_empty());
    assert_eq!(a.subtract(&Rect::new(40, 30, 10, 10)).len(), 4, "挖掉中间一块剩四块");
    // 选区往右下拖一点：只有两条 L 形边带要重画
    let changed = Rect::changed(&a, &b);
    assert_eq!(area(&changed), 2 * (100 * 80 - 90 * 60));
    assert!(Rect::changed(&a, &a).is_empty());
}

// ---------------------------------------------------------------- 钉图

/// 400×200 的图钉在 (1000, 500)。
fn pinned(zoom: f64) -> (PinView, Rect) {
    PinView::new(400, 200).zoom_at(&Rect::new(1000, 500, 400, 200), zoom, (1000, 500))
}

/// 整张图左上角在屏幕上的位置。
fn origin((p, win): (PinView, Rect)) -> (i32, i32) {
    (win.x - p.shown().x, win.y - p.shown().y)
}

#[test]
fn pin_edges_and_corners_leave_the_middle_for_moving() {
    let at = |x, y| pin_handle((400, 200), (x, y), 1.0);
    assert_eq!([at(5, 100), at(6, 100), at(394, 100), at(200, 0), at(200, 199)], [Handle(-1, 0), Handle::MOVE, Handle(1, 0), Handle(0, -1), Handle(0, 1)]);
    assert_eq!([at(0, 0), at(11, 0), at(12, 0), at(399, 190)], [Handle(-1, -1), Handle(-1, -1), Handle(0, -1), Handle(1, 1)]);
    assert_eq!(pin_handle((400, 200), (8, 100), 1.5), Handle(-1, 0), "热区随显示器缩放");
    assert_eq!(pin_handle((400, 20), (200, 0), 1.0), Handle::MOVE, "太矮：上下没有热区");
    assert_eq!(pin_handle((400, 20), (0, 10), 1.0), Handle(-1, 0));
}

#[test]
fn pin_crop_keeps_the_picture_still_and_stays_inside_it() {
    for zoom in [0.1, 0.37, 1.0, 2.5, 5.0] {
        let (p, win) = pinned(zoom);
        let (a, r) = p.crop(&win, Handle(-1, -1), (7, 5), 0.1);
        assert_eq!((r.right(), r.bottom()), (win.right(), win.bottom()), "对边不动 {zoom}");
        assert_eq!(origin((a, r)), (1000, 500), "内容不动 {zoom}");
        assert_eq!((r.w, r.h), (a.shown().w, a.shown().h));
        assert_eq!(a.crop(&r, Handle(-1, -1), (-9999, -9999), 0.1), (p, win), "拉回到原图边界 {zoom}");
        assert_eq!(a.uncrop(&r), (p, win));
    }
    let (p, win) = pinned(2.0);
    let (a, r) = p.crop(&win, Handle(1, 0), (-100, 30), 1.0);
    assert_eq!((a.view, r), (Rect::new(0, 0, 350, 200), Rect::new(1000, 500, 700, 400)), "范围按原图像素记");
    // 拖过头停在最小尺寸（屏幕上 32 逻辑像素），不翻转
    assert_eq!(p.crop(&win, Handle(1, 0), (-9999, 0), 1.5).1, Rect::new(1000, 500, 48, 400));
    assert_eq!(p.crop(&win, Handle(-1, 0), (9999, 0), 1.5).1, Rect::new(1752, 500, 48, 400));
    // 本来就比最小尺寸小：不能再收
    let small = Rect::new(0, 0, 20, 100);
    assert_eq!(PinView::new(20, 100).crop(&small, Handle(1, 0), (-10, 0), 1.0).1, small);
}

#[test]
fn pin_scales_from_the_opposite_side_within_limits() {
    let (p, win) = pinned(1.0);
    assert_eq!(p.scale(&win, Handle(1, 0), (200, 50)), (PinView { zoom: 1.5, ..p }, Rect::new(1000, 500, 600, 300)));
    assert_eq!(p.scale(&win, Handle(-1, 0), (200, 0)).1, Rect::new(1200, 500, 200, 100));
    assert_eq!(p.scale(&win, Handle(-1, -1), (-400, -200)).1, Rect::new(600, 300, 800, 400));
    assert_eq!(p.scale(&win, Handle(0, 1), (0, 9999)).0.zoom, 5.0);
    assert_eq!(p.scale(&win, Handle(0, 1), (0, -9999)).0.zoom, 0.1);
    // 收缩后缩放：露出的范围不变
    let (a, r) = p.crop(&win, Handle(-1, 0), (100, 0), 1.0);
    let (b, r) = a.scale(&r, Handle(1, 1), (300, 200));
    assert_eq!((b.view, r), (a.view, Rect::new(1100, 500, 600, 400)));
    assert_eq!(b.zoom_at(&r, 1.0, (1100, 500)).1, Rect::new(1100, 500, 300, 200));
}
