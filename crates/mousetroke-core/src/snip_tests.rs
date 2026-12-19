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
    assert_eq!(hit_handle(&sel, (100, 100), 5), Some(Handle::NW));
    assert_eq!(hit_handle(&sel, (299, 199), 5), Some(Handle::SE));
    assert_eq!(hit_handle(&sel, (200, 97), 5), Some(Handle::N));
    assert_eq!(hit_handle(&sel, (303, 150), 5), Some(Handle::E));
    assert_eq!(hit_handle(&sel, (200, 150), 5), Some(Handle::Move));
    assert_eq!(hit_handle(&sel, (50, 50), 5), None);
    // 很窄的选区：取离得近的那边
    let thin = Rect::new(100, 100, 4, 100);
    assert_eq!(hit_handle(&thin, (100, 150), 5), Some(Handle::W));
    assert_eq!(hit_handle(&thin, (103, 150), 5), Some(Handle::E));
}

#[test]
fn dragging_moves_within_bounds_and_edges_can_flip() {
    let sel = Rect::new(100, 100, 200, 100);
    assert_eq!(drag(&sel, Handle::Move, (150, 150), (160, 140), &SCREEN), Rect::new(110, 90, 200, 100));
    assert_eq!(drag(&sel, Handle::Move, (150, 150), (-500, 150), &SCREEN), Rect::new(0, 100, 200, 100), "移动不出屏幕");
    assert_eq!(drag(&sel, Handle::SE, (299, 199), (309, 219), &SCREEN), Rect::new(100, 100, 210, 120));
    // 右边拖过左边：翻转，原来的左边成了右边
    assert_eq!(drag(&sel, Handle::E, (299, 150), (49, 150), &SCREEN), Rect::new(49, 100, 52, 100));
    assert_eq!(drag(&sel, Handle::N, (200, 100), (200, -50), &SCREEN), Rect::new(100, 0, 200, 200), "边拖不出屏幕");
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
    assert_eq!(below.buttons.len(), 12);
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
    let mut r = Shape::start(Tool::Rect, (10, 10));
    r.update((40, 20), true);
    assert_eq!(r, Shape::Rect { a: (10, 10), b: (40, 40) });
    let mut a = Shape::start(Tool::Arrow, (0, 0));
    a.update((100, 8), true);
    assert_eq!(a, Shape::Arrow { a: (0, 0), b: (100, 0) });
    a.update((70, 75), true);
    assert_eq!(a, Shape::Arrow { a: (0, 0), b: (73, 73) });
    let mut p = Shape::start(Tool::Pen, (1, 1));
    p.update((1, 1), false);
    p.update((3, 4), false);
    assert_eq!(p, Shape::Pen(vec![(1, 1), (3, 4)]));
    assert_eq!(p.bounds(), Rect::new(1, 1, 3, 4));
    assert!(!Shape::start(Tool::Rect, (5, 5)).is_visible(), "单击不留下空矩形");
    assert!(Shape::start(Tool::Pen, (5, 5)).is_visible(), "画笔单击留一个点");
}

#[test]
fn undo_and_redo_and_new_marks_drop_the_redo_stack() {
    let mark = |x| Mark { shape: Shape::Pen(vec![(x, x)]), color: COLORS[0], size: Size::Medium };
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
    assert_eq!(m.items.last().map(|x| &x.shape), Some(&Shape::Pen(vec![(3, 3)])));
}

#[test]
fn sizes_step_with_the_wheel_and_colors_and_names_format() {
    assert_eq!(Size::Small.step(true), Size::Medium);
    assert_eq!(Size::Large.step(true), Size::Large);
    assert_eq!(Size::Medium.step(false), Size::Small);
    assert_eq!(Size::Small.step(false), Size::Small);
    assert!(Size::Large.width(Tool::Marker) > Size::Large.width(Tool::Pen));
    assert_eq!(color_text(0x1E90FF, true), "#1E90FF");
    assert_eq!(color_text(0x1E90FF, false), "RGB(30, 144, 255)");
    let now = crate::action_datetime::LocalDateTime { year: 2026, month: 12, day: 9, hour: 7, minute: 5, second: 3 };
    assert_eq!(file_name(now), "Mousetroke_2026-12-09_07-05-03.png");
}
