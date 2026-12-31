//! 自定义截图（Windows）：触发时冻结整个虚拟屏，在一个全屏置顶窗口里框选区域或点选窗口、
//! 标注、取色，最后复制到剪贴板或保存为 PNG。
//!
//! 在独立线程里跑自己的消息循环，不占用引擎线程；同一时间只有一个截图会话。
//! 选区、工具条布局和标注模型在 [`mousetroke_core::snip`]，本目录按职责分文件：
//! `session` 状态与鼠标键盘，`edit` 标注画布与编辑，`render` 屏幕浮层，`draw` 用 SVG 画标注和工具条，
//! `text` 文字排版与输入法，`capture` 抓屏，`output` 剪贴板、保存与识别文字，`pin` 钉图。

pub(crate) mod capture;
pub(crate) mod draw;
mod edit;
mod output;
mod pin;
mod render;
mod session;
mod text;

use capture::*;
use draw::BarState;
use edit::Canvas;
use output::*;
use render::*;
use session::*;
use text::*;

use crate::labs::window::Dib;
use mousetroke_core::i18n::{keys, t, tf};
use mousetroke_core::ocr::OcrEngine;
use mousetroke_core::presets::native::{Ask, ReadPanel, SnipSelection};
use mousetroke_core::snip::{self as model, Button, Caret, CaretMove, Grip, Handle, Mark, Marks, Nudge, PinView, Rect, Size, Tool, COLORS};
use resvg::tiny_skia as sk;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmFlush, DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, ReleaseCapture, SetCapture, SetFocus, VK_CONTROL, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::*;

static ACTIVE: AtomicBool = AtomicBool::new(false);
/// 上次成功截图（复制或保存）的区域，按 R 恢复。
static LAST: Mutex<Option<Rect>> = Mutex::new(None);

/// 手势范围当选区时的最小边长（物理像素），更小的按自己框选处理。
const MIN_STROKE_SELECTION: i32 = 10;

/// 选好区域后怎么处理图里的内容。
pub(crate) enum Job {
    /// 识别文字，显示在小面板里；`panel` 为空则直接复制。
    Read { engine: OcrEngine, panel: Option<ReadPanel> },
    /// 按要求交给大模型，显示在小面板里或直接复制。
    Ask { ask: Ask, panel: bool },
}

/// 开始一次截图；已有截图会话时忽略。`stroke`：触发手势轨迹的外框。
/// `job`：识别文字、交给大模型的动作，代替复制图片。
/// `pin`：选好区域（或按手势范围）就直接钉在屏幕上，不显示工具条。
pub(crate) fn start(folder: Option<String>, selection: SnipSelection, stroke: Option<Rect>, job: Option<Job>, pin: bool) -> Result<(), String> {
    if ACTIVE.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    std::thread::Builder::new()
        .name("snip".into())
        .spawn(move || {
            if let Err(e) = unsafe { run(folder, selection, stroke, job, pin) } {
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

fn remember(sel: Rect) {
    if let Ok(mut last) = LAST.lock() {
        *last = Some(sel);
    }
}

unsafe fn run(folder: Option<String>, selection: SnipSelection, stroke: Option<Rect>, job: Option<Job>, pin: bool) -> Result<(), String> {
    let vr = Rect::new(GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
    if vr.is_empty() {
        return Err("Virtual screen is empty".into());
    }
    // 识别文字、交给大模型时，上一次的结果面板不能截进来；普通截图和钉图不关，可能就是想截它
    if job.is_some() {
        crate::read::close_panel();
    }
    let started = std::time::Instant::now();
    let (monitors, windows, shot) = (monitors(), visible_windows(), capture(vr)?);
    let manual = matches!(selection, SnipSelection::Manual | SnipSelection::ManualCopy);
    let initial = stroke.filter(|_| !manual).and_then(|r| r.intersect(&vr)).filter(|r| r.w >= MIN_STROKE_SELECTION && r.h >= MIN_STROKE_SELECTION);
    if !manual && initial.is_none() {
        crate::log!("自定义截图：手势范围太小（{stroke:?}），改为自己框选");
    }
    if let (SnipSelection::GestureCopy, Some(sel)) = (selection, initial) {
        if let Some(image) = draw::crop(&shot, vr.w, Rect::new(sel.x - vr.x, sel.y - vr.y, sel.w, sel.h)) {
            crate::log!("自定义截图：按手势范围直接{} {}×{}", if pin { "钉住" } else if job.is_some() { "识别" } else { "复制" }, sel.w, sel.h);
            match job {
                _ if pin => pin::pin(image.clone(), image, (sel.x, sel.y)),
                Some(job) => output_text(image, job, sel),
                None => output(&image, None),
            }
            remember(sel);
        }
        return Ok(());
    }
    let hwnd = create_window(vr)?;
    let back = Dib::new(vr.w as u32, vr.h as u32).ok_or("Create screen buffer")?;
    crate::log!("自定义截图：{}×{}，{} 个显示器，{} 个窗口，抓屏 {} ms", vr.w, vr.h, monitors.len(), windows.len(), started.elapsed().as_millis());
    let instant = match &job {
        _ if pin => Some(Finish::Pin),
        Some(Job::Ask { .. }) => Some(Finish::Ocr),
        _ => (selection == SnipSelection::ManualCopy).then_some(Finish::Copy),
    };
    SESSION.with(|s| *s.borrow_mut() = Some(Session::new(hwnd, vr, monitors, windows, shot, back, initial, folder, job, instant)));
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
    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
        let Some(finish) = with(|s| s.finish).flatten() else { continue };
        if finish == Finish::Cancel {
            break;
        }
        // 另存为对话框在借用之外弹出：它自己的消息循环还会给本窗口发消息
        let _ = ShowWindow(hwnd, SW_HIDE);
        if finish == Finish::Pin {
            // 钉的是标注后的画面，放在选区原来的位置
            if let Some(((image, original), sel)) = with(|s| s.image().zip(s.original()).zip(s.sel)).flatten() {
                pin::pin(image, original, (sel.x, sel.y));
                remember(sel);
            }
            break;
        }
        if finish == Finish::Ocr {
            if let Some((image, sel)) = with(|s| s.to_read().zip(s.sel)).flatten() {
                // 工具条上的“识别文字”：自动选引擎，直接复制
                output_text(image, with(|s| s.job.take()).flatten().unwrap_or(Job::Read { engine: OcrEngine::Auto, panel: None }), sel);
                remember(sel);
            }
            break;
        }
        let (image, dir) = with(|s| (s.image(), s.save_dir())).unwrap_or_default();
        let name = model::file_name(crate::preset_datetime::local_now());
        let path = match finish {
            Finish::QuickSave => dir.map(|d| std::path::Path::new(&d).join(name)),
            Finish::SaveAs => dir.and_then(|d| save_dialog(hwnd, &d, &name)),
            _ => None,
        };
        if finish == Finish::SaveAs && path.is_none() {
            with(|s| s.finish = None);
            let _ = ShowWindow(hwnd, SW_SHOW);
            activate(hwnd);
            continue;
        }
        if let (Some(image), true) = (image, finish == Finish::Copy || path.is_some()) {
            output(&image, path.as_deref());
            with(|s| s.sel.map(remember));
        }
        break;
    }
    let _ = DestroyWindow(hwnd);
    SESSION.with(|s| s.borrow_mut().take());
    Ok(())
}

/// 切到前台并拿到键盘焦点。截图在后台线程里开窗，系统的前台锁会拦下直接切换
/// （不点一下鼠标，Esc 等按键都还发给原来的程序），所以先挂到当前前台线程的输入队列上再切。
pub(crate) unsafe fn activate(hwnd: HWND) {
    use windows::Win32::Foundation::{GetLastError, SetLastError, WIN32_ERROR};
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    let fg_thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
    let me = GetCurrentThreadId();
    let attached = fg_thread != 0 && fg_thread != me && AttachThreadInput(me, fg_thread, true).as_bool();
    let _ = BringWindowToTop(hwnd);
    SetLastError(WIN32_ERROR(0)); // 免得记下前面调用留下的错误码
    if !SetForegroundWindow(hwnd).as_bool() {
        let error = GetLastError().0;
        crate::log!("切到前台被拒绝：错误码 {error}，已挂接 {attached}，窗口类 {}", crate::targeting::class_name(hwnd));
    }
    // 别的程序的窗口由它自己决定焦点放在哪个控件
    if GetWindowThreadProcessId(hwnd, None) == me {
        let _ = SetFocus(Some(hwnd));
    }
    if attached {
        let _ = AttachThreadInput(me, fg_thread, false);
    }
}

unsafe fn create_window(vr: Rect) -> Result<HWND, String> {
    let instance = GetModuleHandleW(None).map_err(|e| e.to_string())?.into();
    let class = w!("MousetrokeSnip");
    RegisterClassW(&WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: instance, lpszClassName: class, ..Default::default() });
    let hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, class, w!("Mousetroke"), WS_POPUP, vr.x, vr.y, vr.w, vr.h, None, None, Some(instance), None)
        .map_err(|e| format!("Create screenshot window: {e}"))?;
    // 平时关掉输入法：中文输入法开着时 C、R、WASD 等单键会被拿去组字；输入文字时再打开
    ime_enable(hwnd, false);
    Ok(hwnd)
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let at = |s: &Session| (lp.0 as i16 as i32 + s.vr.x, (lp.0 >> 16) as i16 as i32 + s.vr.y);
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
        WM_MOUSEMOVE => with(|s| s.on_move(at(s))).map(|_| 0),
        WM_LBUTTONDOWN => {
            SetCapture(hwnd);
            with(|s| s.on_down(at(s))).map(|_| 0)
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            with(|s| s.on_up(at(s))).map(|_| 0)
        }
        WM_LBUTTONDBLCLK => with(|s| s.on_double(at(s))).map(|_| 0),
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
            if let Ok(c) = LoadCursorW(None, s.cursor_for((p.x, p.y))) {
                SetCursor(Some(c));
            }
        })
        .map(|_| 1),
        // 切到别的程序就退出（另存为对话框弹出时窗口已隐藏，不算）
        WM_ACTIVATE if (wp.0 & 0xFFFF) as u32 == WA_INACTIVE => with(|s| {
            if s.finish.is_none() && IsWindowVisible(hwnd).as_bool() {
                s.finish = Some(Finish::Cancel);
            }
        })
        .map(|_| 0),
        WM_DISPLAYCHANGE => with(|s| s.finish = Some(Finish::Cancel)).map(|_| 0),
        _ => None,
    };
    handled.map_or_else(|| DefWindowProcW(hwnd, msg, wp, lp), LRESULT)
}
