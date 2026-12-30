//! 面板里显示 Markdown 的文字框：系统自带的 RichEdit，只读，用到时才加载。

use super::markdown::{self, Block, Look, LINK};
use super::panel::measure;
use std::cell::{Cell, RefCell};
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{RedrawWindow, HFONT, RDW_INVALIDATE, RDW_UPDATENOW};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, LoadLibraryW};
use windows::Win32::UI::Controls::RichEdit::*;
use windows::Win32::UI::Controls::Dialogs::FR_DOWN;
use windows::Win32::UI::Controls::{SetWindowTheme, EM_GETFIRSTVISIBLELINE, EM_LINESCROLL, EM_REPLACESEL, EM_SETREADONLY, NMHDR};
use windows::Win32::UI::WindowsAndMessaging::*;

thread_local! {
    /// 能点开的范围和网址。
    static LINKS: RefCell<Vec<(CHARRANGE, String)>> = const { RefCell::new(Vec::new()) };
    /// 内容要多高。
    static HEIGHT: Cell<i32> = const { Cell::new(0) };
}

pub(super) unsafe fn create(parent: HWND, font: HFONT, back: COLORREF) -> Result<HWND, String> {
    LoadLibraryW(w!("Msftedit.dll")).map_err(|e| e.to_string())?;
    let instance = GetModuleHandleW(None).map_err(|e| e.to_string())?.into();
    let style = WINDOW_STYLE((ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32);
    let hwnd = CreateWindowExW(Default::default(), MSFTEDIT_CLASS, None, WS_CHILD | WS_VSCROLL | WS_TABSTOP | style, 0, 0, 10, 10, Some(parent), None, Some(instance), None).map_err(|e| e.to_string())?;
    send(hwnd, WM_SETFONT, font.0 as usize, 0);
    send(hwnd, EM_SETBKGNDCOLOR, 0, back.0 as isize);
    send(hwnd, EM_SETEVENTMASK, 0, (ENM_LINK | ENM_REQUESTRESIZE) as isize);
    // 中文和西文混排时，缺的字从界面字体里找
    let options = send(hwnd, EM_GETLANGOPTIONS, 0, 0);
    send(hwnd, EM_SETLANGOPTIONS, 0, options | IMF_UIFONTS as isize);
    Ok(hwnd)
}

unsafe fn send(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    SendMessageW(hwnd, msg, Some(WPARAM(wp)), Some(LPARAM(lp))).0
}

/// 按 `width`（物理像素）排好内容，返回需要的高度。`colors` 见 [`Look`]。
pub(super) unsafe fn set(hwnd: HWND, blocks: &[Block], (width, text_width): (i32, i32), font: HFONT, scale: f64, colors: [u32; 5]) -> i32 {
    // 量高度时不能让滚动条占掉宽度
    show_bar(hwnd, false, false);
    let _ = SetWindowPos(hwnd, None, 0, 0, width, 30_000, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
    // 字号按控件自己换算出来的算，不管它用哪个 DPI
    let mut format = CHARFORMATW { cbSize: size_of::<CHARFORMATW>() as u32, ..Default::default() };
    send(hwnd, WM_SETFONT, font.0 as usize, 0);
    send(hwnd, EM_GETCHARFORMAT, SCF_DEFAULT as usize, &mut format as *mut _ as isize);
    let face = String::from_utf16_lossy(&format.szFaceName).trim_end_matches('\0').to_string();
    let unit = f64::from(format.yHeight) / 15.0;
    let look = Look { face: &face, size: (f64::from(format.yHeight) / 10.0).round() as i32, unit, width: f64::from(text_width) / scale, colors, measure: &|text| f64::from(measure(font, text, i32::MAX / 2).0) / scale };
    let (rtf, urls) = markdown::rtf(blocks, &look);
    let rtf = std::ffi::CString::new(rtf).unwrap_or_default();
    send(hwnd, EM_SETREADONLY, 0, 0);
    send(hwnd, EM_SETTEXTEX, &SETTEXTEX { flags: ST_DEFAULT, codepage: 0 } as *const _ as usize, rtf.as_ptr() as isize);
    link(hwnd, urls);
    // 表格、代码块后面必有一个空段落，压到最矮
    if !matches!(blocks.last(), Some(Block::Text(_))) {
        select(hwnd, CHARRANGE { cpMin: 0, cpMax: -1 });
        let end = selection(hwnd).cpMax;
        select(hwnd, CHARRANGE { cpMin: end - 1, cpMax: end });
        format.dwMask = CFM_SIZE;
        format.yHeight = 20;
        send(hwnd, EM_SETCHARFORMAT, SCF_SELECTION as usize, &format as *const _ as isize);
    }
    send(hwnd, EM_SETREADONLY, 1, 0);
    select(hwnd, CHARRANGE::default());
    send(hwnd, EM_REQUESTRESIZE, 0, 0);
    HEIGHT.get()
}

pub(super) unsafe fn show_bar(hwnd: HWND, on: bool, dark: bool) {
    send(hwnd, EM_SHOWSCROLLBAR, SB_VERT.0 as usize, on as isize);
    if on && dark {
        // RichEdit 每次显示滚动条都会变回浅色；主题要先清掉，再设才有用
        let _ = SetWindowTheme(hwnd, w!(""), w!(""));
        let _ = SetWindowTheme(hwnd, w!("DarkMode_Explorer"), None);
    }
}

/// 做完 `change` 滚动位置不变：改大小、拿到焦点时 RichEdit 会自己滚到光标所在的行。
pub(super) unsafe fn keep_scroll(hwnd: HWND, change: impl FnOnce()) {
    let pos = scroll_pos(hwnd);
    change();
    // 滚动在重画时才发生，先让它画完
    let _ = RedrawWindow(Some(hwnd), None, None, RDW_INVALIDATE | RDW_UPDATENOW);
    set_scroll_pos(hwnd, pos);
}

pub(super) unsafe fn scroll_pos(hwnd: HWND) -> POINT {
    let mut pos = POINT::default();
    send(hwnd, EM_GETSCROLLPOS, 0, &mut pos as *mut _ as isize);
    pos
}

pub(super) unsafe fn set_scroll_pos(hwnd: HWND, pos: POINT) {
    send(hwnd, EM_SETSCROLLPOS, 0, &pos as *const _ as isize);
}

/// 选中 `range`，再滚到第 `top` 个字所在的行；到底了就停，不露出空白。
pub(super) unsafe fn restore(hwnd: HWND, range: CHARRANGE, top: i32) {
    keep_scroll(hwnd, || select(hwnd, range));
    let line = send(hwnd, EM_EXLINEFROMCHAR, 0, top as isize);
    send(hwnd, EM_LINESCROLL, 0, line - send(hwnd, EM_GETFIRSTVISIBLELINE, 0, 0));
    let mut bar = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_RANGE | SIF_PAGE, ..Default::default() };
    let _ = GetScrollInfo(hwnd, SB_VERT, &mut bar);
    let (pos, last) = (scroll_pos(hwnd), (bar.nMax - bar.nPage as i32).max(0));
    if pos.y > last {
        set_scroll_pos(hwnd, POINT { y: last, ..pos });
    }
}

pub(super) unsafe fn select(hwnd: HWND, range: CHARRANGE) {
    send(hwnd, EM_EXSETSEL, 0, &range as *const _ as isize);
}

pub(super) unsafe fn selection(hwnd: HWND) -> CHARRANGE {
    let mut range = CHARRANGE::default();
    send(hwnd, EM_EXGETSEL, 0, &mut range as *mut _ as isize);
    range
}

/// 把标记换成链接格式。从后往前删，前面的位置不变。
unsafe fn link(hwnd: HWND, urls: Vec<String>) {
    // 表格里有取不出来的隐藏记号，位置要问控件，不能按文字数
    let mut marks: Vec<i32> = vec![];
    for i in 0..2 * urls.len() {
        let mark = [LINK[i % 2] as u16, 0];
        let from = marks.last().map_or(0, |m| m + 1);
        let mut find = FINDTEXTEXW { chrg: CHARRANGE { cpMin: from, cpMax: -1 }, lpstrText: PCWSTR(mark.as_ptr()), chrgText: Default::default() };
        match send(hwnd, EM_FINDTEXTEXW, FR_DOWN.0 as usize, &mut find as *mut _ as isize) {
            -1 => break,
            at => marks.push(at as i32),
        }
    }
    for at in marks.iter().rev() {
        select(hwnd, CHARRANGE { cpMin: *at, cpMax: at + 1 });
        send(hwnd, EM_REPLACESEL, 0, w!("").0 as isize);
    }
    // 前面每删一个标记，位置往前移一格
    let ranges = marks.chunks_exact(2).enumerate().map(|(i, m)| CHARRANGE { cpMin: m[0] - 2 * i as i32, cpMax: m[1] - 2 * i as i32 - 1 });
    let links: Vec<_> = ranges.zip(urls).collect();
    let format = CHARFORMATW { cbSize: size_of::<CHARFORMATW>() as u32, dwMask: CFM_LINK, dwEffects: CFE_LINK, ..Default::default() };
    for (range, _) in &links {
        select(hwnd, *range);
        send(hwnd, EM_SETCHARFORMAT, SCF_SELECTION as usize, &format as *const _ as isize);
    }
    LINKS.set(links);
}

unsafe fn range_text(hwnd: HWND, range: CHARRANGE) -> Vec<u16> {
    let mut text = vec![0u16; (range.cpMax - range.cpMin).max(0) as usize + 1];
    let n = send(hwnd, EM_GETTEXTRANGE, 0, &TEXTRANGEW { chrg: range, lpstrText: PWSTR(text.as_mut_ptr()) } as *const _ as isize);
    text.truncate(n as usize);
    text
}

/// 选中的文字，和看到的一样：表格的格子用制表符隔开。
pub(super) unsafe fn selected(hwnd: HWND) -> String {
    // 表格每行前后有记号：U+FFF9 \r …\u{7}…\u{7} U+FFFB \r
    String::from_utf16_lossy(&range_text(hwnd, selection(hwnd))).replace("\u{FFF9}\r", "").replace("\u{7}\u{FFFB}", "").replace('\u{7}', "\t").replace(['\r', '\u{B}'], "\r\n")
}

/// 文字框发给面板的通知：记下高度，或返回点中的网址。
pub(super) unsafe fn notified(header: *const NMHDR) -> Option<String> {
    match (*header).code {
        EN_REQUESTRESIZE => {
            let r = std::ptr::read_unaligned(header.cast::<REQRESIZE>()).rc;
            HEIGHT.set(r.bottom - r.top);
            None
        }
        EN_LINK => {
            let hit = std::ptr::read_unaligned(header.cast::<ENLINK>());
            let (msg, at) = (hit.msg, hit.chrg);
            let selection = selection((*header).hwndFrom);
            // 拖着选文字时松开不算点击
            (msg == WM_LBUTTONUP && selection.cpMin == selection.cpMax).then(|| LINKS.with_borrow(|links| links.iter().find(|(r, _)| r.cpMin <= at.cpMin && at.cpMin < r.cpMax).map(|(_, url)| url.clone()))).flatten()
        }
        _ => None,
    }
}
