//! 显示圈出文字的面板：文字可以选中、改正，下面是复制、翻译、搜索。Esc 或点外面关闭。
//!
//! 每次一个窗口、一个线程；识别和大模型翻译在另外的线程做，做完用消息交回来。
//! 关闭面板会取消还没完成的大模型请求。

use super::{Image, Options};
use crate::http::Cancel;
use crate::labs::window::Dib;
use crate::llm;
use mousetroke_core::i18n::{keys, t, tf};
use mousetroke_core::ocr::OcrEngine;
use mousetroke_core::snip::Rect;
use resvg::tiny_skia as sk;
use std::cell::RefCell;
use std::sync::atomic::{AtomicIsize, Ordering};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DWMWINDOWATTRIBUTE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{SetWindowTheme, ShowScrollBar, DRAWITEMSTRUCT, EM_SETSEL, ODS_FOCUS, ODS_SELECTED};
use windows::Win32::UI::HiDpi::SystemParametersInfoForDpi;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, GetKeyState, SetFocus, VK_CONTROL, VK_ESCAPE, VK_SHIFT, VK_TAB};
use windows::Win32::UI::WindowsAndMessaging::*;

/// 后台任务完成；`lp` 是 `Box<Done>`。
const WM_DONE: u32 = WM_APP + 1;

const COPY: u16 = 101;
const TRANSLATE: u16 = 102;
const SEARCH: u16 = 103;
const CANCEL: u16 = 104;
const CLOSE: u16 = 105;
const BUTTONS: [u16; 5] = [COPY, TRANSLATE, SEARCH, CANCEL, CLOSE];

/// 现在开着的面板。
static CURRENT: AtomicIsize = AtomicIsize::new(0);

pub(super) enum Input {
    /// 直接读到的文字。
    Text(String),
    /// 要识别的截图。
    Image(Image),
}

enum Done {
    Recognized(Result<(String, OcrEngine), String>),
    Translated(Result<String, String>),
}

/// 颜色，0xRRGGBB。
struct Theme {
    back: u32,
    text: u32,
    muted: u32,
    border: u32,
    button: u32,
    accent: u32,
}

const LIGHT: Theme = Theme { back: 0xFFFFFF, text: 0x17212B, muted: 0x5C6B7A, border: 0xCBD5DF, button: 0xEAEFF4, accent: 0x0077B6 };
const DARK: Theme = Theme { back: 0x1A2026, text: 0xE8EDF2, muted: 0x9AA8B5, border: 0x3A444E, button: 0x2A333C, accent: 0x1679B8 };

struct State {
    hwnd: HWND,
    edit: HWND,
    font: HFONT,
    small: HFONT,
    brush: HBRUSH,
    theme: &'static Theme,
    scale: f64,
    options: Options,
    /// 圈的范围和所在显示器，面板放在圈旁边。
    area: Rect,
    monitor: Rect,
    /// 文字上方的一行说明：来源或出错原因。
    note: String,
    /// 正在识别或翻译。
    cancel: Option<Cancel>,
    /// 显示译文时记着原文和它的说明。
    original: Option<(String, String)>,
    /// 翻译前的说明。
    source: String,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// 取状态。只在闭包里借用：改窗口时系统会给面板发消息，那时不能还借着。
fn with<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|s| s.borrow_mut().as_mut().map(f))
}

pub(super) fn close_current() {
    let hwnd = CURRENT.swap(0, Ordering::SeqCst);
    if hwnd != 0 {
        let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
}

/// 打开面板并处理消息，直到关闭。
pub(super) fn show(options: Options, area: Rect, input: Input) -> Result<(), String> {
    unsafe {
        let hwnd = create(options, area)?;
        CURRENT.store(hwnd.0 as isize, Ordering::SeqCst);
        begin(hwnd, input);
        let _ = ShowWindow(hwnd, SW_SHOW);
        crate::snip::activate(hwnd);
        focus_first();
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if !on_key(hwnd, &msg) {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        let _ = CURRENT.compare_exchange(hwnd.0 as isize, 0, Ordering::SeqCst, Ordering::SeqCst);
        if let Some(s) = STATE.with(|s| s.borrow_mut().take()) {
            for object in [s.font.into(), s.small.into(), s.brush.into()] {
                let _ = DeleteObject(object);
            }
        }
    }
    Ok(())
}

/// 放进要处理的内容：直接显示文字，或开始识别。
unsafe fn begin(hwnd: HWND, input: Input) {
    match input {
        Input::Text(text) => finish(hwnd, t(keys::READ_SOURCE_DIRECT).into(), Some(&text)),
        Input::Image(image) => {
            let engine = with(|s| s.options.engine).unwrap_or_default();
            work(hwnd, keys::READ_RECOGNIZING, move |cancel| Done::Recognized(crate::ocr::recognize_with(&image.bgra, image.w, image.h, engine, cancel)));
        }
    }
}

/// 在后台线程做 `job`，完成后把结果交回面板。
unsafe fn work(hwnd: HWND, note: &'static str, job: impl FnOnce(&Cancel) -> Done + Send + 'static) {
    let cancel = Cancel::default();
    with(|s| {
        s.note = t(note).into();
        s.cancel = Some(cancel.clone());
    });
    layout(hwnd);
    let target = hwnd.0 as isize;
    let spawned = std::thread::Builder::new().name("read-text-work".into()).spawn(move || {
        let done = Box::into_raw(Box::new(job(&cancel)));
        // 面板已关闭就收回结果
        if cancel.cancelled() || PostMessageW(Some(HWND(target as *mut _)), WM_DONE, WPARAM(0), LPARAM(done as isize)).is_err() {
            drop(Box::from_raw(done));
        }
    });
    if let Err(e) = spawned {
        finish(hwnd, e.to_string(), None);
    }
}

/// 任务结束：更新说明，有新文字就换上。
unsafe fn finish(hwnd: HWND, note: String, text: Option<&str>) {
    let Some(edit) = with(|s| {
        s.note = note;
        s.cancel = None;
        s.edit
    }) else {
        return;
    };
    if let Some(text) = text {
        // 编辑框的换行是 \r\n；\0 会截断后面的文字
        let text: Vec<u16> = text.replace('\0', "").replace("\r\n", "\n").replace('\n', "\r\n").encode_utf16().chain([0]).collect();
        let _ = SetWindowTextW(edit, PCWSTR(text.as_ptr()));
    }
    layout(hwnd);
    focus_first();
}

unsafe fn on_done(hwnd: HWND, done: Done) {
    match done {
        Done::Recognized(Ok((text, _))) if text.is_empty() => finish(hwnd, t(keys::OCR_EMPTY).into(), None),
        Done::Recognized(Ok((text, engine))) => {
            let source = match engine {
                OcrEngine::WeChat => keys::READ_SOURCE_WECHAT,
                OcrEngine::Llm => keys::READ_SOURCE_LLM,
                OcrEngine::System | OcrEngine::Auto => keys::READ_SOURCE_SYSTEM,
            };
            finish(hwnd, t(source).into(), Some(&text));
        }
        Done::Translated(Ok(text)) => {
            let original = shown_text();
            with(|s| s.original = Some((std::mem::take(&mut s.source), original)));
            finish(hwnd, t(keys::READ_SOURCE_TRANSLATION).into(), Some(&text));
        }
        Done::Recognized(Err(e)) | Done::Translated(Err(e)) => finish(hwnd, e, None),
    }
}

unsafe fn on_button(hwnd: HWND, id: u16) {
    let text = shown_text();
    match id {
        COPY if crate::input::set_clipboard_text(&text) => {
            mousetroke_engine::push_toast(t(keys::READ_COPIED).into(), 1600);
            let _ = DestroyWindow(hwnd);
        }
        COPY => finish(hwnd, tf(keys::OCR_FAILED, &[("error", "Copy to clipboard")]), None),
        TRANSLATE => {
            if let Some((note, original)) = with(|s| s.original.take()).flatten() {
                return finish(hwnd, note, Some(&original));
            }
            let Some(options) = with(|s| s.options.clone()) else { return };
            // 选了大模型并且它能翻译时直接显示译文，否则打开翻译网页
            let settings = (options.engine == OcrEngine::Llm).then(|| llm::load().settings().ok()).flatten().filter(|s| !s.ocr_only);
            if let Some(settings) = settings {
                with(|s| s.source = s.note.clone());
                work(hwnd, keys::READ_TRANSLATING, move |cancel| Done::Translated(llm::translate(&settings, &text, options.language, cancel).map_err(|e| e.message())));
            } else {
                open(hwnd, &options.translate_url, &text, false);
            }
        }
        SEARCH => {
            let Some(options) = with(|s| s.options.clone()) else { return };
            open(hwnd, &options.search_url, &text.split_whitespace().collect::<Vec<_>>().join(" "), true);
        }
        CANCEL => {
            if let Some(cancel) = with(|s| s.cancel.take()).flatten() {
                cancel.cancel();
                finish(hwnd, t(keys::LLM_ERROR_CANCELLED).into(), None);
            }
        }
        CLOSE => {
            let _ = DestroyWindow(hwnd);
        }
        _ => {}
    }
}

/// 把文字代入网址模板，用默认浏览器打开。
unsafe fn open(hwnd: HWND, template: &str, text: &str, search: bool) {
    let vars = mousetroke_core::vars::Vars::from([("MS_SELECTED_TEXT".to_string(), text.to_string())]);
    if crate::input::open_url(&mousetroke_core::vars::expand_url(template, search, &vars), None) {
        let _ = DestroyWindow(hwnd);
    } else {
        finish(hwnd, t(keys::READ_OPEN_FAILED).into(), None);
    }
}

/// 面板里现在的文字（用户可能改过）。
unsafe fn shown_text() -> String {
    let Some(edit) = with(|s| s.edit) else { return String::new() };
    let mut text = vec![0u16; GetWindowTextLengthW(edit) as usize + 1];
    let n = GetWindowTextW(edit, &mut text) as usize;
    String::from_utf16_lossy(&text[..n]).trim().to_string()
}

/// 键盘：Esc 关闭，Tab 切换按钮，Ctrl+A 全选。返回是否已处理。
unsafe fn on_key(hwnd: HWND, msg: &MSG) -> bool {
    if msg.message != WM_KEYDOWN {
        return false;
    }
    let down = |key: u16| GetKeyState(key as i32) < 0;
    match msg.wParam.0 as u16 {
        k if k == VK_ESCAPE.0 => {
            let _ = DestroyWindow(hwnd);
        }
        k if k == VK_TAB.0 => {
            if let Ok(next) = GetNextDlgTabItem(hwnd, Some(GetFocus()), down(VK_SHIFT.0)) {
                let _ = SetFocus(Some(next));
            }
        }
        0x41 if down(VK_CONTROL.0) && with(|s| s.edit) == Some(msg.hwnd) => {
            SendMessageW(msg.hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        }
        // 焦点在按钮上时，回车和空格一样是按下按钮
        0x0D if with(|s| s.edit) != Some(msg.hwnd) && msg.hwnd != hwnd => {
            SendMessageW(msg.hwnd, BM_CLICK, None, None);
        }
        _ => return false,
    }
    true
}

/// 焦点放在第一个能用的按钮上：文字框里不闪光标，回车就能复制。
unsafe fn focus_first() {
    let Some(hwnd) = with(|s| s.hwnd) else { return };
    let first = BUTTONS.iter().filter_map(|id| GetDlgItem(Some(hwnd), *id as i32).ok()).find(|b| GetWindowLongPtrW(*b, GWL_STYLE) & WS_VISIBLE.0 as isize != 0);
    let _ = SetFocus(first);
}

unsafe fn create(options: Options, area: Rect) -> Result<HWND, String> {
    let instance = GetModuleHandleW(None).map_err(|e| e.to_string())?.into();
    let class = w!("MousetrokeRead");
    // 已注册过时会失败，不影响
    RegisterClassW(&WNDCLASSW { style: CS_DROPSHADOW, lpfnWndProc: Some(proc), hInstance: instance, lpszClassName: class, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() });
    let center = (area.x + area.w / 2, area.y + area.h / 2);
    let monitors = crate::snip::capture::monitors();
    let (monitor, scale) = monitors.iter().find(|(r, _)| r.contains(center)).or(monitors.first()).copied().ok_or("No monitor")?;
    // 先放在圈所在的显示器上，窗口按那里的缩放创建
    let hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, class, w!("Mousetroke"), WS_POPUP | WS_CLIPCHILDREN, center.0, center.1, 10, 10, None, None, Some(instance), None)
        .map_err(|e| format!("Create text panel: {e}"))?;
    let dark = crate::panel::dark();
    let theme = if dark { &DARK } else { &LIGHT };
    let font = |pt: f64| {
        let mut metrics = NONCLIENTMETRICSW { cbSize: size_of::<NONCLIENTMETRICSW>() as u32, ..Default::default() };
        let _ = SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS.0, metrics.cbSize, Some((&mut metrics as *mut NONCLIENTMETRICSW).cast()), 0, 96);
        let mut face = metrics.lfMessageFont;
        face.lfHeight = -(pt * scale).round() as i32;
        CreateFontIndirectW(&face)
    };
    let (body, small) = (font(15.0), font(12.0));
    let style = WINDOW_STYLE(ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32 | ES_WANTRETURN as u32);
    let edit = CreateWindowExW(Default::default(), w!("EDIT"), None, WS_CHILD | WS_VSCROLL | WS_TABSTOP | style, 0, 0, 10, 10, Some(hwnd), None, Some(instance), None).map_err(|e| e.to_string())?;
    SendMessageW(edit, WM_SETFONT, Some(WPARAM(body.0 as usize)), None);
    // 默认上限 3 万字，放开
    SendMessageW(edit, windows::Win32::UI::Controls::EM_LIMITTEXT, Some(WPARAM(0)), None);
    if dark {
        let _ = SetWindowTheme(edit, w!("DarkMode_Explorer"), None);
    }
    for id in BUTTONS {
        CreateWindowExW(Default::default(), w!("BUTTON"), None, WS_CHILD | WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32), 0, 0, 10, 10, Some(hwnd), Some(HMENU(id as usize as *mut _)), Some(instance), None).map_err(|e| e.to_string())?;
    }
    // Windows 11 的圆角和边框颜色；旧系统不认，忽略
    let set = |attribute: DWMWINDOWATTRIBUTE, value: u32| {
        let _ = DwmSetWindowAttribute(hwnd, attribute, (&value as *const u32).cast(), 4);
    };
    set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0 as u32);
    set(DWMWA_BORDER_COLOR, bgr(theme.border).0);
    STATE.with(|s| *s.borrow_mut() = Some(State { hwnd, edit, font: body, small, brush: CreateSolidBrush(bgr(theme.back)), theme, scale, options, area, monitor, note: String::new(), cancel: None, original: None, source: String::new() }));
    Ok(hwnd)
}

fn bgr(rgb: u32) -> COLORREF {
    COLORREF(rgb.swap_bytes() >> 8)
}

/// 量出 `text` 在 `width` 宽度里的高度和实际宽度。
unsafe fn measure(font: HFONT, text: &str, width: i32) -> (i32, i32) {
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    if wide.is_empty() {
        return (0, 0);
    }
    let dc = GetDC(None);
    let old = SelectObject(dc, font.into());
    let mut r = RECT { right: width, ..Default::default() };
    DrawTextW(dc, &mut wide, &mut r, DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL);
    SelectObject(dc, old);
    ReleaseDC(None, dc);
    (r.right, r.bottom)
}

/// 面板放在圈的下方，放不下就放上方；不超出显示器。
fn place(area: Rect, monitor: Rect, (w, h): (i32, i32), gap: i32) -> (i32, i32) {
    let below = area.bottom() + gap;
    let y = if below + h <= monitor.bottom() - gap { below } else { area.y - gap - h };
    let clamp = |v: i32, lo: i32, hi: i32| v.min(hi).max(lo);
    (clamp(area.x, monitor.x + gap, monitor.right() - w - gap), clamp(y, monitor.y + gap, monitor.bottom() - h - gap))
}

fn label(id: u16, translated: bool) -> &'static str {
    match id {
        COPY => t(keys::READ_COPY),
        TRANSLATE if translated => t(keys::READ_ORIGINAL),
        TRANSLATE => t(keys::READ_TRANSLATE),
        SEARCH => t(keys::READ_SEARCH),
        CANCEL => t(keys::COMMON_CANCEL),
        _ => "×",
    }
}

/// 按内容重新排布：说明、文字、按钮。
unsafe fn layout(hwnd: HWND) {
    let text = shown_text();
    let Some((edit, font, small, scale, area, monitor, note, busy, translated)) =
        with(|s| (s.edit, s.font, s.small, s.scale, s.area, s.monitor, s.note.clone(), s.cancel.is_some(), s.original.is_some()))
    else {
        return;
    };
    let px = |v: f64| (v * scale).round() as i32;
    let (pad, row, close) = (px(12.0), px(30.0), px(24.0));
    let line = measure(font, "Ag", px(400.0)).1;
    // 太窄显示不下按钮和说明，太宽不好读
    let inner = (area.w - 2 * pad).clamp(px(300.0), px(480.0)).min(monitor.w - 4 * pad);
    let scrollbar = px(18.0);
    let full_h = measure(font, &text, inner - scrollbar).1 + px(4.0);
    let text_h = if text.is_empty() { 0 } else { full_h.min(line * 10) };
    let note_h = measure(small, &note, inner - close).1.max(close);
    let has_text = text_h > 0 && !busy;
    let mut y = pad + note_h + px(6.0);
    let _ = SetWindowPos(edit, None, pad, y, inner, text_h, SWP_NOZORDER | SWP_NOACTIVATE | if text_h > 0 { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW });
    let _ = ShowScrollBar(edit, SB_VERT, full_h > text_h);
    if text_h > 0 {
        y += text_h + px(10.0);
    }
    let mut x = pad;
    for id in BUTTONS {
        let Ok(button) = GetDlgItem(Some(hwnd), id as i32) else { continue };
        let visible = match id {
            CLOSE => true,
            CANCEL => busy,
            _ => has_text,
        };
        let (bx, by, bw, bh) = if id == CLOSE {
            (pad + inner - close, pad, close, close)
        } else {
            (x, y, measure(font, label(id, translated), px(300.0)).0 + px(28.0), row)
        };
        let wide: Vec<u16> = label(id, translated).encode_utf16().chain([0]).collect();
        let _ = SetWindowTextW(button, PCWSTR(wide.as_ptr()));
        let _ = SetWindowPos(button, None, bx, by, bw, bh, SWP_NOZORDER | SWP_NOACTIVATE | if visible { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW });
        if visible && id != CLOSE {
            x += bw + px(8.0);
        }
    }
    let height = if busy || has_text { y + row + pad } else { y - px(6.0) + pad };
    let size = (inner + 2 * pad, height);
    let at = place(area, monitor, size, px(8.0));
    let _ = SetWindowPos(hwnd, None, at.0, at.1, size.0, size.1, SWP_NOZORDER | SWP_NOACTIVATE);
    let _ = InvalidateRect(Some(hwnd), None, true);
}

/// 说明那行文字。
unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut ps);
    let mut client = RECT::default();
    let _ = GetClientRect(hwnd, &mut client);
    with(|s| {
        FillRect(dc, &client, s.brush);
        let px = |v: f64| (v * s.scale).round() as i32;
        let (pad, close) = (px(12.0), px(24.0));
        let old = SelectObject(dc, s.small.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, bgr(s.theme.muted));
        let width = client.right - 2 * pad - close;
        let height = measure(s.small, &s.note, width).1;
        let top = pad + ((close - height) / 2).max(0);
        let mut r = RECT { left: pad, top, right: pad + width, bottom: client.bottom };
        // 空串的指针是悬空的，系统照样会去读
        if !s.note.is_empty() {
            DrawTextW(dc, &mut s.note.encode_utf16().collect::<Vec<_>>(), &mut r, DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL);
        }
        SelectObject(dc, old);
    });
    let _ = EndPaint(hwnd, &ps);
}

/// 自绘按钮：圆角底色，复制用强调色。
unsafe fn draw_button(item: &DRAWITEMSTRUCT) {
    let (w, h) = (item.rcItem.right - item.rcItem.left, item.rcItem.bottom - item.rcItem.top);
    if w <= 0 || h <= 0 {
        return;
    }
    let state = |flag: windows::Win32::UI::Controls::ODS_FLAGS| item.itemState.0 & flag.0 != 0;
    let (pressed, focused) = (state(ODS_SELECTED), state(ODS_FOCUS));
    with(|s| {
        let id = item.CtlID as u16;
        let (fill, text) = match id {
            COPY => (s.theme.accent, 0xFFFFFF),
            CLOSE => (s.theme.back, s.theme.muted),
            _ => (s.theme.button, s.theme.text),
        };
        let Some(mut dib) = Dib::new(w as u32, h as u32) else { return };
        if let Some(pm) = button_face((w as u32, h as u32), (6.0 * s.scale) as f32, s.theme, if pressed { s.theme.border } else { fill }, focused) {
            for (d, p) in dib.px().iter_mut().zip(pm.pixels()) {
                *d = u32::from(p.red()) << 16 | u32::from(p.green()) << 8 | u32::from(p.blue());
            }
        }
        let old = SelectObject(dib.dc, s.font.into());
        SetBkMode(dib.dc, TRANSPARENT);
        SetTextColor(dib.dc, bgr(if pressed { s.theme.text } else { text }));
        let mut r = RECT { left: 0, top: 0, right: w, bottom: h };
        DrawTextW(dib.dc, &mut label(id, s.original.is_some()).encode_utf16().collect::<Vec<_>>(), &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        SelectObject(dib.dc, old);
        let _ = BitBlt(item.hDC, item.rcItem.left, item.rcItem.top, w, h, Some(dib.dc), 0, 0, SRCCOPY);
    });
}

fn button_face((w, h): (u32, u32), radius: f32, theme: &Theme, fill: u32, focused: bool) -> Option<sk::Pixmap> {
    let color = |c: u32| sk::Color::from_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, 255);
    let mut pm = sk::Pixmap::new(w, h)?;
    pm.fill(color(theme.back));
    let shape = |inset: f32| {
        let (l, t, r, b, k) = (inset, inset, w as f32 - inset, h as f32 - inset, radius - inset);
        let mut p = sk::PathBuilder::new();
        p.move_to(l + k, t);
        p.line_to(r - k, t);
        p.quad_to(r, t, r, t + k);
        p.line_to(r, b - k);
        p.quad_to(r, b, r - k, b);
        p.line_to(l + k, b);
        p.quad_to(l, b, l, b - k);
        p.line_to(l, t + k);
        p.quad_to(l, t, l + k, t);
        p.close();
        p.finish()
    };
    let mut paint = sk::Paint { anti_alias: true, ..Default::default() };
    // 键盘焦点：外圈一道文字色的边
    if focused {
        paint.set_color(color(theme.muted));
        pm.fill_path(&shape(0.0)?, &paint, sk::FillRule::Winding, sk::Transform::identity(), None);
    }
    paint.set_color(color(fill));
    pm.fill_path(&shape(if focused { 1.5 } else { 0.0 })?, &paint, sk::FillRule::Winding, sk::Transform::identity(), None);
    Some(pm)
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => paint(hwnd),
        WM_ERASEBKGND => return LRESULT(1),
        WM_DRAWITEM => draw_button(&*(lp.0 as *const DRAWITEMSTRUCT)),
        WM_CTLCOLOREDIT => {
            let dc = HDC(wp.0 as *mut _);
            let Some(brush) = with(|s| {
                SetTextColor(dc, bgr(s.theme.text));
                SetBkColor(dc, bgr(s.theme.back));
                s.brush
            }) else {
                return DefWindowProcW(hwnd, msg, wp, lp);
            };
            return LRESULT(brush.0 as isize);
        }
        WM_COMMAND if (wp.0 >> 16) as u32 == BN_CLICKED && lp.0 != 0 => on_button(hwnd, wp.0 as u16),
        WM_DONE => {
            let done = Box::from_raw(lp.0 as *mut Done);
            // 点过取消后才到的结果不要
            if with(|s| s.cancel.is_some()) == Some(true) {
                on_done(hwnd, *done);
            }
        }
        // 点了外面，或切到别的程序
        WM_ACTIVATE if (wp.0 & 0xFFFF) as u32 == WA_INACTIVE => {
            let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        // 空白处按住可以拖动
        WM_NCHITTEST => {
            let hit = DefWindowProcW(hwnd, msg, wp, lp);
            return if hit.0 == HTCLIENT as isize { LRESULT(HTCAPTION as isize) } else { hit };
        }
        WM_DISPLAYCHANGE => layout(hwnd),
        WM_DESTROY => {
            if let Some(cancel) = with(|s| s.cancel.take()).flatten() {
                cancel.cancel();
            }
            PostQuitMessage(0);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

#[cfg(test)]
#[path = "panel_tests.rs"]
mod tests;
