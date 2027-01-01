//! 「显示手势列表」面板窗口（#210）：分层置顶窗口，不抢焦点（WS_EX_NOACTIVATE、MA_NOACTIVATE）。
//! 窗口与引擎同在钩子线程：引擎在钩子回调里调用 [`show`]/[`hide`]，`show` 只记下面板并投递消息，
//! 钩子返回后由本线程的窗口过程绘制（程序图标和文件说明也在这时读取并按 exe 缓存）。
//! 点击和按键由钩子吞下交给引擎，窗口本身收不到。
use crate::labs::window::Dib;
use mousetroke_core::panel::Panel;
use mousetroke_labs::panel::{render, Align, AppInfo, Icon, Image, ICON};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::UI::Shell::SHDefExtractIconW;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::UI::WindowsAndMessaging::*;

const WM_PANEL_DRAW: u32 = WM_APP + 1;

struct State {
    hwnd: HWND,
    /// 等待绘制的面板；投递的消息到达时取走。
    pending: Option<Panel>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    /// (exe 路径, 图标像素边长) → 文件说明和图标。
    static APPS: RefCell<HashMap<(String, u32), AppInfo>> = RefCell::new(HashMap::new());
}

/// 钩子回调：记下面板，投递一次绘制（已有待绘制的就只替换内容）。
pub(crate) fn show(panel: &Panel) {
    STATE.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            *slot = unsafe { create() }.map(|hwnd| State { hwnd, pending: None });
        }
        let Some(state) = slot.as_mut() else {
            crate::log!("手势列表面板：创建窗口失败");
            return;
        };
        if state.pending.replace(panel.clone()).is_none() {
            unsafe {
                if let Err(e) = PostMessageW(Some(state.hwnd), WM_PANEL_DRAW, WPARAM(0), LPARAM(0)) {
                    crate::log!("手势列表面板：投递绘制消息失败 {e}");
                }
            }
        }
    });
}

pub(crate) fn hide() {
    STATE.with(|slot| {
        if let Some(state) = slot.borrow_mut().as_mut() {
            state.pending = None;
            unsafe {
                let _ = ShowWindow(state.hwnd, SW_HIDE);
            }
        }
    });
}

unsafe fn create() -> Option<HWND> {
    let instance = GetModuleHandleW(None).ok()?.into();
    let class = w!("MousetrokeGesturePanel");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(proc),
        hInstance: instance,
        lpszClassName: class,
        // 光标在面板上显示箭头，不沿用下面窗口的光标
        hCursor: LoadCursorW(None, IDC_ARROW).ok()?,
        ..Default::default()
    };
    RegisterClassW(&wc);
    CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
        class,
        None,
        WS_POPUP,
        0,
        0,
        1,
        1,
        None,
        None,
        Some(instance),
        None,
    )
    .ok()
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_PANEL_DRAW => {
            if let Some(panel) = STATE.with(|slot| slot.borrow_mut().as_mut().and_then(|s| s.pending.take())) {
                draw(hwnd, &panel);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// 应用是否使用深色模式；旧系统没有这个值，按浅色。
pub(crate) fn dark() -> bool {
    dark_mode(w!("AppsUseLightTheme"))
}

/// 应用（`AppsUseLightTheme`）或系统与任务栏（`SystemUsesLightTheme`）是否为深色。
pub(crate) fn dark_mode(name: PCWSTR) -> bool {
    let (mut value, mut size) = (1u32, 4u32);
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            name,
            RRF_RT_REG_DWORD,
            None,
            Some((&mut value as *mut u32).cast()),
            Some(&mut size),
        )
    };
    read.is_ok() && value == 0
}

/// 程序的文件说明（版本信息里的 FileDescription，如“Google Chrome”）和图标；取不到的项为空。
fn app_info(exe: &str, size: u32) -> AppInfo {
    APPS.with(|cache| {
        cache
            .borrow_mut()
            .entry((exe.to_string(), size))
            .or_insert_with(|| {
                let path: Vec<u16> = exe.encode_utf16().chain([0]).collect();
                unsafe { AppInfo { name: file_description(&path), icon: icon(&path, size) } }
            })
            .clone()
    })
}

pub(crate) unsafe fn file_description(path: &[u16]) -> Option<String> {
    let path = PCWSTR(path.as_ptr());
    let len = GetFileVersionInfoSizeW(path, None);
    if len == 0 {
        return None;
    }
    let mut data = vec![0u8; len as usize];
    GetFileVersionInfoW(path, None, len, data.as_mut_ptr().cast()).ok()?;
    let (mut ptr, mut n) = (std::ptr::null_mut(), 0u32);
    // 取第一种语言和代码页
    if !VerQueryValueW(data.as_ptr().cast(), w!(r"\VarFileInfo\Translation"), &mut ptr, &mut n).as_bool() || n < 4 {
        return None;
    }
    let (lang, page) = (*(ptr as *const u16), *(ptr as *const u16).add(1));
    let key: Vec<u16> = format!(r"\StringFileInfo\{lang:04x}{page:04x}\FileDescription").encode_utf16().chain([0]).collect();
    if !VerQueryValueW(data.as_ptr().cast(), PCWSTR(key.as_ptr()), &mut ptr, &mut n).as_bool() || n == 0 {
        return None;
    }
    let text = String::from_utf16_lossy(std::slice::from_raw_parts(ptr as *const u16, n as usize));
    let text = text.trim_end_matches('\0').trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// exe 的图标，按 `size` 像素取（系统按需缩放）。
pub(crate) unsafe fn icon(path: &[u16], size: u32) -> Option<Icon> {
    let mut hicon = HICON::default();
    SHDefExtractIconW(PCWSTR(path.as_ptr()), 0, 0, Some(&mut hicon), None, size).ok().ok()?;
    if hicon.is_invalid() {
        return None;
    }
    let mut info = ICONINFO::default();
    let got = GetIconInfo(hicon, &mut info);
    let _ = DestroyIcon(hicon);
    got.ok()?;
    let color = (!info.hbmColor.is_invalid()).then(|| bits(info.hbmColor, size)).flatten();
    let mask = bits(info.hbmMask, size);
    let _ = DeleteObject(info.hbmColor.into());
    let _ = DeleteObject(info.hbmMask.into());
    Some(Icon::from_bgra(size, &color?, mask.as_deref()))
}

/// 位图 → 自上而下的 32 位 BGRA；尺寸不是 size×size 时返回 None。
unsafe fn bits(bmp: HBITMAP, size: u32) -> Option<Vec<u8>> {
    let mut bm = BITMAP::default();
    if GetObjectW(bmp.into(), size_of::<BITMAP>() as i32, Some((&mut bm as *mut BITMAP).cast())) == 0 || (bm.bmWidth, bm.bmHeight) != (size as i32, size as i32) {
        return None;
    }
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: size as i32, biHeight: -(size as i32), biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
        ..Default::default()
    };
    let mut buf = vec![0u8; (size * size * 4) as usize];
    let dc = CreateCompatibleDC(None);
    let lines = GetDIBits(dc, bmp, 0, size, Some(buf.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS);
    let _ = DeleteDC(dc);
    (lines > 0).then_some(buf)
}

unsafe fn draw(hwnd: HWND, panel: &Panel) {
    let size = (ICON * panel.area.scale).ceil() as u32;
    let app = panel.app.as_deref().map_or(AppInfo { name: None, icon: None }, |exe| app_info(exe, size));
    let img = render(panel, dark(), &app);
    if present(hwnd, &img, panel.origin, draw_texts) {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE);
    }
}

/// 用 `text` 补上文字，更新分层窗口的内容和位置；失败时记日志并返回 false。弹出菜单也用它。
pub(crate) unsafe fn present(hwnd: HWND, img: &Image, origin: (i32, i32), text: unsafe fn(&mut Dib, &Image, &str) -> bool) -> bool {
    let Some(mut dib) = Dib::new(img.w, img.h) else {
        crate::log!("浮层：创建位图失败");
        return false;
    };
    dib.px().copy_from_slice(&img.px);
    if !text(&mut dib, img, mousetroke_core::i18n::ui_font(mousetroke_core::i18n::lang())) {
        crate::log!("浮层：创建文字位图失败");
    }
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
    let dest = POINT { x: origin.0, y: origin.1 };
    let size = SIZE { cx: img.w as i32, cy: img.h as i32 };
    if let Err(e) = UpdateLayeredWindow(hwnd, None, Some(&dest), Some(&size), Some(dib.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA) {
        crate::log!("浮层：更新分层窗口失败 {e}");
        return false;
    }
    true
}

/// 用 GDI 灰度抗锯齿把文字画进遮罩，再按颜色混合到预乘像素上（TextOut 直接画会破坏 alpha）。
/// 创建遮罩位图失败返回 false。
pub(crate) unsafe fn draw_texts(dst: &mut Dib, img: &Image, face: &str) -> bool {
    let face: Vec<u16> = face.encode_utf16().chain([0]).collect();
    let mut fonts = BTreeMap::new();
    let mut ok = true;
    for t in &img.texts {
        let (w, h) = (t.w.ceil() as i32, (t.size * 1.6).ceil() as i32);
        let Some(mut mask) = Dib::new(w as u32, h as u32) else {
            ok = false;
            break;
        };
        let size = t.size.round() as i32;
        let font = *fonts.entry((size, t.bold)).or_insert_with(|| {
            CreateFontW(-size, 0, 0, 0, if t.bold { 600 } else { 400 }, 0, 0, 0, FONT_CHARSET(1), FONT_OUTPUT_PRECISION(0), FONT_CLIP_PRECISION(0), FONT_QUALITY(4), 0, PCWSTR(face.as_ptr()))
        });
        let old = SelectObject(mask.dc, font.into());
        SetTextColor(mask.dc, COLORREF(0xffffff));
        SetBkColor(mask.dc, COLORREF(0));
        let mut text: Vec<u16> = t.text.encode_utf16().collect();
        let mut rect = RECT { left: 0, top: 0, right: w, bottom: h };
        let align = match t.align {
            Align::Left => DT_LEFT,
            Align::Center => DT_CENTER,
            Align::Right => DT_RIGHT,
        };
        DrawTextW(mask.dc, &mut text, &mut rect, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX | align);
        let _ = GdiFlush();
        SelectObject(mask.dc, old);
        let (left, top) = (t.x.round() as i32, (t.y - h as f32 / 2.).round() as i32);
        let coverage = mask.px().to_vec();
        let pixels = dst.px();
        for y in 0..h {
            let dy = top + y;
            if !(0..img.h as i32).contains(&dy) {
                continue;
            }
            for x in 0..w {
                let dx = left + x;
                let a = coverage[(y * w + x) as usize] & 255;
                if a == 0 || !(0..img.w as i32).contains(&dx) {
                    continue;
                }
                let px = &mut pixels[(dy * img.w as i32 + dx) as usize];
                let mix = |shift: u32| ((t.color >> shift & 255) * a + (*px >> shift & 255) * (255 - a)) / 255;
                *px = (a + (*px >> 24) * (255 - a) / 255) << 24 | mix(16) << 16 | mix(8) << 8 | mix(0);
            }
        }
    }
    for font in fonts.into_values() {
        let _ = DeleteObject(font.into());
    }
    ok
}
