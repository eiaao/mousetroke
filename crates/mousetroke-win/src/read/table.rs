//! 面板里的表格：大模型的回答是制表符分隔的表格时，画出格子，可以上下左右滚动。

use super::panel::{bgr, measure};
use std::cell::{Cell, RefCell};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{SetScrollInfo, SetWindowTheme};
use windows::Win32::UI::Input::KeyboardAndMouse::{SetFocus, VK_DOWN, VK_END, VK_HOME, VK_LEFT, VK_NEXT, VK_PRIOR, VK_RIGHT, VK_UP};
use windows::Win32::UI::WindowsAndMessaging::*;

/// 要画的内容；尺寸是物理像素。
#[derive(PartialEq)]
pub(super) struct Grid {
    rows: Vec<Vec<String>>,
    widths: Vec<i32>,
    heights: Vec<i32>,
    font: HFONT,
    pad: i32,
    /// 背景、第一行的背景、线、文字，0xRRGGBB。
    colors: [u32; 4],
}

thread_local! {
    static GRID: RefCell<Option<Grid>> = const { RefCell::new(None) };
    /// 还不够滚一格的滚轮增量；高精度触控板一次只给一点。
    static WHEEL: Cell<i32> = const { Cell::new(0) };
}

fn with<R>(f: impl FnOnce(&Grid) -> R) -> Option<R> {
    GRID.with(|g| g.borrow().as_ref().map(f))
}

impl Grid {
    /// 列宽按内容定，太长的在格子里换行。
    pub(super) unsafe fn new(table: &[Vec<&str>], font: HFONT, scale: f64, colors: [u32; 4]) -> Self {
        let px = |v: f64| (v * scale).round() as i32;
        let pad = px(9.0);
        let columns = table.iter().map(Vec::len).max().unwrap_or(0);
        let widths: Vec<i32> = (0..columns)
            .map(|c| table.iter().filter_map(|r| r.get(c)).map(|cell| measure(font, cell, px(220.0)).0.min(px(220.0))).max().unwrap_or(0).max(px(16.0)) + 2 * pad)
            .collect();
        let line = measure(font, "Ag", px(220.0)).1;
        let heights = table.iter().map(|r| r.iter().zip(&widths).map(|(cell, w)| measure(font, cell, w - 2 * pad).1).max().unwrap_or(0).max(line) + pad).collect();
        Grid { rows: table.iter().map(|r| r.iter().map(|c| c.to_string()).collect()).collect(), widths, heights, font, pad, colors }
    }

    /// 整个表格的宽和高，含边线。
    pub(super) fn size(&self) -> (i32, i32) {
        (self.widths.iter().sum::<i32>() + 1, self.heights.iter().sum::<i32>() + 1)
    }
}

pub(super) unsafe fn create(parent: HWND, dark: bool) -> Result<HWND, String> {
    let instance = GetModuleHandleW(None).map_err(|e| e.to_string())?.into();
    let class = w!("MousetrokeTable");
    // 已注册过时会失败，不影响
    RegisterClassW(&WNDCLASSW { style: CS_HREDRAW | CS_VREDRAW, lpfnWndProc: Some(proc), hInstance: instance, lpszClassName: class, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() });
    let hwnd = CreateWindowExW(Default::default(), class, None, WS_CHILD | WS_VSCROLL | WS_HSCROLL | WS_TABSTOP, 0, 0, 10, 10, Some(parent), None, Some(instance), None).map_err(|e| e.to_string())?;
    if dark {
        let _ = SetWindowTheme(hwnd, w!("DarkMode_Explorer"), None);
    }
    Ok(hwnd)
}

/// 换上新内容，回到左上角；内容没变时滚动位置不动。窗口大小先由面板设置。
pub(super) unsafe fn set(hwnd: HWND, grid: Grid) {
    let same = with(|old| *old == grid) == Some(true);
    GRID.with(|g| *g.borrow_mut() = Some(grid));
    if !same {
        WHEEL.set(0);
    }
    for bar in [SB_VERT, SB_HORZ].into_iter().filter(|_| !same) {
        SetScrollInfo(hwnd, bar, &SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_POS, ..Default::default() }, false);
    }
    update_bars(hwnd);
    let _ = InvalidateRect(Some(hwnd), None, true);
}

/// 滚动条按窗口大小更新；一个出现会占掉另一个方向的位置，所以算两遍。
unsafe fn update_bars(hwnd: HWND) {
    let Some((w, h)) = with(Grid::size) else { return };
    for _ in 0..2 {
        for (bar, total) in [(SB_VERT, h), (SB_HORZ, w)] {
            let mut r = RECT::default();
            let _ = GetClientRect(hwnd, &mut r);
            let page = if bar == SB_VERT { r.bottom } else { r.right };
            SetScrollInfo(hwnd, bar, &SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_RANGE | SIF_PAGE, nMin: 0, nMax: total - 1, nPage: page.max(0) as u32, ..Default::default() }, true);
        }
    }
}

pub(super) unsafe fn info(hwnd: HWND, bar: SCROLLBAR_CONSTANTS) -> SCROLLINFO {
    let mut info = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_ALL, ..Default::default() };
    let _ = GetScrollInfo(hwnd, bar, &mut info);
    info
}

pub(super) unsafe fn scroll_to(hwnd: HWND, bar: SCROLLBAR_CONSTANTS, pos: i32) {
    SetScrollInfo(hwnd, bar, &SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_POS, nPos: pos, ..Default::default() }, true);
    let _ = InvalidateRect(Some(hwnd), None, true);
}

/// 处理一条滚动命令（`SB_LINEUP` 等）。
unsafe fn scroll(hwnd: HWND, bar: SCROLLBAR_CONSTANTS, command: SCROLLBAR_COMMAND) {
    let line = with(|g| g.heights.iter().copied().min().unwrap_or(20)).unwrap_or(20);
    let i = info(hwnd, bar);
    let page = i.nPage as i32;
    let pos = match command {
        SB_LINEUP => i.nPos - line,
        SB_LINEDOWN => i.nPos + line,
        SB_PAGEUP => i.nPos - page,
        SB_PAGEDOWN => i.nPos + page,
        SB_THUMBTRACK | SB_THUMBPOSITION => i.nTrackPos,
        SB_TOP => 0,
        SB_BOTTOM => i.nMax,
        _ => return,
    };
    // 系统会把位置限制在范围内
    scroll_to(hwnd, bar, pos.max(0));
}

/// 滚轮转了 `delta`，连同上次剩下的 `rest` 一起算：返回要滚的行数（正数向上）和新的余量。一格滚三行，反向时余量作废。
fn wheel(rest: i32, delta: i32) -> (i32, i32) {
    const LINE: i32 = WHEEL_DELTA as i32 / 3;
    let total = delta + if rest.signum() == -delta.signum() { 0 } else { rest };
    (total / LINE, total % LINE)
}

unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut ps);
    let mut client = RECT::default();
    let _ = GetClientRect(hwnd, &mut client);
    let (dx, dy) = (info(hwnd, SB_HORZ).nPos, info(hwnd, SB_VERT).nPos);
    with(|g| {
        let [back, head, line, text] = g.colors.map(|c| CreateSolidBrush(bgr(c)));
        FillRect(dc, &client, back);
        let old = SelectObject(dc, g.font.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, bgr(g.colors[3]));
        let (width, _) = g.size();
        let mut y = -dy;
        for (n, (row, h)) in g.rows.iter().zip(&g.heights).enumerate() {
            if y + h > 0 && y < client.bottom {
                if n == 0 {
                    FillRect(dc, &RECT { left: -dx, top: y, right: width - dx, bottom: y + h }, head);
                }
                let mut x = -dx;
                for (c, w) in g.widths.iter().enumerate() {
                    FrameRect(dc, &RECT { left: x, top: y, right: x + w + 1, bottom: y + h + 1 }, line);
                    if let Some(cell) = row.get(c).filter(|t| !t.is_empty()) {
                        let mut r = RECT { left: x + g.pad, top: y + g.pad / 2 + 1, right: x + w - g.pad, bottom: y + h };
                        DrawTextW(dc, &mut cell.encode_utf16().collect::<Vec<_>>(), &mut r, DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL);
                    }
                    x += w;
                }
            }
            y += h;
        }
        SelectObject(dc, old);
        for brush in [back, head, line, text] {
            let _ = DeleteObject(brush.into());
        }
    });
    let _ = EndPaint(hwnd, &ps);
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => paint(hwnd),
        WM_ERASEBKGND => return LRESULT(1),
        WM_SIZE => update_bars(hwnd),
        WM_VSCROLL => scroll(hwnd, SB_VERT, SCROLLBAR_COMMAND((wp.0 & 0xFFFF) as i32)),
        WM_HSCROLL => scroll(hwnd, SB_HORZ, SCROLLBAR_COMMAND((wp.0 & 0xFFFF) as i32)),
        WM_MOUSEWHEEL => {
            let (lines, rest) = wheel(WHEEL.get(), i32::from((wp.0 >> 16) as i16));
            WHEEL.set(rest);
            for _ in 0..lines.abs() {
                scroll(hwnd, SB_VERT, if lines > 0 { SB_LINEUP } else { SB_LINEDOWN });
            }
        }
        WM_LBUTTONDOWN => {
            let _ = SetFocus(Some(hwnd));
        }
        WM_KEYDOWN => {
            let (bar, command) = match windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY(wp.0 as u16) {
                VK_UP => (SB_VERT, SB_LINEUP),
                VK_DOWN => (SB_VERT, SB_LINEDOWN),
                VK_PRIOR => (SB_VERT, SB_PAGEUP),
                VK_NEXT => (SB_VERT, SB_PAGEDOWN),
                VK_HOME => (SB_VERT, SB_TOP),
                VK_END => (SB_VERT, SB_BOTTOM),
                VK_LEFT => (SB_HORZ, SB_LINEUP),
                VK_RIGHT => (SB_HORZ, SB_LINEDOWN),
                _ => return DefWindowProcW(hwnd, msg, wp, lp),
            };
            scroll(hwnd, bar, command);
        }
        WM_DESTROY => {
            GRID.with(|g| g.borrow_mut().take());
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_wheel_steps_add_up() {
        assert_eq!((wheel(0, 120), wheel(0, -120), wheel(0, 240)), ((3, 0), (-3, 0), (6, 0)));
        let total = |deltas: &[i32]| deltas.iter().fold((0, 0), |(lines, rest), d| { let (n, rest) = wheel(rest, *d); (lines + n, rest) });
        assert_eq!(total(&[-30; 4]), (-3, 0), "四次四分之一格和一格一样");
        assert_eq!(total(&[30, -30, -10]), (-1, 0), "反向时不带上次的余量");
    }
}
