//! 自定义截图（Windows）：触发时冻结整个虚拟屏，在一个全屏置顶窗口里框选区域或点选窗口、
//! 标注、取色，最后复制到剪贴板或保存为 PNG。
//!
//! 在独立线程里跑自己的消息循环，不占用引擎线程；同一时间只有一个截图会话。
//! 选区、工具条布局和标注模型在 [`mousetroke_core::snip`]，本目录按职责分文件：
//! `session` 状态与输入，`render` 屏幕浮层，`draw` 标注与工具条图层，`text` 文字工具，
//! `capture` 抓屏，`output` 剪贴板与保存。
//!
//! 绘制：屏幕后台缓冲（DIB）只重画变化的矩形——底图（选区外压暗）先铺，再把所有浮层
//! （边框、手柄、尺寸、工具条、面板、提示、放大镜）整个画上去；浮层的新旧位置都算进重画范围。

mod capture;
mod draw;
mod output;
mod render;
mod session;
mod shape;
mod text;

use capture::*;
use draw::BarState;
use output::*;
use render::*;
use session::*;
use text::*;

use crate::labs::window::Dib;
use mousetroke_core::i18n::{keys, t, tf};
use mousetroke_core::presets::native::SnipSelection;
use mousetroke_core::snip::{self as model, Button, Handle, Mark, Marks, Nudge, Rect, Shape, Size, Tool, COLORS};
use resvg::tiny_skia as sk;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, ReleaseCapture, SetCapture, SetFocus, VK_CONTROL, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::*;

static ACTIVE: AtomicBool = AtomicBool::new(false);
/// 上次成功截图（复制或保存）的区域，按 R 恢复。
static LAST: Mutex<Option<Rect>> = Mutex::new(None);

/// 手势范围当选区时的最小边长（物理像素），更小的按自己框选处理。
const MIN_STROKE_SELECTION: i32 = 10;

/// 开始一次截图；已有截图会话时忽略。`stroke`：触发手势轨迹的外框。
pub(crate) fn start(folder: Option<String>, selection: SnipSelection, stroke: Option<Rect>) -> Result<(), String> {
    if ACTIVE.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    std::thread::Builder::new()
        .name("snip".into())
        .spawn(move || {
            let result = unsafe { run(folder, selection, stroke) };
            if let Err(e) = result {
                crate::log!("自定义截图失败：{e}");
                mousetroke_engine::push_toast(tf(keys::SNIP_FAILED, &[("error", &e)]), 2400);
            }
            ACTIVE.store(false, Ordering::SeqCst);
        })
        .map(|_| ())
        .map_err(|e| {
            ACTIVE.store(false, Ordering::SeqCst);
            format!("Start screenshot thread: {e}")
        })
}

unsafe fn run(folder: Option<String>, selection: SnipSelection, stroke: Option<Rect>) -> Result<(), String> {
    let vr = Rect::new(
        GetSystemMetrics(SM_XVIRTUALSCREEN),
        GetSystemMetrics(SM_YVIRTUALSCREEN),
        GetSystemMetrics(SM_CXVIRTUALSCREEN),
        GetSystemMetrics(SM_CYVIRTUALSCREEN),
    );
    if vr.is_empty() {
        return Err("Virtual screen is empty".into());
    }
    let started = std::time::Instant::now();
    let monitors = monitors();
    let windows = visible_windows();
    let shot = capture(vr)?;
    let initial = match selection {
        SnipSelection::Manual => None,
        _ => {
            let r = stroke.and_then(|r| r.intersect(&vr)).filter(|r| r.w >= MIN_STROKE_SELECTION && r.h >= MIN_STROKE_SELECTION);
            if r.is_none() {
                crate::log!("自定义截图：手势范围太小（{stroke:?}），改为自己框选");
            }
            r
        }
    };
    if let (SnipSelection::GestureCopy, Some(sel)) = (selection, initial) {
        // 直接复制：不显示截图界面，剪贴板仍要一个窗口做所有者
        let hwnd = create_window(vr)?;
        let image = draw::crop(&shot, vr.w, Rect::new(sel.x - vr.x, sel.y - vr.y, sel.w, sel.h));
        if let Some(image) = image {
            output(&image, Some(hwnd), None);
            if let Ok(mut last) = LAST.lock() {
                *last = Some(sel);
            }
        }
        let _ = DestroyWindow(hwnd);
        crate::log!("自定义截图：按手势范围直接复制 {}×{}", sel.w, sel.h);
        return Ok(());
    }
    let back = Dib::new(vr.w as u32, vr.h as u32).ok_or("Create screen buffer")?;
    let hwnd = create_window(vr)?;
    crate::log!("自定义截图：{}×{}，{} 个显示器，{} 个窗口，抓屏 {} ms", vr.w, vr.h, monitors.len(), windows.len(), started.elapsed().as_millis());
    let mut cursor = POINT::default();
    let _ = GetCursorPos(&mut cursor);
    let session = Session {
        hwnd,
        vr,
        monitors,
        windows,
        shot,
        back,
        sel: initial,
        hover: None,
        mode: if initial.is_some() { Mode::Selected } else { Mode::Idle },
        tool: None,
        color: COLORS[0],
        size: Size::Medium,
        marks: Marks::default(),
        base: None,
        committed: None,
        work: None,
        shown: Vec::new(),
        drawing: None,
        drawn: Rect::default(),
        cursor: (cursor.x, cursor.y),
        magnifier: false,
        hex: true,
        bar_hover: None,
        surrogate: None,
        caret: model::Caret::default(),
        editing: None,
        selected: None,
        overlays: Vec::new(),
        folder,
        finish: None,
        fonts: Vec::new(),
    };
    SESSION.with(|s| *s.borrow_mut() = Some(session));
    with(|s| {
        if s.sel.is_none() {
            s.hover = s.pick(s.cursor);
        }
        s.refresh(Some(s.vr));
    });
    let _ = ShowWindow(hwnd, SW_SHOW);
    activate(hwnd);
    if GetForegroundWindow() != hwnd {
        crate::log!("自定义截图：没能切到前台，键盘操作可能无效");
    }

    let mut msg = MSG::default();
    loop {
        if !GetMessageW(&mut msg, None, 0, 0).as_bool() {
            break;
        }
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
        match with(|s| s.finish).flatten() {
            None => continue,
            Some(Finish::SaveAs) => {
                // 对话框在借用之外弹出：它自己的消息循环还会给本窗口发消息
                let _ = ShowWindow(hwnd, SW_HIDE);
                let (image, dir) = with(|s| (s.image(), s.save_dir())).unwrap_or((None, None));
                let path = dir.as_deref().and_then(|d| save_dialog(hwnd, d));
                match (image, path) {
                    (Some(image), Some(path)) => {
                        output(&image, None, Some(&path));
                        with(|s| s.remember());
                        break;
                    }
                    _ => {
                        with(|s| s.finish = None);
                        let _ = ShowWindow(hwnd, SW_SHOW);
                        activate(hwnd);
                    }
                }
            }
            Some(Finish::Cancel) => break,
            Some(done) => {
                let _ = ShowWindow(hwnd, SW_HIDE);
                let job = with(|s| (s.image(), s.save_dir())).unwrap_or((None, None));
                if let (Some(image), dir) = job {
                    if done == Finish::Copy {
                        output(&image, Some(hwnd), None);
                    } else if let Some(dir) = dir {
                        let name = model::file_name(crate::preset_datetime::local_now());
                        output(&image, None, Some(&std::path::Path::new(&dir).join(name)));
                    }
                    with(|s| s.remember());
                }
                break;
            }
        }
    }
    let _ = DestroyWindow(hwnd);
    if let Some(s) = SESSION.with(|s| s.borrow_mut().take()) {
        for (_, f) in s.fonts {
            let _ = DeleteObject(f.into());
        }
    }
    Ok(())
}

/// 切到前台并拿到键盘焦点。截图在后台线程里开窗，系统的前台锁会拦下直接切换
/// （不点一下鼠标，Esc 等按键都还发给原来的程序），所以先挂到当前前台线程的输入队列上再切。
unsafe fn activate(hwnd: HWND) {
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    let fg = GetForegroundWindow();
    let fg_thread = GetWindowThreadProcessId(fg, None);
    let me = GetCurrentThreadId();
    let attached = fg_thread != 0 && fg_thread != me && AttachThreadInput(me, fg_thread, true).as_bool();
    let _ = BringWindowToTop(hwnd);
    let _ = SetForegroundWindow(hwnd);
    let _ = SetFocus(Some(hwnd));
    if attached {
        let _ = AttachThreadInput(me, fg_thread, false);
    }
}

unsafe fn create_window(vr: Rect) -> Result<HWND, String> {
    let instance = GetModuleHandleW(None).map_err(|e| e.to_string())?.into();
    let class = w!("MousetrokeSnip");
    let wc = WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: instance, lpszClassName: class, ..Default::default() };
    RegisterClassW(&wc);
    let hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, class, w!("Mousetroke"), WS_POPUP, vr.x, vr.y, vr.w, vr.h, None, None, Some(instance), None)
        .map_err(|e| format!("Create screenshot window: {e}"))?;
    // 平时关掉输入法：中文输入法开着时 C、R、WASD 等单键会被拿去组字；输入文字时再打开
    ime_enable(hwnd, false);
    Ok(hwnd)
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let pt = |lp: LPARAM| (lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32);
    let abs = |s: &Session, lp: LPARAM| {
        let (x, y) = pt(lp);
        (x + s.vr.x, y + s.vr.y)
    };
    let handled = match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let r = ps.rcPaint;
            let _ = with(|s| BitBlt(dc, r.left, r.top, r.right - r.left, r.bottom - r.top, Some(s.back.dc), r.left, r.top, SRCCOPY));
            let _ = EndPaint(hwnd, &ps);
            Some(0)
        }
        WM_ERASEBKGND => Some(1),
        WM_MOUSEMOVE => with(|s| s.on_move(abs(s, lp))).map(|_| 0),
        WM_LBUTTONDOWN => {
            SetCapture(hwnd);
            with(|s| s.on_down(abs(s, lp))).map(|_| 0)
        }
        WM_LBUTTONUP => {
            let r = with(|s| s.on_up(abs(s, lp))).map(|_| 0);
            let _ = ReleaseCapture();
            r
        }
        WM_LBUTTONDBLCLK => with(|s| {
            let p = abs(s, lp);
            if s.mode == Mode::Selected && s.tool.is_none() && s.selected.is_none() && s.sel.is_some_and(|r| r.contains(p)) {
                s.finish = Some(Finish::Copy);
            } else {
                s.on_down(p);
            }
        })
        .map(|_| 0),
        WM_RBUTTONUP => with(|s| s.on_right()).map(|_| 0),
        WM_RBUTTONDOWN => Some(0),
        WM_MOUSEWHEEL => with(|s| s.on_wheel((wp.0 >> 16) as i16 > 0)).map(|_| 0),
        WM_KEYDOWN => with(|s| s.on_key(wp.0 as u16, lp.0 & (1 << 30) != 0)).map(|_| 0),
        WM_CHAR => with(|s| s.on_char(wp.0 as u16)).map(|_| 0),
        // Alt：切换放大镜（吞掉，不弹系统菜单）
        WM_SYSKEYDOWN if wp.0 == 0x12 => with(|s| {
            if lp.0 & (1 << 30) == 0 {
                s.magnifier = !s.magnifier;
                s.refresh(None);
            }
        })
        .map(|_| 0),
        WM_SYSKEYUP | WM_SYSCHAR if wp.0 == 0x12 => Some(0),
        WM_SETCURSOR => with(|s| {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let id = s.cursor_for((p.x, p.y));
            if let Ok(c) = LoadCursorW(None, id) {
                SetCursor(Some(c));
            }
        })
        .map(|_| 1),
        WM_ACTIVATE if (wp.0 & 0xFFFF) as u32 == WA_INACTIVE => with(|s| {
            // 切到别的程序就退出（另存为对话框弹出时窗口已隐藏，不算）
            if s.finish.is_none() && IsWindowVisible(hwnd).as_bool() {
                s.finish = Some(Finish::Cancel);
            }
        })
        .map(|_| 0),
        WM_DISPLAYCHANGE => with(|s| s.finish = Some(Finish::Cancel)).map(|_| 0),
        _ => None,
    };
    match handled {
        Some(v) => LRESULT(v),
        None => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
