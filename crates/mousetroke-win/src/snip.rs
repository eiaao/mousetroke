//! 自定义截图（Windows）：触发时冻结整个虚拟屏，在一个全屏置顶窗口里框选区域或点选窗口、
//! 标注、取色，最后复制到剪贴板或保存为 PNG。
//!
//! 在独立线程里跑自己的消息循环，不占用引擎线程；同一时间只有一个截图会话。
//! 选区、工具条布局和标注模型在 [`mousetroke_core::snip`]，绘制在 [`crate::snip_draw`]。
//!
//! 绘制：屏幕后台缓冲（DIB）只重画变化的矩形——底图（选区外压暗）先铺，再把所有浮层
//! （边框、手柄、尺寸、工具条、面板、提示、放大镜）整个画上去；浮层的新旧位置都算进重画范围。

use crate::labs::window::Dib;
use crate::snip_draw::{self, BarState};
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

#[derive(Debug, Clone, Copy, PartialEq)]
enum Mode {
    /// 还没有选区：鼠标经过时框出窗口。
    Idle,
    /// 按下了左键，还没拖动（松开就选中窗口）。
    Pending { start: (i32, i32) },
    Selecting { start: (i32, i32) },
    /// 有选区，没在拖。
    Selected,
    Adjust { handle: Handle, start: (i32, i32), from: Rect },
    Drawing,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Finish {
    Cancel,
    Copy,
    SaveAs,
    QuickSave,
}

/// 浮层：每一帧按状态重新算出来；位置用来确定重画范围。
enum Overlay {
    Frame(Rect),
    Handles(Rect),
    Label(Rect, String),
    Toolbar(model::Toolbar),
    Style(model::StylePanel, Tool),
    Magnifier(Rect, (i32, i32)),
}

impl Overlay {
    fn bounds(&self, s: &Session) -> Rect {
        match self {
            Overlay::Frame(r) => r.inflate(s.px_at(r.x, r.y, 2.0) + 1),
            Overlay::Handles(r) => r.inflate(s.px_at(r.x, r.y, 5.0) + 1),
            Overlay::Label(r, _) | Overlay::Magnifier(r, _) => *r,
            Overlay::Toolbar(tb) => tb.rect,
            Overlay::Style(p, _) => p.rect,
        }
    }
}

struct Session {
    hwnd: HWND,
    /// 虚拟屏（窗口位置与大小）。
    vr: Rect,
    /// 各显示器及其缩放比例。
    monitors: Vec<(Rect, f64)>,
    /// 可选的窗口，从前到后。
    windows: Vec<Rect>,
    /// 冻结的画面（BGRA，虚拟屏大小）。
    shot: Vec<u32>,
    back: Dib,
    sel: Option<Rect>,
    hover: Option<Rect>,
    mode: Mode,
    tool: Option<Tool>,
    color: u32,
    size: Size,
    marks: Marks,
    /// 选区原图、已提交的标注、正在画的这一笔（都是选区大小的画布）；第一次用标注工具时建立。
    base: Option<sk::Pixmap>,
    committed: Option<sk::Pixmap>,
    work: Option<sk::Pixmap>,
    /// `work` 的 BGRA，合成屏幕时用。
    shown: Vec<u32>,
    drawing: Option<Mark>,
    drawn: Rect,
    cursor: (i32, i32),
    /// Alt 切换的放大镜（标注时默认不显示）。
    magnifier: bool,
    hex: bool,
    bar_hover: Option<Button>,
    overlays: Vec<Rect>,
    folder: Option<String>,
    finish: Option<Finish>,
    fonts: Vec<(i32, HFONT)>,
}

thread_local! {
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Session) -> R) -> Option<R> {
    SESSION.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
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
        let image = snip_draw::crop(&shot, vr.w, Rect::new(sel.x - vr.x, sel.y - vr.y, sel.w, sel.h));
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

// ---------------------------------------------------------------- 系统信息与抓屏

unsafe fn monitors() -> Vec<(Rect, f64)> {
    unsafe extern "system" fn visit(mon: HMONITOR, _: HDC, r: *mut RECT, data: LPARAM) -> windows::core::BOOL {
        let list = &mut *(data.0 as *mut Vec<(Rect, f64)>);
        let r = *r;
        let (mut x, mut y) = (96, 96);
        let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        list.push((Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top), (x as f64 / 96.0).clamp(1.0, 4.0)));
        true.into()
    }
    let mut list = Vec::new();
    let _ = EnumDisplayMonitors(None, None, Some(visit), LPARAM(&mut list as *mut _ as isize));
    list
}

/// 可见的顶层窗口（从前到后），取实际可见的边界；跳过最小化、隐藏、点击穿透的窗口和本程序自己的窗口。
unsafe fn visible_windows() -> Vec<Rect> {
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> windows::core::BOOL {
        let list = &mut *(data.0 as *mut Vec<Rect>);
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return true.into();
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == std::process::id() || GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TRANSPARENT.0 as isize != 0 {
            return true.into();
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&mut cloaked as *mut u32).cast(), 4);
        if cloaked != 0 {
            return true.into();
        }
        let mut r = RECT::default();
        if DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, (&mut r as *mut RECT).cast(), size_of::<RECT>() as u32).is_err() {
            let _ = GetWindowRect(hwnd, &mut r);
        }
        let rect = Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top);
        if !rect.is_empty() {
            list.push(rect);
        }
        true.into()
    }
    let mut list = Vec::new();
    let _ = EnumWindows(Some(visit), LPARAM(&mut list as *mut _ as isize));
    list
}

/// 本程序点击穿透的窗口（轨迹、手势名、提示）：刚触发时可能还在屏幕上，抓屏时排除。
/// 只在抓屏这一下排除，录屏软件平时照常能录到轨迹。系统不支持排除（Windows 10 2004 之前）就等它们淡出。
unsafe fn exclude_own_overlays(exclude: bool, windows: &mut Vec<HWND>) -> bool {
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> windows::core::BOOL {
        let list = &mut *(data.0 as *mut Vec<HWND>);
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if pid == std::process::id() && IsWindowVisible(hwnd).as_bool() && ex & WS_EX_TRANSPARENT.0 as isize != 0 {
            list.push(hwnd);
        }
        true.into()
    }
    if exclude {
        let _ = EnumWindows(Some(visit), LPARAM(windows as *mut _ as isize));
    }
    let affinity = if exclude { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };
    let mut ok = true;
    for &hwnd in windows.iter() {
        if let Err(e) = SetWindowDisplayAffinity(hwnd, affinity) {
            ok = false;
            crate::log!("自定义截图：设置窗口抓屏排除失败：{e}");
        }
    }
    ok
}

/// 整个虚拟屏截成 BGRA（带 CAPTUREBLT：分层窗口、半透明窗口也截进来）。
unsafe fn capture(vr: Rect) -> Result<Vec<u32>, String> {
    let mut own = Vec::new();
    if exclude_own_overlays(true, &mut own) {
        if !own.is_empty() {
            // 等合成器按新设置出一帧
            let _ = windows::Win32::Graphics::Dwm::DwmFlush();
            let _ = windows::Win32::Graphics::Dwm::DwmFlush();
        }
    } else {
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    let result = capture_screen(vr);
    exclude_own_overlays(false, &mut own);
    result
}

unsafe fn capture_screen(vr: Rect) -> Result<Vec<u32>, String> {
    let mut dib = Dib::new(vr.w as u32, vr.h as u32).ok_or("Create capture buffer")?;
    let screen = GetDC(None);
    let ok = BitBlt(dib.dc, 0, 0, vr.w, vr.h, Some(screen), vr.x, vr.y, ROP_CODE(SRCCOPY.0 | CAPTUREBLT.0));
    ReleaseDC(None, screen);
    ok.map_err(|e| format!("Capture screen: {e}"))?;
    let _ = GdiFlush();
    Ok(dib.px().iter().map(|p| p | 0xFF00_0000).collect())
}

unsafe fn create_window(vr: Rect) -> Result<HWND, String> {
    let instance = GetModuleHandleW(None).map_err(|e| e.to_string())?.into();
    let class = w!("MousetrokeSnip");
    let wc = WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: instance, lpszClassName: class, ..Default::default() };
    RegisterClassW(&wc);
    CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, class, w!("Mousetroke"), WS_POPUP, vr.x, vr.y, vr.w, vr.h, None, None, Some(instance), None)
        .map_err(|e| format!("Create screenshot window: {e}"))
}

// ---------------------------------------------------------------- 状态

impl Session {
    fn monitor_at(&self, (x, y): (i32, i32)) -> (Rect, f64) {
        self.monitors.iter().copied().find(|(r, _)| r.contains((x, y))).or_else(|| self.monitors.first().copied()).unwrap_or((self.vr, 1.0))
    }

    fn scale_at(&self, x: i32, y: i32) -> f64 {
        self.monitor_at((x, y)).1
    }

    /// 某处的逻辑像素换算成物理像素。
    fn px_at(&self, x: i32, y: i32, v: f64) -> i32 {
        (v * self.scale_at(x, y)).round() as i32
    }

    fn pick(&self, p: (i32, i32)) -> Option<Rect> {
        let (screen, _) = self.monitor_at(p);
        model::pick_window(&self.windows, p, &screen).or(Some(screen))
    }

    /// 选区所在显示器的缩放（标注粗细按它算）。
    fn sel_scale(&self) -> f64 {
        self.sel.map_or(1.0, |r| self.scale_at(r.x + r.w / 2, r.y + r.h / 2))
    }

    fn set_sel(&mut self, r: Option<Rect>) {
        let old = self.sel.unwrap_or_default();
        self.sel = r;
        // 选区变了，标注画布按新选区重建
        self.base = None;
        self.committed = None;
        self.work = None;
        self.shown.clear();
        self.refresh(Some(old.union(&r.unwrap_or_default())));
    }

    fn bar(&self) -> Option<model::Toolbar> {
        let sel = self.sel?;
        if matches!(self.mode, Mode::Selected | Mode::Drawing) {
            let (screen, scale) = self.monitor_at((sel.x + sel.w / 2, sel.bottom() - 1));
            Some(model::toolbar_layout(&sel, &screen, scale))
        } else {
            None
        }
    }

    fn style(&self, bar: &model::Toolbar) -> Option<(model::StylePanel, Tool)> {
        let tool = self.tool?;
        let (screen, scale) = self.monitor_at((bar.rect.x, bar.rect.y));
        Some((model::style_layout(bar, &screen, scale, !matches!(tool, Tool::Mosaic | Tool::Blur)), tool))
    }

    fn magnifier_visible(&self, bar: Option<&model::Toolbar>) -> bool {
        let over_bar = bar.is_some_and(|b| b.rect.contains(self.cursor));
        let busy = match self.mode {
            Mode::Idle | Mode::Pending { .. } | Mode::Selecting { .. } => true,
            Mode::Adjust { handle, .. } => handle != Handle::Move,
            Mode::Selected | Mode::Drawing => false,
        };
        !over_bar && (busy || self.magnifier)
    }

    /// 当前要显示的浮层。
    fn layout(&mut self) -> Vec<Overlay> {
        let mut out = Vec::new();
        let lit = match self.mode {
            Mode::Idle | Mode::Pending { .. } => self.hover,
            _ => self.sel,
        };
        if let Some(r) = lit {
            out.push(Overlay::Frame(r));
            let s = self.scale_at(r.x, r.y);
            let text = format!("{} × {}", r.w, r.h);
            let size = self.text_size(&text, s);
            let pad = (6.0 * s) as i32;
            let (w, h) = (size.0 + 2 * pad, size.1 + pad);
            let (screen, _) = self.monitor_at((r.x, r.y));
            let y = if r.y - h - (4.0 * s) as i32 >= screen.y { r.y - h - (4.0 * s) as i32 } else { r.y + (4.0 * s) as i32 };
            let label = Rect::new(r.x.max(screen.x), y, w, h).clamp_into(&screen);
            out.push(Overlay::Label(label, text));
        }
        if self.mode == Mode::Selected && self.tool.is_none() && self.marks.items.is_empty() {
            if let Some(r) = self.sel {
                out.push(Overlay::Handles(r));
            }
        }
        let bar = self.bar();
        if let Some(bar) = &bar {
            if let Some((panel, tool)) = self.style(bar) {
                out.push(Overlay::Style(panel, tool));
            }
            if let Some(b) = self.bar_hover {
                if let Some((_, r)) = bar.buttons.iter().find(|(x, _)| *x == b) {
                    let text = button_tip(b);
                    let s = self.scale_at(r.x, r.y);
                    let size = self.text_size(&text, s);
                    let pad = (6.0 * s) as i32;
                    let (w, h) = (size.0 + 2 * pad, size.1 + pad);
                    let (screen, _) = self.monitor_at((r.x, r.y));
                    let y = if bar.above { bar.rect.y - h - (4.0 * s) as i32 } else { bar.rect.bottom() + (4.0 * s) as i32 };
                    let y = if self.tool.is_some() && !bar.above { y + (44.0 * s) as i32 } else if self.tool.is_some() { y - (44.0 * s) as i32 } else { y };
                    out.push(Overlay::Label(Rect::new(r.x + r.w / 2 - w / 2, y, w, h).clamp_into(&screen), text));
                }
            }
            out.push(Overlay::Toolbar(bar.clone()));
        }
        if self.magnifier_visible(bar.as_ref()) {
            let (screen, s) = self.monitor_at(self.cursor);
            let zoom = (8.0 * s).round() as i32;
            let (w, h) = (15 * zoom + 2, 11 * zoom + 2 + (44.0 * s) as i32);
            let off = (20.0 * s) as i32;
            let mut x = self.cursor.0 + off;
            let mut y = self.cursor.1 + off;
            if x + w > screen.right() {
                x = self.cursor.0 - off - w;
            }
            if y + h > screen.bottom() {
                y = self.cursor.1 - off - h;
            }
            out.push(Overlay::Magnifier(Rect::new(x, y, w, h).clamp_into(&screen), self.cursor));
        }
        out
    }

    /// 重画：`content` 是底图有变化的范围；浮层新旧位置都一起重画。
    fn refresh(&mut self, content: Option<Rect>) {
        let overlays = self.layout();
        let mut dirty: Vec<Rect> = std::mem::take(&mut self.overlays);
        let now: Vec<Rect> = overlays.iter().map(|o| o.bounds(self)).collect();
        dirty.extend(now.iter().copied());
        if let Some(c) = content {
            dirty.push(c);
        }
        self.overlays = now;
        let dirty: Vec<Rect> = dirty.iter().filter_map(|r| r.intersect(&self.vr)).collect();
        for r in &dirty {
            self.compose(*r);
        }
        for o in &overlays {
            unsafe { self.draw_overlay(o) };
        }
        for r in &dirty {
            let rc = RECT { left: r.x - self.vr.x, top: r.y - self.vr.y, right: r.right() - self.vr.x, bottom: r.bottom() - self.vr.y };
            unsafe {
                let _ = InvalidateRect(Some(self.hwnd), Some(&rc), false);
            }
        }
    }

    /// 底图：选区（或悬停的窗口）里是原样或标注后的画面，外面压暗。
    fn compose(&mut self, r: Rect) {
        let lit = match self.mode {
            Mode::Idle | Mode::Pending { .. } => self.hover,
            _ => self.sel,
        };
        let marked = self.sel.filter(|_| !self.shown.is_empty());
        let (vw, vx, vy) = (self.vr.w, self.vr.x, self.vr.y);
        let px = self.back.px();
        for y in r.y..r.bottom() {
            let row = ((y - vy) * vw) as usize;
            for x in r.x..r.right() {
                let i = row + (x - vx) as usize;
                let p = self.shot[i];
                px[i] = if lit.is_some_and(|l| l.contains((x, y))) {
                    match marked {
                        Some(m) if m.contains((x, y)) => self.shown[((y - m.y) * m.w + (x - m.x)) as usize],
                        _ => p,
                    }
                } else {
                    0xFF00_0000 | (p >> 1) & 0x007F_7F7F
                };
            }
        }
    }

    fn font(&mut self, px: i32) -> HFONT {
        if let Some((_, f)) = self.fonts.iter().find(|(s, _)| *s == px) {
            return *f;
        }
        let face: Vec<u16> = mousetroke_core::i18n::ui_font(mousetroke_core::i18n::lang()).encode_utf16().chain([0]).collect();
        let f = unsafe { CreateFontW(-px, 0, 0, 0, 400, 0, 0, 0, FONT_CHARSET(1), FONT_OUTPUT_PRECISION(0), FONT_CLIP_PRECISION(0), FONT_QUALITY(5), 0, PCWSTR(face.as_ptr())) };
        self.fonts.push((px, f));
        f
    }

    fn text_size(&mut self, text: &str, scale: f64) -> (i32, i32) {
        let font = self.font((12.0 * scale).round() as i32);
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut size = SIZE::default();
        unsafe {
            let old = SelectObject(self.back.dc, font.into());
            let _ = GetTextExtentPoint32W(self.back.dc, &wide, &mut size);
            SelectObject(self.back.dc, old);
        }
        (size.cx, size.cy)
    }

    fn text(&mut self, text: &str, at: (i32, i32), scale: f64, rgb: u32) {
        let font = self.font((12.0 * scale).round() as i32);
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let old = SelectObject(self.back.dc, font.into());
            SetBkMode(self.back.dc, TRANSPARENT);
            SetTextColor(self.back.dc, COLORREF(((rgb & 0xFF) << 16) | (rgb & 0xFF00) | ((rgb >> 16) & 0xFF)));
            let _ = TextOutW(self.back.dc, at.0 - self.vr.x, at.1 - self.vr.y, &wide);
            SelectObject(self.back.dc, old);
            let _ = GdiFlush();
        }
    }

    fn fill(&mut self, r: Rect, rgb: u32) {
        let Some(r) = r.intersect(&self.vr) else { return };
        let (vw, vx, vy) = (self.vr.w, self.vr.x, self.vr.y);
        let px = self.back.px();
        for y in r.y..r.bottom() {
            let row = ((y - vy) * vw) as usize;
            px[row + (r.x - vx) as usize..row + (r.right() - vx) as usize].fill(0xFF00_0000 | rgb);
        }
    }

    fn frame(&mut self, r: Rect, t: i32, rgb: u32) {
        self.fill(Rect::new(r.x, r.y, r.w, t), rgb);
        self.fill(Rect::new(r.x, r.bottom() - t, r.w, t), rgb);
        self.fill(Rect::new(r.x, r.y, t, r.h), rgb);
        self.fill(Rect::new(r.right() - t, r.y, t, r.h), rgb);
    }

    unsafe fn draw_overlay(&mut self, o: &Overlay) {
        const ACCENT: u32 = 0x1E88E5;
        match o {
            Overlay::Frame(r) => {
                let t = self.px_at(r.x, r.y, 1.0).max(1);
                self.frame(r.inflate(t), t, ACCENT);
            }
            Overlay::Handles(r) => {
                let k = self.px_at(r.x, r.y, 3.0).max(2);
                let (cx, cy) = (r.x + r.w / 2, r.y + r.h / 2);
                for (x, y) in [(r.x, r.y), (cx, r.y), (r.right() - 1, r.y), (r.x, cy), (r.right() - 1, cy), (r.x, r.bottom() - 1), (cx, r.bottom() - 1), (r.right() - 1, r.bottom() - 1)] {
                    let h = Rect::new(x - k, y - k, 2 * k + 1, 2 * k + 1);
                    self.fill(h, 0xFFFFFF);
                    self.frame(h, 1, ACCENT);
                }
            }
            Overlay::Label(r, text) => {
                let s = self.scale_at(r.x, r.y);
                self.fill(*r, 0x2B2B2B);
                let pad = (6.0 * s) as i32;
                self.text(text, (r.x + pad, r.y + pad / 2), s, 0xFFFFFF);
            }
            Overlay::Toolbar(bar) => {
                let st = BarState { tool: self.tool, hover: self.bar_hover, can_undo: self.marks.can_undo(), can_redo: self.marks.can_redo() };
                let scale = self.scale_at(bar.rect.x, bar.rect.y);
                if let Some(layer) = snip_draw::toolbar(bar, &st, scale) {
                    let at = (bar.rect.x - self.vr.x, bar.rect.y - self.vr.y);
                    snip_draw::blend(self.back.px(), self.vr.w, self.vr.h, &layer, at);
                }
            }
            Overlay::Style(panel, tool) => {
                let scale = self.scale_at(panel.rect.x, panel.rect.y);
                if let Some(layer) = snip_draw::style_panel(panel, self.size, self.color, *tool, scale) {
                    let at = (panel.rect.x - self.vr.x, panel.rect.y - self.vr.y);
                    snip_draw::blend(self.back.px(), self.vr.w, self.vr.h, &layer, at);
                }
            }
            Overlay::Magnifier(r, at) => self.draw_magnifier(*r, *at),
        }
    }

    fn draw_magnifier(&mut self, r: Rect, at: (i32, i32)) {
        let s = self.scale_at(at.0, at.1);
        let zoom = (8.0 * s).round() as i32;
        let (cols, rows) = (15, 11);
        self.fill(r, 0x2B2B2B);
        let (vw, vx, vy) = (self.vr.w, self.vr.x, self.vr.y);
        for j in 0..rows {
            for i in 0..cols {
                let (sx, sy) = (at.0 + i - cols / 2, at.1 + j - rows / 2);
                let rgb = if self.vr.contains((sx, sy)) { self.shot[((sy - vy) * vw + sx - vx) as usize] & 0xFF_FFFF } else { 0 };
                self.fill(Rect::new(r.x + 1 + i * zoom, r.y + 1 + j * zoom, zoom, zoom), rgb);
            }
        }
        // 十字准线：中间一行、一列淡蓝，中心格描边
        let center = Rect::new(r.x + 1 + cols / 2 * zoom, r.y + 1 + rows / 2 * zoom, zoom, zoom);
        self.frame(center.inflate(1), 1, 0x4FC3F7);
        let rgb = if self.vr.contains(at) { self.shot[((at.1 - vy) * vw + at.0 - vx) as usize] & 0xFF_FFFF } else { 0 };
        let line = (18.0 * s) as i32;
        let top = r.y + 2 + rows * zoom + (4.0 * s) as i32;
        let pad = (8.0 * s) as i32;
        self.text(&format!("({}, {})", at.0, at.1), (r.x + pad, top), s, 0xFFFFFF);
        let swatch = Rect::new(r.x + pad, top + line + (2.0 * s) as i32, (12.0 * s) as i32, (12.0 * s) as i32);
        self.fill(swatch.inflate(1), 0xFFFFFF);
        self.fill(swatch, rgb);
        let hint = model::color_text(rgb, self.hex);
        self.text(&hint, (swatch.right() + (6.0 * s) as i32, top + line), s, 0xFFFFFF);
    }

    // ---------------------------------------------------------------- 标注

    /// 第一次用标注工具时建立画布。
    fn ensure_canvas(&mut self) -> bool {
        if self.base.is_some() {
            return true;
        }
        let Some(sel) = self.sel else { return false };
        let local = Rect::new(sel.x - self.vr.x, sel.y - self.vr.y, sel.w, sel.h);
        let Some(base) = snip_draw::crop(&self.shot, self.vr.w, local) else { return false };
        self.committed = Some(base.clone());
        self.work = Some(base.clone());
        self.shown = vec![0; (sel.w * sel.h) as usize];
        if let Some(work) = &self.work {
            snip_draw::to_bgra(work, Rect::new(0, 0, sel.w, sel.h), &mut self.shown);
        }
        self.base = Some(base);
        true
    }

    /// 已提交的标注全部重画一遍（撤销、重做、提交新的一笔后）。
    fn rerender(&mut self) {
        let (Some(sel), Some(base)) = (self.sel, self.base.as_ref()) else { return };
        let scale = self.sel_scale();
        let mut committed = base.clone();
        for m in &self.marks.items {
            snip_draw::draw_mark(&mut committed, m, (sel.x, sel.y), scale);
        }
        let mut work = committed.clone();
        if let Some(m) = &self.drawing {
            snip_draw::draw_mark(&mut work, m, (sel.x, sel.y), scale);
        }
        snip_draw::to_bgra(&work, Rect::new(0, 0, sel.w, sel.h), &mut self.shown);
        self.committed = Some(committed);
        self.work = Some(work);
        self.refresh(Some(sel));
    }

    /// 正在画的这一笔变了：只重画它前后覆盖的范围。
    fn redraw_stroke(&mut self) {
        let (Some(sel), Some(m)) = (self.sel, self.drawing.clone()) else { return };
        let scale = self.sel_scale();
        let now = snip_draw::mark_bounds(&m, (sel.x, sel.y), scale);
        let region = now.union(&self.drawn);
        self.drawn = now;
        let (Some(committed), Some(work)) = (self.committed.as_ref(), self.work.as_mut()) else { return };
        snip_draw::copy_region(committed, work, region);
        snip_draw::draw_mark(work, &m, (sel.x, sel.y), scale);
        snip_draw::to_bgra(work, region, &mut self.shown);
        self.refresh(Some(Rect::new(region.x + sel.x, region.y + sel.y, region.w, region.h)));
    }

    /// 最终图像：有标注用标注后的画布，否则直接裁选区。
    fn image(&self) -> Option<sk::Pixmap> {
        let sel = self.sel?;
        if let Some(c) = &self.committed {
            return Some(c.clone());
        }
        snip_draw::crop(&self.shot, self.vr.w, Rect::new(sel.x - self.vr.x, sel.y - self.vr.y, sel.w, sel.h))
    }

    /// 快速保存的文件夹：动作里设置的，或“图片\Mousetroke”。
    fn save_dir(&self) -> Option<String> {
        match &self.folder {
            Some(f) => Some(expand_env(f)),
            None => pictures_dir().map(|p| format!("{p}\\Mousetroke")),
        }
    }

    fn remember(&self) {
        if let (Ok(mut last), Some(sel)) = (LAST.lock(), self.sel) {
            *last = Some(sel);
        }
    }

    // ---------------------------------------------------------------- 输入

    fn on_move(&mut self, p: (i32, i32)) {
        self.cursor = p;
        let shift = key_down(VK_SHIFT.0);
        match self.mode {
            Mode::Idle => {
                let hover = self.pick(p);
                if hover != self.hover {
                    let old = self.hover.unwrap_or_default();
                    self.hover = hover;
                    self.refresh(Some(old.union(&hover.unwrap_or_default())));
                    return;
                }
            }
            Mode::Pending { start } => {
                let moved = (p.0 - start.0).abs().max((p.1 - start.1).abs());
                if moved >= self.px_at(p.0, p.1, 3.0) {
                    let old = self.hover.take().unwrap_or_default();
                    self.mode = Mode::Selecting { start };
                    self.sel = Some(Rect::from_points(start, self.clamp(p)));
                    self.refresh(Some(old.union(&self.sel.unwrap_or_default())));
                    return;
                }
            }
            Mode::Selecting { start } => {
                let old = self.sel.unwrap_or_default();
                let r = Rect::from_points(start, self.clamp(p));
                self.sel = Some(r);
                self.refresh(Some(old.union(&r)));
                return;
            }
            Mode::Adjust { handle, start, from } => {
                let r = model::drag(&from, handle, start, p, &self.vr);
                if Some(r) != self.sel {
                    let old = self.sel.unwrap_or_default();
                    self.sel = Some(r);
                    self.refresh(Some(old.union(&r)));
                    return;
                }
            }
            Mode::Drawing => {
                let sel = self.sel.unwrap_or(self.vr);
                let q = (p.0.clamp(sel.x, sel.right() - 1), p.1.clamp(sel.y, sel.bottom() - 1));
                if let Some(m) = self.drawing.as_mut() {
                    m.shape.update(q, shift);
                }
                self.redraw_stroke();
                return;
            }
            Mode::Selected => {
                let hover = self.bar().and_then(|b| b.buttons.iter().find(|(_, r)| r.contains(p)).map(|(b, _)| *b));
                if hover != self.bar_hover {
                    self.bar_hover = hover;
                }
            }
        }
        self.refresh(None);
    }

    fn clamp(&self, p: (i32, i32)) -> (i32, i32) {
        (p.0.clamp(self.vr.x, self.vr.right() - 1), p.1.clamp(self.vr.y, self.vr.bottom() - 1))
    }

    fn on_down(&mut self, p: (i32, i32)) {
        if let Some(bar) = self.bar() {
            if let Some((b, _)) = bar.buttons.iter().find(|(_, r)| r.contains(p)) {
                self.click(*b);
                return;
            }
            if let Some((panel, _)) = self.style(&bar) {
                if let Some((s, _)) = panel.sizes.iter().find(|(_, r)| r.contains(p)) {
                    self.size = *s;
                    self.refresh(None);
                    return;
                }
                if let Some((c, _)) = panel.colors.iter().find(|(_, r)| r.contains(p)) {
                    self.color = *c;
                    self.refresh(None);
                    return;
                }
                if panel.rect.contains(p) {
                    return;
                }
            }
            if bar.rect.contains(p) {
                return;
            }
        }
        match self.mode {
            Mode::Idle => self.mode = Mode::Pending { start: p },
            Mode::Selected => {
                let Some(sel) = self.sel else { return };
                if let Some(tool) = self.tool {
                    if sel.contains(p) && self.ensure_canvas() {
                        self.drawing = Some(Mark { shape: Shape::start(tool, p), color: self.color, size: self.size });
                        self.drawn = Rect::default();
                        self.mode = Mode::Drawing;
                        self.redraw_stroke();
                    }
                    return;
                }
                if !self.marks.items.is_empty() {
                    return;
                }
                let grip = self.px_at(p.0, p.1, 6.0);
                match model::hit_handle(&sel, p, grip) {
                    Some(handle) => self.mode = Mode::Adjust { handle, start: p, from: sel },
                    None => {
                        // 选区外按下：重新框选
                        self.set_sel(None);
                        self.mode = Mode::Pending { start: p };
                        self.hover = self.pick(p);
                    }
                }
                self.refresh(None);
            }
            _ => {}
        }
    }

    fn on_up(&mut self, p: (i32, i32)) {
        match self.mode {
            Mode::Pending { .. } => {
                let r = self.hover.or_else(|| self.pick(p));
                self.hover = None;
                self.mode = Mode::Selected;
                self.set_sel(r);
            }
            Mode::Selecting { .. } | Mode::Adjust { .. } => {
                self.mode = Mode::Selected;
                let sel = self.sel;
                self.set_sel(sel);
            }
            Mode::Drawing => {
                self.mode = Mode::Selected;
                if let Some(m) = self.drawing.take() {
                    if m.shape.is_visible() {
                        self.marks.push(m);
                    }
                }
                self.rerender();
            }
            _ => {}
        }
    }

    fn on_right(&mut self) {
        match self.mode {
            Mode::Drawing => {
                self.drawing = None;
                self.mode = Mode::Selected;
                self.rerender();
            }
            Mode::Selected if self.tool.is_some() => {
                self.tool = None;
                self.refresh(None);
            }
            Mode::Selected | Mode::Adjust { .. } | Mode::Selecting { .. } => {
                // 有选区时右键先取消选区，回到选窗口
                self.marks = Marks::default();
                self.mode = Mode::Idle;
                self.bar_hover = None;
                self.hover = self.pick(self.cursor);
                self.set_sel(None);
            }
            Mode::Idle | Mode::Pending { .. } => self.finish = Some(Finish::Cancel),
        }
    }

    fn click(&mut self, b: Button) {
        match b {
            Button::Tool(t) => {
                self.tool = if self.tool == Some(t) { None } else { Some(t) };
                self.refresh(None);
            }
            Button::Undo => {
                if self.marks.undo() {
                    self.rerender();
                }
            }
            Button::Redo => {
                if self.marks.redo() {
                    self.rerender();
                }
            }
            Button::Close => self.finish = Some(Finish::Cancel),
            Button::Save => self.finish = Some(if key_down(VK_SHIFT.0) { Finish::QuickSave } else { Finish::SaveAs }),
            Button::Copy => self.finish = Some(Finish::Copy),
        }
    }

    fn on_key(&mut self, vk: u16, repeat: bool) {
        let ctrl = key_down(VK_CONTROL.0);
        let shift = key_down(VK_SHIFT.0);
        let has_sel = self.sel.is_some() && self.mode == Mode::Selected;
        let bar = self.bar();
        let mag = self.magnifier_visible(bar.as_ref());
        match vk {
            0x1B => self.finish = Some(Finish::Cancel),
            0x0D if has_sel => self.finish = Some(Finish::Copy),
            0x43 if ctrl && has_sel => self.finish = Some(Finish::Copy),
            0x43 if !ctrl && mag => {
                let (x, y) = self.cursor;
                if self.vr.contains((x, y)) {
                    let rgb = self.shot[((y - self.vr.y) * self.vr.w + x - self.vr.x) as usize] & 0xFF_FFFF;
                    let text = model::color_text(rgb, self.hex);
                    crate::input::set_clipboard_text(&text);
                    mousetroke_engine::push_toast(tf(keys::SNIP_COLOR_COPIED, &[("color", &text)]), 1600);
                }
            }
            0x53 if ctrl && has_sel => self.finish = Some(if shift { Finish::QuickSave } else { Finish::SaveAs }),
            0x41 if ctrl => {
                let (screen, _) = self.monitor_at(self.cursor);
                self.reset_marks();
                self.mode = Mode::Selected;
                self.hover = None;
                self.set_sel(Some(screen));
            }
            0x52 if !ctrl => {
                if let Some(last) = LAST.lock().ok().and_then(|l| *l).and_then(|r| r.intersect(&self.vr)) {
                    self.reset_marks();
                    self.mode = Mode::Selected;
                    self.hover = None;
                    self.set_sel(Some(last));
                }
            }
            0x5A if ctrl && self.marks.undo() => self.rerender(),
            0x59 if ctrl && self.marks.redo() => self.rerender(),
            // WASD：光标移动 1 像素
            0x57 | 0x41 | 0x53 | 0x44 if !ctrl => {
                let (dx, dy) = match vk {
                    0x57 => (0, -1),
                    0x53 => (0, 1),
                    0x41 => (-1, 0),
                    _ => (1, 0),
                };
                unsafe {
                    let _ = SetCursorPos(self.cursor.0 + dx, self.cursor.1 + dy);
                }
            }
            0x25..=0x28 if has_sel && self.tool.is_none() && self.marks.items.is_empty() => {
                let dir = match vk {
                    0x25 => (-1, 0),
                    0x26 => (0, -1),
                    0x27 => (1, 0),
                    _ => (0, 1),
                };
                let kind = if ctrl { Nudge::Grow } else if shift { Nudge::Shrink } else { Nudge::Move };
                if let Some(sel) = self.sel {
                    self.set_sel(Some(model::nudge(&sel, kind, dir, &self.vr)));
                }
            }
            0x10 if !repeat && mag => {
                self.hex = !self.hex;
                self.refresh(None);
            }
            _ => {}
        }
    }

    fn reset_marks(&mut self) {
        self.marks = Marks::default();
        self.drawing = None;
        self.tool = None;
    }

    fn on_wheel(&mut self, up: bool) {
        if self.tool.is_some() {
            self.size = self.size.step(up);
            self.refresh(None);
        }
    }

    fn cursor_for(&self, p: (i32, i32)) -> PCWSTR {
        if let Some(bar) = self.bar() {
            if bar.rect.contains(p) || self.style(&bar).is_some_and(|(s, _)| s.rect.contains(p)) {
                return IDC_ARROW;
            }
        }
        match (self.mode, self.sel) {
            (Mode::Selected, Some(sel)) if self.tool.is_none() && self.marks.items.is_empty() => {
                match model::hit_handle(&sel, p, self.px_at(p.0, p.1, 6.0)) {
                    Some(Handle::Move) => IDC_SIZEALL,
                    Some(Handle::N | Handle::S) => IDC_SIZENS,
                    Some(Handle::E | Handle::W) => IDC_SIZEWE,
                    Some(Handle::NW | Handle::SE) => IDC_SIZENWSE,
                    Some(Handle::NE | Handle::SW) => IDC_SIZENESW,
                    None => IDC_CROSS,
                }
            }
            (Mode::Adjust { handle: Handle::Move, .. }, _) => IDC_SIZEALL,
            _ => IDC_CROSS,
        }
    }
}

fn key_down(vk: u16) -> bool {
    unsafe { GetKeyState(vk as i32) < 0 }
}

fn button_tip(b: Button) -> String {
    t(match b {
        Button::Tool(Tool::Rect) => keys::SNIP_TOOL_RECT,
        Button::Tool(Tool::Ellipse) => keys::SNIP_TOOL_ELLIPSE,
        Button::Tool(Tool::Arrow) => keys::SNIP_TOOL_ARROW,
        Button::Tool(Tool::Pen) => keys::SNIP_TOOL_PEN,
        Button::Tool(Tool::Marker) => keys::SNIP_TOOL_MARKER,
        Button::Tool(Tool::Mosaic) => keys::SNIP_TOOL_MOSAIC,
        Button::Tool(Tool::Blur) => keys::SNIP_TOOL_BLUR,
        Button::Undo => keys::SNIP_UNDO,
        Button::Redo => keys::SNIP_REDO,
        Button::Close => keys::SNIP_CLOSE,
        Button::Save => keys::SNIP_SAVE,
        Button::Copy => keys::SNIP_COPY,
    })
    .to_string()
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
            if s.mode == Mode::Selected && s.tool.is_none() && s.sel.is_some_and(|r| r.contains(p)) {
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

// ---------------------------------------------------------------- 输出

/// 复制到剪贴板（`owner` 有值时）或保存到 `path`；完成后提示。
fn output(image: &sk::Pixmap, owner: Option<HWND>, path: Option<&std::path::Path>) {
    let result = match (owner, path) {
        (Some(owner), _) => copy_image(owner, image).map(|_| t(keys::SNIP_COPIED).to_string()),
        (None, Some(path)) => save_png(image, path).map(|_| tf(keys::SNIP_SAVED, &[("path", &path.display().to_string())])),
        _ => return,
    };
    match result {
        Ok(msg) => mousetroke_engine::push_toast(msg, 2000),
        Err(e) => {
            crate::log!("自定义截图输出失败：{e}");
            mousetroke_engine::push_toast(tf(keys::SNIP_FAILED, &[("error", &e)]), 2400);
        }
    }
}

fn save_png(image: &sk::Pixmap, path: &std::path::Path) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let png = image.encode_png().map_err(|e| e.to_string())?;
    std::fs::write(path, png).map_err(|e| format!("{}: {e}", path.display()))
}

/// 剪贴板同时放位图（CF_DIB，各种程序都认）和 PNG（Office、浏览器等优先取这个）。
fn copy_image(owner: HWND, image: &sk::Pixmap) -> Result<(), String> {
    use windows::Win32::Foundation::{HANDLE, HGLOBAL};
    use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData};
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    const CF_DIB: u32 = 8;
    let (w, h) = (image.width() as i32, image.height() as i32);
    let header = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() };
    let mut dib = Vec::with_capacity(size_of::<BITMAPINFOHEADER>() + (w * h * 4) as usize);
    // SAFETY: BITMAPINFOHEADER 是纯数据结构，按字节拷出。
    dib.extend_from_slice(unsafe { std::slice::from_raw_parts((&header as *const BITMAPINFOHEADER).cast::<u8>(), size_of::<BITMAPINFOHEADER>()) });
    let data = image.data();
    for y in (0..h).rev() {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            dib.extend_from_slice(&[data[i + 2], data[i + 1], data[i], 255]);
        }
    }
    let png = image.encode_png().map_err(|e| e.to_string())?;
    let put = |format: u32, bytes: &[u8]| -> Result<(), String> {
        unsafe {
            let mem: HGLOBAL = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).map_err(|e| e.to_string())?;
            let ptr = GlobalLock(mem);
            if ptr.is_null() {
                return Err("GlobalLock failed".into());
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr.cast::<u8>(), bytes.len());
            let _ = GlobalUnlock(mem);
            // 成功后系统接管这块内存
            SetClipboardData(format, Some(HANDLE(mem.0))).map(|_| ()).map_err(|e| e.to_string())
        }
    };
    unsafe {
        let mut opened = false;
        for _ in 0..20 {
            if OpenClipboard(Some(owner)).is_ok() {
                opened = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        if !opened {
            return Err("Open clipboard".into());
        }
        let result = EmptyClipboard().map_err(|e| e.to_string()).and_then(|_| put(CF_DIB, &dib)).and_then(|_| put(RegisterClipboardFormatW(w!("PNG")), &png));
        let _ = CloseClipboard();
        result
    }
}

fn pictures_dir() -> Option<String> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_Pictures, SHGetKnownFolderPath, KNOWN_FOLDER_FLAG};
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Pictures, KNOWN_FOLDER_FLAG(0), None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

fn expand_env(s: &str) -> String {
    use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
    let wide: Vec<u16> = s.encode_utf16().chain([0]).collect();
    let mut buf = vec![0u16; 1024];
    let n = unsafe { ExpandEnvironmentStringsW(PCWSTR(wide.as_ptr()), Some(&mut buf)) } as usize;
    if n == 0 || n > buf.len() {
        return s.into();
    }
    String::from_utf16_lossy(&buf[..n.saturating_sub(1)])
}

/// 另存为对话框；取消返回 `None`。
fn save_dialog(owner: HWND, dir: &str) -> Option<std::path::PathBuf> {
    use windows::Win32::UI::Controls::Dialogs::{GetSaveFileNameW, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW};
    let _ = std::fs::create_dir_all(dir);
    let name = model::file_name(crate::preset_datetime::local_now());
    let mut file: Vec<u16> = name.encode_utf16().collect();
    file.resize(4096, 0);
    let filter: Vec<u16> = format!("{}\0*.png\0\0", t(keys::SNIP_PNG_FILTER)).encode_utf16().collect();
    let dir_w: Vec<u16> = dir.encode_utf16().chain([0]).collect();
    let title: Vec<u16> = t(keys::SNIP_SAVE_TITLE).encode_utf16().chain([0]).collect();
    let mut ofn = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(file.as_mut_ptr()),
        nMaxFile: file.len() as u32,
        lpstrInitialDir: PCWSTR(dir_w.as_ptr()),
        lpstrTitle: PCWSTR(title.as_ptr()),
        lpstrDefExt: w!("png"),
        Flags: OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    if !unsafe { GetSaveFileNameW(&mut ofn) }.as_bool() {
        return None;
    }
    let end = file.iter().position(|c| *c == 0).unwrap_or(file.len());
    Some(String::from_utf16_lossy(&file[..end]).into())
}
