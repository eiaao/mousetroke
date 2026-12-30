use super::*;
use std::time::{Duration, Instant};

#[test]
fn panel_stays_beside_the_circle_and_inside_the_monitor() {
    let monitor = Rect::new(1920, 0, 1920, 1080);
    let size = (400, 200);
    assert_eq!(place(Rect::new(2000, 100, 300, 40), monitor, size, 8), (2000, 148), "放在下方");
    assert_eq!(place(Rect::new(2000, 900, 300, 40), monitor, size, 8), (2000, 692), "下方放不下就放上方");
    assert_eq!(place(Rect::new(3700, 100, 100, 40), monitor, size, 8).0, 3840 - 400 - 8);
    let (x, y) = place(Rect::new(1900, 0, 1900, 1080), monitor, size, 8);
    assert!(x >= 1928 && y >= 8 && y + 200 <= 1072, "圈住整屏也不出界");
}

#[test]
fn dragged_panel_stays_put_unless_it_outgrows_the_work_area() {
    let work = Rect::new(0, 0, 1920, 1040);
    let dropped = Rect::new(1400, 700, 500, 200);
    assert_eq!(fit(dropped, (500, 340), work), (1400, 700), "放得下就不动");
    assert_eq!(fit(dropped, (984, 600), work), (936, 440), "变大后刚好放得下");
    assert_eq!(fit(dropped, (500, 100), work), (1400, 700), "变小后回到放的位置");
    assert_eq!(fit(Rect::new(1800, 1000, 500, 200), (500, 180), work), (1800, 1000), "自己拖出去一部分的也不动");
    assert_eq!(fit(Rect::new(100, 300, 900, 1200), (900, 700), Rect::new(0, 0, 1366, 728)), (100, 28), "从大屏拖来的，缩小后仍要全部看得见");
}

#[test]
fn body_height_leaves_room_for_everything_else() {
    // 200% 缩放的面板拖到 1366×768、任务栏 40 的屏幕上：说明两行、缩略图、输入框单独一排
    let (scale, note, shot) = (2.0, 64, 144 + 16);
    let body = body_room(728, note + shot, 2, scale);
    let panel = 24 + note + 12 + shot + body + 20 + 60 + 16 + 60 + 24;
    assert_eq!(panel, 728 - 2 * 16, "刚好占满，上下各留一点空");
    assert!(body > 5 * 40);
    assert!(body_room(1040, 32 + 80, 2, 1.0) > 14 * 24, "平常的屏幕不受限制");
}

#[test]
fn notes_keep_both_lines() {
    assert_eq!(join("已取消", "回答太长"), "已取消\n回答太长");
    assert_eq!((join("已取消", ""), join("", "回答太长"), join("", "")), ("已取消".into(), "回答太长".into(), String::new()));
}

/// 白底黑字的测试图。
fn sample(lines: &[&str]) -> Image {
    canvas(460, 30 * lines.len() as u32 + 20, lines)
}

fn canvas(w: u32, h: u32, lines: &[&str]) -> Image {
    let mut dib = unsafe { Dib::new(w, h) }.unwrap();
    dib.px().fill(0xFFFF_FFFF);
    unsafe {
        let font = CreateFontW(-18, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Microsoft YaHei UI"));
        let old = SelectObject(dib.dc, font.into());
        for (i, line) in lines.iter().enumerate() {
            let _ = TextOutW(dib.dc, 12, 12 + i as i32 * 30, &line.encode_utf16().collect::<Vec<_>>());
        }
        SelectObject(dib.dc, old);
        let _ = DeleteObject(font.into());
        let _ = GdiFlush();
    }
    Image { bgra: dib.px().iter().flat_map(|p| (p | 0xFF00_0000).to_le_bytes()).collect(), w, h }
}

unsafe fn shot(hwnd: HWND, name: &str) {
    // 等布局和重画做完
    std::thread::sleep(Duration::from_millis(200));
    let mut r = RECT::default();
    let _ = GetWindowRect(hwnd, &mut r);
    let (w, h) = ((r.right - r.left) as u32, (r.bottom - r.top) as u32);
    let mut dib = Dib::new(w, h).unwrap();
    let _ = windows::Win32::Storage::Xps::PrintWindow(hwnd, dib.dc, windows::Win32::Storage::Xps::PRINT_WINDOW_FLAGS(2));
    let bgra: Vec<u8> = dib.px().iter().flat_map(|p| (p | 0xFF00_0000).to_le_bytes()).collect();
    let dir = std::env::var("MOUSETROKE_SHOTS").unwrap();
    std::fs::write(std::path::Path::new(&dir).join(format!("{name}.png")), crate::ocr::png(&bgra, w, h).unwrap()).unwrap();
}

/// 当前线程换到隐藏桌面。
fn use_desktop(desktop: usize) {
    use windows::Win32::System::StationsAndDesktops::{SetThreadDesktop, HDESK};
    unsafe { SetThreadDesktop(HDESK(desktop as *mut _)) }.unwrap();
}

/// 按 Esc 并等窗口消失。不等界面线程结束：隐藏桌面上没有系统的输入法服务，Windows 会在本进程里临时起一个，
/// 销毁窗口时偶尔一直等它（栈在 msctfmonitor 里），真实桌面不走那里。
fn close(hwnd: HWND) {
    unsafe {
        let _ = PostMessageW(Some(hwnd), WM_KEYDOWN, WPARAM(VK_ESCAPE.0 as usize), LPARAM(0));
        let limit = Instant::now() + Duration::from_secs(5);
        while IsWindowVisible(hwnd).as_bool() && Instant::now() < limit {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!IsWindowVisible(hwnd).as_bool());
    }
    CURRENT.store(0, Ordering::SeqCst);
}

/// 像用户拖动那样移到 `(x, y)`。
fn drag(hwnd: HWND, x: i32, y: i32) {
    unsafe {
        SendMessageW(hwnd, WM_ENTERSIZEMOVE, None, None);
        let _ = SetWindowPos(hwnd, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        SendMessageW(hwnd, WM_EXITSIZEMOVE, None, None);
    }
}

/// 在隐藏桌面上打开真的面板，走一遍三种识别方式并截图，不影响正在用的桌面。
/// `MOUSETROKE_SHOTS=<目录> cargo test -p mousetroke-win live_panel -- --ignored --nocapture`
#[test]
#[ignore = "需要本机的识别引擎，会打开窗口（在隐藏桌面上）"]
fn live_panel() {
    use windows::Win32::System::StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS};
    let desktop = unsafe { CreateDesktopW(w!("mousetroke-read-test"), None, None, DESKTOP_CONTROL_FLAGS(0), 0x1000_0000, None) }.unwrap().0 as usize;
    let lang = std::env::var("MOUSETROKE_SHOT_LANG").ok().and_then(|l| mousetroke_core::i18n::Lang::from_tag(&l)).unwrap_or(mousetroke_core::i18n::Lang::ZhCn);
    mousetroke_core::i18n::set_lang(lang);
    let engines = std::env::var("MOUSETROKE_SHOT_ENGINES").unwrap_or("wechat,system,llm".into());
    for name in engines.split(',') {
        let engine = OcrEngine::from_param(&format!("ocr_{name}"));
        if engine == OcrEngine::Llm {
            assert!(std::env::var("APPDATA").unwrap().contains("mousetroke-test"), "APPDATA 要指到临时目录，不能碰真实设置");
            let (url, _) = crate::llm::tests::serve(vec![crate::llm::tests::answer("订单金额 ¥12,800.00\n收货人：测试用户"), crate::llm::tests::answer("Order amount ¥12,800.00\nRecipient: Test User")]);
            llm::save(&llm::tests::store(url, "sk-live-panel-test")).unwrap();
        }
        let links = mousetroke_core::presets::native::ReadPanel { translate_url: "about:blank".into(), search_url: "about:blank".into(), language: mousetroke_core::i18n::Lang::EnUs };
        std::thread::spawn(move || {
            use_desktop(desktop);
            show(Job::Read { engine, links }, Rect::new(300, 200, 460, 60), Input::Image(sample(&["订单金额 ¥12,800.00", "Mousetroke 圈一下就处理"]))).unwrap();
        });
        let started = Instant::now();
        // 说明不再是“正在识别”就算完成；用窗口上的按钮判断，不跨线程读状态
        let hwnd = loop {
            let h = CURRENT.load(Ordering::SeqCst);
            if h != 0 {
                break HWND(h as *mut _);
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        println!("{name}：面板打开 {} ms", started.elapsed().as_millis());
        unsafe {
            let shown = |id: u16| GetDlgItem(Some(hwnd), id as i32).is_ok_and(|b| GetWindowLongPtrW(b, GWL_STYLE) & WS_VISIBLE.0 as isize != 0);
            let wait = |what: &dyn Fn() -> bool| {
                let limit = Instant::now() + Duration::from_secs(20);
                while !what() && Instant::now() < limit {
                    std::thread::sleep(Duration::from_millis(5));
                }
                assert!(what());
            };
            let text = || {
                let edit = FindWindowExW(Some(hwnd), None, w!("EDIT"), None).unwrap();
                let mut buf = vec![0u16; 4096];
                let n = SendMessageW(edit, WM_GETTEXT, Some(WPARAM(buf.len())), Some(LPARAM(buf.as_mut_ptr() as isize))).0 as usize;
                String::from_utf16_lossy(&buf[..n])
            };
            wait(&|| shown(COPY));
            println!("{name}：{} ms，{:?}", started.elapsed().as_millis(), text());
            shot(hwnd, &format!("panel-{name}"));
            if name == "system" {
                // 长文字：限高并出现滚动条
                let edit = FindWindowExW(Some(hwnd), None, w!("EDIT"), None).unwrap();
                let long: Vec<u16> = (1..=20).map(|i| format!("第 {i} 行 a long line of recognized text")).collect::<Vec<_>>().join("\r\n").encode_utf16().chain([0]).collect();
                SendMessageW(edit, WM_SETTEXT, None, Some(LPARAM(long.as_ptr() as isize)));
                let _ = PostMessageW(Some(hwnd), WM_DISPLAYCHANGE, WPARAM(0), LPARAM(0));
                shot(hwnd, "panel-long");
            }
            if engine == OcrEngine::Llm {
                let button = GetDlgItem(Some(hwnd), TRANSLATE as i32).unwrap();
                let _ = PostMessageW(Some(button), BM_CLICK, WPARAM(0), LPARAM(0));
                wait(&|| text().contains("Recipient"));
                wait(&|| shown(COPY));
                shot(hwnd, "panel-translated");
                let _ = PostMessageW(Some(button), BM_CLICK, WPARAM(0), LPARAM(0));
                wait(&|| text().contains("收货人"));
            }
            close(hwnd);
        }
    }
}

/// 在隐藏桌面上走一遍大模型的回答：等待、取消、重新生成、补充要求、文字、表格、没写完、出错，并截图。
/// `MOUSETROKE_SHOT_WIDTH` 是选区宽度，面板跟着它变宽。
/// `MOUSETROKE_SHOTS=<目录> cargo test -p mousetroke-win live_ask -- --ignored --nocapture`
#[test]
#[ignore = "会打开窗口（在隐藏桌面上），要指定截图目录"]
fn live_ask() {
    use windows::Win32::System::StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS};
    assert!(std::env::var("APPDATA").unwrap().contains("mousetroke-test"), "APPDATA 要指到临时目录，不能碰真实设置");
    let desktop = unsafe { CreateDesktopW(w!("mousetroke-ask-test"), None, None, DESKTOP_CONTROL_FLAGS(0), 0x1000_0000, None) }.unwrap().0 as usize;
    let lang = std::env::var("MOUSETROKE_SHOT_LANG").ok().and_then(|l| mousetroke_core::i18n::Lang::from_tag(&l)).unwrap_or(mousetroke_core::i18n::Lang::ZhCn);
    mousetroke_core::i18n::set_lang(lang);
    let long: String = (1..=30).map(|i| format!("{i}. 这是一段比较长的回答，用来看换行和滚动。\n")).collect();
    let wide = (0..25).map(|r| (0..9).map(|c| format!("第 {r} 行第 {c} 列")).collect::<Vec<_>>().join("\t")).collect::<Vec<_>>().join("\n");
    let cut = serde_json::json!({ "choices": [{ "message": { "content": long }, "finish_reason": "length" }] }).to_string();
    let answer = crate::llm::tests::answer;
    let (url, requests) = crate::llm::tests::serve(vec![(200, String::new()), answer("这是一张订单截图：键盘 2 个，鼠标 1 个，合计 527 元。"), (200, String::new()), answer("名称\t数量\t金额\n键盘\t2 个\t¥398\n鼠标\t1 个\t¥129\n显示器\t1 台\t¥1,599"), answer(&wide), (200, cut), (402, "{}".into())]);
    llm::save(&llm::tests::store(url, "sk-live-ask-test")).unwrap();
    let t = |key| mousetroke_core::i18n::t(key);
    let ask = mousetroke_core::presets::native::Ask { prompt: "x".into(), name: t(keys::PRESET_CHOICE_LLM_TABLE).into(), language: lang };
    std::thread::spawn(move || {
        use_desktop(desktop);
        let width = std::env::var("MOUSETROKE_SHOT_WIDTH").ok().and_then(|w| w.parse().ok()).unwrap_or(460);
        show(Job::Ask(ask), Rect::new(300, 200, width, 60), Input::Image(sample(&["键盘 2 个 ¥398", "鼠标 1 个 ¥129"]))).unwrap();
    });
    let hwnd = loop {
        let h = CURRENT.load(Ordering::SeqCst);
        if h != 0 {
            break HWND(h as *mut _);
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    unsafe {
        let button = |id: u16| GetDlgItem(Some(hwnd), id as i32).unwrap();
        let shown = |h: HWND| GetWindowLongPtrW(h, GWL_STYLE) & WS_VISIBLE.0 as isize != 0;
        let press = |id: u16| {
            let _ = PostMessageW(Some(button(id)), BM_CLICK, WPARAM(0), LPARAM(0));
        };
        let wait = |what: &dyn Fn() -> bool| {
            let limit = Instant::now() + Duration::from_secs(10);
            while !what() && Instant::now() < limit {
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(what());
        };
        let edit = FindWindowExW(Some(hwnd), None, w!("EDIT"), None).unwrap();
        let grid = FindWindowExW(Some(hwnd), None, w!("MousetrokeTable"), None).unwrap();
        let text = || {
            let mut buf = vec![0u16; 8192];
            let n = SendMessageW(edit, WM_GETTEXT, Some(WPARAM(buf.len())), Some(LPARAM(buf.as_mut_ptr() as isize))).0 as usize;
            String::from_utf16_lossy(&buf[..n])
        };
        wait(&|| shown(button(CANCEL)));
        shot(hwnd, "ask-waiting");
        press(CANCEL);
        wait(&|| shown(button(AGAIN)) && !shown(button(COPY)));
        shot(hwnd, "ask-cancelled");
        // 按着回车没松：不能接着又重新生成
        let _ = PostMessageW(Some(button(AGAIN)), WM_KEYDOWN, WPARAM(0x0D), LPARAM(1 << 30));
        std::thread::sleep(Duration::from_millis(100));
        assert!(shown(button(AGAIN)));
        press(AGAIN);
        wait(&|| shown(button(COPY)) && text().contains("订单截图"));
        shot(hwnd, "ask-text");
        // 补充要求：输入法选字时的回车不算，真的回车才重新生成
        let more = button(MORE);
        let typed = "换成英文，更简短";
        let written = || {
            let mut buf = vec![0u16; 100];
            let n = SendMessageW(more, WM_GETTEXT, Some(WPARAM(buf.len())), Some(LPARAM(buf.as_mut_ptr() as isize))).0 as usize;
            String::from_utf16_lossy(&buf[..n])
        };
        let key = |to: HWND, key: u16| {
            let _ = PostMessageW(Some(to), WM_KEYDOWN, WPARAM(key as usize), LPARAM(0));
        };
        let _ = PostMessageW(Some(hwnd), WM_LBUTTONDOWN, WPARAM(0), LPARAM(0));
        key(more, 0x0D);
        // 直接发的消息会插到投递的按键前面，先等按键处理完
        std::thread::sleep(Duration::from_millis(100));
        let value: Vec<u16> = typed.encode_utf16().chain([0]).collect();
        SendMessageW(more, WM_SETTEXT, None, Some(LPARAM(value.as_ptr() as isize)));
        key(more, windows::Win32::UI::Input::KeyboardAndMouse::VK_PROCESSKEY.0);
        key(more, VK_ESCAPE.0);
        let _ = PostMessageW(Some(hwnd), WM_LBUTTONDOWN, WPARAM(0), LPARAM(0));
        shot(hwnd, "ask-more");
        assert!(shown(button(AGAIN)), "空着按回车、选字时按回车、按 Esc 都不会生成或关闭");
        assert_eq!(requests.try_iter().filter(|r| r.contains("Additional request")).count(), 0);
        key(more, 0x0D);
        wait(&|| shown(button(CANCEL)));
        shot(hwnd, "ask-more-waiting");
        assert!(requests.recv_timeout(Duration::from_secs(5)).unwrap().contains(typed));
        press(CANCEL);
        wait(&|| shown(button(AGAIN)));
        for (name, part, table) in [("ask-table", "名称\t数量", true), ("ask-table-wide", "第 0 行第 0 列\t", true), ("ask-cut", "30.", false)] {
            press(AGAIN);
            wait(&|| shown(button(COPY)) && text().contains(part));
            assert_eq!(shown(grid), table, "{name}");
            shot(hwnd, name);
        }
        press(AGAIN);
        wait(&|| shown(button(CANCEL)));
        wait(&|| shown(button(AGAIN)));
        assert!(text().contains("30."), "出错时留着上一次的回答");
        assert_eq!(written(), typed);
        shot(hwnd, "ask-error");
        close(hwnd);
    }
}

/// 在隐藏桌面上看 Markdown 回答的样子，并核对“复制”用的是原文、选中的是看到的文字。
/// `MOUSETROKE_SHOTS=<目录> cargo test -p mousetroke-win live_markdown -- --ignored --nocapture`
#[test]
#[ignore = "会打开窗口（在隐藏桌面上），要指定截图目录"]
fn live_markdown() {
    use windows::Win32::System::StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS};
    use windows::Win32::UI::Controls::RichEdit::{CHARRANGE, EM_EXSETSEL};
    assert!(std::env::var("APPDATA").unwrap().contains("mousetroke-test"), "APPDATA 要指到临时目录，不能碰真实设置");
    let long = (1..=12).map(|i| format!("## 第 {i} 节 Section {i}\n\n这一节说明 **第 {i} 项**，mixed with *English* 文字。\n\n- 要点一\n- 要点二\n")).collect::<Vec<_>>().join("\n").trim_end().to_string();
    // 名称、原文、是否按格式显示、选中全部时应包含的文字
    let docs: Vec<(&str, String, bool, &str)> = vec![
        ("plain", "普通回答，没有格式。\n第二行 3*5=15。".into(), false, ""),
        ("mixed", "# 订单说明 Order\n这张图是一份**订单截图**，来自 *Example Store*，合计 `¥527`。\n\n1. 键盘 Keyboard\n   - 数量 2 个\n   - 单价较高，建议比较其他商家的报价之后再决定要不要购买\n2. 鼠标 Mouse\n\n> 注意：价格含税，tax included。\n\n---\n\n详情见 [官方说明](https://example.com/a?b=1&c=2)，<b>标签</b> 不解释。".into(), true, "详情见 官方说明，<b>标签</b> 不解释。"),
        ("code", "改成这样：\n\n```rust\nfn main() {\n    // 注释 comment\n    println!(\"{}\", \"a very long line that needs to wrap inside the panel instead of scrolling sideways\");\n}\n```\n\n再运行 `cargo run`。".into(), true, "    // 注释 comment\r\n"),
        ("table", "共三件商品：\n\n| 名称 | 数量 | 金额 | 备注 |\n|---|--:|--:|---|\n| **键盘** | 2 | ¥398 | 机械轴，发货前请再确认一次颜色和布局 |\n| Mouse | 1 | ¥129 | [链接](https://example.com) |\n\n合计 **¥527**。".into(), true, "键盘\t2\t¥398\t机械轴，发货前请再确认一次颜色和布局\r\nMouse\t1\t¥129\t链接\r\n"),
        ("table-many", "各月数据：\n\n| 月份 | 收入 | 支出 | 结余 | 同比 | 环比 | 目标 | 完成率 |\n|---|---|---|---|---|---|---|---|\n| 一月 | 12,800.00 | 9,600.00 | 3,200.00 | +12.5% | -3.1% | 12,000.00 | 106.7% |\n| 二月 | 11,200.00 | 8,700.00 | 2,500.00 | +8.4% | -12.5% | 12,000.00 | 93.3% |\n\n以上。".into(), true, "106.7%"),
        ("long", long, true, "第 12 节 Section 12"),
        ("cut", "## 步骤\n\n1. 打开 **设置**\n2. 运行 **下面的命令\n\n```sh\nnpm install\nnpm run bui".into(), true, "运行 **下面的命令"),
    ];
    let desktop = unsafe { CreateDesktopW(w!("mousetroke-markdown-test"), None, None, DESKTOP_CONTROL_FLAGS(0), 0x1000_0000, None) }.unwrap().0 as usize;
    let (url, _requests) = crate::llm::tests::serve(docs.iter().map(|d| crate::llm::tests::answer(&d.1)).collect());
    llm::save(&llm::tests::store(url, "sk-live-markdown-test")).unwrap();
    let ask = mousetroke_core::presets::native::Ask { prompt: "x".into(), name: t(keys::PRESET_CHOICE_LLM_EXPLAIN).into(), language: mousetroke_core::i18n::Lang::ZhCn };
    std::thread::spawn(move || {
        use_desktop(desktop);
        let width = std::env::var("MOUSETROKE_SHOT_WIDTH").ok().and_then(|w| w.parse().ok()).unwrap_or(460);
        show(Job::Ask(ask), Rect::new(300, 200, width, 60), Input::Image(sample(&["键盘 2 个 ¥398"]))).unwrap();
    });
    let hwnd = loop {
        let h = CURRENT.load(Ordering::SeqCst);
        if h != 0 {
            break HWND(h as *mut _);
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    unsafe {
        let shown = |h: HWND| GetWindowLongPtrW(h, GWL_STYLE) & WS_VISIBLE.0 as isize != 0;
        for (i, (name, source, formatted, seen)) in docs.iter().enumerate() {
            let button = GetDlgItem(Some(hwnd), AGAIN as i32).unwrap();
            if i > 0 {
                let _ = PostMessageW(Some(button), BM_CLICK, WPARAM(0), LPARAM(0));
            }
            let edit = FindWindowExW(Some(hwnd), None, w!("EDIT"), None).unwrap();
            let text = || {
                let mut buf = vec![0u16; 8192];
                let n = SendMessageW(edit, WM_GETTEXT, Some(WPARAM(buf.len())), Some(LPARAM(buf.as_mut_ptr() as isize))).0 as usize;
                String::from_utf16_lossy(&buf[..n]).replace("\r\n", "\n")
            };
            let limit = Instant::now() + Duration::from_secs(5);
            while (text() != *source || !shown(button)) && Instant::now() < limit {
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(text() == *source, "{name}：“复制”读的文字框里是原文");
            shot(hwnd, &format!("md-{name}"));
            let rich = FindWindowExW(Some(hwnd), None, w!("RICHEDIT50W"), None).ok();
            assert_eq!((shown(edit), rich.is_some_and(shown)), (!formatted, *formatted), "{name}");
            if let Some(rich) = rich.filter(|_| *formatted) {
                SendMessageW(rich, EM_EXSETSEL, None, Some(LPARAM(&CHARRANGE { cpMin: 0, cpMax: -1 } as *const _ as isize)));
                let selected = rich::selected(rich);
                assert!(selected.contains(seen), "{name}：{selected:?}");
                assert!(!selected.contains(['\u{7}', '\u{B}', '\u{FFF9}', '\u{FFFB}', '\u{E000}', '\u{E001}']), "{selected:?}");
            }
        }
        close(hwnd);
    }
}

/// 在隐藏桌面上点截图放大、缩小：等待、长回答、表格、出错时都能切换；缩小后位置、滚动、选中、补充要求和焦点都和原来一样。
/// `MOUSETROKE_SHOT_IMAGE` 只跑其中一张图，可以分开同时跑。
/// `MOUSETROKE_SHOTS=<目录> cargo test -p mousetroke-win live_zoom -- --ignored --nocapture`
#[test]
#[ignore = "会打开窗口（在隐藏桌面上），要指定截图目录"]
fn live_zoom() {
    use windows::Win32::System::StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS};
    use windows::Win32::UI::Controls::RichEdit::{CHARRANGE, EM_EXGETSEL, EM_EXSETSEL};
    use windows::Win32::UI::Controls::{EM_GETFIRSTVISIBLELINE, EM_GETSEL, EM_LINESCROLL, TTM_GETTEXTW};
    assert!(std::env::var("APPDATA").unwrap().contains("mousetroke-test"), "APPDATA 要指到临时目录，不能碰真实设置");
    let desktop = unsafe { CreateDesktopW(&windows::core::HSTRING::from(format!("mousetroke-zoom-test-{}", std::process::id())), None, None, DESKTOP_CONTROL_FLAGS(0), 0x1000_0000, None) }.unwrap().0 as usize;
    // 要在同一个桌面上才查得到焦点
    use_desktop(desktop);
    let lang = mousetroke_core::i18n::Lang::ZhCn;
    mousetroke_core::i18n::set_lang(lang);
    let answer = crate::llm::tests::answer;
    let long = (1..=30).map(|i| format!("## 第 {i} 节\n\n这一节说明 **第 {i} 项**，用来看滚动位置。\n")).collect::<String>().trim_end().to_string();
    let plain = (1..=40).map(|i| format!("第 {i} 行普通文字")).collect::<Vec<_>>().join("\n");
    let table = (0..30).map(|r| format!("第 {r} 行\t{r}\t¥{r}.00")).collect::<Vec<_>>().join("\n");
    let lines: Vec<String> = (1..=60).map(|i| format!("{i}. 订单截图里的小字 Order line {i}，金额 ¥{}.50", i * 13)).collect();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    for (name, w, h) in [("shot", 1500, 900), ("wide", 3000, 50), ("tall", 90, 2400), ("small", 200, 60)] {
        if std::env::var("MOUSETROKE_SHOT_IMAGE").is_ok_and(|only| only != name) {
            continue;
        }
        let (url, _requests) = crate::llm::tests::serve(vec![(200, String::new()), answer(&long), answer(&plain), answer(&table), (402, "{}".into())]);
        llm::save(&llm::tests::store(url, "sk-live-zoom-test")).unwrap();
        let image = canvas(w, h, &lines);
        std::thread::spawn(move || {
            use_desktop(desktop);
            let ask = mousetroke_core::presets::native::Ask { prompt: "x".into(), name: t(keys::PRESET_CHOICE_LLM_EXPLAIN).into(), language: lang };
            let width = std::env::var("MOUSETROKE_SHOT_WIDTH").ok().and_then(|w| w.parse().ok()).unwrap_or(460);
            show(Job::Ask(ask), Rect::new(700, 300, width, 60), Input::Image(image)).unwrap();
        });
        let hwnd = loop {
            let h = CURRENT.load(Ordering::SeqCst);
            if h != 0 {
                break HWND(h as *mut _);
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        unsafe {
            let button = |id: u16| GetDlgItem(Some(hwnd), id as i32).unwrap();
            let child = |class: PCWSTR| FindWindowExW(Some(hwnd), None, class, None).unwrap();
            let shown = |h: HWND| GetWindowLongPtrW(h, GWL_STYLE) & WS_VISIBLE.0 as isize != 0;
            let wait = |what: &dyn Fn() -> bool| {
                let limit = Instant::now() + Duration::from_secs(8);
                while !what() && Instant::now() < limit {
                    std::thread::sleep(Duration::from_millis(5));
                }
                assert!(what(), "{name}");
            };
            let settle = || {
                std::thread::sleep(Duration::from_millis(200));
                // 等正在处理的那条消息做完，布局不会只看到一半
                SendMessageW(hwnd, WM_NULL, None, None);
            };
            let focus = || {
                let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
                GetGUIThreadInfo(GetWindowThreadProcessId(hwnd, None), &mut info).unwrap();
                info.hwndFocus
            };
            let click = |id: u16| {
                for (message, held) in [(WM_LBUTTONDOWN, 1), (WM_LBUTTONUP, 0)] {
                    let _ = PostMessageW(Some(button(id)), message, WPARAM(held), LPARAM(5 << 16 | 5));
                }
                settle();
            };
            let key = |to: HWND, key: u16| {
                let _ = PostMessageW(Some(to), WM_KEYDOWN, WPARAM(key as usize), LPARAM(0));
                settle();
            };
            let at = || (window_rect(hwnd), window_rect(button(SHOT)));
            let work = monitor_of(hwnd).1;
            let fits = |state: &str| {
                let (panel, picture) = at();
                assert!(panel.x >= work.x && panel.y >= work.y && panel.right() <= work.right() && panel.bottom() <= work.bottom(), "{name} {state}：{panel:?} 超出 {work:?}");
                assert!(picture.w <= (w as i32).max(picture.h) && picture.right() <= panel.right(), "{name} {state}：{picture:?}");
                for id in BUTTONS.into_iter().filter(|id| shown(button(*id))) {
                    assert!(window_rect(button(id)).bottom() < panel.bottom(), "{name} {state}");
                }
            };
            wait(&|| shown(button(CANCEL)));
            let small = at();
            if name == "small" {
                // 已经是原始大小，不能放大
                assert!(GetWindowLongPtrW(button(SHOT), GWL_STYLE) & WS_DISABLED.0 as isize != 0);
                shot(hwnd, "small");
                close(hwnd);
                continue;
            }
            shot(hwnd, &format!("{name}-waiting"));
            click(SHOT);
            wait(&|| at().1.w > small.1.w || at().1.h > small.1.h);
            // 请求出错后“取消”会换成“重新生成”
            wait(&|| [button(CANCEL), button(AGAIN)].contains(&focus()));
            let tip = FindWindowExW(None, None, TOOLTIPS_CLASSW, None).unwrap();
            let mut hint = [0u16; 40];
            let mut info = TTTOOLINFOW { cbSize: std::mem::offset_of!(TTTOOLINFOW, lpReserved) as u32, hwnd, uId: button(SHOT).0 as usize, lpszText: PWSTR(hint.as_mut_ptr()), ..Default::default() };
            SendMessageW(tip, TTM_GETTEXTW, Some(WPARAM(hint.len())), Some(LPARAM(&mut info as *mut _ as isize)));
            assert!(String::from_utf16_lossy(&hint).starts_with(t(keys::ASK_ZOOM_OUT)));
            fits("等待");
            shot(hwnd, &format!("{name}-waiting-big"));
            // 第一次的服务不回应，断开后出错；放大着重新生成，得到长回答
            wait(&|| shown(button(AGAIN)));
            fits("出错");
            shot(hwnd, &format!("{name}-error-big"));
            for (what, class) in [("long", w!("RICHEDIT50W")), ("plain", w!("EDIT")), ("table", w!("MousetrokeTable"))] {
                if what != "long" {
                    click(SHOT);
                }
                click(AGAIN);
                wait(&|| shown(button(COPY)) && shown(child(class)));
                settle();
                assert!(at().1.w > small.1.w || at().1.h > small.1.h, "重新生成后还是大图");
                fits(what);
                shot(hwnd, &format!("{name}-{what}-big"));
                click(SHOT);
                assert_eq!((at().1.w, at().1.h), (small.1.w, small.1.h));
                let body = child(class);
                // 滚到中间、选中一段，写着补充要求，再来回切换
                let state = || {
                    let mut range = CHARRANGE::default();
                    let mut bar = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_POS, ..Default::default() };
                    let _ = GetScrollInfo(body, SB_VERT, &mut bar);
                    match what {
                        "long" => drop(SendMessageW(body, EM_EXGETSEL, None, Some(LPARAM(&mut range as *mut _ as isize)))),
                        "plain" => drop(SendMessageW(body, EM_GETSEL, Some(WPARAM(&mut range.cpMin as *mut _ as usize)), Some(LPARAM(&mut range.cpMax as *mut _ as isize)))),
                        _ => {}
                    }
                    let mut caret = (0u32, 0u32);
                    SendMessageW(button(MORE), EM_GETSEL, Some(WPARAM(&mut caret.0 as *mut _ as usize)), Some(LPARAM(&mut caret.1 as *mut _ as isize)));
                    (at(), bar.nPos, SendMessageW(body, EM_GETFIRSTVISIBLELINE, None, None).0, (range.cpMin, range.cpMax), caret, focus())
                };
                match what {
                    "long" => {
                        SendMessageW(body, EM_EXSETSEL, None, Some(LPARAM(&CHARRANGE { cpMin: 150, cpMax: 170 } as *const _ as isize)));
                        SendMessageW(body, EM_LINESCROLL, None, Some(LPARAM(12)));
                    }
                    "plain" => {
                        SendMessageW(body, EM_SETSEL, Some(WPARAM(150)), Some(LPARAM(170)));
                        SendMessageW(body, EM_LINESCROLL, None, Some(LPARAM(12)));
                    }
                    _ => {
                        for _ in 0..6 {
                            SendMessageW(body, WM_VSCROLL, Some(WPARAM(SB_LINEDOWN.0 as usize)), None);
                        }
                    }
                }
                let typed: Vec<u16> = "只看金额".encode_utf16().chain([0]).collect();
                SendMessageW(button(MORE), WM_SETTEXT, None, Some(LPARAM(typed.as_ptr() as isize)));
                SendMessageW(button(MORE), EM_SETSEL, Some(WPARAM(1)), Some(LPARAM(3)));
                let _ = PostMessageW(Some(hwnd), WM_LBUTTONDOWN, WPARAM(0), LPARAM(0));
                settle();
                let before = state();
                assert!(before.5 == button(MORE) && (what == "table" || before.3 .0 == 150) && before.1 > 0, "{what}：{before:?}");
                shot(hwnd, &format!("{name}-{what}"));
                click(SHOT);
                fits(what);
                assert_eq!(focus(), button(MORE));
                shot(hwnd, &format!("{name}-{what}-more-big"));
                click(SHOT);
                assert_eq!(state(), before, "{name} {what}");
                // 焦点在正文里
                if what != "table" {
                    SendMessageW(body, WM_LBUTTONDOWN, None, Some(LPARAM(5 << 16 | 5)));
                    SendMessageW(body, WM_LBUTTONUP, None, Some(LPARAM(5 << 16 | 5)));
                    SendMessageW(body, EM_LINESCROLL, None, Some(LPARAM(-8)));
                    let before = state();
                    assert_eq!(before.5, body);
                    click(SHOT);
                    click(SHOT);
                    assert_eq!(state(), before, "{name} {what}");
                    shot(hwnd, &format!("{name}-{what}-focused"));
                }
            }
            // 拖动过的面板缩小后回到拖到的地方
            drag(hwnd, 300, 160);
            let moved = at();
            // 键盘：在截图上按回车放大；Esc 先缩小，再按才关闭
            for _ in 0..2 {
                key(button(SHOT), 0x0D);
                assert!(at() != moved);
                fits("拖动后");
                key(button(COPY), VK_ESCAPE.0);
                assert_eq!(at(), moved, "{name}");
            }
            // 写着补充要求时出错，仍然能切换
            click(AGAIN);
            wait(&|| shown(button(AGAIN)));
            click(SHOT);
            fits("再次出错");
            shot(hwnd, &format!("{name}-failed-big"));
            click(SHOT);
        }
        close(hwnd);
    }
}

/// 在隐藏桌面上拖动面板、重新生成、翻看历次结果、放大截图：拖过后位置不变，取消和失败都回到之前那条，放大后正文和面板一样宽。
/// `MOUSETROKE_SHOTS=<目录> cargo test -p mousetroke-win live_replies -- --ignored --nocapture`
#[test]
#[ignore = "会打开窗口（在隐藏桌面上），要指定截图目录"]
fn live_replies() {
    use windows::Win32::System::StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS};
    use windows::Win32::UI::Controls::RichEdit::{EM_EXLINEFROMCHAR, EM_EXSETSEL};
    assert!(std::env::var("APPDATA").unwrap().contains("mousetroke-test"), "APPDATA 要指到临时目录，不能碰真实设置");
    let desktop = unsafe { CreateDesktopW(&windows::core::HSTRING::from(format!("mousetroke-replies-test-{}", std::process::id())), None, None, DESKTOP_CONTROL_FLAGS(0), 0x1000_0000, None) }.unwrap().0 as usize;
    use_desktop(desktop);
    let lang = std::env::var("MOUSETROKE_SHOT_LANG").ok().and_then(|l| mousetroke_core::i18n::Lang::from_tag(&l)).unwrap_or(mousetroke_core::i18n::Lang::ZhCn);
    mousetroke_core::i18n::set_lang(lang);
    let long = (1..=30).map(|i| format!("## 第 {i} 节\n\n这一节说明 **第 {i} 项**，正文长一些才看得出换行有没有跟着面板变宽，mixed with English words。\n")).collect::<String>().trim_end().to_string();
    let short = "一句话的普通回答。".to_string();
    let table = "共三件：\n\n| 名称 | 数量 | 备注 |\n|---|--:|---|\n| 键盘 | 2 | 机械轴，发货前请再确认一次颜色和布局 |\n| 鼠标 | 1 | 无 |\n\n以上。".to_string();
    let tabs = (0..30).map(|r| format!("第 {r} 行\t{r}\t¥{r}.00")).collect::<Vec<_>>().join("\n");
    let answer = crate::llm::tests::answer;
    let hang = || (200, String::new());
    let cut = (200, serde_json::json!({ "choices": [{ "message": { "content": short }, "finish_reason": "length" }] }).to_string());
    let replies = vec![answer(&long), cut, answer(&table), hang(), (402, "{}".into()), answer(&tabs)];
    let (url, requests) = crate::llm::tests::serve_slowly(replies, Duration::from_millis(3500));
    llm::save(&llm::tests::store(url, "sk-live-replies-test")).unwrap();
    let lines: Vec<String> = (1..=30).map(|i| format!("{i}. 订单截图里的小字 Order line {i}，金额 ¥{}.50", i * 13)).collect();
    let image = canvas(1500, 900, &lines.iter().map(String::as_str).collect::<Vec<_>>());
    std::thread::spawn(move || {
        use_desktop(desktop);
        let ask = mousetroke_core::presets::native::Ask { prompt: "x".into(), name: t(keys::PRESET_CHOICE_LLM_EXPLAIN).into(), language: lang };
        let width = std::env::var("MOUSETROKE_SHOT_WIDTH").ok().and_then(|w| w.parse().ok()).unwrap_or(460);
        show(Job::Ask(ask), Rect::new(700, 300, width, 60), Input::Image(image)).unwrap();
    });
    let hwnd = loop {
        let h = CURRENT.load(Ordering::SeqCst);
        if h != 0 {
            break HWND(h as *mut _);
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    unsafe {
        let button = |id: u16| GetDlgItem(Some(hwnd), id as i32).unwrap();
        let press = |id: u16| {
            SendMessageW(button(id), BM_CLICK, None, None);
        };
        let wait = |what: &dyn Fn() -> bool| {
            let limit = Instant::now() + Duration::from_secs(8);
            while !what() && Instant::now() < limit {
                std::thread::sleep(Duration::from_millis(5));
            }
            SendMessageW(hwnd, WM_NULL, None, None);
            assert!(what());
        };
        let text = || {
            let edit = FindWindowExW(Some(hwnd), None, w!("EDIT"), None).unwrap();
            let mut buf = vec![0u16; 8192];
            let n = SendMessageW(edit, WM_GETTEXT, Some(WPARAM(buf.len())), Some(LPARAM(buf.as_mut_ptr() as isize))).0 as usize;
            String::from_utf16_lossy(&buf[..n]).replace("\r\n", "\n")
        };
        let body = || [w!("EDIT"), w!("RICHEDIT50W"), w!("MousetrokeTable")].into_iter().filter_map(|class| FindWindowExW(Some(hwnd), None, class, None).ok()).find(|h| shows(*h) && *h != button(MORE));
        let spot = || (window_rect(hwnd).x, window_rect(hwnd).y);
        let written = |value: &str| {
            let mut buf = [0u16; 50];
            let n = SendMessageW(button(MORE), WM_GETTEXT, Some(WPARAM(buf.len())), Some(LPARAM(buf.as_mut_ptr() as isize))).0 as usize;
            String::from_utf16_lossy(&buf[..n]) == value
        };
        // 说明每多一行，截图就低一些
        let note_h = || window_rect(button(SHOT)).y - window_rect(hwnd).y;
        // 等待时拖动，结果到了不移回去
        wait(&|| shows(button(CANCEL)));
        assert!(!shows(button(PREV)));
        drag(hwnd, 240, 120);
        shot(hwnd, "1-waiting");
        wait(&|| shows(button(AGAIN)));
        assert_eq!((text(), spot()), (long.clone(), (240, 120)));
        assert!(!shows(button(PREV)), "只有一条时没有翻页");
        shot(hwnd, "2-first");
        // 重新生成：正文清空，面板不变；翻看旧的不影响请求
        let typed: Vec<u16> = "只看金额".encode_utf16().chain([0]).collect();
        SendMessageW(button(MORE), WM_SETTEXT, None, Some(LPARAM(typed.as_ptr() as isize)));
        let size = window_rect(hwnd);
        press(AGAIN);
        assert_eq!((window_rect(hwnd), body(), shows(button(COPY)), shows(button(PREV))), (size, None, false, true));
        shot(hwnd, "3-again");
        press(PREV);
        assert!(body().is_some() && shows(button(COPY)) && shows(button(CANCEL)));
        assert_eq!((text(), spot()), (long.clone(), (240, 120)));
        shot(hwnd, "4-look-back");
        press(NEXT);
        assert!(body().is_none());
        press(PREV);
        wait(&|| shows(button(AGAIN)));
        assert_eq!((text(), spot()), (short.clone(), (240, 120)), "自动显示最新的");
        shot(hwnd, "5-second");
        // 没写完的那条，生成中翻回来看时说明也在
        let cut_h = note_h();
        press(AGAIN);
        press(PREV);
        assert!(text() == short && note_h() > cut_h);
        shot(hwnd, "5-look-back-cut");
        press(NEXT);
        // 拖动中途到的结果，松手后才显示
        SendMessageW(hwnd, WM_ENTERSIZEMOVE, None, None);
        std::thread::sleep(Duration::from_millis(4000));
        assert!(body().is_none() && shows(button(CANCEL)));
        let _ = SetWindowPos(hwnd, None, 200, 100, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        SendMessageW(hwnd, WM_EXITSIZEMOVE, None, None);
        assert_eq!((text(), spot()), (table.clone(), (200, 100)));
        // 来回翻看，键盘也能按；选中的是正在显示的
        for (id, expect) in [(PREV, &short), (PREV, &long), (PREV, &long), (NEXT, &short), (NEXT, &table), (NEXT, &table), (PREV, &short), (PREV, &long)] {
            let _ = PostMessageW(Some(button(id)), WM_KEYDOWN, WPARAM(0x0D), LPARAM(0));
            std::thread::sleep(Duration::from_millis(60));
            assert_eq!((&text(), spot()), (expect, (200, 100)));
            assert!(written("只看金额"));
            if *expect != short {
                let rich = body().unwrap();
                SendMessageW(rich, EM_EXSETSEL, None, Some(LPARAM(&CHARRANGE { cpMin: 0, cpMax: -1 } as *const _ as isize)));
                assert!(rich::selected(rich).contains(if *expect == long { "第 30 项" } else { "键盘\t2" }));
            }
        }
        // 取消、失败都回到第二条，“没有写完”的说明还在
        press(NEXT);
        assert_eq!((text(), note_h()), (short.clone(), cut_h));
        while requests.try_recv().is_ok() {}
        press(AGAIN);
        requests.recv_timeout(Duration::from_secs(5)).unwrap();
        press(CANCEL);
        assert_eq!((text(), spot(), body().is_some()), (short.clone(), (200, 100), true));
        assert!(note_h() > cut_h);
        shot(hwnd, "6-cancelled");
        press(AGAIN);
        wait(&|| shows(button(AGAIN)));
        assert_eq!((text(), spot(), body().is_some()), (short.clone(), (200, 100), true));
        assert!(note_h() > cut_h);
        shot(hwnd, "7-failed");
        press(AGAIN);
        wait(&|| shows(button(AGAIN)));
        assert_eq!(text(), tabs);
        shot(hwnd, "8-fourth");
        // 每条都放大看；正文和面板一样宽，滚动条贴着右边缘
        let pad = window_rect(button(SHOT)).x - 200;
        for (name, scrolls) in [("tabs", true), ("table", false), ("short", false), ("long", true)] {
            let small = window_rect(hwnd);
            press(SHOT);
            let (panel, picture, body) = (window_rect(hwnd), window_rect(button(SHOT)), window_rect(body().unwrap()));
            assert_eq!(panel.right() - body.right(), if scrolls { 0 } else { pad }, "{name}");
            assert!(picture.right() + pad == panel.right() && body.h > 0 && picture.w > small.w, "{name}：{picture:?}");
            shot(hwnd, &format!("9-{name}-big"));
            press(SHOT);
            assert_eq!(window_rect(hwnd), small, "{name}");
            shot(hwnd, &format!("9-{name}-small"));
            press(PREV);
        }
        // 放大后滚动过，缩小后最上面仍是刚才看到的那段
        let rich = body().unwrap();
        let line = |at: i32| SendMessageW(rich, EM_EXLINEFROMCHAR, None, Some(LPARAM(at as isize))).0;
        let top = || SendMessageW(rich, EM_LINEINDEX, Some(WPARAM(SendMessageW(rich, EM_GETFIRSTVISIBLELINE, None, None).0 as usize)), None).0 as i32;
        press(SHOT);
        SendMessageW(rich, EM_LINESCROLL, None, Some(LPARAM(21)));
        let seen = top();
        press(SHOT);
        assert!(seen > 0 && line(seen) == line(top()), "{seen} {}", top());
        shot(hwnd, "9-scrolled-small");
        // 放在右下角：放大时挪到刚好放得下，缩小后回到放的位置
        let work = monitor_of(hwnd).1;
        let small = window_rect(hwnd);
        drag(hwnd, work.right() - small.w, work.bottom() - small.h);
        press(SHOT);
        let big = window_rect(hwnd);
        assert_eq!((big.right(), big.bottom()), (work.right(), work.bottom()));
        press(SHOT);
        assert_eq!(spot(), (work.right() - small.w, work.bottom() - small.h));
        close(hwnd);
    }
}

/// 在隐藏桌面上看表格里连续的长文字（逐字换行，全部看得见）、滚轮的小增量，和打开着的面板被下一次截图关掉。
/// `MOUSETROKE_SHOTS=<目录> cargo test -p mousetroke-win live_table -- --ignored --nocapture`
#[test]
#[ignore = "会打开窗口（在隐藏桌面上），要指定截图目录"]
fn live_table() {
    use windows::Win32::System::StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS};
    assert!(std::env::var("APPDATA").unwrap().contains("mousetroke-test"), "APPDATA 要指到临时目录，不能碰真实设置");
    let desktop = unsafe { CreateDesktopW(&windows::core::HSTRING::from(format!("mousetroke-table-test-{}", std::process::id())), None, None, DESKTOP_CONTROL_FLAGS(0), 0x1000_0000, None) }.unwrap().0 as usize;
    use_desktop(desktop);
    let source = format!("编号\t说明\n1\thttps://example.com/orders/2026/12/30/{}\n2\t这一格是比较长的中文说明，放不下时要正常换行，看得到全部内容\n3\tan English sentence that wraps at spaces as usual\n{}", "abcdef0123456789".repeat(4), (4..40).map(|i| format!("{i}\t第 {i} 行")).collect::<Vec<_>>().join("\n"));
    let (url, _requests) = crate::llm::tests::serve(vec![crate::llm::tests::answer(&source)]);
    llm::save(&llm::tests::store(url, "sk-live-table-test")).unwrap();
    std::thread::spawn(move || {
        use_desktop(desktop);
        let ask = mousetroke_core::presets::native::Ask { prompt: "x".into(), name: t(keys::PRESET_CHOICE_LLM_TABLE).into(), language: mousetroke_core::i18n::Lang::ZhCn };
        show(Job::Ask(ask), Rect::new(300, 200, 460, 60), Input::Image(sample(&["键盘 2 个 ¥398"]))).unwrap();
    });
    let hwnd = loop {
        let h = CURRENT.load(Ordering::SeqCst);
        if h != 0 {
            break HWND(h as *mut _);
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    unsafe {
        let grid = FindWindowExW(Some(hwnd), None, w!("MousetrokeTable"), None).unwrap();
        let limit = Instant::now() + Duration::from_secs(5);
        while !shows(grid) && Instant::now() < limit {
            std::thread::sleep(Duration::from_millis(5));
        }
        shot(hwnd, "table-long-cell");
        let edit = FindWindowExW(Some(hwnd), None, w!("EDIT"), None).unwrap();
        let mut buf = vec![0u16; 8192];
        let n = SendMessageW(edit, WM_GETTEXT, Some(WPARAM(buf.len())), Some(LPARAM(buf.as_mut_ptr() as isize))).0 as usize;
        assert_eq!(String::from_utf16_lossy(&buf[..n]).replace("\r\n", "\n"), source, "复制的仍是完整内容");
        let turn = |delta: i16| {
            SendMessageW(grid, WM_MOUSEWHEEL, Some(WPARAM((delta as u16 as usize) << 16)), None);
            table::info(grid, SB_VERT).nPos
        };
        let notch = turn(-120);
        assert!(notch > 0 && turn(120) == 0);
        assert_eq!((turn(-30), turn(-30), turn(-30), turn(-30)).3, notch, "四次小增量和一格一样");
        shot(hwnd, "table-scrolled");
        // 截图前调用的：返回时面板已经不在屏幕上
        let started = Instant::now();
        super::close_current();
        assert!(!IsWindowVisible(hwnd).as_bool());
        println!("关掉上一个面板 {} ms", started.elapsed().as_millis());
        super::close_current();
    }
}
