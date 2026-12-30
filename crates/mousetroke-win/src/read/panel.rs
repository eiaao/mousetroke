//! 显示识别出的文字或大模型回答的面板：文字可以选中、改正，下面是复制、翻译、搜索，或复制、重新生成。
//! Esc 或点外面关闭；光标在补充要求里时，Esc 先离开输入框。
//!
//! 大模型每次重新生成的结果都留着，可以翻看；只在内存里，关掉面板就没有了。
//!
//! 每次一个窗口、一个线程；识别和大模型请求在另外的线程做，做完用消息交回来。
//! 关闭面板会取消还没完成的大模型请求。

use super::{cursor, markdown, rich, table, Image, Job};
use crate::http::Cancel;
use crate::labs::window::Dib;
use crate::llm;
use mousetroke_core::i18n::{keys, t, tf};
use mousetroke_core::llm::{with_more, Answer, Error};
use mousetroke_core::ocr::OcrEngine;
use mousetroke_core::snip::Rect;
use resvg::tiny_skia as sk;
use std::cell::RefCell;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Arc;
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmFlush, DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DWMWINDOWATTRIBUTE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{
    InitCommonControlsEx, SetWindowTheme, ShowScrollBar, DRAWITEMSTRUCT, EM_GETFIRSTVISIBLELINE, EM_GETLINECOUNT, EM_LINEFROMCHAR, EM_LINEINDEX, EM_LINESCROLL, EM_SETSEL, ICC_BAR_CLASSES, INITCOMMONCONTROLSEX, ODS_FOCUS, ODS_SELECTED, TOOLTIPS_CLASSW, TTF_IDISHWND, TTF_SUBCLASS, TTM_ADDTOOLW, TTM_POP,
    TTM_UPDATETIPTEXTW, TTS_ALWAYSTIP, TTS_NOPREFIX, TTTOOLINFOW,
};
use windows::Win32::UI::Controls::RichEdit::CHARRANGE;
use windows::Win32::UI::HiDpi::SystemParametersInfoForDpi;
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, GetFocus, GetKeyState, SetFocus, VK_CONTROL, VK_ESCAPE, VK_INSERT, VK_SHIFT, VK_TAB};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;

/// 后台任务完成；`lp` 是 `Box<Done>`。
const WM_DONE: u32 = WM_APP + 1;

const COPY: u16 = 101;
const TRANSLATE: u16 = 102;
const SEARCH: u16 = 103;
const CANCEL: u16 = 104;
const CLOSE: u16 = 105;
const AGAIN: u16 = 106;
/// 重新生成时的补充要求（输入框）。
const MORE: u16 = 107;
/// 截图：点一下在小图和大图之间切换。
const SHOT: u16 = 108;
/// 翻看前后的结果，在关闭按钮左边。
const PREV: u16 = 109;
const NEXT: u16 = 110;
const BUTTONS: [u16; 8] = [COPY, TRANSLATE, SEARCH, AGAIN, CANCEL, PREV, NEXT, CLOSE];

/// 现在开着的面板。
static CURRENT: AtomicIsize = AtomicIsize::new(0);

pub(super) enum Input {
    /// 直接读到的文字。
    Text(String),
    /// 要处理的截图。
    Image(Image),
}

enum Done {
    Recognized(Result<(String, OcrEngine), String>),
    Translated(Result<String, String>),
    Answered(Result<Answer, Error>),
}

/// 大模型的一条结果。
struct Reply {
    /// 用户改过的也记在这里。
    text: String,
    note: String,
}

/// 正文滚到了哪里、选中了什么。
struct View {
    body: HWND,
    selected: CHARRANGE,
    /// 最上面一行的第一个字；表格是滚动的距离。
    top: i32,
    /// 滚动位置，单位随控件。
    pos: POINT,
}

/// 颜色，0xRRGGBB。
struct Theme {
    back: u32,
    text: u32,
    muted: u32,
    border: u32,
    button: u32,
    accent: u32,
    link: u32,
}

const LIGHT: Theme = Theme { back: 0xFFFFFF, text: 0x17212B, muted: 0x5C6B7A, border: 0xCBD5DF, button: 0xEAEFF4, accent: 0x0077B6, link: 0x0077B6 };
const DARK: Theme = Theme { back: 0x1A2026, text: 0xE8EDF2, muted: 0x9AA8B5, border: 0x3A444E, button: 0x2A333C, accent: 0x1679B8, link: 0x5CB8E8 };

struct State {
    hwnd: HWND,
    edit: HWND,
    /// 回答是表格时盖在文字框的位置上；复制的仍是文字框里制表符分隔的原文。
    grid: HWND,
    /// 回答是 Markdown 时盖在文字框的位置上，第一次用到才创建；复制的仍是文字框里的原文。
    rich: HWND,
    /// 上次排版的文字、宽度，和内容的高度；不是 Markdown 时没有高度。
    formatted: (String, i32, Option<i32>),
    /// 普通文字上次排布的文字、宽度和高度。
    plain: (String, i32, i32),
    /// 正文现在用的是哪个控件：`edit`、`grid` 或 `rich`。
    body: HWND,
    /// 正文左上角，清空时在这里写“正在生成…”。
    body_at: (i32, i32),
    /// 补充要求的输入框和它的外框；只在大模型的面板上显示。
    more: HWND,
    more_box: Option<Rect>,
    font: HFONT,
    small: HFONT,
    brush: HBRUSH,
    theme: &'static Theme,
    scale: f64,
    job: Job,
    /// 交给大模型的截图，重新生成时再用。
    image: Option<Arc<Image>>,
    /// 圈的范围和所在显示器，面板放在圈旁边。
    area: Rect,
    monitor: Rect,
    /// 文字上方的说明：来源、进度或出错原因。
    note: String,
    /// 正在识别或翻译。
    cancel: Option<Cancel>,
    /// 第几次请求；取消后才到的旧结果按它认出来。
    request: usize,
    shot: Shot,
    /// 大模型的历次结果和正在看第几条。
    replies: Vec<Reply>,
    current: usize,
    /// 正在看还没生成好的那一条：正文空着，控件里仍是 `current` 那条，取消或失败时原样回来。
    blank: bool,
    /// 标题行右侧按钮占的宽度，和“2/3”的位置。
    head: i32,
    number: Option<(Rect, String)>,
    /// 用户拖动后面板的位置和大小，之后以左上角为准。
    dropped: Option<Rect>,
    /// 正在拖动时面板原来的位置；这时到的结果先放着，松手再显示。
    dragging: Option<Rect>,
    late: Option<Done>,
    /// 显示译文时记着原文和它的说明。
    original: Option<(String, String)>,
    /// 翻译前的说明。
    source: String,
}

/// 所发的截图，画在一个按钮上。
struct Shot {
    button: HWND,
    tip: HWND,
    small: Option<Picture>,
    /// 只在放大时有。
    big: Option<Picture>,
    zoomed: bool,
    /// 放大前正文的样子，和刚放大时最上面的字；放大后没滚动过，缩小就回到原来那里。
    view: Option<(View, i32)>,
    lens: Option<cursor::Lens>,
    /// 用鼠标点之前的焦点，点完还回去。
    focus: HWND,
}

/// 缩放好的截图和它的宽高。
type Picture = (Dib, (i32, i32));

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// 取状态。只在闭包里借用：改窗口时系统会给面板发消息，那时不能还借着。
fn with<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|s| s.borrow_mut().as_mut().map(f))
}

/// 关掉开着的面板，等它从屏幕上消失，接着截图才不会截到它。会等面板所在的线程，不能在引擎线程里调用。
pub(super) fn close_current() {
    let hwnd = CURRENT.swap(0, Ordering::SeqCst);
    if hwnd != 0 {
        unsafe {
            // 面板万一没有回应，最多等半秒
            if SendMessageTimeoutW(HWND(hwnd as *mut _), WM_CLOSE, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 500, None).0 == 0 {
                crate::log!("上一个面板没有及时关闭");
            }
            let _ = DwmFlush();
        }
    }
}

/// 打开面板并处理消息，直到关闭。
pub(super) fn show(job: Job, area: Rect, input: Input) -> Result<(), String> {
    unsafe {
        let hwnd = create(job, area)?;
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
        Input::Image(image) if with(|s| matches!(s.job, Job::Ask(_))) == Some(true) => {
            let Some((theme, scale, inner, button)) = with(|s| (s.theme, s.scale, inner_width(s.area, s.monitor, s.scale), s.shot.button)) else { return };
            let k = small_scale(&image, inner, scale);
            // 本来就是原始大小的不用放大，点它和点空白处一样
            let _ = EnableWindow(button, k < 1.0);
            let small = picture(&image, k, scale, theme);
            with(|s| {
                s.shot.small = small;
                s.image = Some(Arc::new(image));
            });
            generate(hwnd);
        }
        Input::Image(image) => {
            let Some(Job::Read { engine, .. }) = with(|s| s.job.clone()) else { return };
            work(hwnd, keys::READ_RECOGNIZING, move |cancel| Done::Recognized(crate::ocr::recognize_with(&image.bgra, image.w, image.h, engine, cancel)));
        }
    }
}

/// 把截图和要求发给大模型。
unsafe fn generate(hwnd: HWND) {
    let Some((Job::Ask(mut ask), Some(image), more)) = with(|s| (s.job.clone(), s.image.clone(), s.more)) else { return };
    with(|s| s.blank = !s.replies.is_empty());
    ask.prompt = with_more(&ask.prompt, &window_text(more));
    work(hwnd, keys::ASK_GENERATING, move |cancel| {
        let started = std::time::Instant::now();
        let result = llm::ready().and_then(|s| llm::ask(&s, &crate::ocr::llm_image(&image.bgra, image.w, image.h).map_err(|_| Error::BadReply)?, &ask, cancel));
        crate::log!("交给大模型：{}×{}，{}，{} ms", image.w, image.h, result.as_ref().map_or_else(|e| format!("{e:?}"), |_| "成功".into()), started.elapsed().as_millis());
        Done::Answered(result)
    });
}

/// 说明文字；大模型的回答前面加上要求的名称。
fn describe(job: &Job, note: &str) -> String {
    match job {
        Job::Read { .. } => note.into(),
        Job::Ask(ask) => join(&tf(keys::ASK_TITLE, &[("name", &ask.name)]), note),
    }
}

/// 两行说明，空的那行不占地方。
fn join(first: &str, second: &str) -> String {
    [first, second].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n")
}

/// 在后台线程做 `job`，完成后把结果交回面板。
unsafe fn work(hwnd: HWND, note: &'static str, job: impl FnOnce(&Cancel) -> Done + Send + 'static) {
    let cancel = Cancel::default();
    let Some(request) = with(|s| {
        s.note = describe(&s.job, if s.blank { "" } else { t(note) });
        s.cancel = Some(cancel.clone());
        s.request += 1;
        s.request
    }) else {
        return;
    };
    layout(hwnd);
    // 按下的按钮或正文藏起来了，焦点不能留在上面
    let focus = GetFocus();
    if focus == hwnd || !focus.is_invalid() && !shows(focus) {
        focus_first();
    }
    let target = hwnd.0 as isize;
    let spawned = std::thread::Builder::new().name("read-text-work".into()).spawn(move || {
        let done = Box::into_raw(Box::new(job(&cancel)));
        // 面板已关闭就收回结果
        if cancel.cancelled() || PostMessageW(Some(HWND(target as *mut _)), WM_DONE, WPARAM(request), LPARAM(done as isize)).is_err() {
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
        // 退回之前的结果时，它自己的说明也要留着
        let kept = s.replies.get(s.current).filter(|_| text.is_none()).map_or("", |r| &r.note);
        s.note = describe(&s.job, &join(&note, kept));
        s.cancel = None;
        s.blank = false;
        s.edit
    }) else {
        return;
    };
    if let Some(text) = text {
        set_text(edit, text);
    }
    layout(hwnd);
    settle_focus(hwnd);
}

unsafe fn set_text(edit: HWND, text: &str) {
    with(|s| s.shot.view = None);
    // 编辑框的换行是 \r\n；\0 会截断后面的文字
    let text: Vec<u16> = text.replace('\0', "").replace("\r\n", "\n").replace('\n', "\r\n").encode_utf16().chain([0]).collect();
    let _ = SetWindowTextW(edit, PCWSTR(text.as_ptr()));
}

/// 正在写补充要求，或键盘停在截图、翻页按钮上，就不抢走焦点。
unsafe fn settle_focus(hwnd: HWND) {
    let focus = GetFocus();
    let pager = [PREV, NEXT].iter().any(|id| GetDlgItem(Some(hwnd), *id as i32) == Ok(focus));
    if !shows(focus) || !pager && with(|s| [s.more, s.shot.button].contains(&focus)) != Some(true) {
        focus_first();
    }
}

/// 控件没有藏起来；面板自己还没显示时也算。
unsafe fn shows(hwnd: HWND) -> bool {
    GetWindowLongPtrW(hwnd, GWL_STYLE) & WS_VISIBLE.0 as isize != 0
}

/// 一共有几条结果（算上正在生成的）、正在看第几条，从 0 数。
fn pages(s: &State) -> (usize, usize) {
    let waiting = s.cancel.is_some() && !s.replies.is_empty();
    (s.replies.len() + waiting as usize, if s.blank { s.replies.len() } else { s.current })
}

/// 记下用户在文字框里改过的。
unsafe fn keep_edits() {
    let Some(edit) = with(|s| s.edit) else { return };
    let text = window_text(edit);
    with(|s| {
        let current = s.current;
        if let Some(reply) = s.replies.get_mut(current) {
            reply.text = text;
        }
    });
}

/// 翻到前一条或后一条结果；不影响正在生成的。
unsafe fn flip(hwnd: HWND, back: bool) {
    let Some((total, at)) = with(|s| pages(s)) else { return };
    let to = if back { at.checked_sub(1) } else { Some(at + 1).filter(|to| *to < total) };
    let Some(to) = to else { return };
    keep_edits();
    let changed = with(|s| {
        s.blank = to == s.replies.len();
        let text = (!s.blank && to != s.current).then(|| s.replies[to].text.clone());
        if !s.blank {
            s.current = to;
        }
        let note = match s.cancel {
            _ if s.blank => String::new(),
            Some(_) => join(t(keys::ASK_GENERATING), &s.replies[to].note),
            None => s.replies[to].note.clone(),
        };
        s.note = describe(&s.job, &note);
        text.map(|text| (s.edit, text))
    });
    if let Some((edit, text)) = changed.flatten() {
        set_text(edit, &text);
    }
    layout(hwnd);
    settle_focus(hwnd);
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
        Done::Answered(Ok(answer)) if answer.text.trim().is_empty() => finish(hwnd, t(keys::ASK_EMPTY).into(), None),
        Done::Answered(Ok(answer)) => {
            let note = if answer.cut { t(keys::ASK_CUT).to_string() } else { String::new() };
            let text = answer.raw.unwrap_or(answer.text);
            keep_edits();
            with(|s| {
                s.replies.push(Reply { text: text.clone(), note: note.clone() });
                s.current = s.replies.len() - 1;
            });
            finish(hwnd, note, Some(&text));
        }
        Done::Answered(Err(e)) => finish(hwnd, e.message(), None),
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
        // 可能还在生成，只换说明
        COPY => {
            with(|s| s.note = describe(&s.job, &tf(keys::OCR_FAILED, &[("error", "Copy to clipboard")])));
            layout(hwnd);
        }
        TRANSLATE => {
            if let Some((note, original)) = with(|s| s.original.take()).flatten() {
                return finish(hwnd, note, Some(&original));
            }
            let Some(Job::Read { engine, links }) = with(|s| s.job.clone()) else { return };
            // 选了大模型并且它能翻译时直接显示译文，否则打开翻译网页
            let settings = (engine == OcrEngine::Llm).then(|| llm::load().settings().ok()).flatten().filter(|s| !s.ocr_only);
            if let Some(settings) = settings {
                with(|s| s.source = s.note.clone());
                work(hwnd, keys::READ_TRANSLATING, move |cancel| Done::Translated(llm::translate(&settings, &text, links.language, cancel).map_err(|e| e.message())));
            } else {
                open(hwnd, &links.translate_url, &text, false);
            }
        }
        SEARCH => {
            let Some(Job::Read { links, .. }) = with(|s| s.job.clone()) else { return };
            open(hwnd, &links.search_url, &text.split_whitespace().collect::<Vec<_>>().join(" "), true);
        }
        AGAIN => generate(hwnd),
        SHOT => zoom(hwnd),
        PREV | NEXT => flip(hwnd, id == PREV),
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

/// 截图在小图和大图之间切换。
unsafe fn zoom(hwnd: HWND) {
    let before = view();
    let Some((button, tip, zoomed)) = with(|s| {
        s.shot.zoomed = !s.shot.zoomed;
        (s.shot.button, s.shot.tip, s.shot.zoomed)
    }) else {
        return;
    };
    let hint = t(if zoomed { keys::ASK_ZOOM_OUT } else { keys::ASK_ZOOM_IN });
    set_hint(hwnd, button, tip, TTM_UPDATETIPTEXTW, hint);
    SendMessageW(tip, TTM_POP, None, None);
    layout(hwnd);
    if zoomed {
        let top = view().top;
        with(|s| s.shot.view = Some((before, top)));
    } else if let Some((home, top)) = with(|s| s.shot.view.take()).flatten() {
        if home.body == before.body && top == before.top {
            scroll_back(&home);
        }
    }
}

/// 正文现在滚到了哪里、选中了什么。
unsafe fn view() -> View {
    let Some((body, edit, grid)) = with(|s| (s.body, s.edit, s.grid)) else { return View { body: HWND::default(), selected: CHARRANGE::default(), top: 0, pos: POINT::default() } };
    if body == grid {
        let pos = POINT { x: table::info(grid, SB_HORZ).nPos, y: table::info(grid, SB_VERT).nPos };
        return View { body, selected: CHARRANGE::default(), top: pos.y, pos };
    }
    let first = SendMessageW(body, EM_GETFIRSTVISIBLELINE, None, None).0;
    let top = SendMessageW(body, EM_LINEINDEX, Some(WPARAM(first as usize)), None).0 as i32;
    if body == edit {
        // 改大小不影响文字框里选中的
        View { body, selected: CHARRANGE::default(), top, pos: POINT { x: 0, y: first as i32 } }
    } else {
        View { body, selected: rich::selection(body), top, pos: rich::scroll_pos(body) }
    }
}

/// 宽度没变时，回到原来的滚动位置。
unsafe fn scroll_back(view: &View) {
    let Some((edit, grid)) = with(|s| (s.edit, s.grid)) else { return };
    if view.body == edit {
        scroll_edit(edit, view.pos.y);
    } else if view.body == grid {
        table::scroll_to(grid, SB_HORZ, view.pos.x);
        table::scroll_to(grid, SB_VERT, view.pos.y);
    } else {
        rich::set_scroll_pos(view.body, view.pos);
    }
}

/// 让第 `line` 行在最上面。
unsafe fn scroll_edit(edit: HWND, line: i32) {
    let first = SendMessageW(edit, EM_GETFIRSTVISIBLELINE, None, None).0;
    SendMessageW(edit, EM_LINESCROLL, None, Some(LPARAM(line as isize - first)));
}

/// 鼠标停在截图上时的提示；按钮的文字也用它，读屏软件会念。
unsafe fn set_hint(hwnd: HWND, button: HWND, tip: HWND, message: u32, hint: &str) {
    let mut hint: Vec<u16> = hint.encode_utf16().chain([0]).collect();
    let _ = SetWindowTextW(button, PCWSTR(hint.as_ptr()));
    // 新系统才有的最后一项不算在大小里，旧版控件也认
    let info = TTTOOLINFOW { cbSize: std::mem::offset_of!(TTTOOLINFOW, lpReserved) as u32, uFlags: TTF_IDISHWND | TTF_SUBCLASS, hwnd, uId: button.0 as usize, lpszText: PWSTR(hint.as_mut_ptr()), ..Default::default() };
    SendMessageW(tip, message, None, Some(LPARAM(&info as *const _ as isize)));
}

unsafe fn window_rect(hwnd: HWND) -> Rect {
    let mut r = RECT::default();
    let _ = GetWindowRect(hwnd, &mut r);
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

/// 面板所在的显示器，和它除去任务栏的部分。
unsafe fn monitor_of(hwnd: HWND) -> (Rect, Rect) {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info);
    let rect = |r: RECT| Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top);
    (rect(info.rcMonitor), rect(info.rcWork))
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
    // 开头的制表符留着：表格第一格可能是空的
    window_text(edit).trim_matches([' ', '\r', '\n']).to_string()
}

unsafe fn window_text(hwnd: HWND) -> String {
    let mut text = vec![0u16; GetWindowTextLengthW(hwnd) as usize + 1];
    let n = GetWindowTextW(hwnd, &mut text) as usize;
    String::from_utf16_lossy(&text[..n])
}

/// 键盘：Esc 先缩小截图，再按关闭，Tab 切换按钮，Ctrl+A 全选；补充要求里回车重新生成、Esc 离开输入框。返回是否已处理。
/// 输入法选字时的按键是 `VK_PROCESSKEY`，不会走到这里的回车和 Esc。
unsafe fn on_key(hwnd: HWND, msg: &MSG) -> bool {
    let in_rich = with(|s| s.rich) == Some(msg.hwnd);
    // RichEdit 没有自带的右键菜单
    if in_rich && msg.message == WM_RBUTTONUP {
        copy_menu(hwnd, msg);
        return true;
    }
    if msg.message != WM_KEYDOWN {
        return false;
    }
    let down = |key: u16| GetKeyState(key as i32) < 0;
    let in_more = with(|s| s.more) == Some(msg.hwnd);
    let in_edit = with(|s| s.edit) == Some(msg.hwnd);
    // 按住不放时重复的回车、Esc 不算：取消后焦点会落到“重新生成”上，不能接着又按下它
    let key = msg.wParam.0 as u16;
    if msg.lParam.0 & 1 << 30 != 0 && (key == VK_ESCAPE.0 || key == 0x0D && !in_edit) {
        return true;
    }
    match msg.wParam.0 as u16 {
        k if in_more && k == VK_ESCAPE.0 => focus_first(),
        // RichEdit 自己复制会带上颜色，深色面板的白字贴到别处看不见
        k if in_rich && down(VK_CONTROL.0) && (k == 0x43 || k == VK_INSERT.0) => copy_selected(msg.hwnd),
        0x0D if in_rich => {}
        0x0D if in_more => {
            if with(|s| s.cancel.is_none()) == Some(true) && !window_text(msg.hwnd).trim().is_empty() {
                generate(hwnd);
            }
        }
        k if k == VK_ESCAPE.0 && with(|s| s.shot.zoomed) == Some(true) => zoom(hwnd),
        k if k == VK_ESCAPE.0 => {
            let _ = DestroyWindow(hwnd);
        }
        k if k == VK_TAB.0 => {
            if let Ok(next) = GetNextDlgTabItem(hwnd, Some(GetFocus()), down(VK_SHIFT.0)) {
                let _ = SetFocus(Some(next));
            }
        }
        0x41 if down(VK_CONTROL.0) && (in_more || in_edit) => {
            SendMessageW(msg.hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        }
        // 焦点在按钮上时，回车和空格一样是按下按钮
        0x0D if !in_edit && msg.hwnd != hwnd => {
            SendMessageW(msg.hwnd, BM_CLICK, None, None);
        }
        _ => return false,
    }
    true
}

unsafe fn copy_selected(rich: HWND) {
    let text = rich::selected(rich);
    if !text.is_empty() {
        crate::input::set_clipboard_text(&text);
    }
}

unsafe fn copy_menu(hwnd: HWND, msg: &MSG) {
    let Ok(menu) = CreatePopupMenu() else { return };
    let label: Vec<u16> = t(keys::READ_COPY).encode_utf16().chain([0]).collect();
    let enabled = if rich::selected(msg.hwnd).is_empty() { MF_GRAYED } else { MF_ENABLED };
    let _ = AppendMenuW(menu, MF_STRING | enabled, 1, PCWSTR(label.as_ptr()));
    if TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY, msg.pt.x, msg.pt.y, None, hwnd, None).as_bool() {
        copy_selected(msg.hwnd);
    }
    let _ = DestroyMenu(menu);
}

/// 焦点放在第一个能用的按钮上：文字框里不闪光标，回车就能复制。
unsafe fn focus_first() {
    let Some(hwnd) = with(|s| s.hwnd) else { return };
    let first = BUTTONS.iter().filter_map(|id| GetDlgItem(Some(hwnd), *id as i32).ok()).find(|b| shows(*b));
    let _ = SetFocus(first);
}

unsafe fn create(job: Job, area: Rect) -> Result<HWND, String> {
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
    // 排在最前面，Tab 的顺序和看到的一样
    let button = CreateWindowExW(Default::default(), w!("BUTTON"), None, WS_CHILD | WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32), 0, 0, 10, 10, Some(hwnd), Some(HMENU(SHOT as usize as *mut _)), Some(instance), None).map_err(|e| e.to_string())?;
    let _ = SetWindowSubclass(button, Some(shot_proc), 0, 0);
    let _ = InitCommonControlsEx(&INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_BAR_CLASSES });
    // 随面板一起销毁；创建失败只是没有提示
    let tip = CreateWindowExW(WS_EX_TOPMOST, TOOLTIPS_CLASSW, None, WS_POPUP | WINDOW_STYLE(TTS_ALWAYSTIP | TTS_NOPREFIX), 0, 0, 0, 0, Some(hwnd), None, Some(instance), None).unwrap_or_default();
    SendMessageW(tip, WM_SETFONT, Some(WPARAM(small.0 as usize)), None);
    if dark {
        let _ = SetWindowTheme(tip, w!("DarkMode_Explorer"), None);
    }
    set_hint(hwnd, button, tip, TTM_ADDTOOLW, t(keys::ASK_ZOOM_IN));
    let style = WINDOW_STYLE(ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32 | ES_WANTRETURN as u32);
    let edit = CreateWindowExW(Default::default(), w!("EDIT"), None, WS_CHILD | WS_VSCROLL | WS_TABSTOP | style, 0, 0, 10, 10, Some(hwnd), None, Some(instance), None).map_err(|e| e.to_string())?;
    SendMessageW(edit, WM_SETFONT, Some(WPARAM(body.0 as usize)), None);
    // 默认上限 3 万字，放开
    SendMessageW(edit, windows::Win32::UI::Controls::EM_LIMITTEXT, Some(WPARAM(0)), None);
    if dark {
        let _ = SetWindowTheme(edit, w!("DarkMode_Explorer"), None);
    }
    let grid = table::create(hwnd, dark)?;
    let more = CreateWindowExW(Default::default(), w!("EDIT"), None, WS_CHILD | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32), 0, 0, 10, 10, Some(hwnd), Some(HMENU(MORE as usize as *mut _)), Some(instance), None).map_err(|e| e.to_string())?;
    SendMessageW(more, WM_SETFONT, Some(WPARAM(body.0 as usize)), None);
    let _ = SetWindowSubclass(more, Some(more_proc), 0, 0);
    for id in BUTTONS {
        let button = CreateWindowExW(Default::default(), w!("BUTTON"), None, WS_CHILD | WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32), 0, 0, 10, 10, Some(hwnd), Some(HMENU(id as usize as *mut _)), Some(instance), None).map_err(|e| e.to_string())?;
        if [PREV, NEXT].contains(&id) {
            set_hint(hwnd, button, tip, TTM_ADDTOOLW, label(id, false));
        }
    }
    let lens = cursor::Lens::new(scale).inspect_err(|e| crate::log!("创建放大镜光标失败：{e}")).ok();
    // Windows 11 的圆角和边框颜色；旧系统不认，忽略
    let set = |attribute: DWMWINDOWATTRIBUTE, value: u32| {
        let _ = DwmSetWindowAttribute(hwnd, attribute, (&value as *const u32).cast(), 4);
    };
    set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0 as u32);
    set(DWMWA_BORDER_COLOR, bgr(theme.border).0);
    STATE.with(|s| *s.borrow_mut() = Some(State { hwnd, edit, grid, rich: HWND::default(), formatted: Default::default(), plain: Default::default(), body: edit, body_at: (0, 0), more, more_box: None, font: body, small, brush: CreateSolidBrush(bgr(theme.back)), theme, scale, job, image: None, area, monitor, note: String::new(), cancel: None, request: 0, shot: Shot { button, tip, small: None, big: None, zoomed: false, view: None, lens, focus: HWND::default() }, replies: vec![], current: 0, blank: false, head: 0, number: None, dropped: None, dragging: None, late: None, original: None, source: String::new() }));
    Ok(hwnd)
}

pub(super) fn bgr(rgb: u32) -> COLORREF {
    COLORREF(rgb.swap_bytes() >> 8)
}

/// 量出 `text` 在 `width` 宽度里的高度和实际宽度。
pub(super) unsafe fn measure(font: HFONT, text: &str, width: i32) -> (i32, i32) {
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
        AGAIN => t(keys::ASK_REGENERATE),
        CANCEL => t(keys::COMMON_CANCEL),
        PREV => t(keys::ASK_PREVIOUS),
        NEXT => t(keys::ASK_NEXT),
        _ => "×",
    }
}

/// `text` 是 Markdown 时排好格式，返回内容的高度。
unsafe fn format(hwnd: HWND, text: &str, inner: i32, margin: i32) -> Option<i32> {
    // 没变就不重排，滚动位置和选中的文字都还在
    if let Some(height) = with(|s| (s.formatted.0 == text && s.formatted.1 == inner).then_some(s.formatted.2)).flatten() {
        return height;
    }
    let height = markdown::parse(text).and_then(|blocks| {
        let (rich, edit, font, scale, theme) = with(|s| (s.rich, s.edit, s.font, s.scale, s.theme))?;
        let rich = if rich.is_invalid() {
            let rich = rich::create(hwnd, font, bgr(theme.back)).inspect_err(|e| crate::log!("创建格式文字框失败：{e}")).ok()?;
            // Tab 的顺序跟着文字框
            let _ = SetWindowPos(rich, Some(edit), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            with(|s| s.rich = rich);
            rich
        } else {
            rich
        };
        Some(rich::set(rich, &blocks, (inner, inner - margin), font, scale, [theme.text, theme.muted, theme.button, theme.border, theme.link]))
    });
    with(|s| s.formatted = (text.into(), inner, height));
    height
}

/// 普通文字在 `width` 宽的文字框里有多高，由控件自己换行。
unsafe fn plain_height(edit: HWND, text: &str, width: i32, line: i32) -> i32 {
    if let Some(height) = with(|s| (s.plain.0 == text && s.plain.1 == width).then_some(s.plain.2)).flatten() {
        return height;
    }
    let _ = ShowScrollBar(edit, SB_VERT, false);
    let _ = SetWindowPos(edit, None, 0, 0, width, line, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
    let height = SendMessageW(edit, EM_GETLINECOUNT, None, None).0 as i32 * line;
    with(|s| s.plain = (text.into(), width, height));
    height
}

/// 用户把面板放在了 `dropped`：左上角不动；变大后超出工作区，或原来就比工作区大时，才挪到刚好放得下。
fn fit(dropped: Rect, (w, h): (i32, i32), work: Rect) -> (i32, i32) {
    let axis = |at: i32, was: i32, now: i32, from: i32, to: i32| if now <= was && was <= to - from { at } else { at.min(to - now).max(from) };
    (axis(dropped.x, dropped.w, w, work.x, work.right()), axis(dropped.y, dropped.h, h, work.y, work.bottom()))
}

/// 正文最多多高，标题、截图和 `rows` 排控件才都在工作区里；`above` 是说明和截图的高度。
fn body_room(work_h: i32, above: i32, rows: i32, scale: f64) -> i32 {
    let px = |v: f64| (v * scale).round() as i32;
    // 工作区上下和两排控件之间各空 8，面板上下边距各 12，说明下面 6，正文下面 10
    work_h - 2 * px(8.0) - 2 * px(12.0) - above - px(6.0) - px(10.0) - rows * px(30.0) - (rows - 1) * px(8.0)
}

/// 面板里文字的宽度：太窄显示不下按钮和说明，太宽不好读。
fn inner_width(area: Rect, monitor: Rect, scale: f64) -> i32 {
    let px = |v: f64| (v * scale).round() as i32;
    (area.w - 2 * px(12.0)).clamp(px(300.0), px(480.0)).min(monitor.w - 4 * px(12.0))
}

/// 按内容重新排布：说明、文字、按钮。
unsafe fn layout(hwnd: HWND) {
    let text = shown_text();
    let before = view();
    let Some((edit, grid, font, small, scale, theme, area, monitor, note, busy, translated, ask)) =
        with(|s| (s.edit, s.grid, s.font, s.small, s.scale, s.theme, s.area, s.monitor, s.note.clone(), s.cancel.is_some(), s.original.is_some(), matches!(s.job, Job::Ask(_))))
    else {
        return;
    };
    let Some((blank, (total, page), dropped, laid)) = with(|s| (s.blank, pages(s), s.dropped, (s.formatted.0 == text, s.formatted.1))) else { return };
    let px = |v: f64| (v * scale).round() as i32;
    let (pad, row, close) = (px(12.0), px(30.0), px(24.0));
    let line = measure(font, "Ag", px(400.0)).1;
    let mut inner = inner_width(area, monitor, scale);
    let gap = px(8.0);
    let number = format!("{}/{total}", page + 1);
    let number_w = measure(small, &number, px(100.0)).0 + px(4.0);
    let head = close + if total > 1 { 2 * close + number_w } else { 0 };
    let note_height = |inner: i32| measure(small, &note, inner - head).1.max(close);
    let work = monitor_of(hwnd).1;
    let (button, zoomed) = with(|s| (s.shot.button, s.shot.zoomed)).unwrap_or_default();
    if zoomed {
        // 大图不太宽也不太高，下面至少留五行正文；再把正文放宽到和它一样
        let room = body_room(work.h, note_height(inner) + gap, 2, scale) - line * 5;
        enlarge((px(960.0).min(work.w - 2 * gap - 2 * pad), (work.h * 45 / 100).min(room)));
    }
    let shot = with(|s| {
        if !zoomed {
            s.shot.big = None;
        }
        s.shot.big.as_ref().or(s.shot.small.as_ref()).map(|(_, size)| *size)
    })
    .flatten();
    inner = inner.max(shot.map_or(0, |(w, _)| w));
    let scrollbar = px(18.0);
    let cells = mousetroke_core::llm::table(&text).filter(|_| ask).map(|t| table::Grid::new(&t, font, scale, [theme.back, theme.button, theme.border, theme.text]));
    let formatted = if ask && cells.is_none() { format(hwnd, &text, inner, px(6.0)) } else { None };
    let (inner, full_h, mut text_h) = if let Some(cells) = &cells {
        let (w, h) = cells.size();
        // 表格宽就把面板放宽一些，还放不下就左右滚动
        let inner = inner.max((w + scrollbar).min(px(640.0)).min(monitor.w - 4 * pad));
        (inner, h, h.min(line * 14) + if w > inner { scrollbar } else { 0 })
    } else if let Some(h) = formatted {
        (inner, h, h.min(line * 14))
    } else {
        let full_h = plain_height(edit, &text, inner, line) + px(4.0);
        (inner, full_h, if text.is_empty() { 0 } else { full_h.min(line * if ask { 14 } else { 10 }) })
    };
    if blank {
        text_h = text_h.max(line);
    }
    let note_h = note_height(inner);
    let has_text = text_h > 0 && !blank;
    let width = |id: u16| measure(font, label(id, translated), px(300.0)).0 + px(28.0);
    let Some((more, shown)) = with(|s| (s.more, s.more_box.is_some())) else { return };
    // 第一次生成时还用不上；显示过就一直在，生成中也能接着写
    let has_more = ask && (!busy || shown);
    // 按钮旁边放得下提示文字就放一行，否则单独占一行；生成中按钮变了，行数不变
    let copy = if text_h > 0 { width(COPY) + gap } else { 0 };
    let own_row = has_more && inner - copy - width(AGAIN) - gap < measure(font, t(keys::ASK_MORE_PH), px(400.0)).0 + px(24.0);
    let mut y = pad + note_h + px(6.0);
    let show_shot = if shot.is_some() { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW };
    let (shot_w, shot_h) = shot.unwrap_or_default();
    let _ = SetWindowPos(button, None, pad, y, shot_w, shot_h, SWP_NOZORDER | SWP_NOACTIVATE | show_shot);
    let shot_room = if shot.is_some() { shot_h + gap } else { 0 };
    y += shot_room;
    text_h = text_h.min(body_room(work.h, note_h + shot_room, 1 + own_row as i32, scale).max(line));
    // 滚动条贴着面板右边缘，不占正文的宽度
    let bar = full_h > text_h;
    let body_w = inner + if bar { pad } else { 0 };
    let show = |on: bool| SWP_NOZORDER | SWP_NOACTIVATE | if on { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW };
    let _ = SetWindowPos(edit, None, pad, y, body_w, text_h, show(has_text && cells.is_none() && formatted.is_none()));
    let _ = SetWindowPos(grid, None, pad, y, body_w, text_h, show(cells.is_some() && !blank));
    if let Some(rich) = with(|s| s.rich).filter(|r| !r.is_invalid()) {
        rich::keep_scroll(rich, || {
            let _ = SetWindowPos(rich, None, pad, y, body_w, text_h, show(formatted.is_some() && !blank));
        });
        // 放在最后：滚动过的滚动条又会变回浅色
        rich::show_bar(rich, bar, std::ptr::eq(theme, &DARK));
    }
    let body = if cells.is_some() { grid } else if formatted.is_some() { with(|s| s.rich).unwrap_or_default() } else { edit };
    if let Some(cells) = cells {
        table::set(grid, cells);
    }
    let _ = ShowScrollBar(edit, SB_VERT, bar);
    // 宽度变了会重新换行，让刚才最上面的字仍在最上面
    if body == before.body && body == edit {
        scroll_edit(edit, SendMessageW(edit, EM_LINEFROMCHAR, Some(WPARAM(before.top as usize)), None).0 as i32);
    } else if body == before.body && body != edit && body != grid && laid.0 && laid.1 != inner {
        rich::restore(body, before.selected, before.top);
    }
    with(|s| (s.body, s.body_at) = (body, (pad, y)));
    if text_h > 0 {
        y += text_h + px(10.0);
    }
    let more_box = has_more.then(|| {
        if !own_row {
            let left = if blank || text_h == 0 { 0 } else { copy };
            let last = width(if busy { CANCEL } else { AGAIN });
            Rect::new(pad + left, y, inner - left - last - gap, row)
        } else {
            y += row + gap;
            Rect::new(pad, y - row - gap, inner, row)
        }
    });
    let left = pad + inner - head;
    let number = (total > 1).then(|| (Rect::new(left + close, pad, number_w, close), number));
    with(|s| (s.more_box, s.head, s.number) = (more_box, head, number));
    let field = more_box.unwrap_or_default();
    let _ = SetWindowPos(more, None, field.x + px(10.0), field.y + (row - line) / 2, field.w - px(20.0), line, show(more_box.is_some()));
    let mut x = pad;
    for id in BUTTONS {
        let Ok(button) = GetDlgItem(Some(hwnd), id as i32) else { continue };
        // 输入框和按钮同一行时，后面的按钮排在它右边
        if id == AGAIN && more_box.is_some_and(|b| b.y == y) {
            x = field.right() + gap;
        }
        let visible = match id {
            CLOSE => true,
            CANCEL => busy,
            AGAIN => ask && !busy,
            TRANSLATE | SEARCH => has_text && !ask && !busy,
            PREV | NEXT => total > 1,
            _ => has_text && (ask || !busy),
        };
        let corner = match id {
            CLOSE => Some(inner - close),
            PREV => Some(inner - head),
            NEXT => Some(inner - 2 * close),
            _ => None,
        };
        let (bx, by, bw, bh) = corner.map_or_else(|| (x, y, width(id), row), |x| (pad + x, pad, close, close));
        let wide: Vec<u16> = label(id, translated).encode_utf16().chain([0]).collect();
        let _ = SetWindowTextW(button, PCWSTR(wide.as_ptr()));
        let _ = SetWindowPos(button, None, bx, by, bw, bh, SWP_NOZORDER | SWP_NOACTIVATE | if visible { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW });
        if corner.is_some() {
            // 到头时颜色变淡
            let _ = InvalidateRect(Some(button), None, false);
        } else if visible {
            x += bw + gap;
        }
    }
    let height = if busy || text_h > 0 || ask { y + row + pad } else { y - px(6.0) + pad };
    let size = (inner + 2 * pad, height);
    let inside = |r: Rect| (r.x.min(work.right() - gap - size.0).max(work.x + gap), r.y.min(work.bottom() - gap - size.1).max(work.y + gap));
    let at = match dropped {
        Some(dropped) => fit(dropped, size, work),
        // 从现在的位置展开，放不下才挪
        None if zoomed => inside(window_rect(hwnd)),
        None => place(area, monitor, size, gap),
    };
    let _ = SetWindowPos(hwnd, None, at.0, at.1, size.0, size.1, SWP_NOZORDER | SWP_NOACTIVATE);
    let _ = InvalidateRect(Some(hwnd), None, true);
}

/// 说明那行文字和补充要求的外框。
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
        let width = client.right - 2 * pad - s.head;
        let height = measure(s.small, &s.note, width).1;
        let top = pad + ((close - height) / 2).max(0);
        let mut r = RECT { left: pad, top, right: pad + width, bottom: client.bottom };
        // 空串的指针是悬空的，系统照样会去读
        if !s.note.is_empty() {
            DrawTextW(dc, &mut s.note.encode_utf16().collect::<Vec<_>>(), &mut r, DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL);
        }
        if let Some((b, number)) = &s.number {
            let mut r = RECT { left: b.x, top: b.y, right: b.right(), bottom: b.bottom() };
            DrawTextW(dc, &mut number.encode_utf16().collect::<Vec<_>>(), &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        }
        if s.blank {
            SelectObject(dc, s.font.into());
            let mut r = RECT { left: s.body_at.0, top: s.body_at.1, right: client.right - pad, bottom: client.bottom };
            DrawTextW(dc, &mut t(keys::ASK_GENERATING).encode_utf16().collect::<Vec<_>>(), &mut r, DT_SINGLELINE | DT_NOPREFIX);
        }
        SelectObject(dc, old);
        if let Some(b) = s.more_box {
            let edge = if GetFocus() == s.more { (s.theme.accent, 1.5) } else { (s.theme.border, 1.0) };
            if let (Some(mut dib), Some(pm)) = (Dib::new(b.w as u32, b.h as u32), button_face((b.w as u32, b.h as u32), (6.0 * s.scale) as f32, s.theme, s.theme.back, Some(edge))) {
                blit(&mut dib, &pm);
                let _ = BitBlt(dc, b.x, b.y, b.w, b.h, Some(dib.dc), 0, 0, SRCCOPY);
            }
        }
    });
    let _ = EndPaint(hwnd, &ps);
}

fn blit(dib: &mut Dib, pm: &sk::Pixmap) {
    for (d, p) in dib.px().iter_mut().zip(pm.pixels()) {
        *d = u32::from(p.red()) << 16 | u32::from(p.green()) << 8 | u32::from(p.blue());
    }
}

/// 自绘按钮：圆角底色，复制用强调色。
unsafe fn draw_button(item: &DRAWITEMSTRUCT) {
    let (w, h) = (item.rcItem.right - item.rcItem.left, item.rcItem.bottom - item.rcItem.top);
    if w <= 0 || h <= 0 {
        return;
    }
    let state = |flag: windows::Win32::UI::Controls::ODS_FLAGS| item.itemState.0 & flag.0 != 0;
    let (pressed, focused) = (state(ODS_SELECTED), state(ODS_FOCUS));
    if item.CtlID as u16 == SHOT {
        with(|s| {
            let Some((dib, _)) = s.shot.big.as_ref().or(s.shot.small.as_ref()) else { return };
            let _ = BitBlt(item.hDC, 0, 0, w, h, Some(dib.dc), 0, 0, SRCCOPY);
            if focused {
                let (line, corner) = ((2.0 * s.scale).round() as i32, (12.0 * s.scale).round() as i32);
                let pen = CreatePen(PS_INSIDEFRAME, line, bgr(s.theme.accent));
                let old = (SelectObject(item.hDC, pen.into()), SelectObject(item.hDC, GetStockObject(NULL_BRUSH)));
                let _ = RoundRect(item.hDC, 0, 0, w, h, corner, corner);
                SelectObject(item.hDC, old.0);
                SelectObject(item.hDC, old.1);
                let _ = DeleteObject(pen.into());
            }
        });
        return;
    }
    with(|s| {
        let id = item.CtlID as u16;
        let (fill, text) = match id {
            COPY => (s.theme.accent, 0xFFFFFF),
            CLOSE => (s.theme.back, s.theme.muted),
            PREV | NEXT => {
                let (total, page) = pages(s);
                let more = if id == PREV { page > 0 } else { page + 1 < total };
                (s.theme.back, if more { s.theme.text } else { s.theme.border })
            }
            _ => (s.theme.button, s.theme.text),
        };
        let Some(mut dib) = Dib::new(w as u32, h as u32) else { return };
        if let Some(pm) = button_face((w as u32, h as u32), (6.0 * s.scale) as f32, s.theme, if pressed { s.theme.border } else { fill }, focused.then_some((s.theme.muted, 1.5))) {
            blit(&mut dib, &pm);
        }
        let old = SelectObject(dib.dc, s.font.into());
        SetBkMode(dib.dc, TRANSPARENT);
        SetTextColor(dib.dc, bgr(if pressed { s.theme.text } else { text }));
        let mut r = RECT { left: 0, top: 0, right: w, bottom: h };
        let label = match id {
            PREV => "‹",
            NEXT => "›",
            _ => label(id, s.original.is_some()),
        };
        DrawTextW(dib.dc, &mut label.encode_utf16().collect::<Vec<_>>(), &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        SelectObject(dib.dc, old);
        let _ = BitBlt(item.hDC, item.rcItem.left, item.rcItem.top, w, h, Some(dib.dc), 0, 0, SRCCOPY);
    });
}

fn rounded((w, h): (u32, u32), radius: f32, inset: f32) -> Option<sk::Path> {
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
}

/// 小图的缩放比例：高 72 像素以内，不超过文字的宽度，不放大。
fn small_scale(image: &Image, inner: i32, scale: f64) -> f64 {
    ((72.0 * scale).round() / f64::from(image.h)).min(f64::from(inner) / f64::from(image.w)).min(1.0)
}

/// 准备 `max` 宽高以内的大图，最多到原始大小，不比小图还小；大小没变就用现成的。
unsafe fn enlarge(max: (i32, i32)) {
    let Some((Some(image), theme, scale, inner, old)) = with(|s| (s.image.clone(), s.theme, s.scale, inner_width(s.area, s.monitor, s.scale), s.shot.big.as_ref().map(|(_, size)| *size))) else { return };
    let k = (f64::from(max.0) / f64::from(image.w)).min(f64::from(max.1) / f64::from(image.h)).min(1.0).max(small_scale(&image, inner, scale));
    if old != Some(picture_size(&image, k, scale).1) {
        let big = picture(&image, k, scale, theme);
        with(|s| s.shot.big = big);
    }
}

/// 截图缩放后的宽高，和连同四周底色的宽高：极宽、极高的图也至少有 28 像素，点得到。
fn picture_size(image: &Image, k: f64, scale: f64) -> ((i32, i32), (i32, i32)) {
    let side = |v: u32| (f64::from(v) * k).round().max(1.0) as i32;
    let (w, h, least) = (side(image.w), side(image.h), (28.0 * scale).round() as i32);
    ((w, h), (w.max(least), h.max(least)))
}

/// 按比例 `k` 缩放截图，加圆角和细边框；不够大时四周留底色，不拉伸。
unsafe fn picture(image: &Image, k: f64, scale: f64, theme: &Theme) -> Option<Picture> {
    let ((iw, ih), (w, h)) = picture_size(image, k, scale);
    let mut out = Dib::new(w as u32, h as u32)?;
    let fill = CreateSolidBrush(bgr(theme.button));
    FillRect(out.dc, &RECT { left: 0, top: 0, right: w, bottom: h }, fill);
    let _ = DeleteObject(fill.into());
    // 负的高度表示从上往下存
    let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: image.w as i32, biHeight: -(image.h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    SetStretchBltMode(out.dc, HALFTONE);
    StretchDIBits(out.dc, (w - iw) / 2, (h - ih) / 2, iw, ih, 0, 0, image.w as i32, image.h as i32, Some(image.bgra.as_ptr().cast()), &info, DIB_RGB_COLORS, SRCCOPY);
    let _ = GdiFlush();
    let pixels: Vec<u8> = out.px().iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255]).collect();
    let picture = sk::Pixmap::from_vec(pixels, sk::IntSize::from_wh(w as u32, h as u32)?)?;
    let radius = (6.0 * scale).round() as f32;
    let mut face = button_face((w as u32, h as u32), radius, theme, theme.border, None)?;
    let paint = sk::Paint { anti_alias: true, shader: sk::Pattern::new(picture.as_ref(), sk::SpreadMode::Pad, sk::FilterQuality::Nearest, 1.0, sk::Transform::identity()), ..Default::default() };
    face.fill_path(&rounded((w as u32, h as u32), radius, 1.0)?, &paint, sk::FillRule::Winding, sk::Transform::identity(), None);
    blit(&mut out, &face);
    Some((out, (w, h)))
}

/// 圆角底色；`edge` 是外圈的颜色和粗细。
fn button_face((w, h): (u32, u32), radius: f32, theme: &Theme, fill: u32, edge: Option<(u32, f32)>) -> Option<sk::Pixmap> {
    let color = |c: u32| sk::Color::from_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, 255);
    let mut pm = sk::Pixmap::new(w, h)?;
    pm.fill(color(theme.back));
    let shape = |inset: f32| rounded((w, h), radius, inset);
    let mut paint = sk::Paint { anti_alias: true, ..Default::default() };
    if let Some((edge, _)) = edge {
        paint.set_color(color(edge));
        pm.fill_path(&shape(0.0)?, &paint, sk::FillRule::Winding, sk::Transform::identity(), None);
    }
    paint.set_color(color(fill));
    pm.fill_path(&shape(edge.map_or(0.0, |(_, width)| width))?, &paint, sk::FillRule::Winding, sk::Transform::identity(), None);
    Some(pm)
}

/// 截图按钮：放大镜光标；用鼠标点完把焦点还给原来的地方，正在写的要求、选中的文字不受影响。
unsafe extern "system" fn shot_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    match msg {
        WM_SETCURSOR => {
            let lens = with(|s| s.shot.lens.as_ref().map(|l| l.get(s.shot.zoomed))).flatten();
            SetCursor(lens.or_else(|| LoadCursorW(None, IDC_HAND).ok()));
            return LRESULT(1);
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let focus = GetFocus();
            with(|s| s.shot.focus = focus);
        }
        _ => {}
    }
    let result = DefSubclassProc(hwnd, msg, wp, lp);
    if msg == WM_LBUTTONUP {
        match with(|s| std::mem::take(&mut s.shot.focus)) {
            Some(focus) if focus == hwnd => {}
            // 按下到松开之间按钮可能换了
            Some(focus) if !IsWindowVisible(focus).as_bool() => focus_first(),
            Some(focus) if with(|s| s.rich) == Some(focus) => rich::keep_scroll(focus, || {
                let _ = SetFocus(Some(focus));
            }),
            focus => {
                let _ = SetFocus(focus);
            }
        }
    }
    result
}

/// 输入框空着、光标不在里面时画提示文字；系统自带的提示在深色底上看不清。
unsafe extern "system" fn more_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    let result = DefSubclassProc(hwnd, msg, wp, lp);
    if msg == WM_PAINT && GetWindowTextLengthW(hwnd) == 0 && GetFocus() != hwnd {
        let dc = GetDC(Some(hwnd));
        let mut r = RECT::default();
        let _ = GetClientRect(hwnd, &mut r);
        with(|s| {
            let old = SelectObject(dc, s.font.into());
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, bgr(s.theme.muted));
            DrawTextW(dc, &mut t(keys::ASK_MORE_PH).encode_utf16().collect::<Vec<_>>(), &mut r, DT_SINGLELINE | DT_NOPREFIX);
            SelectObject(dc, old);
        });
        ReleaseDC(Some(hwnd), dc);
    }
    result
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
        // 焦点进出输入框：外框换颜色，提示文字隐去或显示
        WM_COMMAND if wp.0 as u16 == MORE && matches!((wp.0 >> 16) as u32, EN_SETFOCUS | EN_KILLFOCUS) => {
            let _ = InvalidateRect(Some(hwnd), None, false);
            let _ = InvalidateRect(with(|s| s.more), None, true);
        }
        WM_NOTIFY => {
            if let Some(url) = rich::notified(lp.0 as *const _) {
                crate::input::open_url(&url, None);
            }
        }
        // 点在输入框的边上也算点了输入框
        WM_LBUTTONDOWN => {
            let _ = SetFocus(with(|s| s.more));
        }
        WM_DONE => {
            let done = Box::from_raw(lp.0 as *mut Done);
            if let Some(Some(done)) = with(|s| {
                // 点过取消后才到的结果不要
                if s.cancel.is_none() || s.request != wp.0 {
                    return None;
                }
                if s.dragging.is_some() {
                    s.late = Some(*done);
                    return None;
                }
                Some(*done)
            }) {
                on_done(hwnd, done);
            }
        }
        WM_ENTERSIZEMOVE => {
            let now = window_rect(hwnd);
            with(|s| s.dragging = Some(now));
        }
        WM_EXITSIZEMOVE => {
            let now = window_rect(hwnd);
            let monitor = monitor_of(hwnd).0;
            let done = with(|s| {
                // 只是点了一下，不算拖动
                if s.dragging.take().is_some_and(|from| (from.x, from.y) != (now.x, now.y)) {
                    s.dropped = Some(now);
                }
                let moved = std::mem::replace(&mut s.monitor, monitor) != monitor;
                (s.late.take(), moved)
            });
            match done {
                Some((Some(done), _)) => on_done(hwnd, done),
                // 换了显示器，按那里的大小重新排
                Some((None, true)) => layout(hwnd),
                _ => {}
            }
        }
        // 点了外面，或切到别的程序
        WM_ACTIVATE if (wp.0 & 0xFFFF) as u32 == WA_INACTIVE => {
            let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        // 空白处按住可以拖动
        WM_NCHITTEST => {
            let hit = DefWindowProcW(hwnd, msg, wp, lp);
            let mut at = POINT { x: lp.0 as i16 as i32, y: (lp.0 >> 16) as i16 as i32 };
            let _ = ScreenToClient(hwnd, &mut at);
            let in_more = with(|s| s.more_box.is_some_and(|b| b.contains((at.x, at.y)))) == Some(true);
            return if hit.0 == HTCLIENT as isize && !in_more { LRESULT(HTCAPTION as isize) } else { hit };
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
