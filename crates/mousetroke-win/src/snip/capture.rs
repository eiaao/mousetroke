//! 抓屏与系统信息：显示器、可点选的窗口、冻结画面。

use super::*;

pub(super) unsafe fn monitors() -> Vec<(Rect, f64)> {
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
pub(super) unsafe fn visible_windows() -> Vec<Rect> {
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
pub(super) unsafe fn exclude_own_overlays(exclude: bool, windows: &mut Vec<HWND>) -> bool {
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
pub(super) unsafe fn capture(vr: Rect) -> Result<Vec<u32>, String> {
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

pub(super) unsafe fn capture_screen(vr: Rect) -> Result<Vec<u32>, String> {
    let mut dib = Dib::new(vr.w as u32, vr.h as u32).ok_or("Create capture buffer")?;
    let screen = GetDC(None);
    let ok = BitBlt(dib.dc, 0, 0, vr.w, vr.h, Some(screen), vr.x, vr.y, ROP_CODE(SRCCOPY.0 | CAPTUREBLT.0));
    ReleaseDC(None, screen);
    ok.map_err(|e| format!("Capture screen: {e}"))?;
    let _ = GdiFlush();
    Ok(dib.px().iter().map(|p| p | 0xFF00_0000).collect())
}
