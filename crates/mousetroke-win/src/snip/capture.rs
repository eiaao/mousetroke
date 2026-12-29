//! 抓屏与系统信息：显示器、可点选的窗口、冻结画面。

use super::*;

pub(crate) unsafe fn monitors() -> Vec<(Rect, f64)> {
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

unsafe fn own(hwnd: HWND) -> bool {
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    pid == std::process::id()
}

unsafe fn click_through(hwnd: HWND) -> bool {
    GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TRANSPARENT.0 as isize != 0
}

/// 可见的顶层窗口（从前到后），取实际可见的边界；跳过最小化、隐藏、点击穿透的窗口和本程序自己的窗口。
pub(super) unsafe fn visible_windows() -> Vec<Rect> {
    let shown = |h: HWND| {
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&mut cloaked as *mut u32).cast(), 4);
        IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() && !own(h) && !click_through(h) && cloaked == 0
    };
    let bounds = |h: HWND| {
        let mut r = RECT::default();
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, (&mut r as *mut RECT).cast(), size_of::<RECT>() as u32).is_err() {
            let _ = GetWindowRect(h, &mut r);
        }
        Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
    };
    crate::targeting::all_top_windows().into_iter().filter(|&h| shown(h)).map(bounds).filter(|r| !r.is_empty()).collect()
}

/// 屏幕上的一块（截图时是整个虚拟屏）截成 BGRA（带 CAPTUREBLT：分层窗口、半透明窗口也截进来）。
///
/// 本程序点击穿透的窗口（轨迹、手势名、提示）刚触发时可能还在屏幕上，抓屏这一下排除它们，
/// 录屏软件平时照常能录到轨迹。系统不支持排除（Windows 10 2004 之前）就等它们淡出。
pub(crate) unsafe fn capture(vr: Rect) -> Result<Vec<u32>, String> {
    let mut dib = Dib::new(vr.w as u32, vr.h as u32).ok_or("Create capture buffer")?;
    let overlays: Vec<HWND> = crate::targeting::all_top_windows().into_iter().filter(|&h| own(h) && IsWindowVisible(h).as_bool() && click_through(h)).collect();
    let exclude = |affinity| {
        let failed = overlays.iter().filter(|&&h| SetWindowDisplayAffinity(h, affinity).inspect_err(|e| crate::log!("自定义截图：设置窗口抓屏排除失败：{e}")).is_err());
        failed.count() == 0
    };
    if !exclude(WDA_EXCLUDEFROMCAPTURE) {
        std::thread::sleep(std::time::Duration::from_millis(200));
    } else if !overlays.is_empty() {
        // 等合成器按新设置出一帧
        let _ = DwmFlush();
        let _ = DwmFlush();
    }
    let screen = GetDC(None);
    let ok = BitBlt(dib.dc, 0, 0, vr.w, vr.h, Some(screen), vr.x, vr.y, ROP_CODE(SRCCOPY.0 | CAPTUREBLT.0));
    ReleaseDC(None, screen);
    exclude(WDA_NONE);
    ok.map_err(|e| format!("Capture screen: {e}"))?;
    let _ = GdiFlush();
    Ok(dib.px().iter().map(|p| p | 0xFF00_0000).collect())
}
