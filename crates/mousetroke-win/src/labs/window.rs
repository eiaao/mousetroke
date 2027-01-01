use super::*;
use mousetroke_core::schema::PetSettings;
use mousetroke_labs::{
    controls::{self, Drag, Pointer},
    render::Frame,
};
use std::path::Path;
use windows::{
    core::{w, BOOL, PCWSTR},
    Win32::{
        Foundation::{COLORREF, HWND, LRESULT, POINT, RECT, SIZE, WPARAM},
        Graphics::Gdi::*,
        System::{LibraryLoader::GetModuleHandleW, RemoteDesktop::*},
        UI::HiDpi::*,
    },
};

thread_local! {
    // Preserve the press point even if the cursor moves before the next tick.
    static PRESS: Cell<Option<[i32; 2]>> = const {Cell::new(None)};
}
pub static CHANGED: AtomicBool = AtomicBool::new(false);
pub static LOCKED: AtomicBool = AtomicBool::new(false);
pub struct Screen {
    pub name: String,
    pub area: [i32; 4],
    pub scale: f32,
    pub primary: bool,
}
impl Screen {
    pub fn contains(&self, [x, y]: [i32; 2]) -> bool {
        let [l, t, r, b] = self.area;
        x >= l && x < r && y >= t && y < b
    }
}
unsafe fn screen(mon: HMONITOR) -> Option<Screen> {
    let mut mi = MONITORINFOEXW::default();
    mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    if !GetMonitorInfoW(mon, &mut mi.monitorInfo).as_bool() {
        return None;
    }
    let r = mi.monitorInfo.rcWork;
    let mut x = 96;
    let mut y = 96;
    let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut x, &mut y);
    Some(Screen {
        name: String::from_utf16_lossy(&mi.szDevice)
            .trim_end_matches('\0')
            .into(),
        area: [r.left, r.top, r.right, r.bottom],
        scale: (x as f32 / 96.).clamp(1., 4.),
        primary: mi.monitorInfo.dwFlags & 1 != 0,
    })
}
/// 这一点所在的显示器，按完整边界判断（任务栏上也算）；不在任何显示器上时取最近的。
pub fn screen_at(x: i32, y: i32) -> Option<Screen> {
    unsafe { screen(MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST)) }
}
pub fn screens() -> Vec<Screen> {
    unsafe extern "system" fn visit(mon: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        (*(data.0 as *mut Vec<Screen>)).extend(screen(mon));
        BOOL(1)
    }
    let mut list = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(visit),
            LPARAM(&mut list as *mut _ as isize),
        );
    }
    if list.is_empty() {
        list.push(Screen {
            name: String::new(),
            area: [0, 0, 800, 600],
            scale: 1.,
            primary: true,
        })
    }
    list
}
pub fn reduced() -> bool {
    let mut on = BOOL(1);
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&mut on as *mut BOOL).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    !on.as_bool()
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_DPICHANGED | WM_DISPLAYCHANGE | WM_SETTINGCHANGE => CHANGED.store(true, Release),
        WM_WTSSESSION_CHANGE => {
            LOCKED.store(
                !matches!(
                    wp.0 as u32,
                    WTS_SESSION_UNLOCK
                        | WTS_CONSOLE_CONNECT
                        | WTS_REMOTE_CONNECT
                        | WTS_SESSION_LOGON
                ),
                Release,
            );
            GATE.invalidate();
        }
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_LBUTTONDOWN => {
            PRESS.set(Some([lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32]));
            SetCapture(hwnd);
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            return LRESULT(0);
        }
        WM_RBUTTONUP => {
            crate::tray::request_pet_menu(hwnd);
            return LRESULT(0);
        }
        WM_SYSCOMMAND if wp.0 & 0xfff0 == SC_MINIMIZE as usize => return LRESULT(0),
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}
/// 32 位 DIB 节；手势列表面板也用它画分层窗口。
pub(crate) struct Dib {
    pub(crate) dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    len: usize,
}
impl Dib {
    pub(crate) unsafe fn new(w: u32, h: u32) -> Option<Self> {
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return None;
        }
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let Ok(bmp) = CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(dc);
            return None;
        };
        let old = SelectObject(dc, bmp.into());
        Some(Self {
            dc,
            bmp,
            old,
            bits: bits.cast(),
            len: (w * h) as usize,
        })
    }
    pub(crate) fn px(&mut self) -> &mut [u32] {
        unsafe { std::slice::from_raw_parts_mut(self.bits, self.len) }
    }
}
impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}
// Only static physical legends are cached. A shortcut or a bubble is
// composited from the current scratch buffer and is never put in this map.
#[derive(Default)]
struct Legend {
    size: i32,
    name: String,
    mask: Vec<u8>,
    extent: SIZE,
}

/// Scratch masks use grayscale antialiasing. TextOutW alone destroys the DIB alpha.
unsafe fn draw_text(dst: &mut Dib, f: &Frame, legends: &mut Vec<Legend>) {
    if f.labels.is_empty() {
        return;
    }
    let max = f.labels.iter().map(|l| l.size).max().unwrap_or(1);
    let (w, h) = (f.w.min((max * 40) as u32), max as u32 * 2 + 4);
    let Some(mut mask) = Dib::new(w, h) else {
        return;
    };
    SetTextColor(mask.dc, COLORREF(0xffffff));
    SetBkColor(mask.dc, COLORREF(0));
    let face: Vec<_> = mousetroke_core::i18n::ui_font(mousetroke_core::i18n::lang())
        .encode_utf16()
        .chain([0])
        .collect();
    let mut fonts = std::collections::BTreeMap::new();
    legends.resize_with(f.legends, Legend::default);
    for (i, l) in f.labels.iter().enumerate().filter(|(_, l)| l.alpha != 0) {
        let cached = legends.get_mut(i);
        let (size, data) = if let Some(c) = cached.filter(|c| c.size == l.size && c.name == l.text)
        {
            (c.extent, Some(c.mask.as_slice()))
        } else {
            let font = *fonts.entry(l.size).or_insert_with(|| {
                CreateFontW(
                    -l.size,
                    0,
                    0,
                    0,
                    600,
                    0,
                    0,
                    0,
                    FONT_CHARSET(1),
                    FONT_OUTPUT_PRECISION(0),
                    FONT_CLIP_PRECISION(0),
                    FONT_QUALITY(4),
                    0,
                    PCWSTR(face.as_ptr()),
                )
            });
            let old = SelectObject(mask.dc, font.into());
            let text: Vec<_> = l.text.encode_utf16().collect();
            let mut size = SIZE::default();
            let _ = GetTextExtentPoint32W(mask.dc, &text, &mut size);
            let _ = TextOutW(mask.dc, 0, 0, &text);
            let _ = GdiFlush();
            SelectObject(mask.dc, old);
            size.cx = size.cx.clamp(0, w as i32);
            size.cy = size.cy.clamp(0, h as i32);
            if let Some(c) = legends.get_mut(i) {
                c.size = l.size;
                c.name.clone_from(&l.text);
                c.extent = size;
                c.mask.clear();
                for row in mask.px().chunks_exact(w as usize).take(size.cy as usize) {
                    c.mask
                        .extend(row[..size.cx as usize].iter().map(|p| *p as u8));
                }
            }
            (size, None)
        };
        let pixels = dst.px();
        let tmp = mask.px();
        for y in 0..size.cy.min(h as i32) {
            let dy = l.y - size.cy / 2 + y;
            if dy < 0 || dy >= f.h as i32 {
                continue;
            }
            for x in 0..size.cx.min(w as i32) {
                let dx = l.x - size.cx / 2 + x;
                if dx < 0 || dx >= f.w as i32 {
                    continue;
                }
                let alpha = match data {
                    Some(bytes) => bytes[(y * size.cx + x) as usize],
                    None => tmp[(y * w as i32 + x) as usize] as u8,
                };
                let a = alpha as u32 * l.alpha as u32 / 255;
                if a == 0 {
                    continue;
                }
                let px = &mut pixels[(dy * f.w as i32 + dx) as usize];
                let mix = |shift: u32| {
                    ((l.color >> shift & 255) * a + (*px >> shift & 255) * (255 - a)) / 255
                };
                *px = (a + (*px >> 24) * (255 - a) / 255) << 24
                    | mix(16) << 16
                    | mix(8) << 8
                    | mix(0);
            }
        }
    }
    for font in fonts.into_values() {
        let _ = DeleteObject(font.into());
    }
}
pub struct Window {
    hwnd: HWND,
    visible: bool,
    pos: [i32; 2],
    size: [i32; 2],
    legends: Vec<Legend>,
    interactive: bool,
    pub scale: f32,
    pub raise: bool,
}
impl Window {
    pub fn new(pet: bool) -> Option<Self> {
        unsafe {
            let class = if pet {
                w!("MousetrokeLabsPet")
            } else {
                w!("MousetrokeLabsKeys")
            };
            let instance = GetModuleHandleW(None).ok()?.into();
            let wc = WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: instance,
                lpszClassName: class,
                ..Default::default()
            };
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_TOPMOST
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOOLWINDOW,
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
            .ok()?;
            let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
            Some(Self {
                hwnd,
                visible: false,
                pos: [0; 2],
                size: [0; 2],
                legends: Vec::new(),
                interactive: false,
                scale: 1.,
                raise: true,
            })
        }
    }
    pub fn hide(&mut self) {
        if self.visible {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
            self.visible = false
        }
    }
    /// Replace a revoked frame in place. Never reveal a hidden pet while
    /// the next focus check is pending.
    pub fn rest_if_visible(&mut self, frame: Option<&Frame>, generation: u64) {
        if !self.visible {
            return;
        }
        if let Some(frame) = frame {
            self.show(frame, self.pos, true, generation)
        } else {
            self.hide()
        }
    }
    fn handle(&mut self, enable: bool) {
        if enable == self.interactive {
            return;
        }
        self.interactive = enable;
        unsafe {
            let flags = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            let bit = WS_EX_TRANSPARENT.0 as isize;
            SetWindowLongPtrW(
                self.hwnd,
                GWL_EXSTYLE,
                if enable { flags & !bit } else { flags | bit },
            );
        }
    }
    pub fn show(&mut self, f: &Frame, pos: [i32; 2], dirty: bool, generation: u64) {
        unsafe {
            if !self.visible || dirty {
                let Some(mut dib) = Dib::new(f.w, f.h) else {
                    self.hide();
                    return;
                };
                dib.px().copy_from_slice(&f.px);
                draw_text(&mut dib, f, &mut self.legends);
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                let dest = POINT {
                    x: pos[0],
                    y: pos[1],
                };
                let size = SIZE {
                    cx: f.w as i32,
                    cy: f.h as i32,
                };
                if GATE.version() != generation
                    || UpdateLayeredWindow(
                        self.hwnd,
                        None,
                        Some(&dest),
                        Some(&size),
                        Some(dib.dc),
                        Some(&POINT::default()),
                        COLORREF(0),
                        Some(&blend),
                        ULW_ALPHA,
                    )
                    .is_err()
                {
                    self.hide();
                    return;
                }
                self.size = [size.cx, size.cy];
            }
            // Show Desktop can lower or minimize a topmost tool window
            // without the renderer receiving a new frame.
            let minimized = IsIconic(self.hwnd).as_bool();
            if !self.visible || minimized || !IsWindowVisible(self.hwnd).as_bool() {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.visible = true;
            }
            if self.pos != pos || minimized || self.raise {
                let _ = SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOPMOST),
                    pos[0],
                    pos[1],
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOSIZE,
                );
                self.raise = false;
            }
            self.pos = pos;
        }
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            let _ = WTSUnRegisterSessionNotification(self.hwnd);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

impl Window {
    pub fn cancel(&mut self, drag: &mut Drag, cfg: &mut PetSettings) {
        PRESS.set(None);
        drag.cancel(cfg);
        self.handle(false);
        self.hide();
    }
    pub fn interact(
        &mut self,
        drag: &mut Drag,
        cfg: &mut PetSettings,
        path: Option<&Path>,
        screen: &Screen,
        cursor: [i32; 2],
    ) -> bool {
        if let Some(local) = PRESS.take() {
            drag.press(cfg, self.pos, local, self.scale);
        }
        let p = Pointer {
            cursor,
            display: &screen.name,
            area: screen.area,
            scale: screen.scale,
            down: unsafe { GetAsyncKeyState(1) } < 0,
            escape: unsafe { GetAsyncKeyState(27) } < 0,
        };
        if drag.update(cfg, p, Instant::now()) {
            if let Some(path) = path {
                if controls::save_position(path, cfg).is_err() {
                    crate::log!("无法保存桌宠位置");
                }
            }
        }
        // Layered windows pass completely transparent pixels through.
        self.handle(!cfg.click_through || drag.active());
        drag.active()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mousetroke_core::schema::KeyvizMode;
    use mousetroke_labs::privacy::Signals;

    #[test]
    #[ignore = "requires a Windows desktop for off-screen layered windows"]
    fn hot_reload_wakes_the_same_window_owner_until_shutdown() {
        let mut cfg = Config::default();
        cfg.settings.labs.pet.enabled = true;
        cfg.settings.labs.keyviz.enabled = true;
        let mut rt = Runtime::new(cfg.settings.labs.clone(), false);
        rt.reduced = true;
        EXIT.store(false, Release);
        input::start(&cfg);
        assert!(GATE.decide(
            GATE.version(),
            Signals {
                password: Some(false),
                ..Signals::default()
            }
        ));
        let generation = GATE.ticket().unwrap();
        let (updates, rx) = mpsc::channel();
        let (report, seen) = mpsc::channel();
        let owner = thread::spawn(move || {
            pump();
            let mut w = Window::new(true).unwrap();
            let mut seq = 0;
            while !EXIT.load(Acquire) {
                pump();
                let next = rx.try_iter().last();
                if let Some(cfg) = next {
                    assert!(!rt.apply_settings(cfg));
                } else if seq > 0 {
                    // Long wait makes a missing WM_NULL wake observable.
                    wait_for_messages(5000);
                    continue;
                }
                rt.tick(generation, 1., 1., 0);
                w.show(
                    &rt.skin.as_ref().unwrap().frame,
                    [-30000, -30000],
                    rt.pet_dirty,
                    generation,
                );
                let visible = unsafe { IsWindowVisible(w.hwnd).as_bool() };
                report
                    .send((w.hwnd.0 as usize, visible, rt.cfg.clone()))
                    .unwrap();
                seq += 1;
            }
        });
        let timeout = Duration::from_secs(3);
        let (hwnd, visible, _) = seen.recv_timeout(timeout).unwrap();
        assert!(visible);
        WORKER.set(Some(Worker {
            thread: owner,
            updates,
            last: cfg.settings.labs.clone(),
        }));
        configure(&cfg, None);
        assert!(seen.try_recv().is_err());
        for i in 0..12 {
            cfg.settings.labs.keyviz.opacity = 35 + i;
            cfg.settings.labs.pet.show_keys = i % 2 == 0;
            cfg.settings.labs.pet.position = "custom".into();
            cfg.settings.labs.pet.offset = [i as i32 * 2, 100];
            configure(&cfg, None);
            let (current, visible, applied) = seen.recv_timeout(timeout).unwrap();
            assert!(visible && hwnd == current);
            assert_eq!(applied, cfg.settings.labs);
            assert_eq!(GATE.ticket(), Some(generation));
        }
        let t = Instant::now();
        stop();
        EXIT.store(false, Release);
        assert!(t.elapsed() < timeout);
    }

    #[test]
    #[ignore = "requires a Windows desktop for off-screen layered windows"]
    fn pet_stays_visible_but_input_disappears_when_focus_is_revoked() {
        let mut cfg = Config::default();
        cfg.settings.labs.pet.enabled = true;
        cfg.settings.labs.keyviz.enabled = true;
        cfg.settings.labs.keyviz.mode = KeyvizMode::All;
        let mut rt = Runtime::new(cfg.settings.labs.clone(), false);
        let mut pet = Window::new(true);
        let mut keys = Window::new(false);
        let pos = [-30000, -30000];
        let visible =
            |w: &Option<Window>| unsafe { IsWindowVisible(w.as_ref().unwrap().hwnd).as_bool() };
        let normal = Signals {
            password: Some(false),
            ..Signals::default()
        };
        input::start(&cfg);
        rt.idle(1.);
        let resting_pixels = rt.skin.as_ref().unwrap().frame.px.clone();
        for i in 0..32 {
            assert!(GATE.decide(GATE.version(), normal));
            let v = GATE.ticket().unwrap();
            for x in 0..1024 {
                observe(InputEvent::MouseMove { x, y: 5 }, false, false, LPARAM(0));
            }
            assert_eq!(input::queued(), 0);
            input::send(
                Kind::Key(Key {
                    scan: 30,
                    vk: 65,
                    down: true,
                    ..Key::default()
                }),
                false,
            );
            rt.tick(v, 1., 1., input::queued());
            assert!(rt.pet.bubble.is_some());
            pet.as_mut()
                .unwrap()
                .show(&rt.skin.as_ref().unwrap().frame, pos, true, v);
            keys.as_mut()
                .unwrap()
                .show(rt.keyframe.as_ref().unwrap(), pos, true, v);
            assert!(visible(&pet) && visible(&keys));
            if i % 2 == 0 {
                GATE.invalidate();
                revoke_frame(&mut rt, &mut keys, &mut pet);
            } else {
                let Presentation::Idle(generation) = GATE.resolve(v, Signals::default()) else {
                    panic!("expected idle");
                };
                rt.idle(1.);
                keys.as_mut().unwrap().hide();
                pet.as_mut().unwrap().show(
                    &rt.skin.as_ref().unwrap().frame,
                    pos,
                    rt.pet_dirty,
                    generation,
                );
            }
            assert!(visible(&pet) && !visible(&keys));
            assert!(rt.keyframe.is_none() && rt.pet.bubble.is_none() && rt.pet.held.is_empty());
            let frame = &rt.skin.as_ref().unwrap().frame;
            assert_eq!(frame.labels.len(), frame.legends);
            assert!(frame.px.iter().any(|px| px >> 24 == 255));
            assert!(
                frame.px == resting_pixels,
                "a stale highlight or bubble survived"
            );
            assert!(GATE.ticket().is_none());
        }
        // A confirmed password keeps just the clean covered pet visible.
        rt.reduced = true;
        let Presentation::Covered(generation) = GATE.resolve(
            GATE.version(),
            Signals {
                password: Some(true),
                ..normal
            },
        ) else {
            panic!("expected covered eyes")
        };
        rt.covered(1.);
        let frame = &rt.skin.as_ref().unwrap().frame;
        pet.as_mut()
            .unwrap()
            .show(frame, pos, rt.pet_dirty, generation);
        assert!(visible(&pet) && !visible(&keys));
        assert!(GATE.ticket().is_none() && rt.keyframe.is_none());
        assert!(frame.px != resting_pixels && !frame.px.contains(&0xff18c8ff));
        assert_eq!(frame.labels.len(), frame.legends);
        pet.as_mut().unwrap().hide();
        revoke_frame(&mut rt, &mut keys, &mut pet);
        assert!(!visible(&pet));
        input::stop();
    }
}
