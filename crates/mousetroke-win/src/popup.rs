//! 弹出菜单窗口（#328）：自绘的分层置顶窗口，不抢焦点。布局与交互见 `mousetroke_core::menu`。
//!
//! 每次弹出用一个工作线程（与以前的系统菜单一样）：[`show`] 在里面建窗口、绘制，直到选中或关闭。
//! 菜单收不到键盘焦点，点击和按键由钩子交给 [`input`]：改菜单状态、决定是否吞下，再唤醒工作线程去画，
//! 钩子里不绘制。

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use mousetroke_core::matcher::modifier_class;
use mousetroke_core::menu::{Card, Menu, Node, Outcome};
use mousetroke_core::menu_icon::{self, MenuIcon};
use mousetroke_core::menu_style::{self, Colors, MenuSize, Metrics, Style};
use mousetroke_core::panel::{Area, MARGIN};
use mousetroke_core::schema::{Action, Config, MenuItem, MouseButton};
use mousetroke_engine::{InputEvent, Verdict};
use mousetroke_labs::menu::Icons;
use mousetroke_labs::panel::{Align, Icon, Image};
use crate::labs::window::Dib;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::WindowsAndMessaging::*;

/// 菜单打开时隔这么久看一次前台窗口：切到了别的窗口（如 Alt+Tab、通知）就关闭菜单。
const FOREGROUND_POLL: Duration = Duration::from_millis(100);

/// 图标在这段时间内取到就和菜单一起显示，否则先显示菜单，取到后补上。
const ICON_WAIT: Duration = Duration::from_millis(40);

struct State {
    style: &'static Style,
    size: MenuSize,
    /// 按着的键。
    down: Vec<u16>,
    /// 按下时被吞掉、还没抬起的键和鼠标键：菜单关闭后，自动重复和抬起仍要吞掉。
    keys: Vec<u16>,
    buttons: Vec<MouseButton>,
    /// 最近一次弹出的编号；新的菜单会顶掉旧的。
    last: u32,
    open: Option<Session>,
}

struct Session {
    menu: Menu,
    /// 屏幕坐标 ÷ 它 = 菜单用的逻辑坐标。
    scale: f64,
    /// 最近的指针位置（滚轮事件不带坐标），逻辑坐标。
    pointer: (f64, f64),
    /// 绘制用的工作线程。
    thread: u32,
    end: Option<End>,
}

enum End {
    Closed,
    Picked(Action),
}

static STATE: Mutex<State> = Mutex::new(State {
    style: &menu_style::STYLES[0],
    size: MenuSize::Standard,
    down: Vec::new(),
    keys: Vec::new(),
    buttons: Vec::new(),
    last: 0,
    open: None,
});

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// 启动和配置重新载入时调用。
pub(crate) fn configure(cfg: &Config) {
    let mut st = state();
    st.style = menu_style::style(&cfg.settings.menu_style);
    st.size = cfg.settings.menu_size;
}

impl State {
    fn active(&mut self) -> Option<&mut Session> {
        self.open.as_mut().filter(|s| s.end.is_none())
    }
}

impl Session {
    fn wake(&self) {
        let _ = unsafe { PostThreadMessageW(self.thread, WM_NULL, WPARAM(0), LPARAM(0)) };
    }

    fn close(&mut self) {
        self.end = Some(End::Closed);
        self.wake();
    }

    fn apply(&mut self, outcome: Outcome) {
        match outcome {
            Outcome::None => return,
            Outcome::Redraw => {}
            Outcome::Close => self.end = Some(End::Closed),
            Outcome::Pick(action) => self.end = Some(End::Picked(action)),
        }
        self.wake();
    }

    fn at(&self, x: i32, y: i32) -> (f64, f64) {
        (x as f64 / self.scale, y as f64 / self.scale)
    }
}

/// 鼠标按在打开的菜单上：悬浮按钮不能接管（菜单可能盖住它）。
pub(crate) fn covers(ev: &InputEvent) -> bool {
    let InputEvent::MouseDown { x, y, .. } = *ev else { return false };
    state().active().is_some_and(|s| s.menu.contains(s.at(x, y)))
}

/// 按在菜单外面、又不经过 [`input`] 时调用；锁屏、切换用户、显示器变化时也用它关闭菜单。
pub(crate) fn dismiss() {
    if let Some(s) = state().active() {
        s.close();
    }
}

/// 钩子回调：菜单打开时先处理输入。返回 None 表示交给引擎照常处理。
pub(crate) fn input(ev: InputEvent) -> Option<Verdict> {
    let mut st = state();
    let st = &mut *st;
    match ev {
        InputEvent::MouseMove { x, y } => {
            let s = st.active()?;
            s.pointer = s.at(x, y);
            let before = s.menu.deadline();
            let outcome = s.menu.moved(s.pointer, Instant::now());
            s.apply(outcome);
            if s.menu.deadline() != before {
                s.wake();
            }
            None
        }
        InputEvent::MouseDown { btn, x, y } => {
            // 又按下说明上次的抬起没收到（如中途锁屏），旧记录作废，免得吞掉这次的抬起
            st.buttons.retain(|b| *b != btn);
            let s = st.active()?;
            let at = s.at(x, y);
            if !s.menu.contains(at) {
                s.close();
                return None;
            }
            if clicks(btn) {
                s.menu.button(at, true);
            }
            st.buttons.push(btn);
            Some(Verdict::Swallow)
        }
        InputEvent::MouseUp { btn, x, y } => {
            // 按下时没吞的不归菜单管：如弹出菜单的手势自己的触发键
            let i = st.buttons.iter().position(|b| *b == btn)?;
            st.buttons.remove(i);
            if let Some(s) = st.active().filter(|_| clicks(btn)) {
                let outcome = s.menu.button(s.at(x, y), false);
                s.apply(outcome);
            }
            Some(Verdict::Swallow)
        }
        InputEvent::Wheel(rows) => {
            let s = st.active()?;
            if !s.menu.contains(s.pointer) {
                return None;
            }
            let outcome = s.menu.wheel(s.pointer, rows, Instant::now());
            s.apply(outcome);
            Some(Verdict::Swallow)
        }
        InputEvent::KeyUp(vk) => {
            st.down.retain(|k| *k != vk);
            let i = st.keys.iter().position(|k| *k == vk)?;
            st.keys.remove(i);
            Some(Verdict::Swallow)
        }
        InputEvent::KeyDown(vk) => {
            let repeat = st.down.contains(&vk);
            if !repeat {
                st.down.push(vk);
            }
            let ours = st.keys.contains(&vk);
            let Some(s) = st.active() else { return ours.then_some(Verdict::Swallow) };
            // 弹出前就按着的键（如弹出菜单的手势里的键）不是给菜单按的
            if repeat && !ours {
                return None;
            }
            let shortcut = |class: Option<u16>| matches!(class, Some(0x11 | 0x12 | 0x5B));
            // Ctrl、Alt、Win 多半是切换程序等系统快捷键：关闭菜单，键照常交给系统
            if shortcut(modifier_class(vk)) || [0x11, 0x12, 0x5B, 0x5C].into_iter().any(|k| crate::input::is_vk_pressed(mousetroke_core::keyseq::Key::Vk(k))) {
                s.close();
                return None;
            }
            // Shift、大写锁定、截屏、音量和媒体键不影响菜单
            if modifier_class(vk).is_some() || matches!(vk, 0x14 | 0x2C | 0xA6..=0xB7) {
                return None;
            }
            // 其余的键都归菜单，不落到下面的程序里
            let outcome = s.menu.key(vk);
            s.apply(outcome);
            if !ours {
                st.keys.push(vk);
            }
            Some(Verdict::Swallow)
        }
    }
}

fn clicks(btn: MouseButton) -> bool {
    matches!(btn, MouseButton::Left | MouseButton::Right)
}

/// 自绘菜单读屏软件读不到，也不跟随高对比度主题；前台是管理员窗口时钩子收不到点击。这几种情况用系统菜单。
fn needs_system_menu() -> bool {
    let mut reader = windows::core::BOOL(0);
    let mut contrast = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETSCREENREADER, 0, Some((&mut reader as *mut windows::core::BOOL).cast()), Default::default());
        let _ = SystemParametersInfoW(SPI_GETHIGHCONTRAST, contrast.cbSize, Some((&mut contrast as *mut HIGHCONTRASTW).cast()), Default::default());
    }
    reader.as_bool() || contrast.dwFlags.contains(HCF_HIGHCONTRASTON) || crate::hooks::elevated_foreground().is_some()
}

/// 在屏幕坐标 `pos` 弹出菜单，返回选中的动作。**必须在专用工作线程调用**：关闭前不返回。
pub(crate) fn show(items: Vec<MenuItem>, pos: (i32, i32)) -> Option<Action> {
    if items.is_empty() {
        return None;
    }
    if needs_system_menu() {
        return crate::input::show_context_menu(&items, pos.0, pos.1).map(|item| item.action);
    }
    let (style, size) = {
        let st = state();
        (st.style, st.size)
    };
    let area = mousetroke_engine::Host::panel_area(&crate::engine::SystemHost, pos.0, pos.1);
    run(items, pos, area, style.colors(crate::panel::dark()), size.metrics())
}

fn run(items: Vec<MenuItem>, pos: (i32, i32), area: Area, colors: &Colors, metrics: Metrics) -> Option<Action> {
    let start = Instant::now();
    let (scale, work) = (area.scale as f64, area.work);
    let mut root = Node::new(items);
    unsafe { measure(&mut root, &metrics, area.scale) };
    let logical = |v: i32| v as f64 / scale;
    let menu = Menu::new(root, metrics, (logical(pos.0), logical(pos.1)), [work.0, work.1, work.2, work.3].map(logical));
    let thread = unsafe { GetCurrentThreadId() };
    let (images, size) = (menu.images(), (metrics.icon as f32 * area.scale).round() as u32);
    // 先建好本线程的消息队列，钩子才能唤醒它
    let mut msg = MSG::default();
    let _ = unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE) };
    let session = Session { menu, scale, pointer: (logical(pos.0), logical(pos.1)), thread, end: None };
    let id = {
        let mut st = state();
        if let Some(old) = st.active() {
            old.close();
        }
        st.last = st.last.wrapping_add(1);
        st.open = Some(session);
        st.last
    };
    let mut windows = Windows { metrics, colors: *colors, scale: area.scale, icons: Icons::new(), shown: RefCell::default() };
    let mut pending = load_icons(images, size, thread);
    if let Some(icons) = pending.as_ref().and_then(|rx| rx.recv_timeout(ICON_WAIT).ok()) {
        (windows.icons, pending) = (icons, None);
    }
    let foreground = unsafe { GetForegroundWindow() };
    let mut first = Some(start);
    loop {
        let (cards, deadline) = {
            let mut st = state();
            if st.last != id {
                return None;
            }
            let Some(s) = &mut st.open else { return None };
            if s.end.is_none() {
                let outcome = s.menu.tick(Instant::now());
                s.apply(outcome);
                let now = unsafe { GetForegroundWindow() };
                if !now.is_invalid() && now != foreground {
                    s.end = Some(End::Closed);
                }
            }
            if s.end.is_some() {
                return match st.open.take()?.end {
                    Some(End::Picked(action)) => Some(action),
                    _ => None,
                };
            }
            (s.menu.cards(), s.menu.deadline())
        };
        if let Some(icons) = pending.as_ref().and_then(|rx| rx.try_recv().ok()) {
            (windows.icons, pending) = (icons, None);
            windows.shown.borrow_mut().iter_mut().for_each(|(_, card)| *card = None);
        }
        if !unsafe { windows.draw(cards) } {
            // 显示不出来就结束，免得看不见的菜单还在接收按键
            let mut st = state();
            if st.last == id {
                st.open = None;
            }
            return None;
        }
        if let Some(start) = first.take() {
            crate::log!("弹出菜单已显示，用时 {}ms", start.elapsed().as_millis());
        }
        let wait = deadline.map_or(FOREGROUND_POLL, |at| at.saturating_duration_since(Instant::now()).min(FOREGROUND_POLL));
        unsafe {
            MsgWaitForMultipleObjectsEx(None, wait.as_millis() as u32 + 1, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
        }
    }
}

/// 在另一个线程里取图片图标（程序图标可能要查注册表、读磁盘），取完唤醒菜单线程；没有要取的返回 None。
fn load_icons(images: Vec<MenuIcon>, size: u32, thread: u32) -> Option<Receiver<Icons>> {
    if images.is_empty() {
        return None;
    }
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let sites = menu_icon::site_dir(&crate::log::path());
        let _ = tx.send(mousetroke_labs::menu::load_icons(&images, size, &sites, |id| app_icon(id, size)));
        let _ = unsafe { PostThreadMessageW(thread, WM_NULL, WPARAM(0), LPARAM(0)) };
    });
    Some(rx)
}

/// 程序图标；取到过的记住，下次打开菜单不用再找。
fn app_icon(id: &str, size: u32) -> Option<Icon> {
    static FOUND: Mutex<Option<HashMap<(String, u32), Icon>>> = Mutex::new(None);
    let found = || FOUND.lock().unwrap_or_else(PoisonError::into_inner);
    let key = (id.to_string(), size);
    if let Some(icon) = found().as_ref().and_then(|m| m.get(&key).cloned()) {
        return Some(icon);
    }
    let path: Vec<u16> = crate::app_path::resolve_exe(id)?.to_string_lossy().encode_utf16().chain([0]).collect();
    let icon = unsafe { crate::panel::icon(&path, size) }?;
    found().get_or_insert_default().insert(key, icon.clone());
    Some(icon)
}

/// 按界面字体量出各级菜单的宽度。
unsafe fn measure(root: &mut Node, m: &Metrics, scale: f32) {
    let dc = CreateCompatibleDC(None);
    let font = font(mousetroke_core::i18n::ui_font(mousetroke_core::i18n::lang()), m.font * scale, false);
    let old = SelectObject(dc, font.into());
    root.measure(m, &mut |label| {
        let mut size = SIZE::default();
        let _ = GetTextExtentPoint32W(dc, &label.encode_utf16().collect::<Vec<_>>(), &mut size);
        // 多留一点：取整后刚好的宽度可能让末尾变成省略号
        size.cx as f64 / scale as f64 + 1.0
    });
    SelectObject(dc, old);
    let _ = DeleteObject(font.into());
    let _ = DeleteDC(dc);
}

unsafe fn font(face: &str, size: f32, bold: bool) -> HFONT {
    let face: Vec<u16> = face.encode_utf16().chain([0]).collect();
    CreateFontW(-size.round() as i32, 0, 0, 0, if bold { 700 } else { 400 }, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, DEFAULT_QUALITY, 0, PCWSTR(face.as_ptr()))
}

/// 菜单文字都在不透明的底色上，直接用 GDI 画，与系统菜单一样清晰（ClearType 跟随系统设置）。
/// GDI 会把画到的像素的 alpha 清零，画完补回不透明。
unsafe fn draw_texts(dst: &mut Dib, img: &Image, face: &str) -> bool {
    SetBkMode(dst.dc, TRANSPARENT);
    // 菜单项的文字、首字色块里的字各一种字体
    let mut fonts: Vec<(f32, bool, HFONT)> = Vec::new();
    let original = GetCurrentObject(dst.dc, OBJ_FONT);
    for t in &img.texts {
        let font = match fonts.iter().find(|f| (f.0, f.1) == (t.size, t.bold)) {
            Some(f) => f.2,
            None => {
                fonts.push((t.size, t.bold, font(face, t.size, t.bold)));
                fonts[fonts.len() - 1].2
            }
        };
        SelectObject(dst.dc, font.into());
        let half = (t.size * 0.8).ceil();
        let mut area = RECT { left: t.x.round() as i32, top: (t.y - half).round() as i32, right: (t.x + t.w).ceil() as i32, bottom: (t.y + half).round() as i32 };
        SetTextColor(dst.dc, COLORREF((t.color & 0xff) << 16 | t.color & 0xff00 | t.color >> 16));
        let mut text: Vec<u16> = t.text.encode_utf16().collect();
        DrawTextW(dst.dc, &mut text, &mut area, DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | if t.align == Align::Center { DT_CENTER | DT_NOCLIP } else { DT_END_ELLIPSIS });
        let _ = GdiFlush();
        // ClearType 会向左右多染一个像素
        for y in area.top..area.bottom {
            let row = y as usize * img.w as usize;
            dst.px()[row + area.left as usize - 1..=row + area.right as usize].iter_mut().for_each(|p| *p |= 0xff00_0000);
        }
    }
    SelectObject(dst.dc, original);
    for (_, _, font) in fonts {
        let _ = DeleteObject(font.into());
    }
    true
}

/// 每一级菜单一个窗口。
struct Windows {
    metrics: Metrics,
    colors: Colors,
    scale: f32,
    icons: Icons,
    shown: RefCell<Vec<(HWND, Option<Card>)>>,
}

impl Windows {
    /// 只重画变了的卡片。窗口建不出来或画不上时返回 false。
    unsafe fn draw(&self, cards: Vec<Card>) -> bool {
        let mut shown = self.shown.borrow_mut();
        for (hwnd, old) in shown.iter_mut().skip(cards.len()) {
            if old.take().is_some() {
                let _ = ShowWindow(*hwnd, SW_HIDE);
            }
        }
        for (i, card) in cards.into_iter().enumerate() {
            if i == shown.len() {
                let Some(hwnd) = create() else {
                    crate::log!("弹出菜单：创建窗口失败");
                    return false;
                };
                shown.push((hwnd, None));
            }
            let (hwnd, old) = &mut shown[i];
            if old.as_ref() == Some(&card) {
                continue;
            }
            let img = mousetroke_labs::menu::render(&card, &self.metrics, &self.colors, &self.icons, self.scale);
            let origin = |v: f64| (v * self.scale as f64).round() as i32 - (MARGIN * self.scale).round() as i32;
            if !crate::panel::present(*hwnd, &img, (origin(card.x), origin(card.y)), draw_texts) {
                return false;
            }
            if old.is_none() {
                let _ = ShowWindow(*hwnd, SW_SHOWNOACTIVATE);
                let _ = SetWindowPos(*hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE);
            }
            *old = Some(card);
        }
        true
    }
}

impl Drop for Windows {
    fn drop(&mut self) {
        for (hwnd, _) in self.shown.take() {
            let _ = unsafe { DestroyWindow(hwnd) };
        }
    }
}

unsafe fn create() -> Option<HWND> {
    let instance = GetModuleHandleW(None).ok()?.into();
    let class = w!("MousetrokePopupMenu");
    // 重复注册会失败，无妨
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance, lpszClassName: class, hCursor: LoadCursorW(None, IDC_ARROW).ok()?, ..Default::default() });
    CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, class, None, WS_POPUP, 0, 0, 1, 1, None, None, Some(instance), None).ok()
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

#[cfg(test)]
#[path = "popup_tests.rs"]
mod tests;
