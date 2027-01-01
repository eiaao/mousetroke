//! 覆盖层的 Wayland 部分：每个屏幕一个 layer-shell 窗口、两块共享内存缓冲；顺带取得键盘布局。
//!
//! 菜单和手势列表另用一个浮层窗口：同样铺满屏幕，但只有卡片上能点，打开时由 KWin 给它键盘焦点，
//! 所以只在它有焦点时收得到按键。点卡片以外的地方，点击照常落到下面的窗口。
use std::fs::File;
use std::io;
use std::os::fd::{AsFd, AsRawFd, FromRawFd, RawFd};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU8, Ordering};

use memmap2::{Mmap, MmapMut};
use wayland_client::protocol::{
    wl_buffer::{self, WlBuffer},
    wl_callback::{self, WlCallback},
    wl_compositor::WlCompositor,
    wl_keyboard::{self, WlKeyboard},
    wl_output::{self, WlOutput},
    wl_pointer::{self, WlPointer},
    wl_region::WlRegion,
    wl_registry::{self, WlRegistry},
    wl_seat::WlSeat,
    wl_shm::{self, WlShm},
    wl_shm_pool::WlShmPool,
    wl_surface::WlSurface,
};
use wayland_client::{delegate_noop, Connection, Dispatch, EventQueue, QueueHandle, WEnum};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1::{Shape, WpCursorShapeDeviceV1},
    wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
};
use wayland_protocols::wp::text_input::zv3::client::{zwp_text_input_manager_v3::ZwpTextInputManagerV3, zwp_text_input_v3::{self, ZwpTextInputV3}};
use wayland_protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1},
    zwlr_layer_surface_v1::{self, Anchor, KeyboardInteractivity, ZwlrLayerSurfaceV1},
};

use mousetroke_core::schema::MouseButton;

use super::paint::{over, Rect};
use super::Scene;
use crate::kwin::Screen;
use crate::popup::Card;

mod keystate {
    #[allow(clippy::single_component_path_imports)] // 生成代码通过 super::wayland_client 引用
    use wayland_client;
    pub mod __interfaces {
        use wayland_client::backend as wayland_backend;
        wayland_scanner::generate_interfaces!("protocols/keystate.xml");
    }
    use self::__interfaces::*;
    wayland_scanner::generate_client_code!("protocols/keystate.xml");
}
use keystate::org_kde_kwin_keystate::{self, OrgKdeKwinKeystate};

/// KWin 里滚轮一格的滚动量；触控板是连续的，攒够一格算一格。
const NOTCH: f64 = 15.0;

/// 浮层收到的输入，坐标为全局逻辑坐标。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Input {
    Move(f64, f64),
    /// 指针离开卡片。
    Out,
    Button(MouseButton, bool),
    /// 正 = 向下，单位格。
    Wheel(i32),
    /// evdev 键码。
    Key(u16, bool),
    /// 失去键盘焦点。
    Leave,
}

fn other(e: impl std::fmt::Display) -> io::Error {
    io::Error::other(e.to_string())
}

struct Buffer {
    buffer: WlBuffer,
    /// 在共享内存里的起点（像素）。
    start: usize,
    busy: bool,
    /// 上次画过之后变化的区域（像素）。
    stale: Option<Rect>,
}

struct Memory {
    map: MmapMut,
    size: (usize, usize),
    buffers: [Buffer; 2],
}

struct Surface {
    screen: String,
    surface: WlSurface,
    layer: ZwlrLayerSurfaceV1,
    viewport: WpViewport,
    /// KWin 给的逻辑尺寸；收到之前不能提交内容。
    size: Option<(u32, u32)>,
    memory: Option<Memory>,
    /// 上一帧还没上屏。
    frame: Option<WlCallback>,
    changed: bool,
}

impl Drop for Surface {
    fn drop(&mut self) {
        if let Some(memory) = &self.memory {
            memory.buffers.iter().for_each(|b| b.buffer.destroy());
        }
        self.viewport.destroy();
        self.layer.destroy();
        self.surface.destroy();
    }
}

struct Popup {
    surface: Surface,
    /// 所在屏幕左上角的全局坐标。
    origin: (f64, f64),
    cards: Vec<Card>,
    focused: bool,
}

#[derive(Default)]
struct Globals {
    seat: Option<WlSeat>,
    text_manager: Option<ZwpTextInputManagerV3>,
    ime: Option<ZwpTextInputV3>,
    preedit: String,
    committed: String,
    masks: [u32; 4],
    compositor: Option<WlCompositor>,
    shm: Option<WlShm>,
    layers: Option<ZwlrLayerShellV1>,
    viewporter: Option<WpViewporter>,
    /// (注册编号, 输出, 名称)
    outputs: Vec<(u32, WlOutput, String)>,
    surfaces: Vec<Surface>,
    popup: Option<Popup>,
    inputs: Vec<Input>,
    pointer: Option<WlPointer>,
    /// 还不足一格的滚动量。
    scrolled: f64,
    /// 键盘自动重复：开始前的毫秒数与每秒次数；0 = 不重复。
    repeat: (u32, u32),
    shapes: Option<WpCursorShapeManagerV1>,
    shape: Option<WpCursorShapeDeviceV1>,
    keymap: Arc<Mutex<String>>,
    modifiers: Arc<AtomicU8>,
}

impl Globals {
    fn all(&mut self) -> impl Iterator<Item = &mut Surface> {
        self.surfaces.iter_mut().chain(self.popup.as_mut().map(|p| &mut p.surface))
    }

    fn is_popup(&self, surface: &WlSurface) -> bool {
        self.popup.as_ref().is_some_and(|p| p.surface.surface == *surface)
    }
}

pub struct Display {
    connection: Connection,
    queue: EventQueue<Globals>,
    globals: Globals,
}

impl Display {
    pub fn connect(keymap: Arc<Mutex<String>>, modifiers: Arc<AtomicU8>) -> io::Result<Self> {
        let connection = Connection::connect_to_env().map_err(other)?;
        let mut queue = connection.new_event_queue();
        connection.display().get_registry(&queue.handle(), ());
        let mut globals = Globals { keymap, modifiers, ..Default::default() };
        // 第一次取得全局对象，第二次取得输出名称与键盘布局
        for _ in 0..2 {
            queue.roundtrip(&mut globals).map_err(other)?;
        }
        if globals.compositor.is_none() || globals.shm.is_none() || globals.layers.is_none() || globals.viewporter.is_none() {
            return Err(other("missing layer-shell, viewporter or shm"));
        }
        globals.shape = globals.shapes.as_ref().zip(globals.pointer.as_ref()).map(|(shapes, pointer)| shapes.get_pointer(pointer, &queue.handle(), ()));
        Ok(Self { connection, queue, globals })
    }

    pub fn fd(&self) -> RawFd {
        self.connection.as_fd().as_raw_fd()
    }

    pub fn has_surfaces(&self) -> bool {
        !self.globals.surfaces.is_empty()
    }

    pub fn drop_surfaces(&mut self) {
        self.globals.surfaces.clear();
    }

    /// 标记变化的区域（逻辑坐标）。
    pub fn damage(&mut self, area: Rect, screens: &[Screen]) {
        for screen in screens {
            let bounds = Rect { left: screen.x, top: screen.y, right: screen.x + screen.width, bottom: screen.y + screen.height };
            if !area.meets(bounds) {
                continue;
            }
            let index = self.globals.surfaces.iter().position(|s| s.screen == screen.name).or_else(|| self.create(screen));
            let Some(surface) = index.map(|i| &mut self.globals.surfaces[i]) else { continue };
            surface.damage(area, screen);
        }
    }

    fn create(&mut self, screen: &Screen) -> Option<usize> {
        let surface = self.create_surface(screen, KeyboardInteractivity::None)?;
        self.globals.surfaces.push(surface);
        Some(self.globals.surfaces.len() - 1)
    }

    /// 显示或更新浮层；换了屏幕时重建窗口。
    pub fn show_popup(&mut self, screen: &Screen, cards: Vec<Card>) {
        self.cards(screen, cards, KeyboardInteractivity::OnDemand);
    }

    // 圈选窗口单独连接，不画轨迹；打开后 Esc 立即可用。
    pub fn capture(&mut self, screen: &Screen, cards: Vec<Card>) {
        self.cards(screen, cards, KeyboardInteractivity::Exclusive);
    }

    pub fn step(&mut self, readable: bool, screen: &Screen) -> io::Result<()> {
        self.pump(readable, &Scene::default(), std::slice::from_ref(screen))
    }

    fn cards(&mut self, screen: &Screen, cards: Vec<Card>, keyboard: KeyboardInteractivity) {
        if self.globals.popup.as_ref().is_none_or(|p| p.surface.screen != screen.name) {
            let surface = self.create_surface(screen, keyboard);
            self.globals.popup = surface.map(|surface| Popup { surface, origin: (screen.x, screen.y), cards: Vec::new(), focused: false });
        }
        let (handle, globals) = (self.queue.handle(), &mut self.globals);
        let (Some(popup), Some(compositor)) = (&mut globals.popup, &globals.compositor) else { return };
        let region = compositor.create_region(&handle, ());
        for card in &cards {
            let (x, y) = (card.x - screen.x, card.y - screen.y);
            region.add(x.round() as i32, y.round() as i32, card.width.round() as i32, card.height.round() as i32);
        }
        popup.surface.surface.set_input_region(Some(&region));
        region.destroy();
        for card in std::mem::replace(&mut popup.cards, cards).iter().chain(&popup.cards) {
            popup.surface.damage(card.area(screen), screen);
        }
    }

    pub fn popup_focused(&self) -> bool {
        self.globals.popup.as_ref().is_some_and(|p| p.focused)
    }

    pub fn drop_popup(&mut self) {
        self.globals.popup = None;
    }

    pub fn take_inputs(&mut self) -> Vec<Input> {
        std::mem::take(&mut self.globals.inputs)
    }

    pub fn repeat(&self) -> (u32, u32) {
        self.globals.repeat
    }

    fn create_surface(&self, screen: &Screen, keyboard: KeyboardInteractivity) -> Option<Surface> {
        let handle = self.queue.handle();
        let globals = &self.globals;
        let (_, output, _) = globals.outputs.iter().find(|(_, _, name)| *name == screen.name)?;
        let compositor = globals.compositor.as_ref()?;
        let surface = compositor.create_surface(&handle, ());
        let layer = globals.layers.as_ref()?.get_layer_surface(&surface, Some(output), Layer::Overlay, "mousetroke".into(), &handle, ());
        layer.set_anchor(Anchor::all());
        layer.set_exclusive_zone(-1); // 盖住面板
        layer.set_keyboard_interactivity(keyboard);
        let empty = compositor.create_region(&handle, ());
        surface.set_input_region(Some(&empty));
        empty.destroy();
        let viewport = globals.viewporter.as_ref()?.get_viewport(&surface, &handle, ());
        surface.commit();
        Some(Surface { screen: screen.name.clone(), surface, layer, viewport, size: None, memory: None, frame: None, changed: true })
    }

    pub(super) fn pump(&mut self, readable: bool, scene: &Scene, screens: &[Screen]) -> io::Result<()> {
        if readable {
            if let Some(guard) = self.queue.prepare_read() {
                match guard.read() {
                    Err(wayland_client::backend::WaylandError::Io(e)) if e.kind() == io::ErrorKind::WouldBlock => {}
                    result => drop(result.map_err(other)?),
                }
            }
        }
        self.queue.dispatch_pending(&mut self.globals).map_err(other)?;
        let handle = self.queue.handle();
        let Globals { surfaces, popup, shm: Some(shm), .. } = &mut self.globals else { return Ok(()) };
        for surface in surfaces {
            if let Some(screen) = screens.iter().find(|s| s.name == surface.screen) {
                surface.present(shm, &handle, screen, |pixels, size, clip| scene.draw(pixels, size, screen, clip))?;
            }
        }
        if let Some(Popup { surface, cards, .. }) = popup {
            if let Some(screen) = screens.iter().find(|s| s.name == surface.screen) {
                surface.present(shm, &handle, screen, |pixels, size, clip| draw_cards(cards, pixels, size, screen, clip))?;
            }
        }
        match self.connection.flush() {
            Err(wayland_client::backend::WaylandError::Io(e)) if e.kind() == io::ErrorKind::WouldBlock => Ok(()),
            result => result.map_err(other),
        }
    }
}

impl Card {
    /// 图片左上角在屏幕上的像素位置。
    fn pixel(&self, screen: &Screen) -> (i32, i32) {
        let margin = (mousetroke_core::panel::MARGIN as f64 * screen.scale).round();
        let place = |v: f64, origin: f64| (((v - origin) * screen.scale).round() - margin) as i32;
        (place(self.x, screen.x), place(self.y, screen.y))
    }

    /// 图片占的区域（全局逻辑坐标）。
    fn area(&self, screen: &Screen) -> Rect {
        let (x, y) = self.pixel(screen);
        let logical = |v: i32, origin: f64| v as f64 / screen.scale + origin;
        Rect { left: logical(x, screen.x), top: logical(y, screen.y), right: logical(x + self.image.w as i32, screen.x), bottom: logical(y + self.image.h as i32, screen.y) }
    }
}

/// 清空并重画 `clip`，后面的卡片盖在前面的上面。
fn draw_cards(cards: &[Card], pixels: &mut [u32], (width, _): (usize, usize), screen: &Screen, [l, t, r, b]: [usize; 4]) {
    if l >= r {
        return;
    }
    for y in t..b {
        pixels[y * width + l..y * width + r].fill(0);
    }
    for card in cards {
        let (left, top) = card.pixel(screen);
        let (w, h) = (card.image.w as i32, card.image.h as i32);
        for y in (t as i32).max(top)..(b as i32).min(top + h) {
            for x in (l as i32).max(left)..(r as i32).min(left + w) {
                let pixel = &mut pixels[y as usize * width + x as usize];
                *pixel = over(card.image.px[((y - top) * w + x - left) as usize], *pixel);
            }
        }
    }
}

impl Surface {
    /// 标记变化的区域（全局逻辑坐标）。
    fn damage(&mut self, area: Rect, screen: &Screen) {
        self.changed = true;
        let local = |v: f64, origin: f64| (v - origin) * screen.scale;
        let area = Rect { left: local(area.left, screen.x), top: local(area.top, screen.y), right: local(area.right, screen.x), bottom: local(area.bottom, screen.y) };
        for buffer in self.memory.iter_mut().flat_map(|m| &mut m.buffers) {
            buffer.stale = Some(buffer.stale.map_or(area, |s| s.union(area)));
        }
    }

    fn present(&mut self, shm: &WlShm, handle: &QueueHandle<Globals>, screen: &Screen, draw: impl FnOnce(&mut [u32], (usize, usize), [usize; 4])) -> io::Result<()> {
        let Some((width, height)) = self.size.filter(|_| self.changed && self.frame.is_none()) else { return Ok(()) };
        if self.memory.is_none() {
            let size = ((width as f64 * screen.scale).round() as usize, (height as f64 * screen.scale).round() as usize);
            self.memory = Some(Memory::new(shm, handle, size)?);
            self.viewport.set_destination(width as i32, height as i32);
        }
        let Some(Memory { map, size, buffers }) = &mut self.memory else { return Ok(()) };
        let Some(buffer) = buffers.iter_mut().find(|b| !b.busy) else { return Ok(()) };
        self.changed = false;
        let Some(stale) = buffer.stale.take() else { return Ok(()) };
        let clip = stale.pixels(size.0, size.1);
        let bytes = &mut map[buffer.start * 4..(buffer.start + size.0 * size.1) * 4];
        // 安全：映射按页对齐，起点是 4 的倍数，u32 没有无效取值。
        let (_, pixels, _) = unsafe { bytes.align_to_mut::<u32>() };
        draw(pixels, *size, clip);
        let [l, t, r, b] = clip.map(|v| v as i32);
        self.surface.attach(Some(&buffer.buffer), 0, 0);
        self.surface.damage_buffer(l, t, r - l, b - t);
        self.frame = Some(self.surface.frame(handle, ()));
        self.surface.commit();
        buffer.busy = true;
        Ok(())
    }
}

impl Memory {
    fn new(shm: &WlShm, handle: &QueueHandle<Globals>, (width, height): (usize, usize)) -> io::Result<Self> {
        let pixels = width * height;
        // 安全：名称以 NUL 结尾；成功时返回新的描述符，由 File 独占。
        let file = unsafe {
            let fd = libc::memfd_create(c"mousetroke-overlay".as_ptr(), libc::MFD_CLOEXEC);
            if fd < 0 {
                return Err(io::Error::last_os_error());
            }
            File::from_raw_fd(fd)
        };
        file.set_len(pixels as u64 * 8)?;
        // 安全：匿名内存文件只由本进程写；KWin 只读，画到一半最多闪一下。
        let map = unsafe { MmapMut::map_mut(&file)? };
        let pool = shm.create_pool(file.as_fd(), pixels as i32 * 8, handle, ());
        let whole = Rect { left: 0.0, top: 0.0, right: width as f64, bottom: height as f64 };
        let buffers = [0, pixels].map(|start| Buffer {
            buffer: pool.create_buffer(start as i32 * 4, width as i32, height as i32, width as i32 * 4, wl_shm::Format::Argb8888, handle, ()),
            start,
            busy: false,
            stale: Some(whole),
        });
        pool.destroy();
        Ok(Self { map, size: (width, height), buffers })
    }
}

impl Dispatch<WlRegistry, ()> for Globals {
    fn event(state: &mut Self, registry: &WlRegistry, event: wl_registry::Event, _: &(), _: &Connection, handle: &QueueHandle<Self>) {
        match event {
            wl_registry::Event::Global { name, interface, version } => match interface.as_str() {
                "org_kde_kwin_keystate" if version >= 5 => {
                    registry.bind::<OrgKdeKwinKeystate, _, _>(name, 5, handle, ()).fetch_states();
                }
                "zwp_text_input_manager_v3" => state.text_manager = Some(registry.bind(name, 1, handle, ())),
                "wl_compositor" => state.compositor = Some(registry.bind(name, version.min(4), handle, ())),
                "wl_shm" => state.shm = Some(registry.bind(name, 1, handle, ())),
                "zwlr_layer_shell_v1" => state.layers = Some(registry.bind(name, version.min(4), handle, ())),
                "wp_viewporter" => state.viewporter = Some(registry.bind(name, 1, handle, ())),
                // 第 4 版起带输出名称
                "wl_output" if version >= 4 => state.outputs.push((name, registry.bind(name, 4, handle, ()), String::new())),
                "wp_cursor_shape_manager_v1" => state.shapes = Some(registry.bind(name, 1, handle, ())),
                "wl_seat" => {
                    let seat = registry.bind::<WlSeat, _, _>(name, version.min(5), handle, ());
                    state.seat = Some(seat.clone());
                    seat.get_keyboard(handle, ());
                    state.pointer = Some(seat.get_pointer(handle, ()));
                }
                _ => {}
            },
            wl_registry::Event::GlobalRemove { name } => {
                if let Some(i) = state.outputs.iter().position(|o| o.0 == name) {
                    let (_, output, _) = state.outputs.remove(i);
                    output.release();
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<OrgKdeKwinKeystate, ()> for Globals {
    fn event(state: &mut Self, _: &OrgKdeKwinKeystate, event: org_kde_kwin_keystate::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        // v5 的 3..7 分别是 Alt、Ctrl、Shift、Meta、AltGr。非零状态都可能影响发键。
        let org_kde_kwin_keystate::Event::StateChanged { key, state: value } = event;
        if (3..=7).contains(&key) {
            if value == 0 { state.modifiers.fetch_and(!(1 << key), Ordering::Relaxed); }
            else { state.modifiers.fetch_or(1 << key, Ordering::Relaxed); }
        }
    }
}

impl Dispatch<WlOutput, ()> for Globals {
    fn event(state: &mut Self, output: &WlOutput, event: wl_output::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_output::Event::Name { name } = event {
            if let Some(entry) = state.outputs.iter_mut().find(|o| o.1 == *output) {
                entry.2 = name;
            }
        }
    }
}

impl Dispatch<WlKeyboard, ()> for Globals {
    fn event(state: &mut Self, _: &WlKeyboard, event: wl_keyboard::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            wl_keyboard::Event::Keymap { fd, size, .. } => {
                // 安全：KWin 给每个客户端的映射内容不再改动；协议要求用私有映射读取。
                if let Ok(map) = unsafe { memmap2::MmapOptions::new().len(size as usize).map_copy_read_only(&File::from(fd)) } {
                    *state.keymap.lock().unwrap_or_else(|e| e.into_inner()) = keymap_text(&map);
                }
            }
            wl_keyboard::Event::Modifiers { mods_depressed, mods_latched, mods_locked, group, .. } => {
                state.masks = [mods_depressed, mods_latched, mods_locked, group];
            }
            wl_keyboard::Event::RepeatInfo { rate, delay } => state.repeat = (delay as u32, rate as u32),
            wl_keyboard::Event::Enter { surface, .. } | wl_keyboard::Event::Leave { surface, .. } if !state.is_popup(&surface) => {}
            wl_keyboard::Event::Enter { .. } => state.popup.iter_mut().for_each(|p| p.focused = true),
            wl_keyboard::Event::Leave { .. } => {
                state.popup.iter_mut().for_each(|p| p.focused = false);
                state.inputs.push(Input::Leave);
            }
            wl_keyboard::Event::Key { key, state: WEnum::Value(pressed), .. } => state.inputs.push(Input::Key(key as u16, pressed == wl_keyboard::KeyState::Pressed)),
            _ => {}
        }
    }
}

impl Dispatch<WlPointer, ()> for Globals {
    fn event(state: &mut Self, _: &WlPointer, event: wl_pointer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        let (ox, oy) = state.popup.as_ref().map_or((0.0, 0.0), |p| p.origin);
        match event {
            wl_pointer::Event::Enter { serial, surface_x, surface_y, .. } => {
                // 不设的话会沿用下面窗口的光标
                if let Some(shape) = &state.shape {
                    shape.set_shape(serial, Shape::Default);
                }
                state.scrolled = 0.0;
                state.inputs.push(Input::Move(ox + surface_x, oy + surface_y));
            }
            wl_pointer::Event::Motion { surface_x, surface_y, .. } => state.inputs.push(Input::Move(ox + surface_x, oy + surface_y)),
            wl_pointer::Event::Leave { .. } => state.inputs.push(Input::Out),
            wl_pointer::Event::Button { button, state: WEnum::Value(pressed), .. } => {
                let button = match button {
                    0x110 => MouseButton::Left,
                    0x111 => MouseButton::Right,
                    0x112 => MouseButton::Middle,
                    _ => return,
                };
                state.inputs.push(Input::Button(button, pressed == wl_pointer::ButtonState::Pressed));
            }
            wl_pointer::Event::Axis { axis: WEnum::Value(wl_pointer::Axis::VerticalScroll), value, .. } => {
                state.scrolled += value;
                let notches = (state.scrolled / NOTCH).trunc();
                state.scrolled -= notches * NOTCH;
                if notches != 0.0 {
                    state.inputs.push(Input::Wheel(notches as i32));
                }
            }
            _ => {}
        }
    }
}

fn keymap_text(map: &Mmap) -> String {
    String::from_utf8_lossy(map.split(|b| *b == 0).next().unwrap_or_default()).into_owned()
}

impl Dispatch<ZwlrLayerSurfaceV1, ()> for Globals {
    fn event(state: &mut Self, layer: &ZwlrLayerSurfaceV1, event: zwlr_layer_surface_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            zwlr_layer_surface_v1::Event::Configure { serial, width, height } => {
                layer.ack_configure(serial);
                if let Some(surface) = state.all().find(|s| s.layer == *layer) {
                    if surface.size.replace((width, height)).is_some_and(|old| old != (width, height)) {
                        surface.changed = true;
                        if let Some(memory) = surface.memory.take() {
                            memory.buffers.iter().for_each(|b| b.buffer.destroy());
                        }
                    }
                }
            }
            zwlr_layer_surface_v1::Event::Closed => {
                state.surfaces.retain(|s| s.layer != *layer);
                if state.popup.take_if(|p| p.surface.layer == *layer).is_some() {
                    state.inputs.push(Input::Leave);
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<WlBuffer, ()> for Globals {
    fn event(state: &mut Self, buffer: &WlBuffer, event: wl_buffer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_buffer::Event::Release = event {
            let all = state.all().filter_map(|s| s.memory.as_mut()).flat_map(|m| &mut m.buffers);
            all.filter(|b| b.buffer == *buffer).for_each(|b| b.busy = false);
        }
    }
}

impl Dispatch<WlCallback, ()> for Globals {
    fn event(state: &mut Self, callback: &WlCallback, event: wl_callback::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_callback::Event::Done { .. } = event {
            state.all().filter(|s| s.frame.as_ref() == Some(callback)).for_each(|s| s.frame = None);
        }
    }
}

delegate_noop!(Globals: ignore WlCompositor);
delegate_noop!(Globals: ignore WlShm);
delegate_noop!(Globals: ignore WlShmPool);
delegate_noop!(Globals: ignore WlRegion);
delegate_noop!(Globals: ignore WlSeat);
delegate_noop!(Globals: ignore WpCursorShapeManagerV1);
delegate_noop!(Globals: ignore WpCursorShapeDeviceV1);
delegate_noop!(Globals: ignore WlSurface);
delegate_noop!(Globals: ignore ZwlrLayerShellV1);
delegate_noop!(Globals: ignore WpViewporter);
delegate_noop!(Globals: ignore WpViewport);

// 只在标注窗口创建输入法对象。普通按键按 KWin 的键盘布局解释。
delegate_noop!(Globals: ignore ZwpTextInputManagerV3);

impl Display {
    pub fn annotation_keyboard(&mut self) -> Option<xkbcommon::xkb::State> {
        use xkbcommon::xkb;
        let g = &mut self.globals;
        if let (Some(manager), Some(seat)) = (&g.text_manager, &g.seat) {
            g.ime = Some(manager.get_text_input(seat, &self.queue.handle(), ()));
        }
        let ctx = xkb::Context::new(xkb::CONTEXT_NO_DEFAULT_INCLUDES);
        let map = g.keymap.lock().ok()?.clone();
        xkb::Keymap::new_from_string(&ctx, map, xkb::KEYMAP_FORMAT_TEXT_V1, xkb::KEYMAP_COMPILE_NO_FLAGS).map(|map| xkb::State::new(&map))
    }

    pub fn keyboard_masks(&self) -> [u32; 4] {
        self.globals.masks
    }

    pub fn text_input(&mut self, cursor: Option<(i32, i32)>) {
        let g = &mut self.globals;
        let Some(ime) = &g.ime else { return };
        if let Some((x, y)) = cursor {
            ime.enable();
            ime.set_cursor_rectangle(x, y, 1, 24);
        } else {
            ime.disable();
            g.preedit.clear();
            g.committed.clear();
        }
        ime.commit();
    }

    pub fn composition(&mut self) -> (String, &str) {
        (std::mem::take(&mut self.globals.committed), &self.globals.preedit)
    }
}

impl Dispatch<ZwpTextInputV3, ()> for Globals {
    fn event(state: &mut Self, _: &ZwpTextInputV3, event: zwp_text_input_v3::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            zwp_text_input_v3::Event::PreeditString { text, .. } => state.preedit = text.unwrap_or_default(),
            zwp_text_input_v3::Event::CommitString { text: Some(text) } => state.committed.push_str(&text),
            _ => {}
        }
    }
}
