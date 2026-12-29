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

/// 白底黑字的测试图。
fn sample(lines: &[&str]) -> Image {
    let (w, h) = (460u32, 30 * lines.len() as u32 + 20);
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

/// 在隐藏桌面上打开真的面板，走一遍三种识别方式并截图，不影响正在用的桌面。
/// `MOUSETROKE_SHOTS=<目录> cargo test -p mousetroke-win live_panel -- --ignored --nocapture`
#[test]
#[ignore = "需要本机的识别引擎，会打开窗口（在隐藏桌面上）"]
fn live_panel() {
    use windows::Win32::System::StationsAndDesktops::{CreateDesktopW, SetThreadDesktop, DESKTOP_CONTROL_FLAGS, HDESK};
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
        let options = Options { engine, translate_url: "about:blank".into(), search_url: "about:blank".into(), language: mousetroke_core::i18n::Lang::EnUs };
        let ui = std::thread::spawn(move || {
            unsafe { SetThreadDesktop(HDESK(desktop as *mut _)) }.unwrap();
            show(options, Rect::new(300, 200, 460, 60), Input::Image(sample(&["订单金额 ¥12,800.00", "Mousetroke 圈一下就处理"]))).unwrap();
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
            // Esc 关闭
            let _ = PostMessageW(Some(hwnd), WM_KEYDOWN, WPARAM(VK_ESCAPE.0 as usize), LPARAM(0));
        }
        ui.join().unwrap();
        assert_eq!(CURRENT.load(Ordering::SeqCst), 0);
    }
}
