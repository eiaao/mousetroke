//! 钉图：把截图钉在屏幕最上层，截图结束后照样留着。
//!
//! 拖中间挪位置，拖边缘、四角或滚轮缩放，Ctrl+滚轮调透明度；双击或 Esc 关闭，Ctrl+C 复制。
//! 按住 Shift 拖边缘、四角，或右键菜单“调整显示范围”后再拖，只收缩露出的范围，原图还在。
//! 位置和大小的计算在 [`model::PinView`]。每张钉图一个线程、一个窗口，互不影响。

use super::*;

struct Pin {
    image: sk::Pixmap,
    /// 不含标注的原图，识别文字用。
    original: sk::Pixmap,
    dib: Dib,
    view: PinView,
    alpha: u8,
    /// 正在调整显示范围：显示手柄，拖边缘是收缩。
    adjusting: bool,
    drag: Option<Drag>,
}

/// 正在拖边缘或四角。
#[derive(Clone, Copy)]
struct Drag {
    handle: Handle,
    /// 收缩显示范围，否则是缩放。
    crop: bool,
    start: (i32, i32),
    /// 按下时的样子和窗口位置。
    from: (PinView, Rect),
    moved: bool,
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

unsafe fn run(image: sk::Pixmap, original: sk::Pixmap, at: (i32, i32)) -> Result<(), String> {
    let hwnd = create(image, original, at)?;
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

unsafe fn create(image: sk::Pixmap, original: sk::Pixmap, (x, y): (i32, i32)) -> Result<HWND, String> {
    let (w, h) = (image.width(), image.height());
    let mut dib = Dib::new(w, h).ok_or("Create pin buffer")?;
    for (d, s) in dib.px().iter_mut().zip(image.data().chunks_exact(4)) {
        *d = u32::from_le_bytes([s[0], s[1], s[2], s[3]]);
    }
    let instance = GetModuleHandleW(None).map_err(|e| e.to_string())?.into();
    let class = w!("MousetrokePin");
    // 已注册过（之前钉过图）时会失败，不影响
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance, lpszClassName: class, ..Default::default() });
    let win = Rect::new(x, y, w as i32, h as i32);
    let hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED, class, w!("Mousetroke"), WS_POPUP, win.x, win.y, win.w, win.h, None, None, Some(instance), None)
        .map_err(|e| format!("Create pin window: {e}"))?;
    let view = PinView::new(win.w, win.h);
    PIN.with(|p| *p.borrow_mut() = Some(Pin { image, original, dib, view, alpha: 255, adjusting: false, drag: None }));
    apply(hwnd, (view, win));
    Ok(hwnd)
}

/// 取状态。只在闭包里借用：弹对话框、改窗口时系统会给钉图窗口发消息，那时不能还借着。
fn with<R>(f: impl FnOnce(&mut Pin) -> R) -> Option<R> {
    PIN.with(|p| p.borrow_mut().as_mut().map(f))
}

/// 露出的部分，原始清晰度；`original` 取不含标注的。
fn visible(original: bool) -> Option<sk::Pixmap> {
    with(|p| {
        let v = p.view.view;
        let area = sk::IntRect::from_xywh(v.x, v.y, v.w as u32, v.h as u32)?;
        if original { &p.original } else { &p.image }.as_ref().clone_rect(area)
    })
    .flatten()
}

unsafe fn window_rect(hwnd: HWND) -> Rect {
    let mut r = RECT::default();
    let _ = GetWindowRect(hwnd, &mut r);
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

unsafe fn scale(hwnd: HWND) -> f64 {
    (GetDpiForWindow(hwnd) as f64 / 96.0).max(1.0)
}

/// 换成 `view` 的样子，窗口放到 `win`。
unsafe fn apply(hwnd: HWND, (view, win): (PinView, Rect)) {
    with(|p| p.view = view);
    draw(hwnd, win);
}

/// 画好整个窗口，连同位置、大小一次交给系统：拖左边、上边时不会先挪窗口再重画，画面不闪。
unsafe fn draw(hwnd: HWND, win: Rect) {
    let scale = scale(hwnd);
    let Some((frame, alpha)) = with(|p| compose(p, (win.w, win.h), scale).map(|f| (f, p.alpha))).flatten() else {
        return crate::log!("钉图：创建 {}×{} 的画面失败", win.w, win.h);
    };
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: alpha, ..Default::default() };
    let (at, size, origin) = (POINT { x: win.x, y: win.y }, SIZE { cx: win.w, cy: win.h }, POINT::default());
    if let Err(e) = UpdateLayeredWindow(hwnd, None, Some(&at), Some(&size), Some(frame.dc), Some(&origin), COLORREF(0), Some(&blend), ULW_ALPHA) {
        crate::log!("钉图：更新画面失败：{e}");
    }
}

unsafe fn compose(p: &Pin, (w, h): (i32, i32), scale: f64) -> Option<Dib> {
    let frame = Dib::new(w as u32, h as u32)?;
    let dc = frame.dc;
    // 总是按整张图缩放，只画露出的部分：收缩时里面的内容一个像素都不变
    let (shown, (fw, fh)) = (p.view.shown(), p.view.full_size());
    SetStretchBltMode(dc, HALFTONE);
    let _ = StretchBlt(dc, -shown.x, -shown.y, fw, fh, Some(p.dib.dc), 0, 0, p.view.image.0, p.view.image.1, SRCCOPY);
    let rc = |r: Rect| RECT { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() };
    let bounds = Rect::new(0, 0, w, h);
    let accent = CreateSolidBrush(COLORREF(0xE5881E));
    // 细边框，和屏幕上的内容区分开
    FrameRect(dc, &rc(bounds), accent);
    if p.adjusting {
        let (gx, gy) = (model::pin_grip(w, scale), model::pin_grip(h, scale));
        for (Handle(x, y), at) in Handle::around(&bounds) {
            if (x == 0 || gx > 0) && (y == 0 || gy > 0) {
                // 窗口外面画不了，手柄放在边框内侧
                let r = rc(Rect::around(at, (3.0 * scale) as i32).clamp_into(&bounds));
                FillRect(dc, &r, HBRUSH(GetStockObject(WHITE_BRUSH).0));
                FrameRect(dc, &r, accent);
            }
        }
    }
    let _ = DeleteObject(accent.into());
    let _ = GdiFlush();
    Some(frame)
}

/// 滚轮：缩放，鼠标所指的地方不动；按着 Ctrl 调透明度。正在拖边缘时不响应。
unsafe fn on_wheel(hwnd: HWND, up: bool, ctrl: bool, cursor: (i32, i32)) {
    let Some(view) = with(|p| {
        if ctrl {
            p.alpha = if up { p.alpha.saturating_add(25) } else { p.alpha.saturating_sub(25).max(40) };
        }
        p.drag.is_none().then_some(p.view)
    })
    .flatten() else {
        return;
    };
    let win = window_rect(hwnd);
    if ctrl {
        draw(hwnd, win);
    } else {
        apply(hwnd, view.zoom_at(&win, if up { view.zoom * 1.1 } else { view.zoom / 1.1 }, cursor));
    }
}

/// 鼠标（屏幕坐标）在钉图的哪个部位。
unsafe fn handle_at(hwnd: HWND, (x, y): (i32, i32)) -> Handle {
    let win = window_rect(hwnd);
    model::pin_handle((win.w, win.h), (x - win.x, y - win.y), scale(hwnd))
}

unsafe fn on_down(hwnd: HWND, start: (i32, i32), shift: bool) {
    let (handle, win) = (handle_at(hwnd, start), window_rect(hwnd));
    SetCapture(hwnd);
    with(|p| p.drag = Some(Drag { handle, crop: shift || p.adjusting, start, from: (p.view, win), moved: false }));
}

unsafe fn on_move(hwnd: HWND, now: (i32, i32)) {
    let scale = scale(hwnd);
    let Some(d) = with(|p| {
        let d = p.drag.as_mut()?;
        // 点一下时手抖不算拖动
        d.moved |= (now.0 - d.start.0).abs().max((now.1 - d.start.1).abs()) as f64 >= 3.0 * scale;
        d.moved.then_some(*d)
    })
    .flatten() else {
        return;
    };
    let ((view, win), delta) = (d.from, (now.0 - d.start.0, now.1 - d.start.1));
    apply(hwnd, if d.crop { view.crop(&win, d.handle, delta, scale) } else { view.scale(&win, d.handle, delta) });
}

/// 开始或结束调整显示范围。
unsafe fn adjust(hwnd: HWND, on: bool) {
    if with(|p| std::mem::replace(&mut p.adjusting, on) != on) == Some(true) {
        draw(hwnd, window_rect(hwnd));
    }
}

/// Esc 一层层退：放弃这次拖动，结束调整显示范围，最后关闭。
unsafe fn on_escape(hwnd: HWND) {
    if let Some(d) = with(|p| p.drag.take()).flatten() {
        let _ = ReleaseCapture();
        apply(hwnd, d.from);
    } else if with(|p| p.adjusting) == Some(true) {
        adjust(hwnd, false);
    } else {
        let _ = DestroyWindow(hwnd);
    }
}

unsafe fn menu(hwnd: HWND, (x, y): (i32, i32)) {
    const COPY: usize = 1;
    const SAVE: usize = 2;
    const OCR: usize = 3;
    const ACTUAL: usize = 4;
    const ADJUST: usize = 5;
    const SHOW_FULL: usize = 6;
    const CLOSE: usize = 7;
    let Some((view, adjusting)) = with(|p| (p.view, p.adjusting)) else { return };
    let Ok(m) = CreatePopupMenu() else { return };
    let items = [
        (COPY, format!("{}\tCtrl+C", t(keys::PIN_COPY))),
        (SAVE, t(keys::PIN_SAVE).to_string()),
        (OCR, t(keys::PIN_OCR).to_string()),
        (ACTUAL, t(keys::PIN_ACTUAL_SIZE).to_string()),
        (ADJUST, t(keys::PIN_ADJUST).to_string()),
        (SHOW_FULL, t(keys::PIN_SHOW_FULL).to_string()),
        (CLOSE, format!("{}\tEsc", t(keys::PIN_CLOSE))),
    ];
    for (id, label) in items.into_iter().filter(|(id, _)| *id != SHOW_FULL || view.cropped()) {
        let wide: Vec<u16> = label.encode_utf16().chain([0]).collect();
        let _ = AppendMenuW(m, if id == ADJUST && adjusting { MF_CHECKED } else { MF_STRING }, id, PCWSTR(wide.as_ptr()));
    }
    let chosen = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, x, y, None, hwnd, None).0 as usize;
    let _ = DestroyMenu(m);
    match chosen {
        COPY => copy(),
        SAVE => {
            let (Some(image), Some(dir)) = (visible(false), pictures_dir().map(|p| format!("{p}\\Mousetroke"))) else { return };
            if let Some(path) = save_dialog(hwnd, &dir, &model::file_name(crate::preset_datetime::local_now())) {
                output(&image, Some(&path));
            }
        }
        OCR => {
            if let Some(original) = visible(true) {
                output_text(original, Job::Read { engine: OcrEngine::Auto, panel: None }, Rect::default());
            }
        }
        ACTUAL => apply(hwnd, view.zoom_at(&window_rect(hwnd), 1.0, (x, y))),
        ADJUST => {
            // 点图外面靠失去焦点得知，先确保有焦点
            activate(hwnd);
            adjust(hwnd, !adjusting);
        }
        SHOW_FULL => apply(hwnd, view.uncrop(&window_rect(hwnd))),
        CLOSE => {
            let _ = DestroyWindow(hwnd);
        }
        _ => {}
    }
}

fn copy() {
    if let Some(image) = visible(false) {
        output(&image, None);
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let screen = || (lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32);
    // 客户区消息的坐标换成屏幕坐标
    let client = || {
        let (win, (x, y)) = (window_rect(hwnd), screen());
        (win.x + x, win.y + y)
    };
    match msg {
        // 中间当标题栏，按住就能拖；边缘和四角自己处理
        WM_NCHITTEST => LRESULT(if handle_at(hwnd, screen()) == Handle::MOVE { HTCAPTION } else { HTCLIENT } as isize),
        WM_SETCURSOR => {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            if let Ok(c) = LoadCursorW(None, session::handle_cursor(handle_at(hwnd, (p.x, p.y)))) {
                SetCursor(Some(c));
            }
            LRESULT(1)
        }
        WM_LBUTTONDOWN => {
            on_down(hwnd, client(), wp.0 & 0x4 != 0);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            on_move(hwnd, client());
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            with(|p| p.drag = None);
            LRESULT(0)
        }
        // 点了图外面
        WM_KILLFOCUS => {
            adjust(hwnd, false);
            LRESULT(0)
        }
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
        WM_RBUTTONUP => {
            menu(hwnd, client());
            LRESULT(0)
        }
        WM_KEYDOWN => {
            match wp.0 as u16 {
                // 第 30 位：按住产生的重复。放弃拖动时按久一点，不能接着把图关掉
                0x1B if lp.0 & (1 << 30) == 0 => on_escape(hwnd),
                0x0D => adjust(hwnd, false),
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
