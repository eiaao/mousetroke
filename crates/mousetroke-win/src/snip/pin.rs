//! 钉图：把截图钉在屏幕最上层，截图结束后照样留着。
//!
//! 拖动挪位置，滚轮缩放（以鼠标为中心），Ctrl+滚轮调透明度；双击或 Esc 关闭，Ctrl+C 复制；
//! 右键菜单：复制、另存为、识别文字、原始大小、关闭。每张钉图一个线程、一个窗口，互不影响。

use super::*;

struct Pin {
    image: sk::Pixmap,
    /// 不含标注的原图，识别文字用。
    original: sk::Pixmap,
    dib: Dib,
    zoom: f64,
    alpha: u8,
}

thread_local! {
    static PIN: RefCell<Option<Pin>> = const { RefCell::new(None) };
}

/// 把 `image`（BGRA，含标注）钉在屏幕上，左上角在 `at`（物理像素）；`original` 是不含标注的原图。
pub(super) fn pin(image: sk::Pixmap, original: sk::Pixmap, at: (i32, i32)) {
    let spawned = std::thread::Builder::new().name("snip-pin".into()).spawn(move || {
        if let Err(e) = unsafe { run(image, original, at) } {
            crate::log!("钉图失败：{e}");
        }
    });
    if let Err(e) = spawned {
        crate::log!("钉图失败：{e}");
    }
}

unsafe fn run(image: sk::Pixmap, original: sk::Pixmap, (x, y): (i32, i32)) -> Result<(), String> {
    let (w, h) = (image.width(), image.height());
    let mut dib = Dib::new(w, h).ok_or("Create pin buffer")?;
    for (d, s) in dib.px().iter_mut().zip(image.data().chunks_exact(4)) {
        *d = u32::from_le_bytes([s[0], s[1], s[2], s[3]]);
    }
    let instance = GetModuleHandleW(None).map_err(|e| e.to_string())?.into();
    let class = w!("MousetrokePin");
    // 已注册过（之前钉过图）时会失败，不影响
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance, lpszClassName: class, ..Default::default() });
    let hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED, class, w!("Mousetroke"), WS_POPUP, x, y, w as i32, h as i32, None, None, Some(instance), None)
        .map_err(|e| format!("Create pin window: {e}"))?;
    PIN.with(|p| *p.borrow_mut() = Some(Pin { image, original, dib, zoom: 1.0, alpha: 255 }));
    let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
    let _ = ShowWindow(hwnd, SW_SHOW);
    // 按手势范围直接钉时本程序不在前台，直接切换会被系统拦下，Esc、Ctrl+C 就用不了
    activate(hwnd);
    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    PIN.with(|p| p.borrow_mut().take());
    Ok(())
}

/// 钉图的原图（不借着状态弹对话框：对话框自己的消息循环还会给钉图窗口发消息）。
fn image() -> Option<sk::Pixmap> {
    PIN.with(|p| p.borrow().as_ref().map(|p| p.image.clone()))
}

/// 滚轮：缩放，鼠标所指的地方不动；按着 Ctrl 调透明度。
unsafe fn on_wheel(hwnd: HWND, up: bool, ctrl: bool, cursor: (i32, i32)) {
    let Some((w, h, old, zoom, alpha)) = PIN.with(|p| {
        let mut p = p.borrow_mut();
        let p = p.as_mut()?;
        let old = p.zoom;
        if ctrl {
            p.alpha = if up { p.alpha.saturating_add(25) } else { p.alpha.saturating_sub(25).max(40) };
        } else {
            p.zoom = if up { old * 1.1 } else { old / 1.1 }.clamp(0.1, 5.0);
        }
        Some((p.image.width() as f64, p.image.height() as f64, old, p.zoom, p.alpha))
    }) else {
        return;
    };
    if ctrl {
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha, LWA_ALPHA);
    } else {
        resize(hwnd, w * zoom, h * zoom, w * old, cursor);
    }
}

/// 改成 `nw`×`nh`，以 `cursor` 为中心（`ow` 是原来的宽）。
unsafe fn resize(hwnd: HWND, nw: f64, nh: f64, ow: f64, (cx, cy): (i32, i32)) {
    let mut r = RECT::default();
    let _ = GetWindowRect(hwnd, &mut r);
    let k = nw / ow;
    let (x, y) = (cx - ((cx - r.left) as f64 * k).round() as i32, cy - ((cy - r.top) as f64 * k).round() as i32);
    let _ = SetWindowPos(hwnd, None, x, y, nw.round().max(1.0) as i32, nh.round().max(1.0) as i32, SWP_NOZORDER | SWP_NOACTIVATE);
    let _ = InvalidateRect(Some(hwnd), None, false);
}

unsafe fn menu(hwnd: HWND, (x, y): (i32, i32)) {
    const COPY: usize = 1;
    const SAVE: usize = 2;
    const OCR: usize = 3;
    const ACTUAL: usize = 4;
    const CLOSE: usize = 5;
    let Ok(m) = CreatePopupMenu() else { return };
    for (id, label) in [(COPY, format!("{}\tCtrl+C", t(keys::PIN_COPY))), (SAVE, t(keys::PIN_SAVE).to_string()), (OCR, t(keys::PIN_OCR).to_string()), (ACTUAL, t(keys::PIN_ACTUAL_SIZE).to_string()), (CLOSE, format!("{}\tEsc", t(keys::PIN_CLOSE)))] {
        let wide: Vec<u16> = label.encode_utf16().chain([0]).collect();
        let _ = AppendMenuW(m, MF_STRING, id, PCWSTR(wide.as_ptr()));
    }
    let chosen = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, x, y, None, hwnd, None).0 as usize;
    let _ = DestroyMenu(m);
    match chosen {
        COPY => copy(),
        SAVE => {
            let (Some(image), Some(dir)) = (image(), pictures_dir().map(|p| format!("{p}\\Mousetroke"))) else { return };
            if let Some(path) = save_dialog(hwnd, &dir, &model::file_name(crate::preset_datetime::local_now())) {
                output(&image, Some(&path));
            }
        }
        OCR => {
            if let Some(original) = PIN.with(|p| p.borrow().as_ref().map(|p| p.original.clone())) {
                output_text(&original, OcrEngine::Auto);
            }
        }
        ACTUAL => {
            let Some((w, h, old)) = PIN.with(|p| p.borrow_mut().as_mut().map(|p| (p.image.width() as f64, p.image.height() as f64, std::mem::replace(&mut p.zoom, 1.0)))) else { return };
            resize(hwnd, w, h, w * old, (x, y));
        }
        CLOSE => {
            let _ = DestroyWindow(hwnd);
        }
        _ => {}
    }
}

fn copy() {
    if let Some(image) = image() {
        output(&image, None);
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let screen = || (lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32);
    match msg {
        // 整个窗口都当标题栏：按住就能拖
        WM_NCHITTEST => LRESULT(HTCAPTION as isize),
        WM_SETCURSOR => {
            if let Ok(c) = LoadCursorW(None, IDC_SIZEALL) {
                SetCursor(Some(c));
            }
            LRESULT(1)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            PIN.with(|p| {
                if let Some(p) = p.borrow().as_ref() {
                    SetStretchBltMode(dc, HALFTONE);
                    let _ = StretchBlt(dc, 0, 0, rc.right, rc.bottom, Some(p.dib.dc), 0, 0, p.image.width() as i32, p.image.height() as i32, SRCCOPY);
                }
            });
            // 细边框，和屏幕上的内容区分开
            let brush = CreateSolidBrush(COLORREF(0xE5881E));
            FrameRect(dc, &rc, brush);
            let _ = DeleteObject(brush.into());
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_MOUSEWHEEL => {
            on_wheel(hwnd, (wp.0 >> 16) as i16 > 0, wp.0 & 0x8 != 0, screen());
            LRESULT(0)
        }
        WM_NCLBUTTONDBLCLK | WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_NCRBUTTONDOWN => LRESULT(0),
        WM_NCRBUTTONUP => {
            menu(hwnd, screen());
            LRESULT(0)
        }
        WM_KEYDOWN => {
            match wp.0 as u16 {
                0x1B => {
                    let _ = DestroyWindow(hwnd);
                }
                0x43 if session::key_down(VK_CONTROL.0) => copy(),
                _ => {}
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
