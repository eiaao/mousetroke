use super::*;
use mousetroke_core::menu_style::STYLES;

const ENTER: u16 = 0x0D;
const DOWN: u16 = 0x28;

/// 两个测试共用同一份状态，不能同时跑。
static ONE: Mutex<()> = Mutex::new(());

fn item(label: &str, action: Action) -> MenuItem {
    MenuItem::new(label, action)
}

fn shell(label: &str) -> MenuItem {
    item(label, Action::Shell { script: label.into() })
}

/// 打开一个没有窗口的菜单，左上角在 (100, 100)。
fn open() {
    let metrics = MenuSize::Standard.metrics();
    let mut root = Node::new(vec![shell("a"), shell("b")]);
    root.measure(&metrics, &mut |_| 50.0);
    let menu = Menu::new(root, metrics, (100.0, 100.0), [0.0, 0.0, 1000.0, 1000.0]);
    state().open = Some(Session { menu, scale: 1.0, pointer: (0.0, 0.0), thread: 0, end: None });
}

fn picked() -> Option<String> {
    match state().open.take()?.end? {
        End::Picked(Action::Shell { script }) => Some(script),
        _ => Some("closed".into()),
    }
}

#[test]
fn input_goes_to_the_menu_only_while_it_is_open() {
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    use InputEvent::*;
    let (left, right) = (MouseButton::Left, MouseButton::Right);
    let swallow = |ev| matches!(input(ev), Some(Verdict::Swallow));
    // 没有菜单时全部交给引擎
    assert!(!swallow(KeyDown(DOWN)) && !swallow(MouseDown { btn: left, x: 120, y: 120 }));
    // 弹出前就按着的键：自动重复和抬起都不归菜单；触发手势的右键松开也一样
    open();
    assert!(!swallow(KeyDown(DOWN)) && !swallow(KeyUp(DOWN)) && !swallow(MouseUp { btn: right, x: 120, y: 120 }));
    // 回车选中后还按着：重复的回车和抬起不能落到程序里，再按才放行
    assert!(swallow(KeyDown(DOWN)) && swallow(KeyUp(DOWN)) && swallow(KeyDown(ENTER)));
    assert_eq!(picked().as_deref(), Some("a"));
    assert!(swallow(KeyDown(ENTER)) && swallow(KeyUp(ENTER)) && !swallow(KeyDown(ENTER)) && !swallow(KeyUp(ENTER)));
    // 点击：按下、抬起都吞，选中抬起处的一行
    open();
    assert!(covers(&MouseDown { btn: left, x: 120, y: 155 }));
    assert!(swallow(MouseDown { btn: left, x: 120, y: 155 }) && swallow(MouseUp { btn: left, x: 120, y: 155 }));
    assert_eq!(picked().as_deref(), Some("b"));
    // 点外面：关闭，点击照常交给程序
    open();
    assert!(!swallow(MouseDown { btn: right, x: 50, y: 50 }) && !swallow(MouseUp { btn: right, x: 50, y: 50 }));
    assert_eq!(picked().as_deref(), Some("closed"));
    // 按着时锁屏，抬起没收到：下次在菜单外按下、抬起都照常交给程序
    open();
    assert!(swallow(MouseDown { btn: left, x: 120, y: 155 }));
    dismiss();
    assert_eq!(picked().as_deref(), Some("closed"));
    assert!(!swallow(MouseDown { btn: left, x: 50, y: 50 }) && !swallow(MouseUp { btn: left, x: 50, y: 50 }));
}

unsafe fn windows() -> Vec<HWND> {
    let (mut found, mut after) = (Vec::new(), None);
    while let Ok(hwnd) = FindWindowExW(None, after, w!("MousetrokePopupMenu"), None) {
        after = Some(hwnd);
        if IsWindowVisible(hwnd).as_bool() {
            found.push(hwnd);
        }
    }
    found
}

/// 把当前显示的各级菜单截到一张图里，底色按深浅色取桌面的样子。截到的窗口没有透明度，
/// 半透明的阴影会变成黑边，所以只取圆角卡片以内的部分。
unsafe fn shot(name: &str, dark: bool, scale: f32) {
    let rects: Vec<(HWND, RECT)> = windows().into_iter().rev().map(|hwnd| {
        let mut r = RECT::default();
        let _ = GetWindowRect(hwnd, &mut r);
        (hwnd, r)
    }).collect();
    let (l, t) = (rects.iter().map(|r| r.1.left).min().unwrap(), rects.iter().map(|r| r.1.top).min().unwrap());
    let (r, b) = (rects.iter().map(|r| r.1.right).max().unwrap(), rects.iter().map(|r| r.1.bottom).max().unwrap());
    let (w, h) = ((r - l) as usize, (b - t) as usize);
    let mut out = vec![if dark { 0x15191eu32 } else { 0xdfe7ef }; w * h];
    let mut order = rects;
    order.sort_by_key(|r| r.1.left);
    for (hwnd, r) in order {
        let (cw, ch) = ((r.right - r.left) as usize, (r.bottom - r.top) as usize);
        let mut dib = Dib::new(cw as u32, ch as u32).unwrap();
        let _ = windows::Win32::Storage::Xps::PrintWindow(hwnd, dib.dc, windows::Win32::Storage::Xps::PRINT_WINDOW_FLAGS(2));
        for (i, p) in dib.px().iter().enumerate() {
            let inset = |v: usize, size: usize| (v as f32 + 0.5 - (size as f32 / 2.0)).abs() - (size as f32 / 2.0 - MARGIN * scale - 8.0 * scale);
            let (dx, dy) = (inset(i % cw, cw).max(0.0), inset(i / cw, ch).max(0.0));
            if dx.hypot(dy) > 8.0 * scale {
                continue;
            }
            let at = ((r.top - t) as usize + i / cw) * w + (r.left - l) as usize + i % cw;
            out[at] = *p;
        }
    }
    let bgra: Vec<u8> = out.iter().flat_map(|p| (p | 0xFF00_0000).to_le_bytes()).collect();
    let dir = std::env::var("MOUSETROKE_SHOTS").unwrap();
    std::fs::write(std::path::Path::new(&dir).join(format!("{name}.png")), crate::ocr::png(&bgra, w as u32, h as u32).unwrap()).unwrap();
}

/// 在隐藏桌面上打开真的菜单窗口，用键盘展开子菜单并截图，不影响正在用的桌面。
/// `MOUSETROKE_SHOTS=<目录> MOUSETROKE_MENU=<配置文件> cargo test -p mousetroke-win live_menu -- --ignored --nocapture`
#[test]
#[ignore = "会打开窗口（在隐藏桌面上）"]
fn live_menu() {
    use windows::Win32::System::StationsAndDesktops::*;
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    mousetroke_core::i18n::set_lang(mousetroke_core::i18n::Lang::ZhCn);
    unsafe {
        let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let desktop = unsafe { CreateDesktopW(w!("MousetrokePopupTest"), None, None, Default::default(), 0x01FF, None) }.unwrap().0 as usize;
    let use_desktop = move || unsafe { SetThreadDesktop(HDESK(desktop as *mut _)) }.unwrap();
    use_desktop();
    let press = |vk: u16| {
        assert!(matches!(input(InputEvent::KeyDown(vk)), Some(Verdict::Swallow)));
        input(InputEvent::KeyUp(vk));
        std::thread::sleep(Duration::from_millis(150));
    };
    let start = |items: Vec<MenuItem>, colors: Colors, size: MenuSize, scale: f32| {
        let begin = Instant::now();
        let menu = std::thread::spawn(move || {
            use_desktop();
            run(items, (200, 100), Area { work: (0, 0, 1920, 1040), unit: scale, scale }, &colors, size.metrics())
        });
        while unsafe { windows() }.is_empty() {
            assert!(begin.elapsed() < Duration::from_secs(5));
            std::thread::yield_now();
        }
        println!("弹出到显示 {:.1}ms", begin.elapsed().as_secs_f64() * 1000.0);
        std::thread::sleep(Duration::from_millis(100));
        menu
    };
    // 菜单内容来自试用版的配置：网站图标、程序图标、分隔线、没设动作的项都有
    let config: Config = serde_json::from_str(&std::fs::read_to_string(std::env::var("MOUSETROKE_MENU").unwrap()).unwrap()).unwrap();
    let menus: Vec<Vec<MenuItem>> = config.all_bindings().filter_map(|b| if let Action::Menu { items, .. } = &b.action { Some(items.clone()) } else { None }).collect();
    let items = || menus[0].clone();
    for style in STYLES {
        for dark in [false, true] {
            for (size, tag) in [(MenuSize::Compact, "compact"), (MenuSize::Standard, "standard"), (MenuSize::Large, "large")] {
                let menu = start(items(), *style.colors(dark), size, 1.0);
                // 向上两次到“窗口”，向右展开，再向下一项
                [0x26, 0x26, 0x27, DOWN].into_iter().for_each(press);
                assert_eq!(unsafe { windows() }.len(), 2);
                unsafe { shot(&format!("{}-{}-{tag}", style.id, if dark { "dark" } else { "light" }), dark, 1.0) };
                press(ENTER);
                assert!(matches!(menu.join().unwrap(), Some(Action::Preset { id, .. }) if id == "window.snap_left"));
                assert!(unsafe { windows() }.is_empty());
            }
        }
    }
    // 150% 的显示器：左上角仍在弹出的位置，点在“靠左半屏”上选中它
    let menu = start(items(), STYLES[0].light, MenuSize::Standard, 1.5);
    [0x26, 0x26, 0x27].into_iter().for_each(press);
    let mut r = RECT::default();
    let _ = unsafe { GetWindowRect(*windows().last().unwrap(), &mut r) };
    assert_eq!((r.left, r.top), (200 - (MARGIN * 1.5) as i32, 100 - (MARGIN * 1.5) as i32));
    unsafe { shot("scale-150", false, 1.5) };
    let _ = unsafe { GetWindowRect(windows()[0], &mut r) };
    let (x, y) = (r.left + 100, r.top + ((MARGIN + 4.0 + 34.0 * 1.5) * 1.5) as i32);
    input(InputEvent::MouseDown { btn: MouseButton::Left, x, y });
    input(InputEvent::MouseUp { btn: MouseButton::Left, x, y });
    assert!(matches!(menu.join().unwrap(), Some(Action::Preset { id, .. }) if id == "window.snap_left"));
    let menu = start(menus[1].clone(), STYLES[0].light, MenuSize::Standard, 1.0);
    let frames = Instant::now();
    for _ in 0..60 {
        input(InputEvent::KeyDown(DOWN));
        std::thread::sleep(Duration::from_millis(8));
    }
    println!("连续 60 次选中移动 {:?}", frames.elapsed());
    std::thread::sleep(Duration::from_millis(150));
    unsafe { shot("long", false, 1.0) };
    input(InputEvent::KeyUp(DOWN));
    press(0x1B);
    assert_eq!(menu.join().unwrap(), None);
}
