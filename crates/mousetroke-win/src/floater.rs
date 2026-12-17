//! 悬浮按钮窗口（#215）：在它上面起笔、划出去在全屏画手势，给触屏用。
//!
//! - 分层置顶窗口，不抢焦点（拒绝鼠标和指针两种激活）；和引擎同在钩子线程，窗口过程直接调用引擎。
//! - 触摸和笔：窗口自己处理 `WM_POINTER*` 且不交给 `DefWindowProc`，系统就不会再把这次触摸转成鼠标；
//!   按下后系统隐式捕获，整笔都归这个窗口，划过的程序收不到。取回合并掉的历史点，轨迹才不会折线化。
//! - 鼠标左键：按下时 `SetCapture`，划出窗口也收得到抬起；钩子见到落在按钮上的左键就不交给引擎（见 [`claims`]）。
//! - 长按右键：设 `MicrosoftTabletPenServiceProperty` 关掉，只关视觉反馈不够。长按由 [`Press`] 按事件时间自己判定。
//! - 透明度先缩放再给 alpha 补底，整个方框都能按到（自定义图片的透明部分也算按钮）。
//!
//! 调研见 #215；这些做法都在 Windows 11 上用注入的触摸、笔、鼠标验证过。
use mousetroke_core::i18n::{keys, t};
use mousetroke_core::presets::native::FloaterOp;
use mousetroke_core::schema::{Config, FloaterSettings, MouseButton};
use mousetroke_engine::InputEvent;
use mousetroke_labs::floater::{self as logic, Out, Pixmap, Press};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HANDLE, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Controls::{SetWindowFeedbackSetting, FEEDBACK_TYPE};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::Input::Pointer::{GetPointerInfo, GetPointerInfoHistory, POINTER_FLAG_CANCELED, POINTER_FLAG_INCONTACT, POINTER_INFO};
use windows::Win32::UI::WindowsAndMessaging::*;

/// 长按判定定时器。
const TIMER_LONG: usize = 1;
/// 默认位置离右边（逻辑像素）。
const RIGHT_GAP: f32 = 32.;
/// 关掉触摸长按转右键（`TABLET_DISABLE_PRESSANDHOLD`）。
const DISABLE_PRESS_AND_HOLD: usize = 1;

struct State {
    hwnd: HWND,
    cfg: FloaterSettings,
    long_ms: u64,
    /// 配置文件：保存位置、大小、锁定。
    path: Option<PathBuf>,
    /// 临时隐藏（动作或菜单），重启后恢复显示。
    hidden: bool,
    press: Press,
    /// 正在跟踪的触摸或笔的指针 ID。
    pointer: Option<u32>,
    /// 正在跟踪鼠标左键。
    mouse: bool,
    drawing: bool,
    /// 移动中：按下时按钮的左上角。
    moving_from: Option<(i32, i32)>,
    /// 按钮左上角和边长（屏幕像素），及所在显示器的缩放。
    pos: (i32, i32),
    side: i32,
    scale: f32,
    /// 已解码的自定义图片及其图片数据。
    image: Option<(String, Pixmap)>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    /// 可见按钮的屏幕矩形 (x, y, 边长)：钩子据此判断左键是否落在按钮上，不借用 STATE。
    static VISIBLE: Cell<Option<(i32, i32, i32)>> = const { Cell::new(None) };
    /// 钩子已把这次左键（或右键）交给按钮，直到抬起。
    static OWNED: Cell<[bool; 2]> = const { Cell::new([false; 2]) };
}

/// 访问状态；窗口过程被同步消息重入时返回 None（不 panic）。
fn with<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

/// 引擎线程：按配置创建、更新或关闭按钮。启动和每次配置重新载入时调用。
pub fn configure(cfg: &Config, path: Option<PathBuf>) {
    let fc = &cfg.settings.labs.floater;
    if !fc.enabled {
        if let Some(state) = STATE.with(|s| s.borrow_mut().take()) {
            VISIBLE.set(None);
            unsafe {
                let _ = DestroyWindow(state.hwnd);
            }
        }
        return;
    }
    let exists = STATE.with(|s| s.borrow().is_some());
    if !exists {
        let Some(hwnd) = (unsafe { create() }) else {
            crate::log!("悬浮按钮：创建窗口失败");
            return;
        };
        let state = State {
            hwnd, cfg: fc.clone(), long_ms: 500, path: None, hidden: false, press: Press::default(), pointer: None, mouse: false,
            drawing: false, moving_from: None, pos: (0, 0), side: 0, scale: 1., image: None,
        };
        STATE.with(|s| *s.borrow_mut() = Some(state));
        crate::log!("悬浮按钮已开启");
    }
    let long_ms = cfg.settings.long_press_ms as u64;
    // 正在画或移动时不打断，等这次结束后的下一次载入
    let idle = with(|s| {
        let idle = s.press.idle();
        if idle {
            s.cfg = fc.clone();
            s.long_ms = long_ms;
            s.path = path;
            load_image(s);
        }
        idle
    });
    if idle == Some(true) {
        place();
    }
}

/// 工作线程（动作执行器）：请求引擎线程显示、隐藏或切换按钮。
pub fn request(op: FloaterOp) -> Result<(), String> {
    let cmd = match op {
        FloaterOp::Show => crate::tray::CMD_FLOATER_SHOW,
        FloaterOp::Hide => crate::tray::CMD_FLOATER_HIDE,
        FloaterOp::Toggle => crate::tray::CMD_FLOATER_TOGGLE,
    };
    if crate::tray::post_engine_cmd(cmd) {
        Ok(())
    } else {
        Err("Engine control window is unavailable".into())
    }
}

/// 引擎线程：显示、隐藏或切换。功能没开启时提示去实验性功能里打开。
pub fn apply(op: FloaterOp) {
    let changed = with(|s| {
        s.hidden = match op {
            FloaterOp::Show => false,
            FloaterOp::Hide => true,
            FloaterOp::Toggle => !s.hidden,
        };
    });
    if changed.is_none() {
        crate::engine::push_toast(t("labs.floater_off").into(), 1600);
        return;
    }
    place();
}

/// 托盘菜单：功能开启时返回菜单项文字（显示或隐藏）。
pub fn tray_label() -> Option<&'static str> {
    with(|s| t(if s.hidden { "labs.floater_show" } else { "labs.floater_hide" }))
}

/// 钩子：落在按钮上的左键（和右键）不交给引擎，直到抬起，按钮窗口自己处理。返回 true 表示已接管。
pub fn claims(ev: &InputEvent) -> bool {
    let slot = |btn: MouseButton| match btn {
        MouseButton::Left => Some(0),
        MouseButton::Right => Some(1),
        _ => None,
    };
    let mut owned = OWNED.get();
    let claimed = match *ev {
        InputEvent::MouseDown { btn, x, y } => match (slot(btn), VISIBLE.get()) {
            (Some(i), Some((bx, by, side))) if (bx..bx + side).contains(&x) && (by..by + side).contains(&y) => {
                owned[i] = true;
                true
            }
            _ => false,
        },
        InputEvent::MouseMove { .. } => owned[0],
        InputEvent::MouseUp { btn, .. } => slot(btn).is_some_and(|i| std::mem::take(&mut owned[i])),
        _ => false,
    };
    OWNED.set(owned);
    claimed
}

unsafe fn create() -> Option<HWND> {
    let instance = GetModuleHandleW(None).ok()?.into();
    let class = w!("MousetrokeFloater");
    let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance, lpszClassName: class, hCursor: LoadCursorW(None, IDC_HAND).ok()?, ..Default::default() };
    RegisterClassW(&wc);
    let hwnd = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
        class,
        w!("Mousetroke"),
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
    .ok()?;
    // 关掉触摸、笔的视觉反馈和长按转右键（只关反馈不够，还要设窗口属性）
    let off = windows::core::BOOL(0);
    for kind in 1..=11 {
        let _ = SetWindowFeedbackSetting(hwnd, FEEDBACK_TYPE(kind), 0, size_of_val(&off) as u32, Some((&off as *const windows::core::BOOL).cast()));
    }
    let _ = SetPropW(hwnd, w!("MicrosoftTabletPenServiceProperty"), Some(HANDLE(DISABLE_PRESS_AND_HOLD as *mut _)));
    Some(hwnd)
}

/// 自定义图片：内容变了才重新解码；解不出时回落到默认图标。
fn load_image(s: &mut State) {
    let data = s.cfg.image.trim();
    if s.image.as_ref().map(|(d, _)| d.as_str()) == Some(data) || (data.is_empty() && s.image.is_none()) {
        return;
    }
    s.image = logic::decode(data).map(|img| (data.to_string(), img));
    if !data.is_empty() && s.image.is_none() {
        crate::log!("悬浮按钮：自定义图片解不出来，用默认图标");
    }
}

/// 按配置放到屏幕上并重画；隐藏时收起窗口。
fn place() {
    let Some((hwnd, hidden, cfg)) = with(|s| (s.hwnd, s.hidden, s.cfg.clone())) else { return };
    if hidden {
        VISIBLE.set(None);
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        return;
    }
    let screens = crate::labs::window::screens();
    let Some(primary) = screens.iter().find(|s| s.primary).or(screens.first()) else { return };
    let custom = (cfg.position == "custom").then(|| screens.iter().find(|s| s.name == cfg.display)).flatten();
    let screen = custom.unwrap_or(primary);
    let [l, t, r, b] = screen.area;
    let scale = screen.scale;
    let side = (cfg.side() as f32 * scale).round() as i32;
    let (x, y) = match custom {
        Some(_) => (l + (cfg.offset[0] as f32 * scale).round() as i32, t + (cfg.offset[1] as f32 * scale).round() as i32),
        None => (r - (RIGHT_GAP * scale).round() as i32 - side, t + ((b - t) as f32 * 0.62) as i32 - side / 2),
    };
    let pos = clamp((x, y), side, screen.area, scale);
    with(|s| {
        s.pos = pos;
        s.side = side;
        s.scale = scale;
    });
    redraw();
}

/// 外框离左、右、下边缘至少 [`FloaterSettings::EDGE_GAP`]，并留在工作区内。
fn clamp((x, y): (i32, i32), side: i32, [l, t, r, b]: [i32; 4], scale: f32) -> (i32, i32) {
    let gap = (FloaterSettings::EDGE_GAP as f32 * scale).round() as i32;
    (x.min(r - gap - side).max(l + gap), y.min(b - gap - side).max(t))
}

fn redraw() {
    let Some((hwnd, px, pos, side)) = with(|s| {
        let mut px = logic::render(s.side.max(1) as u32, s.image.as_ref().map(|(_, img)| img), s.moving_from.is_some());
        let opacity = if s.drawing { s.cfg.drawing_opacity } else { s.cfg.idle_opacity.max(20) };
        logic::fade(&mut px, opacity, !s.drawing);
        (s.hwnd, px, s.pos, s.side)
    }) else {
        return;
    };
    if side <= 0 {
        return;
    }
    unsafe {
        let Some(mut dib) = crate::labs::window::Dib::new(side as u32, side as u32) else {
            crate::log!("悬浮按钮：创建位图失败");
            return;
        };
        dib.px().copy_from_slice(&px);
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        let dest = POINT { x: pos.0, y: pos.1 };
        let size = SIZE { cx: side, cy: side };
        if let Err(e) = UpdateLayeredWindow(hwnd, None, Some(&dest), Some(&size), Some(dib.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA) {
            crate::log!("悬浮按钮：更新分层窗口失败 {e}");
            return;
        }
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE);
    }
    VISIBLE.set(Some((pos.0, pos.1, side)));
}

/// 开始一次按下（触摸、笔或鼠标左键）。
fn press_down(hwnd: HWND, x: i32, y: i32, at: u64, pointer: Option<u32>) -> bool {
    let started = with(|s| {
        if s.pointer.is_some() || s.mouse {
            return false;
        }
        let threshold = logic::START_DIP * s.scale;
        let ok = s.press.down(x, y, at, threshold, s.long_ms, s.cfg.locked);
        if ok {
            s.pointer = pointer;
            s.mouse = pointer.is_none();
        }
        ok
    })
    .unwrap_or(false);
    if started {
        let long = with(|s| s.long_ms).unwrap_or(500);
        unsafe {
            SetTimer(Some(hwnd), TIMER_LONG, long as u32 + 10, None);
        }
    }
    started
}

/// 处理判定结果：交给引擎、移动按钮、弹菜单。调用时不能借用着 STATE。
fn run(outs: Vec<Out>) {
    for out in outs {
        match out {
            Out::Begin(points) => {
                let btn = with(|s| {
                    s.drawing = true;
                    s.cfg.button
                })
                .unwrap_or(MouseButton::Right);
                redraw();
                let (x, y) = points[0];
                let started = crate::engine::with_engine(|e| {
                    let ok = e.floater_begin(btn, x, y);
                    if ok {
                        for &(x, y) in &points[1..] {
                            e.floater_move(x, y);
                        }
                    }
                    ok
                });
                if started != Some(true) {
                    let fg = crate::targeting::foreground_target().map(|t| format!("{} {}", t.class, t.exe.as_deref().unwrap_or("")));
                    crate::log!("悬浮按钮起笔没有开始手势（引擎 {started:?}），前台：{fg:?}");
                }
            }
            Out::Draw(x, y) => {
                crate::engine::with_engine(|e| e.floater_move(x, y));
            }
            Out::End | Out::Cancel => {
                crate::engine::with_engine(|e| if out == Out::End { e.floater_end() } else { e.floater_cancel() });
                with(|s| s.drawing = false);
                redraw();
            }
            Out::MoveStart => {
                with(|s| s.moving_from = Some(s.pos));
                redraw();
            }
            Out::MoveTo(dx, dy) => move_to(dx, dy),
            Out::MoveEnd { moved } => end_move(moved),
            Out::Menu => unsafe { menu() },
        }
    }
}

fn move_to(dx: i32, dy: i32) {
    let Some((hwnd, Some((x0, y0)), side)) = with(|s| (s.hwnd, s.moving_from, s.side)) else { return };
    let (x, y) = (x0 + dx, y0 + dy);
    let (cx, cy) = (x + side / 2, y + side / 2);
    let screens = crate::labs::window::screens();
    let Some(screen) = screens.iter().find(|s| s.contains([cx, cy])).or(screens.iter().find(|s| s.primary)) else { return };
    let pos = clamp((x, y), side, screen.area, screen.scale);
    with(|s| s.pos = pos);
    unsafe {
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), pos.0, pos.1, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE);
    }
    VISIBLE.set(Some((pos.0, pos.1, side)));
}

/// 移动结束：拖动过就按所在显示器记下位置并保存；没拖动（或被打断）就回到原处。
fn end_move(moved: bool) {
    let Some((from, pos, side, path)) = with(|s| (s.moving_from.take(), s.pos, s.side, s.path.clone())) else { return };
    if !moved {
        if let Some(from) = from {
            with(|s| s.pos = from);
        }
        redraw();
        return;
    }
    let screens = crate::labs::window::screens();
    let center = [pos.0 + side / 2, pos.1 + side / 2];
    if let Some(screen) = screens.iter().find(|s| s.contains(center)).or(screens.iter().find(|s| s.primary)) {
        let [l, t, ..] = screen.area;
        let offset = [((pos.0 - l) as f32 / screen.scale).round() as i32, ((pos.1 - t) as f32 / screen.scale).round() as i32];
        let display = screen.name.clone();
        with(|s| {
            s.cfg.position = "custom".into();
            s.cfg.display.clone_from(&display);
            s.cfg.offset = offset;
            s.scale = screen.scale;
        });
        save(path.as_deref(), |f| {
            f.position = "custom".into();
            f.display = display;
            f.offset = offset;
        });
    }
    redraw();
}

/// 改配置文件里的悬浮按钮设置；引擎约 1 秒内热加载。
fn save(path: Option<&Path>, change: impl FnOnce(&mut FloaterSettings)) {
    let Some(path) = path else { return };
    let result = Config::load(path).and_then(|mut cfg| {
        change(&mut cfg.settings.labs.floater);
        cfg.save_live(path)
    });
    if let Err(e) = result {
        crate::log!("悬浮按钮：保存设置失败 {e}");
    }
}

const MENU_HIDE: usize = 1;
const MENU_LOCK: usize = 2;
const MENU_SETTINGS: usize = 3;
const MENU_SIZE: usize = 10;

/// 长按松开或右键：隐藏、大小、锁定位置、打开设置。
unsafe fn menu() {
    let Some((hwnd, cfg, path, pos, side)) = with(|s| (s.hwnd, s.cfg.clone(), s.path.clone(), s.pos, s.side)) else { return };
    let (Ok(menu), Ok(sizes)) = (CreatePopupMenu(), CreatePopupMenu()) else { return };
    let text = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let item = |m: HMENU, id: usize, label: &str, checked: bool| {
        let label = text(label);
        let _ = AppendMenuW(m, if checked { MF_STRING | MF_CHECKED } else { MF_STRING }, id, PCWSTR(label.as_ptr()));
    };
    item(menu, MENU_HIDE, t("labs.floater_hide"), false);
    for (i, key) in ["labs.small", "labs.medium", "labs.large"].into_iter().enumerate() {
        item(sizes, MENU_SIZE + i, t(key), cfg.size as usize == i);
    }
    let size_label = text(t("labs.size"));
    let _ = AppendMenuW(menu, MF_POPUP | MF_STRING, sizes.0 as usize, PCWSTR(size_label.as_ptr()));
    item(menu, MENU_LOCK, t("labs.floater_lock"), cfg.locked);
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    item(menu, MENU_SETTINGS, t(keys::TRAY_MENU_SETTINGS), false);
    // 菜单要有前台窗口才能点别处关闭：借引擎的控制窗口（按钮本身不接受激活），关掉后把前台还给原来的程序
    let owner = crate::tray::control_hwnd().unwrap_or(hwnd);
    let previous = GetForegroundWindow();
    let _ = SetForegroundWindow(owner);
    let mut params = TPMPARAMS { cbSize: size_of::<TPMPARAMS>() as u32, ..Default::default() };
    params.rcExclude = windows::Win32::Foundation::RECT { left: pos.0, top: pos.1, right: pos.0 + side, bottom: pos.1 + side };
    let choice = TrackPopupMenuEx(menu, (TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY | TPM_VERTICAL).0, pos.0, pos.1 + side, owner, Some(&params));
    let _ = PostMessageW(Some(owner), WM_NULL, WPARAM(0), LPARAM(0));
    let _ = DestroyMenu(menu);
    if !previous.is_invalid() {
        let _ = SetForegroundWindow(previous);
        if GetForegroundWindow() != previous {
            crate::log!("悬浮按钮：菜单关闭后没能把前台还给原来的程序");
        }
    }
    match choice.0 as usize {
        MENU_HIDE => apply(FloaterOp::Hide),
        MENU_LOCK => {
            with(|s| s.cfg.locked = !cfg.locked);
            save(path.as_deref(), |f| f.locked = !cfg.locked);
        }
        MENU_SETTINGS => crate::tray::open_settings(),
        n @ MENU_SIZE..=12 => {
            let size = (n - MENU_SIZE) as u8;
            with(|s| s.cfg.size = size);
            save(path.as_deref(), |f| f.size = size);
            place();
        }
        _ => {}
    }
}

/// 触摸或笔的消息。历史点从旧到新喂给判定，只取接触中的点（笔悬停也会发更新）。
unsafe fn pointer(hwnd: HWND, msg: u32, wp: WPARAM) {
    let id = (wp.0 & 0xffff) as u32;
    let mut info = POINTER_INFO::default();
    if GetPointerInfo(id, &mut info).is_err() {
        return;
    }
    let contact = info.pointerFlags.contains(POINTER_FLAG_INCONTACT);
    let canceled = info.pointerFlags.contains(POINTER_FLAG_CANCELED);
    let at = info.dwTime as u64;
    let (x, y) = (info.ptPixelLocation.x, info.ptPixelLocation.y);
    if msg == WM_POINTERDOWN {
        if contact && !canceled {
            press_down(hwnd, x, y, at, Some(id));
        }
        return;
    }
    if with(|s| s.pointer) != Some(Some(id)) {
        return;
    }
    let outs = if canceled {
        finish_pointer(hwnd);
        with(|s| s.press.cancel().into_iter().collect()).unwrap_or_default()
    } else if msg == WM_POINTERUP {
        finish_pointer(hwnd);
        with(|s| s.press.up(at)).unwrap_or_default()
    } else {
        let mut history = vec![POINTER_INFO::default(); info.historyCount.max(1) as usize];
        let mut count = history.len() as u32;
        if GetPointerInfoHistory(id, &mut count, Some(history.as_mut_ptr())).is_err() {
            history = vec![info];
            count = 1;
        }
        history.truncate(count as usize);
        with(|s| {
            history.iter().rev().filter(|h| h.pointerFlags.contains(POINTER_FLAG_INCONTACT)).flat_map(|h| s.press.moved(h.ptPixelLocation.x, h.ptPixelLocation.y, h.dwTime as u64)).collect()
        })
        .unwrap_or_default()
    };
    run(outs);
}

fn finish_pointer(hwnd: HWND) {
    with(|s| {
        s.pointer = None;
        s.mouse = false;
    });
    unsafe {
        let _ = KillTimer(Some(hwnd), TIMER_LONG);
    }
}

fn cursor() -> (i32, i32) {
    let mut pt = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut pt);
    }
    (pt.x, pt.y)
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_POINTERACTIVATE => LRESULT(PA_NOACTIVATE as isize),
        WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP => {
            pointer(hwnd, msg, wp);
            LRESULT(0)
        }
        WM_POINTERCAPTURECHANGED => {
            // 只管正在画的那根手指；同时碰到按钮的其他触点失去捕获不影响这一笔
            let id = (wp.0 & 0xffff) as u32;
            if with(|s| s.pointer) == Some(Some(id)) {
                finish_pointer(hwnd);
                run(with(|s| s.press.cancel().into_iter().collect()).unwrap_or_default());
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = cursor();
            if press_down(hwnd, x, y, GetMessageTime() as u32 as u64, None) {
                SetCapture(hwnd);
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if with(|s| s.mouse) == Some(true) {
                let (x, y) = cursor();
                let at = GetMessageTime() as u32 as u64;
                run(with(|s| s.press.moved(x, y, at)).unwrap_or_default());
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if with(|s| s.mouse) == Some(true) {
                // 先结束会话再释放捕获：ReleaseCapture 同步发来的 WM_CAPTURECHANGED 就不会当成打断
                finish_pointer(hwnd);
                let outs = with(|s| s.press.up(GetMessageTime() as u32 as u64)).unwrap_or_default();
                let _ = ReleaseCapture();
                run(outs);
            }
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            if with(|s| s.mouse) == Some(true) {
                finish_pointer(hwnd);
                run(with(|s| s.press.cancel().into_iter().collect()).unwrap_or_default());
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            if with(|s| s.press.idle()) == Some(true) {
                menu();
            }
            LRESULT(0)
        }
        WM_TIMER if wp.0 == TIMER_LONG => {
            let _ = KillTimer(Some(hwnd), TIMER_LONG);
            let now = GetTickCount() as u64;
            run(with(|s| s.press.tick(now).into_iter().collect()).unwrap_or_default());
            LRESULT(0)
        }
        // 显示器布局、缩放或任务栏变化：重新放置
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => {
            if with(|s| s.press.idle()) == Some(true) {
                place();
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
