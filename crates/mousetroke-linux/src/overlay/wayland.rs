//! 覆盖层的 Wayland 部分：每个屏幕一个 layer-shell 窗口、两块共享内存缓冲；顺带取得键盘布局。
use std::fs::File;
use std::io;
use std::os::fd::{AsFd, AsRawFd, FromRawFd, RawFd};
use std::sync::{Arc, Mutex};

use memmap2::{Mmap, MmapMut};
use wayland_client::protocol::{
    wl_buffer::{self, WlBuffer},
    wl_callback::{self, WlCallback},
    wl_compositor::WlCompositor,
    wl_keyboard::{self, WlKeyboard},
    wl_output::{self, WlOutput},
    wl_region::WlRegion,
    wl_registry::{self, WlRegistry},
    wl_seat::WlSeat,
    wl_shm::{self, WlShm},
    wl_shm_pool::WlShmPool,
    wl_surface::WlSurface,
};
use wayland_client::{delegate_noop, Connection, Dispatch, EventQueue, QueueHandle};
use wayland_protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1},
    zwlr_layer_surface_v1::{self, Anchor, KeyboardInteractivity, ZwlrLayerSurfaceV1},
};

use super::paint::Rect;
use super::Scene;
use crate::kwin::Screen;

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

#[derive(Default)]
struct Globals {
    compositor: Option<WlCompositor>,
    shm: Option<WlShm>,
    layers: Option<ZwlrLayerShellV1>,
    viewporter: Option<WpViewporter>,
    /// (注册编号, 输出, 名称)
    outputs: Vec<(u32, WlOutput, String)>,
    surfaces: Vec<Surface>,
    keymap: Arc<Mutex<String>>,
}

pub struct Display {
    connection: Connection,
    queue: EventQueue<Globals>,
    globals: Globals,
}

impl Display {
    pub fn connect(keymap: Arc<Mutex<String>>) -> io::Result<Self> {
        let connection = Connection::connect_to_env().map_err(other)?;
        let mut queue = connection.new_event_queue();
        connection.display().get_registry(&queue.handle(), ());
        let mut globals = Globals { keymap, ..Default::default() };
        // 第一次取得全局对象，第二次取得输出名称与键盘布局
        for _ in 0..2 {
            queue.roundtrip(&mut globals).map_err(other)?;
        }
        if globals.compositor.is_none() || globals.shm.is_none() || globals.layers.is_none() || globals.viewporter.is_none() {
            return Err(other("missing layer-shell, viewporter or shm"));
        }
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
            surface.changed = true;
            let local = |v: f64, origin: f64| (v - origin) * screen.scale;
            let area = Rect { left: local(area.left, screen.x), top: local(area.top, screen.y), right: local(area.right, screen.x), bottom: local(area.bottom, screen.y) };
            for buffer in surface.memory.iter_mut().flat_map(|m| &mut m.buffers) {
                buffer.stale = Some(buffer.stale.map_or(area, |s| s.union(area)));
            }
        }
    }

    fn create(&mut self, screen: &Screen) -> Option<usize> {
        let handle = self.queue.handle();
        let globals = &mut self.globals;
        let (_, output, _) = globals.outputs.iter().find(|(_, _, name)| *name == screen.name)?;
        let compositor = globals.compositor.as_ref()?;
        let surface = compositor.create_surface(&handle, ());
        let layer = globals.layers.as_ref()?.get_layer_surface(&surface, Some(output), Layer::Overlay, "mousetroke".into(), &handle, ());
        layer.set_anchor(Anchor::all());
        layer.set_exclusive_zone(-1); // 盖住面板
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        let empty = compositor.create_region(&handle, ());
        surface.set_input_region(Some(&empty));
        empty.destroy();
        let viewport = globals.viewporter.as_ref()?.get_viewport(&surface, &handle, ());
        surface.commit();
        globals.surfaces.push(Surface { screen: screen.name.clone(), surface, layer, viewport, size: None, memory: None, frame: None, changed: true });
        Some(globals.surfaces.len() - 1)
    }

    pub fn pump(&mut self, readable: bool, scene: &Scene, screens: &[Screen]) -> io::Result<()> {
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
        let Globals { surfaces, shm: Some(shm), .. } = &mut self.globals else { return Ok(()) };
        for surface in surfaces {
            if let Some(screen) = screens.iter().find(|s| s.name == surface.screen) {
                surface.present(shm, &handle, scene, screen)?;
            }
        }
        match self.connection.flush() {
            Err(wayland_client::backend::WaylandError::Io(e)) if e.kind() == io::ErrorKind::WouldBlock => Ok(()),
            result => result.map_err(other),
        }
    }
}

impl Surface {
    fn present(&mut self, shm: &WlShm, handle: &QueueHandle<Globals>, scene: &Scene, screen: &Screen) -> io::Result<()> {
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
        scene.draw(pixels, *size, screen, clip);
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
                "wl_compositor" => state.compositor = Some(registry.bind(name, version.min(4), handle, ())),
                "wl_shm" => state.shm = Some(registry.bind(name, 1, handle, ())),
                "zwlr_layer_shell_v1" => state.layers = Some(registry.bind(name, 1, handle, ())),
                "wp_viewporter" => state.viewporter = Some(registry.bind(name, 1, handle, ())),
                // 第 4 版起带输出名称
                "wl_output" if version >= 4 => state.outputs.push((name, registry.bind(name, 4, handle, ()), String::new())),
                "wl_seat" => drop(registry.bind::<WlSeat, _, _>(name, 1, handle, ()).get_keyboard(handle, ())),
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
        if let wl_keyboard::Event::Keymap { fd, size, .. } = event {
            // 安全：KWin 给每个客户端的映射内容不再改动；协议要求用私有映射读取。
            if let Ok(map) = unsafe { memmap2::MmapOptions::new().len(size as usize).map_copy_read_only(&File::from(fd)) } {
                *state.keymap.lock().unwrap_or_else(|e| e.into_inner()) = keymap_text(&map);
            }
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
                if let Some(surface) = state.surfaces.iter_mut().find(|s| s.layer == *layer) {
                    if surface.size.replace((width, height)).is_some_and(|old| old != (width, height)) {
                        surface.changed = true;
                        if let Some(memory) = surface.memory.take() {
                            memory.buffers.iter().for_each(|b| b.buffer.destroy());
                        }
                    }
                }
            }
            zwlr_layer_surface_v1::Event::Closed => state.surfaces.retain(|s| s.layer != *layer),
            _ => {}
        }
    }
}

impl Dispatch<WlBuffer, ()> for Globals {
    fn event(state: &mut Self, buffer: &WlBuffer, event: wl_buffer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_buffer::Event::Release = event {
            let all = state.surfaces.iter_mut().filter_map(|s| s.memory.as_mut()).flat_map(|m| &mut m.buffers);
            all.filter(|b| b.buffer == *buffer).for_each(|b| b.busy = false);
        }
    }
}

impl Dispatch<WlCallback, ()> for Globals {
    fn event(state: &mut Self, callback: &WlCallback, event: wl_callback::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_callback::Event::Done { .. } = event {
            state.surfaces.iter_mut().filter(|s| s.frame.as_ref() == Some(callback)).for_each(|s| s.frame = None);
        }
    }
}

delegate_noop!(Globals: ignore WlCompositor);
delegate_noop!(Globals: ignore WlShm);
delegate_noop!(Globals: ignore WlShmPool);
delegate_noop!(Globals: ignore WlRegion);
delegate_noop!(Globals: ignore WlSeat);
delegate_noop!(Globals: ignore WlSurface);
delegate_noop!(Globals: ignore ZwlrLayerShellV1);
delegate_noop!(Globals: ignore WpViewporter);
delegate_noop!(Globals: ignore WpViewport);
