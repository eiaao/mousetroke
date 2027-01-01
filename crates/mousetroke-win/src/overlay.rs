//! 轨迹覆盖层：全虚拟屏、透明、点击穿透的分层窗口 + 软件光栅（预乘 ARGB DIB）。
//!
//! **性能铁律（钩子回调内零阻塞）**：
//! - 会话开始不做任何系统调用（无清屏、无提交），首次绘制才显示窗口
//! - 提交一律走 `UpdateLayeredWindowIndirect` 的**脏矩形**路径
//! - 淡出动画由 `WM_TIMER` 驱动（消息循环泵送，不在回调里 sleep）
//! - 只对"内容包围盒"做像素操作，绝不整屏遍历
//!
//! 以后若换 Direct2D 渲染，架构不变，只替换渲染后端。

use windows::Win32::Foundation::{GetLastError, COLORREF, ERROR_CLASS_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::core::PCWSTR;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetTextExtentPoint32W, SelectObject, TextOutW,
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BLENDFUNCTION, BITMAPINFO, BITMAPINFOHEADER,
    DIB_RGB_COLORS, HGDIOBJ, HDC, HBITMAP,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetSystemMetrics, KillTimer, RegisterClassW, SetTimer,
    SetWindowPos, ShowWindow, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER,
    SWP_NOSENDCHANGING, SWP_NOSIZE, UpdateLayeredWindow, UpdateLayeredWindowIndirect, CS_HREDRAW, CS_VREDRAW,
    SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    SW_SHOWNOACTIVATE, PostMessageW, UPDATELAYEREDWINDOWINFO, WM_APP, WM_TIMER, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use mousetroke_core::gradient::{self, Palette};
use mousetroke_core::label;

const CLASS_NAME: &str = "MousetrokeOverlay";
const FADE_TIMER_ID: usize = 1;
/// 音量彩蛋的动画第一帧已上屏，可以清掉原来的提示了。
const WM_VOLUME_GONE: u32 = WM_APP + 1;
const FADE_FRAMES: u8 = 5;
const FADE_INTERVAL_MS: u32 = 16;

/// "#RRGGBBAA"（旧格式，如 #00000030 = 黑色 19% 透明）→ (a, r, g, b)。
/// 6 位 "#RRGGBB" 视为不透明。
pub fn parse_argb(s: &str) -> (u8, u8, u8, u8) {
    let hex = s.trim_start_matches('#');
    let v = u64::from_str_radix(hex, 16).unwrap_or(0x0000_0030);
    match hex.len() {
        8 => (
            (v & 0xff) as u8,
            ((v >> 24) & 0xff) as u8,
            ((v >> 16) & 0xff) as u8,
            ((v >> 8) & 0xff) as u8,
        ),
        6 => (0xff, ((v >> 16) & 0xff) as u8, ((v >> 8) & 0xff) as u8, (v & 0xff) as u8),
        _ => (0x30, 0, 0, 0),
    }
}

/// 覆盖层。所有方法须在引擎线程（安装钩子的线程）调用。
pub struct Overlay {
    hwnd: HWND,
    mem_dc: HDC,
    _dib: HBITMAP, // 选入 mem_dc 的位图
    pixels: *mut u32,
    width: i32,
    height: i32,
    vx: i32,
    vy: i32,
    visible: bool,
    /// 上一个原始输入点（平滑曲线的控制点）。
    prev: Option<(f64, f64)>,
    /// 已画到的位置（上一段的中点）。
    mid: Option<(f64, f64)>,
    width_px: f64,
    /// 核心线外再画中层和光晕（#269）；关闭时只画设定粗细的纯色线。
    glow: bool,
    color: (u8, u8, u8, u8),
    /// 沿轨迹渐变的颜色（#276）；`None` 为纯色。
    gradient: Option<Box<Palette>>,
    /// 本次暂时换成了纯色（未识别时变灰）。
    flat: bool,
    /// 本次已画的距离，及其在颜色表里的位置。
    distance: f64,
    position: u8,
    /// 每个像素在颜色表里的位置，变灰后据此恢复渐变；只在画的过程中可能换色时分配。
    positions: Vec<u8>,
    last_present: Option<std::time::Instant>,
    ulw_warned: bool,
    /// 被跳过（节流）的待提交区域并集。
    pending_dirty: Option<RECT>,
    /// 本次会话绘制内容的包围盒（淡出/清屏只处理此区域）。
    content_bounds: Option<RECT>,
    fade_frames: u8,
    // 标签（手势名）渲染的暂存资源与位置
    label_rect: Option<(i32, i32, i32, i32)>, // 本地坐标
    /// 当前标签是音量提示时，画它的参数（音量和屏幕坐标）；标签已清掉时无意义。
    volume_label: Option<(i32, i32, i32)>,
    /// 音量提示已交给动画，等 [`WM_VOLUME_GONE`] 来清掉。
    volume_leaving: bool,
    /// 标签层（预乘 ARGB，按 label_rect 行优先）与其下方原有内容。
    /// 清除标签时还原下方内容，不会把轨迹擦掉一块。淡出时丢弃（整体一起淡出）。
    label_layer: Vec<u32>,
    label_under: Vec<u32>,
    scratch_dc: HDC,
    scratch_ptr: *mut u32,
    _scratch_dib: HBITMAP,
    scratch_width: i32,
    scratch_height: i32,
    font: windows::Win32::Graphics::Gdi::HFONT,
    font_size: u32,
    label_background: (u8, u8, u8, u8),
    label_outline: bool,
    /// 标签字体创建时的语言标签（语言切换后丢弃重建）。
    font_tag: &'static str,
}

unsafe impl Send for Overlay {}

/// 显示器布局变化时会换新覆盖层，旧的窗口与 GDI 资源必须释放。
impl Drop for Overlay {
    fn drop(&mut self) {
        unsafe {
            unmark_not_fullscreen(self.hwnd);
            let _ = DestroyWindow(self.hwnd);
            let _ = DeleteDC(self.mem_dc);
            let _ = DeleteObject(HGDIOBJ(self._dib.0));
            if !self.scratch_dc.is_invalid() {
                let _ = DeleteDC(self.scratch_dc);
            }
            if !self._scratch_dib.is_invalid() {
                let _ = DeleteObject(HGDIOBJ(self._scratch_dib.0));
            }
            if !self.font.is_invalid() {
                let _ = DeleteObject(HGDIOBJ(self.font.0));
            }
        }
    }
}

/// 系统当前的虚拟屏 (x, y, w, h)；覆盖层按它创建，也用来发现过期的覆盖层。
pub fn system_virtual_rect() -> (i32, i32, i32, i32) {
    unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1),
            GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1),
        )
    }
}

impl Overlay {
    /// 创建（窗口隐藏状态，缓冲区全透明）。
    pub fn new(color_normal: &str, width_px: f64) -> Option<Self> {
        unsafe {
            let hinst = GetModuleHandleW(None).ok()?;
            let mut classname: Vec<u16> = CLASS_NAME.encode_utf16().chain([0]).collect();

            let wc = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(overlay_wndproc),
                hInstance: hinst.into(),
                lpszClassName: windows::core::PCWSTR(classname.as_mut_ptr()),
                ..Default::default()
            };
            let atom = RegisterClassW(&wc);
            // 显示器布局变化时会再次创建：类已注册不算失败。
            // 注意 Error::code() 是 HRESULT，不能直接和 Win32 错误码 1410 比。
            if atom == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return None;
            }

            let (vx, vy, vw, vh) = system_virtual_rect();
            crate::log!("覆盖层: ({vx},{vy}) {vw}×{vh}");

            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW
                    | WS_EX_NOACTIVATE,
                windows::core::PCWSTR(classname.as_mut_ptr()),
                None,
                WS_POPUP,
                vx,
                vy,
                vw,
                vh,
                None,
                None,
                Some(hinst.into()),
                None,
            )
            .ok()?;
            mark_not_fullscreen(hwnd);

            // 32bpp 顶向下 DIB，预乘 ARGB
            let mem_dc = CreateCompatibleDC(None);
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: vw,
                    biHeight: -vh, // 顶向下
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let dib = CreateDIBSection(Some(mem_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
                .map_err(|e| crate::log!("DIB 创建失败: {e}"))
                .ok()?;
            if bits.is_null() {
                return None;
            }
            // DIB 段内存由系统按需零填充；不再整屏写零，避免启动即提交整块工作集。
            let _old = SelectObject(mem_dc, HGDIOBJ(dib.0));

            Some(Self {
                hwnd,
                mem_dc,
                _dib: dib,
                pixels: bits as *mut u32,
                width: vw,
                height: vh,
                vx,
                vy,
                visible: false,
                prev: None,
                mid: None,
                width_px,
                glow: true,
                color: parse_argb(color_normal),
                gradient: None,
                flat: false,
                distance: 0.0,
                position: 0,
                positions: Vec::new(),
                last_present: None,
                ulw_warned: false,
                pending_dirty: None,
                content_bounds: None,
                fade_frames: 0,
                label_rect: None,
                volume_label: None,
                volume_leaving: false,
                label_layer: Vec::new(),
                label_under: Vec::new(),
                scratch_dc: HDC(std::ptr::null_mut()),
                scratch_ptr: std::ptr::null_mut(),
                _scratch_dib: HBITMAP(std::ptr::null_mut()),
                scratch_width: 0,
                scratch_height: 0,
                font: windows::Win32::Graphics::Gdi::HFONT::default(),
                font_size: 24,
                label_background: parse_argb("#14181CC8"),
                label_outline: true,
                font_tag: "",
            })
        }
    }

    pub fn set_color(&mut self, color: &str) {
        self.color = parse_argb(color);
        self.flat = false;
    }

    /// 设置渐变；`recolors` 表示画的过程中可能用 [`Self::recolor`] 换色。
    pub fn set_gradient(&mut self, palette: Option<Box<Palette>>, recolors: bool) {
        let size = if palette.is_some() && recolors { self.width as usize * self.height as usize } else { 0 };
        self.positions = vec![0; size];
        self.gradient = palette;
    }

    /// 已画的轨迹和之后要画的都换成 `color`（#274）：各像素的透明度不变，只换颜色，光晕的浓淡因此保持原样。
    /// `gradient` 为真时恢复渐变（没设就是纯色）。新旧颜色的不透明度须相同。标签不受影响。
    pub fn recolor(&mut self, color: &str, gradient: bool) {
        self.set_color(color);
        self.flat = !gradient;
        let Some(bounds) = self.content_bounds else { return };
        let (_, r, g, b) = self.color;
        let palette = self.gradient.as_ref().filter(|_| gradient);
        let (positions, width) = (&self.positions, self.width);
        let repaint = |v: u32, x: i32, y: i32| {
            let [r, g, b] = palette.map_or([r, g, b], |p| p[positions[(y * width + x) as usize] as usize]);
            premul((v >> 24) as u8, r, g, b)
        };
        let (x0, y0) = (bounds.left.max(0), bounds.top.max(0));
        let (x1, y1) = (bounds.right.min(self.width), bounds.bottom.min(self.height));
        if let Some((l, t, rr, _)) = self.label_rect {
            for (j, v) in self.label_under.iter_mut().enumerate() {
                *v = repaint(*v, l + j as i32 % (rr - l), t + j as i32 / (rr - l));
            }
        }
        for y in y0..y1 {
            for x in x0..x1 {
                // SAFETY: 坐标已限制在缓冲区内。
                let p = unsafe { &mut *self.pixels.add(y as usize * self.width as usize + x as usize) };
                if *p == 0 {
                    continue;
                }
                *p = match self.label_rect {
                    Some((l, t, rr, bb)) if x >= l && x < rr && y >= t && y < bb => {
                        let j = ((y - t) * (rr - l) + (x - l)) as usize;
                        over(self.label_layer[j], self.label_under[j])
                    }
                    _ => repaint(*p, x, y),
                };
            }
        }
        self.present_dirty(&bounds, true);
    }

    pub fn set_width(&mut self, width_px: f64) {
        self.width_px = width_px;
    }

    pub fn set_glow(&mut self, on: bool) {
        self.glow = on;
    }

    pub fn set_label_font_size(&mut self, size_px: u32) {
        let size = size_px.clamp(16, 96);
        if self.font_size != size {
            self.font_size = size;
            // 下次绘制时在现有 DC 中换入新字体，再安全释放旧字体。
            self.font_tag = "";
        }
    }

    pub fn set_label_background(&mut self, color: &str, outline: bool) {
        self.label_background = parse_argb(color);
        self.label_outline = outline;
    }

    /// 手势会话开始：重置状态并**强制提交清掉上次残留**（区域级，代价小）。
    /// 若窗口从未显示则零系统调用。
    pub fn start_session(&mut self, x: i32, y: i32) {
        self.stop_fade();
        // 先记下上次的内容区（轨迹 ∪ 标签），清零后再提交——不能先 take 走 content_bounds，
        // 否则 zero_content 拿不到区域，淡出被打断的半透明轨迹会永远留在屏幕上
        let label = self.label_rect.map(|(l, t, r, b)| RECT { left: l, top: t, right: r, bottom: b });
        let stale = match (self.content_bounds, label) {
            (Some(c), Some(l)) => Some(union_rect(&c, &l)),
            (c, l) => c.or(l),
        };
        self.zero_content();
        if let Some(b) = stale {
            // 上次会话的内容可能仍在窗口表面上（淡出未跑完/中断），强制清一次
            if self.visible {
                self.present_dirty(&b, true);
            }
        }
        if self.visible {
            // 窗口常驻只在首次置顶；之后别的置顶窗口可能压在上面，每次手势开始重新置顶。
            unsafe {
                let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING);
            }
        }
        self.prev = Some(self.to_local(x, y));
        self.mid = None;
        self.distance = 0.0;
    }

    /// 手势中：画到 (x, y) 并脏矩形提交（首次绘制才显示窗口）。
    ///
    /// 中点平滑：从上一段中点到本段中点画二次贝塞尔（控制点为上一个输入点），
    /// 再叠加轻度指数平滑，鼠标事件的整数抖动和折线拐角都会被抹平。
    pub fn line_to(&mut self, x: i32, y: i32) {
        let raw = self.to_local(x, y);
        let Some(c) = self.prev else {
            return;
        };
        // 轻度指数平滑：滤掉逐像素抖动，滞后约半个事件
        let p = (c.0 + (raw.0 - c.0) * 0.55, c.1 + (raw.1 - c.1) * 0.55);
        self.prev = Some(p);
        let from = self.mid.unwrap_or(c);
        let to = ((c.0 + p.0) / 2.0, (c.1 + p.1) / 2.0);
        self.mid = Some(to);
        let len = (c.0 - from.0).hypot(c.1 - from.1) + (to.0 - c.0).hypot(to.1 - c.1);
        let n = (len / 3.0).ceil().clamp(1.0, 48.0) as i32;
        let mut dirty = RECT { left: i32::MAX, top: i32::MAX, right: i32::MIN, bottom: i32::MIN };
        let mut a = from;
        for i in 1..=n {
            let t = i as f64 / n as f64;
            let u = 1.0 - t;
            let b = (
                u * u * from.0 + 2.0 * u * t * c.0 + t * t * to.0,
                u * u * from.1 + 2.0 * u * t * c.1 + t * t * to.1,
            );
            self.position = gradient::position(self.distance);
            if let Some(palette) = self.gradient.as_ref().filter(|_| !self.flat) {
                let [r, g, b] = palette[self.position as usize];
                self.color = (self.color.0, r, g, b);
            }
            self.distance += (b.0 - a.0).hypot(b.1 - a.1);
            dirty = union_rect(&dirty, &self.stroke(a, b));
            a = b;
        }
        if dirty.left < dirty.right {
            self.union_bounds(&dirty);
            self.present_dirty(&dirty, false);
        }
    }

    /// 手势结束：清内容区域并提交（窗口保持显示——全透明位图即不可见，
    /// 避免隐藏/重显导致的表面残留）。
    pub fn finish(&mut self) {
        self.prev = None;
        self.mid = None;
        self.stop_fade();
        let bounds = self.content_bounds;
        self.zero_content();
        if let Some(b) = bounds {
            if self.visible {
                self.present_dirty(&b, true);
            }
        }
    }

    /// 手势结束：淡出（**非阻塞**——WM_TIMER 驱动，回调立即返回）。
    pub fn fade_out(&mut self) {
        self.prev = None;
        self.mid = None;
        // 标签与轨迹一起淡出：不再单独还原
        self.label_layer.clear();
        self.label_under.clear();
        if self.content_bounds.is_none() {
            return; // 没画过东西
        }
        if !self.visible {
            self.finish();
            return;
        }
        self.fade_frames = FADE_FRAMES;
        unsafe {
            SetTimer(Some(self.hwnd), FADE_TIMER_ID, FADE_INTERVAL_MS, None);
        }
    }

    /// 淡出动画的一帧（由 overlay wndproc 的 WM_TIMER 调用）。
    pub fn tick_fade(&mut self) {
        if std::mem::take(&mut self.volume_leaving) && self.label_rect.is_some() && self.volume_label.is_some() {
            self.finish(); // 音量提示的动画已经盖在上面
            return;
        }
        if self.fade_frames == 0 {
            return;
        }
        if let Some(b) = self.content_bounds {
            let (l, t, r, bo) = (b.left.max(0), b.top.max(0), b.right.min(self.width), b.bottom.min(self.height));
            if r > l && bo > t {
                unsafe {
                    for y in t..bo {
                        let row = self.pixels.add(y as usize * self.width as usize);
                        for x in l..r {
                            let p = row.add(x as usize);
                            let v = *p;
                            *p = ((((v >> 24) & 0xff) * 13 / 18) << 24)
                                | ((((v >> 16) & 0xff) * 13 / 18) << 16)
                                | ((((v >> 8) & 0xff) * 13 / 18) << 8)
                                | ((v & 0xff) * 13 / 18);
                        }
                    }
                }
            }
            let mut rect = b;
            // 标签区域一并纳入
            if let Some((lx, ly, lr, lb)) = self.label_rect {
                rect.left = rect.left.min(lx);
                rect.top = rect.top.min(ly);
                rect.right = rect.right.max(lr);
                rect.bottom = rect.bottom.max(lb);
            }
            self.present_dirty(&rect, true);
        }
        self.fade_frames -= 1;
        if self.fade_frames == 0 {
            self.stop_fade();
            let bounds = self.content_bounds;
            self.zero_content();
            if let Some(b) = bounds {
                self.present_dirty(&b, true);
            }
        }
    }

    fn stop_fade(&mut self) {
        if self.fade_frames > 0 {
            self.fade_frames = 0;
            unsafe {
                let _ = KillTimer(Some(self.hwnd), FADE_TIMER_ID);
            }
        }
    }

    /// 清空内容包围盒区域（含标签），像素级、只碰画过的部分。
    fn zero_content(&mut self) {
        let mut bounds = self.content_bounds.take();
        if let Some((lx, ly, lr, lb)) = self.label_rect.take() {
            bounds = Some(match bounds {
                Some(b) => RECT {
                    left: b.left.min(lx),
                    top: b.top.min(ly),
                    right: b.right.max(lr),
                    bottom: b.bottom.max(lb),
                },
                None => RECT { left: lx, top: ly, right: lr, bottom: lb },
            });
        }
        if let Some(b) = bounds {
            let (l, t, r, bo) = (b.left.max(0), b.top.max(0), b.right.min(self.width), b.bottom.min(self.height));
            if r > l && bo > t {
                unsafe {
                    for y in t..bo {
                        let row = self.pixels.add(y as usize * self.width as usize);
                        // 计数单位是 u32 像素，不是字节（曾按字节 ×4，越界写到缓冲区之后，右下角会崩溃，#123）
                        std::ptr::write_bytes(row.add(l as usize), 0, (r - l) as usize);
                    }
                }
            }
        }
        self.content_bounds = None;
        self.label_rect = None;
        self.label_layer.clear();
        self.label_under.clear();
        self.pending_dirty = None;
    }

    /// 仅首次显示（之后窗口常驻：全透明位图 = 不可见，避免隐藏/重显的表面残留）。
    fn show(&mut self, on: bool) {
        if on && !self.visible {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
            self.visible = true;
        }
    }

    /// 虚拟屏矩形 (x, y, w, h)——边缘/角落热区检测用。
    pub fn virtual_rect(&self) -> (i32, i32, i32, i32) {
        (self.vx, self.vy, self.width, self.height)
    }

    fn to_local(&self, x: i32, y: i32) -> (f64, f64) {
        ((x - self.vx) as f64, (y - self.vy) as f64)
    }

    fn union_bounds(&mut self, rect: &RECT) {
        let clamped = RECT {
            left: rect.left.clamp(-8, self.width + 8),
            top: rect.top.clamp(-8, self.height + 8),
            right: rect.right.clamp(-8, self.width + 8),
            bottom: rect.bottom.clamp(-8, self.height + 8),
        };
        self.content_bounds = Some(match self.content_bounds {
            Some(b) => RECT {
                left: b.left.min(clamped.left),
                top: b.top.min(clamped.top),
                right: b.right.max(clamped.right),
                bottom: b.bottom.max(clamped.bottom),
            },
            None => clamped,
        });
    }

    /// 画一小段（胶囊形）：按像素到线段的距离算覆盖度——核心 + 中层 + 光晕三档（关闭光晕时只有核心），
    /// 与已有像素**取最大**而不是叠加，拐角、端点、重叠处浓淡一致。返回脏矩形。
    fn stroke(&mut self, a: (f64, f64), b: (f64, f64)) -> RECT {
        let hw = half_width(self.width_px, self.glow);
        let reach = if self.glow { hw * 4.0 } else { hw } + 1.5;
        let x0 = (a.0.min(b.0) - reach).floor().max(0.0) as i32;
        let y0 = (a.1.min(b.1) - reach).floor().max(0.0) as i32;
        let x1 = (a.0.max(b.0) + reach).ceil().min(self.width as f64 - 1.0) as i32;
        let y1 = (a.1.max(b.1) + reach).ceil().min(self.height as f64 - 1.0) as i32;
        if x1 < x0 || y1 < y0 {
            return RECT { left: i32::MAX, top: i32::MAX, right: i32::MIN, bottom: i32::MIN };
        }
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l2 = dx * dx + dy * dy;
        let ca = self.color.0 as f64 / 255.0;
        for py in y0..=y1 {
            for px in x0..=x1 {
                let (cx, cy) = (px as f64, py as f64);
                let t = if l2 > 0.0 { (((cx - a.0) * dx + (cy - a.1) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
                let d = (cx - a.0 - t * dx).hypot(cy - a.1 - t * dy);
                let cov = |r: f64| (r + 0.5 - d).clamp(0.0, 1.0);
                let mut v = 255.0 * cov(hw);
                if self.glow {
                    v = v.max(110.0 * cov(hw * 2.0)).max(36.0 * cov(hw * 4.0));
                }
                if v >= 1.0 {
                    self.trail_pixel(px, py, (v * ca) as u8);
                }
            }
        }
        RECT { left: x0, top: y0, right: x1 + 1, bottom: y1 + 1 }
    }

    /// 轨迹像素：透明度取最大。落在标签区域内时写入标签下层并重新合成。
    fn trail_pixel(&mut self, x: i32, y: i32, a: u8) {
        let (_, r, g, b) = self.color;
        let v = premul(a, r, g, b);
        let i = y as usize * self.width as usize + x as usize;
        unsafe {
            let p = self.pixels.add(i);
            if let (Some((l, t, rr, bb)), false) = (self.label_rect, self.label_under.is_empty()) {
                if x >= l && x < rr && y >= t && y < bb {
                    let j = ((y - t) * (rr - l) + (x - l)) as usize;
                    if a as u32 > self.label_under[j] >> 24 {
                        self.label_under[j] = v;
                        *p = over(self.label_layer[j], v);
                        self.mark_position(i);
                    }
                    return;
                }
            }
            if a as u32 > *p >> 24 {
                *p = v;
                self.mark_position(i);
            }
        }
    }

    fn mark_position(&mut self, i: usize) {
        if let Some(slot) = self.positions.get_mut(i) {
            *slot = self.position;
        }
    }

    /// 以 (cx, cy)（屏幕坐标）为中心绘制手势名：圆角底板 + 文字
    /// （GDI 灰度抗锯齿 → alpha 掩码）。底板太淡时给文字描边（可关闭），保证白底网页上也看得清。
    pub fn draw_label(&mut self, text: &str, cx: i32, cy: i32, color: &str) {
        // 轨迹淡出中再画提示（如手势执行后的提示）会被一起淡掉、一闪而过：
        // 先结束淡出并清掉旧轨迹（与 Mac 覆盖层一致）
        if self.fade_frames > 0 {
            self.finish();
        }
        unsafe {
            // 懒初始化暂存 DC；字体随语言与字号更新。
            let lang = mousetroke_core::i18n::lang();
            if self.scratch_dc.is_invalid() {
                self.scratch_dc = CreateCompatibleDC(None);
            }
            if self.font_tag != lang.tag() {
                use windows::Win32::Graphics::Gdi as gdi;
                let face: Vec<u16> = mousetroke_core::i18n::ui_font(lang).encode_utf16().chain([0]).collect();
                let font = gdi::CreateFontW(
                    -(self.font_size as i32),
                    0,
                    0,
                    0,
                    700,
                    0,
                    0,
                    0,
                    gdi::FONT_CHARSET(1),
                    gdi::FONT_OUTPUT_PRECISION(0),
                    gdi::FONT_CLIP_PRECISION(0),
                    gdi::FONT_QUALITY(4), // ANTIALIASED：灰度抗锯齿才能当 alpha 掩码（ClearType 会有彩边）
                    0,
                    PCWSTR(face.as_ptr()),
                );
                SelectObject(self.scratch_dc, HGDIOBJ(font.0));
                if !self.font.is_invalid() {
                    let _ = DeleteObject(HGDIOBJ(self.font.0));
                }
                self.font = font;
                self.font_tag = lang.tag();
            }
            // 还原旧标签下方的内容（之后一并提交）
            let old = self.label_rect;
            self.clear_label_inner();

            let wide: Vec<u16> = text.encode_utf16().collect();
            let mut size = windows::Win32::Foundation::SIZE::default();
            if !GetTextExtentPoint32W(self.scratch_dc, &wide, &mut size).as_bool() {
                return;
            }
            const PAD_X: i32 = 12;
            const PAD_Y: i32 = 5;
            if size.cx + PAD_X * 2 > self.width || size.cy + PAD_Y * 2 > self.height {
                return;
            }
            // 字号最高 96 px，文字宽度也可能远超旧的 1024 px；缓冲区只在需要时增长。
            if self.scratch_ptr.is_null() || size.cx > self.scratch_width || size.cy > self.scratch_height {
                let sw = (size.cx.max(1) as u32).next_power_of_two().max(256) as i32;
                let sh = (size.cy.max(1) as u32).next_power_of_two().max(64) as i32;
                let bmi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: sw,
                        biHeight: -sh,
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
                let dib = CreateDIBSection(Some(self.scratch_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
                    .unwrap_or_default();
                if dib.is_invalid() || bits.is_null() {
                    return;
                }
                SelectObject(self.scratch_dc, HGDIOBJ(dib.0));
                if !self._scratch_dib.is_invalid() {
                    let _ = DeleteObject(HGDIOBJ(self._scratch_dib.0));
                }
                self._scratch_dib = dib;
                self.scratch_ptr = bits as *mut u32;
                self.scratch_width = sw;
                self.scratch_height = sh;
            }
            // 白字黑底 → 亮度即 alpha 掩码
            std::ptr::write_bytes(
                self.scratch_ptr as *mut u8,
                0,
                (self.scratch_width * self.scratch_height * 4) as usize,
            );
            let _ = windows::Win32::Graphics::Gdi::SetTextColor(
                self.scratch_dc,
                COLORREF(0x00FFFFFF),
            );
            let _ = windows::Win32::Graphics::Gdi::SetBkColor(self.scratch_dc, COLORREF(0));
            let _ = TextOutW(self.scratch_dc, 0, 0, &wide);

            let (a, r, g, b) = parse_argb(color);
            // 底板几何（本地坐标）：文字四周留白，圆角
            const RADIUS: f32 = 9.0;
            let bg = self.label_background;
            let (bw, bh) = (size.cx + PAD_X * 2, size.cy + PAD_Y * 2);
            if bw > self.width || bh > self.height {
                return;
            }
            let bx = ((cx - self.vx) - bw / 2).clamp(0, self.width - bw);
            let by = ((cy - self.vy) - bh / 2).clamp(0, self.height - bh);

            // 标签层：底板（圆角覆盖率抗锯齿）+ 文字
            let mut layer = vec![0u32; (bw * bh) as usize];
            for row in 0..bh {
                for col in 0..bw {
                    let cov = rounded_cover(col as f32 + 0.5, row as f32 + 0.5, bw as f32, bh as f32, RADIUS);
                    if cov > 0.0 {
                        layer[(row * bw + col) as usize] = premul((bg.0 as f32 * cov) as u8, bg.1, bg.2, bg.3);
                    }
                }
            }
            if let Some([oa, or, og, ob]) = label::outline_color([a, r, g, b], bg.0).filter(|_| self.label_outline) {
                let mask: Vec<u8> = (0..size.cy * size.cx)
                    .map(|i| (*self.scratch_ptr.add((i / size.cx * self.scratch_width + i % size.cx) as usize) >> 16) as u8)
                    .collect();
                let edge = label::spread(&mask, size.cx as usize, (PAD_X as usize, PAD_Y as usize), label::outline_width(self.font_size as f64));
                for (p, cover) in layer.iter_mut().zip(edge) {
                    *p = over(premul((oa as u32 * cover as u32 / 255) as u8, or, og, ob), *p);
                }
            }
            for row in 0..size.cy {
                for col in 0..size.cx {
                    let v = *self.scratch_ptr.add(row as usize * self.scratch_width as usize + col as usize);
                    let lum = (v >> 16) & 0xff; // 白字：R 通道即亮度
                    if lum >= 8 {
                        let k = ((row + PAD_Y) * bw + col + PAD_X) as usize;
                        layer[k] = over(premul((a as u32 * lum / 255) as u8, r, g, b), layer[k]);
                    }
                }
            }
            self.put_label(layer, (bx, by, bw, bh), old);
        }
    }

    /// 在 (x, y)（屏幕坐标）所在屏幕的底部中间画音量提示（#315），样式见 [`crate::volume_hint`]。
    pub fn draw_volume(&mut self, level: i32, x: i32, y: i32) {
        if self.fade_frames > 0 {
            self.finish(); // 同 draw_label
        }
        // 连续调时会反复要求画同一个音量：已经显示着就不重画
        if self.label_rect.is_some() && self.volume_label == Some((level, x, y)) {
            return;
        }
        let screens = crate::labs::window::screens();
        let Some(screen) = screens.iter().find(|s| s.contains([x, y])) else { return };
        let Some((w, h, layer)) = crate::volume_hint::render(level, screen.scale.into(), crate::volume_hint::Theme::system()) else { return };
        let [l, _, r, b] = screen.area;
        let (bx, by) = ((l + r - w) / 2 - self.vx, b - h - self.vy);
        if bx < 0 || by < 0 || bx + w > self.width || by + h > self.height {
            return;
        }
        let old = self.label_rect;
        self.clear_label_inner();
        // 安全：上面已确认整块都在缓冲区内
        unsafe { self.put_label(layer, (bx, by, w, h), old) };
        self.volume_label = Some((level, x, y));
    }

    /// 音量彩蛋走满：把正显示的提示交给动画（见 [`crate::fx::play_volume`]），等动画的第一帧上屏再清掉这里的。
    pub fn end_volume(&mut self) {
        if let (Some((value, x, y)), Some((l, t, r, b))) = (self.volume_label, self.label_rect) {
            let screens = crate::labs::window::screens();
            let scale = screens.iter().find(|s| s.contains([x, y])).map_or(1.0, |s| s.scale);
            let ending = if value > 0 { mousetroke_fx::volume::Ending::Burn } else { mousetroke_fx::volume::Ending::Freeze };
            let hint = mousetroke_fx::volume::Hint { px: self.label_layer.clone(), w: r - l, h: b - t, scale };
            let hwnd = self.hwnd.0 as usize;
            let shown = move || {
                // 安全：只投递消息；窗口已销毁时投递失败，不访问内存
                let _ = unsafe { PostMessageW(Some(HWND(hwnd as _)), WM_VOLUME_GONE, WPARAM(0), LPARAM(0)) };
            };
            self.volume_leaving = crate::fx::play_volume(ending, hint, (l + self.vx, t + self.vy), shown);
        }
        if !self.volume_leaving {
            self.finish();
            self.clear_label();
        }
    }

    /// 把标签层 `layer` 合成到本地坐标 (x, y, w, h) 处并提交；`old` 是刚清掉的旧标签的范围，一起提交。
    /// 该范围必须在缓冲区内。
    unsafe fn put_label(&mut self, layer: Vec<u32>, (bx, by, bw, bh): (i32, i32, i32, i32), old: Option<(i32, i32, i32, i32)>) {
        self.volume_label = None;
        unsafe {
            // 保存下方内容，合成上屏
            let mut under = Vec::with_capacity(layer.len());
            for row in 0..bh {
                let base = self.pixels.add((by + row) as usize * self.width as usize + bx as usize);
                for col in 0..bw {
                    let p = base.add(col as usize);
                    under.push(*p);
                    *p = over(layer[(row * bw + col) as usize], *p);
                }
            }
            self.label_layer = layer;
            self.label_under = under;
            self.label_rect = Some((bx, by, bx + bw, by + bh));
            let mut rect = RECT { left: bx - 1, top: by - 1, right: bx + bw + 1, bottom: by + bh + 1 };
            if let Some((l, t, r, b)) = old {
                rect = union_rect(&rect, &RECT { left: l, top: t, right: r, bottom: b });
            }
            self.union_bounds(&rect);
            // 总是强制提交：标签只在文字变化时画，紧跟在清屏（finish、start_session、中断淡出）的强制提交之后，
            // 不强制会被 6ms 节流暂存，之后没有提交把它带出来，文字就上不了屏（#204）
            self.present_dirty(&rect, true);
        }
    }

    /// 清除当前标签（不提交）：还原下方内容；淡出中（下层已丢弃）则清零。
    fn clear_label_inner(&mut self) {
        let Some((l, t, r, b)) = self.label_rect.take() else { return };
        let under = std::mem::take(&mut self.label_under);
        self.label_layer.clear();
        let w = (r - l) as usize;
        unsafe {
            for y in t.max(0)..b.min(self.height) {
                let row = self.pixels.add(y as usize * self.width as usize + l as usize);
                if under.len() == w * (b - t) as usize {
                    std::ptr::copy_nonoverlapping(under.as_ptr().add((y - t) as usize * w), row, w);
                } else {
                    std::ptr::write_bytes(row, 0, w);
                }
            }
        }
    }

    /// 清除当前标签并提交。
    pub fn clear_label(&mut self) {
        self.clear_label_inner();
        let rect = self.content_bounds.unwrap_or(RECT {
            left: 0,
            top: 0,
            right: 8,
            bottom: 8,
        });
        self.present_dirty(&rect, true);
    }

    // ------------------------------------------------------------ 提交

    /// 脏矩形提交（`UpdateLayeredWindowIndirect` + prcDirty）。
    /// `force = true` 忽略节流（动画帧）。被节流的区域并入 pending，
    /// 随后任何一次提交都会覆盖。
    fn present_dirty(&mut self, dirty: &RECT, force: bool) {
        if dirty.left >= dirty.right || dirty.top >= dirty.bottom {
            return;
        }
        // 节流：距上次提交 <6ms 则暂存（缓冲区内容是最新的，下次提交带出）
        if !force {
            if let Some(t) = self.last_present {
                if t.elapsed().as_millis() < 6 {
                    self.pending_dirty = Some(match self.pending_dirty.take() {
                        Some(p) => union_rect(&p, dirty),
                        None => *dirty,
                    });
                    return;
                }
            }
        }
        let rect = match self.pending_dirty.take() {
            Some(p) => union_rect(&p, dirty),
            None => *dirty,
        };
        unsafe {
            let size = SIZE { cx: self.width, cy: self.height };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let info = UPDATELAYEREDWINDOWINFO {
                cbSize: std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
                hdcDst: HDC(std::ptr::null_mut()),
                pptDst: std::ptr::null(),
                psize: &size,
                hdcSrc: self.mem_dc,
                pptSrc: &src,
                crKey: COLORREF(0),
                pblend: &blend,
                dwFlags: windows::Win32::UI::WindowsAndMessaging::ULW_ALPHA,
                prcDirty: &rect,
            };
            if !UpdateLayeredWindowIndirect(self.hwnd, &info).as_bool() {
                // 回退整窗提交（只报一次）
                if !self.ulw_warned {
                    self.ulw_warned = true;
                    let e = windows::core::Error::from_thread();
                    crate::log!("UpdateLayeredWindowIndirect 失败: {e}，回退整窗");
                }
                let _ = UpdateLayeredWindow(
                    self.hwnd,
                    None,
                    None,
                    Some(&size),
                    Some(self.mem_dc),
                    Some(&src),
                    COLORREF(0),
                    Some(&blend),
                    windows::Win32::UI::WindowsAndMessaging::ULW_ALPHA,
                );
            }
        }
        if !self.visible {
            self.show(true); // 首次提交成功后再显示
        }
        self.last_present = Some(std::time::Instant::now());
    }
}

/// 声明“不是全屏程序”。覆盖层与特效窗口铺满显示器、置顶且常驻显示，任务栏
/// （尤其 StartAllBack 等换回 Win10 风格任务栏的工具）会把它当成全屏程序而退到普通窗口之后，
/// 缩略图预览随之被前台窗口挡住（#126）。任务栏的全屏检测会跳过带此属性的窗口。
pub(crate) fn mark_not_fullscreen(hwnd: HWND) {
    use windows::Win32::UI::WindowsAndMessaging::SetPropW;
    // 安全：属性值只作标记，不指向任何数据；窗口销毁前由 unmark_not_fullscreen 移除。
    unsafe {
        let _ = SetPropW(hwnd, windows::core::w!("NonRudeHWND"), Some(windows::Win32::Foundation::HANDLE(1 as _)));
    }
}

/// 销毁窗口前移除 mark_not_fullscreen 加的属性。
pub(crate) fn unmark_not_fullscreen(hwnd: HWND) {
    use windows::Win32::UI::WindowsAndMessaging::RemovePropW;
    // 安全：只移除本程序设置的标记属性。
    unsafe {
        let _ = RemovePropW(hwnd, windows::core::w!("NonRudeHWND"));
    }
}

fn union_rect(a: &RECT, b: &RECT) -> RECT {
    RECT {
        left: a.left.min(b.left),
        top: a.top.min(b.top),
        right: a.right.max(b.right),
        bottom: a.bottom.max(b.bottom),
    }
}

unsafe extern "system" fn overlay_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_TIMER && wparam.0 == FADE_TIMER_ID || msg == WM_VOLUME_GONE {
        // 淡出动画帧（引擎线程消息循环泵送，不阻塞钩子回调）
        let _stage = crate::watchdog::enter(crate::watchdog::Stage::TrailFade, 0);
        crate::engine::with_engine(|e| e.overlay_tick());
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

/// 预乘 ARGB 像素。
fn premul(a: u8, r: u8, g: u8, b: u8) -> u32 {
    let a32 = a as u32;
    (a32 << 24) | ((r as u32 * a32 / 255) << 16) | ((g as u32 * a32 / 255) << 8) | (b as u32 * a32 / 255)
}

/// 预乘 ARGB 合成：src over dst。
pub(crate) fn over(src: u32, dst: u32) -> u32 {
    let k = 255 - (src >> 24);
    let ch = |sh: u32| (((src >> sh) & 0xff) + ((dst >> sh) & 0xff) * k / 255).min(255) << sh;
    ch(24) | ch(16) | ch(8) | ch(0)
}

/// 轨迹核心线的半宽（px）。带光晕时略加粗；不带时按设定粗细，与设置页预览一致。
fn half_width(width_px: f64, glow: bool) -> f64 {
    if glow { (width_px / 2.0 + 0.4).max(1.0) } else { (width_px / 2.0).max(0.5) }
}

/// 圆角矩形 (0,0,w,h) 在点 (x,y) 处的覆盖率（0~1，边缘 1px 抗锯齿）。
fn rounded_cover(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let qx = (x - w / 2.0).abs() - (w / 2.0 - r);
    let qy = (y - h / 2.0).abs() - (h / 2.0 - r);
    let outside = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
    (0.5 - outside).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 显示器布局变化会在同一进程里重建覆盖层：类已注册不能导致创建失败，旧的要能正常释放。
    #[test]
    fn recreate_overlay_in_same_process() {
        for size in [16, 24, 96] {
            let mut o = Overlay::new("#00C2FF08", 2.0).expect("overlay");
            o.set_label_font_size(size);
            o.start_session(o.vx + 10, o.vy + 10);
            o.line_to(o.vx + 40, o.vy + 10);
            o.draw_label("测试", o.vx + 100, o.vy + 100, "#FFFFFF08");
            o.finish();
        }
    }

    /// 音量提示（#315）：各档音量的位置和大小都一样，贴着工作区底部居中。
    #[test]
    fn volume_hint_stays_at_the_bottom_center() {
        let mut o = Overlay::new("#00C2FF08", 2.0).expect("overlay");
        o.visible = true; // 只画进缓冲区，不把窗口显示出来
        let screen = &crate::labs::window::screens()[0];
        let [l, t, r, b] = screen.area;
        for level in [0, 9, 46, 100] {
            o.draw_volume(level, l + 10, t + 10);
            let (x0, y0, x1, y1) = o.label_rect.expect("画出来了");
            assert!((x0 + x1 + o.vx * 2 - l - r).abs() <= 1, "{level}: 居中");
            assert_eq!(y1 + o.vy, b, "{level}: 底部");
            assert_eq!((x1 - x0, y1 - y0), ((252.0 * screen.scale).round() as i32, (76.0 * screen.scale).round() as i32), "{level}: 大小");
            let presented = o.last_present;
            o.draw_volume(level, l + 10, t + 10);
            assert_eq!(o.last_present, presented, "{level}: 没变就不重画");
            o.finish();
            assert!(o.label_rect.is_none());
            o.draw_volume(level, l + 10, t + 10);
            assert!(o.label_rect.is_some(), "{level}: 清掉后要重画");
        }
    }

    /// 光晕开关（#269）：开着时三档浓淡与原来一致；关掉后只剩设定粗细的纯色线。
    #[test]
    fn glow_switch_controls_halo_pixels() {
        // 画一条水平线，返回线中部从中心往下各像素的透明度
        let profile = |width: f64, glow: Option<bool>| {
            let mut o = Overlay::new("#00C2FFFF", width).expect("overlay");
            if let Some(on) = glow {
                o.set_glow(on);
            }
            o.stroke((100.0, 100.0), (160.0, 100.0));
            let row = |y: i32| unsafe { *o.pixels.add(y as usize * o.width as usize + 130) >> 24 };
            for d in 1..30 {
                assert_eq!(row(100 - d), row(100 + d), "上下对称");
            }
            (0..30).map(|d| row(100 + d)).collect::<Vec<_>>()
        };
        let on = profile(2.0, None);
        assert_eq!(on[..8], [255, 229, 110, 36, 36, 36, 3, 0], "默认三档");
        assert_eq!(profile(2.0, Some(true)), on);
        for (width, core) in [(1.0, vec![255]), (2.0, vec![255, 127]), (5.0, vec![255, 255, 255])] {
            let off = profile(width, Some(false));
            assert_eq!(off[..core.len()], core[..], "粗细 {width} 的核心");
            assert!(off[core.len()..].iter().all(|a| *a == 0), "粗细 {width} 仍有光晕：{off:?}");
            // 各像素覆盖度之和就是线宽
            let sum = off[0] + 2 * off[1..].iter().sum::<u32>();
            assert!((sum as f64 / 255.0 - width).abs() < 0.02, "粗细 {width} 实际 {}", sum as f64 / 255.0);
        }
    }

    /// 换色（#274）：结果与一开始就用新颜色画的完全一样，光晕和压在标签下面的部分也是；换回来能还原。
    #[test]
    fn recolor_matches_fresh_drawing() {
        let rainbow = || mousetroke_core::gradient::palette(&mousetroke_core::schema::Trail {
            gradient: mousetroke_core::gradient::Gradient::Rainbow,
            ..Default::default()
        });
        let draw = |color: &str, palette: Option<Box<Palette>>| {
            let mut o = Overlay::new(color, 4.0).expect("overlay");
            o.set_gradient(palette, true);
            let (vx, vy) = (o.vx, o.vy);
            o.start_session(vx + 100, vy + 100);
            for i in 1..20 {
                o.line_to(vx + 100 + i * 5, vy + 100 + i);
            }
            o.draw_label("↓", vx + 150, vy + 105, "#FFFFFF08");
            o
        };
        let pixels = |o: &Overlay| {
            (60..160).flat_map(|y| (60..260).map(move |x| (x, y)))
                .map(|(x, y)| unsafe { *o.pixels.add(y * o.width as usize + x) })
                .collect::<Vec<_>>()
        };
        let gray = draw("#8C8C8C20", None);
        for palette in [None, rainbow()] {
            let mut o = draw("#00C2FF20", palette);
            let (before, under) = (pixels(&o), o.label_under.clone());
            o.recolor("#8C8C8C20", false);
            assert!(pixels(&o) == pixels(&gray) && before != pixels(&gray));
            assert_eq!(o.label_under, gray.label_under);
            o.recolor("#00C2FF20", true);
            assert!(pixels(&o) == before && o.label_under == under);
        }
        // 变灰期间画的部分，恢复后也要接着渐变
        let line = |gray: bool| {
            let mut o = Overlay::new("#00C2FF20", 4.0).expect("overlay");
            o.set_gradient(rainbow(), true);
            let (vx, vy) = (o.vx, o.vy);
            o.start_session(vx + 80, vy + 100);
            for i in 1..30 {
                if gray && i == 10 {
                    o.recolor("#8C8C8C20", false);
                }
                if gray && i == 20 {
                    o.recolor("#00C2FF20", true);
                }
                o.line_to(vx + 80 + i * 5, vy + 100 + i);
            }
            pixels(&o)
        };
        assert!(line(true) == line(false));
    }

    /// 淡出途中画提示（手势执行后的提示）：结束淡出、清掉旧轨迹，提示不跟着淡掉。
    #[test]
    fn label_during_fade_stops_fade() {
        let mut o = Overlay::new("#00C2FF08", 2.0).expect("overlay");
        let (vx, vy) = (o.vx, o.vy);
        o.start_session(vx + 100, vy + 100);
        for i in 1..20 {
            o.line_to(vx + 100 + i * 3, vy + 100);
        }
        o.fade_out();
        o.tick_fade();
        o.draw_label("提示", vx + 300, vy + 300, "#FFFFFF08");
        assert_eq!(o.fade_frames, 0, "不再淡出");
        let px = |o: &Overlay, x: i32, y: i32| unsafe { *o.pixels.add(y as usize * o.width as usize + x as usize) };
        for x in 90..180 {
            assert_eq!(px(&o, x, 100), 0, "轨迹残留于 ({x},100)");
        }
    }

    /// 清屏后紧接着画标签（命中后重画手势名、左键手势第一个键）：必须立即提交，不能被节流暂存（#204）。
    #[test]
    fn label_right_after_clear_is_presented() {
        let mut o = Overlay::new("#00C2FF08", 2.0).expect("overlay");
        let (vx, vy) = (o.vx, o.vy);
        o.start_session(vx + 100, vy + 100);
        o.line_to(vx + 160, vy + 100);
        o.finish();
        o.draw_label("测试", vx + 300, vy + 300, "#FFFFFF08");
        assert!(o.pending_dirty.is_none(), "标签被节流暂存");
        o.start_session(vx + 200, vy + 200);
        o.draw_label("测试", vx + 300, vy + 300, "#FFFFFF08");
        assert!(o.pending_dirty.is_none(), "标签被节流暂存");
    }

    /// 淡出途中开始新手势：上次的轨迹必须清零（曾因先 take 走包围盒而残留在屏幕上）。
    #[test]
    fn new_session_clears_interrupted_fade() {
        let mut o = Overlay::new("#00C2FF08", 2.0).expect("overlay");
        let (vx, vy) = (o.vx, o.vy);
        o.start_session(vx + 100, vy + 100);
        for i in 1..20 {
            o.line_to(vx + 100 + i * 3, vy + 100);
        }
        o.draw_label("测试", vx + 300, vy + 300, "#FFFFFF08");
        o.fade_out();
        o.tick_fade(); // 淡出到一半被打断
        o.start_session(vx + 900, vy + 900);
        let px = |o: &Overlay, x: i32, y: i32| unsafe { *o.pixels.add(y as usize * o.width as usize + x as usize) };
        for y in 90..110 {
            for x in 90..180 {
                assert_eq!(px(&o, x, y), 0, "轨迹残留于 ({x},{y})");
            }
        }
        for y in 270..330 {
            for x in 240..360 {
                assert_eq!(px(&o, x, y), 0, "标签残留于 ({x},{y})");
            }
        }
        o.finish();
    }

    /// #123：右下角画完未识别的手势（淡出 + 中部提示）。清零曾按字节数当像素数写，
    /// 每行多写三倍，靠近缓冲区末尾时越界崩溃；淡出结束后整块内容区必须为 0，区外像素不受影响。
    #[test]
    fn fade_near_bottom_right_stays_in_bounds() {
        let mut o = Overlay::new("#00C2FFE0", 1.0).expect("overlay");
        let (w, h) = (o.width, o.height);
        let px = |o: &Overlay, x: i32, y: i32| unsafe { *o.pixels.add(y as usize * o.width as usize + x as usize) };
        // 区外放一个哨兵像素：内容区所在行的最左侧（旧实现会越界写到下一行开头）
        let sentinel = (10, h - 60);
        unsafe { *o.pixels.add(sentinel.1 as usize * w as usize + sentinel.0 as usize) = 0x8000_0000 };
        // 画线接口用屏幕坐标（多显示器时虚拟屏原点可能为负）
        let (vx, vy) = (o.vx, o.vy);
        let pts = [(w - 160, h - 130), (w - 60, h - 110), (w - 140, h - 40), (w - 40, h - 20), (w - 2, h - 1)].map(|(x, y)| (vx + x, vy + y));
        o.start_session(pts[0].0, pts[0].1);
        for seg in pts.windows(2) {
            let ((x0, y0), (x1, y1)) = (seg[0], seg[1]);
            for k in 1..=15 {
                o.line_to(x0 + (x1 - x0) * k / 15, y0 + (y1 - y0) * k / 15);
            }
        }
        o.fade_out();
        o.clear_label();
        o.draw_label("测试", vx + w / 2, vy + h / 4, "#FFFFFFE6");
        for _ in 0..FADE_FRAMES {
            o.tick_fade();
        }
        for y in h - 140..h {
            for x in w - 180..w {
                assert_eq!(px(&o, x, y), 0, "轨迹残留于 ({x},{y})");
            }
        }
        assert_eq!(px(&o, sentinel.0, sentinel.1), 0x8000_0000, "清零越过了内容区");
        unsafe { *o.pixels.add(sentinel.1 as usize * w as usize + sentinel.0 as usize) = 0 };
    }

    /// 没有背景时底板全透明，文字四周有深色描边（#331），关掉后没有；默认底板不描边。
    #[test]
    fn transparent_background_outlines_the_text() {
        let mut o = Overlay::new("#00C2FFE0", 2.0).expect("overlay");
        let mut draw = |background: &str, outline: bool| {
            o.set_label_background(background, outline);
            o.draw_label("测试", o.vx + 300, o.vy + 300, "#FFFFFFFF");
            let (l, _, r, _) = o.label_rect.unwrap();
            (o.label_layer.clone(), (r - l) as usize)
        };
        let dark = |layer: &[u32]| layer.iter().filter(|p| **p == premul(0xFF, 20, 24, 28)).count();
        let (layer, w) = draw("#14181CC8", true);
        assert_eq!((layer[w * 2 + w / 2], dark(&layer)), (premul(0xC8, 20, 24, 28), 0));
        let (layer, w) = draw("#14181C00", true);
        assert_eq!(layer[w * 2 + w / 2], 0);
        assert!(dark(&layer) > 20);
        assert_eq!(dark(&draw("#14181C00", false).0), 0);
    }

    /// 手动查看轨迹与标签渲染：`cargo test -p mousetroke-win label_render -- --ignored`，
    /// 输出 BMP 到 MT_LABEL_OUT。左半白底、右半黑底。
    /// 轨迹为带抖动的 →↓→；中途在路径上显示标签再清除（轨迹不应被擦掉）；最后显示标签。
    #[test]
    #[ignore]
    fn label_render() {
        let mut o = Overlay::new("#00C2FFE0", 2.0).expect("overlay");
        let (w, h) = (640i32, 400i32);
        let (vx, vy) = (o.vx, o.vy);
        let jitter = |i: i32| (i * 7919) % 5 - 2;
        let mut pts = Vec::new();
        for i in 0..40 { pts.push((60 + i * 6, 60 + jitter(i) / 2 + i / 8)); }
        for i in 0..45 { pts.push((300 + jitter(i) - i / 6, 65 + i * 6)); }
        for i in 0..40 { pts.push((293 + i * 6, 335 + jitter(i) / 2 + i / 10)); }
        o.start_session(vx + pts[0].0, vy + pts[0].1);
        for (k, &(x, y)) in pts.iter().enumerate() {
            o.line_to(vx + x, vy + y);
            if k == 70 {
                o.draw_label("Enter", vx + x, vy + y - 34, "#FFFFFFE6"); // 盖在竖线上
            }
            if k == 90 {
                o.clear_label();
            }
        }
        if std::env::var("MT_LABEL_MATCHED").is_ok() {
            o.draw_label("关闭标签页 Ctrl+W", vx + 520, vy + 330, "#FF7A00F2");
        } else {
            o.draw_label("未识别  → ↓ →", vx + 520, vy + 330, "#FFFFFFE6");
        }
        let mut bmp = Vec::new();
        let row = (w * 3 + 3) & !3;
        let size = 54 + row * h;
        bmp.extend(b"BM");
        bmp.extend((size as u32).to_le_bytes());
        bmp.extend([0u8; 4]);
        bmp.extend(54u32.to_le_bytes());
        bmp.extend(40u32.to_le_bytes());
        bmp.extend(w.to_le_bytes());
        bmp.extend(h.to_le_bytes());
        bmp.extend(1u16.to_le_bytes());
        bmp.extend(24u16.to_le_bytes());
        bmp.extend([0u8; 24]);
        for y in (0..h).rev() {
            for x in 0..w {
                let p = unsafe { *o.pixels.add(y as usize * o.width as usize + x as usize) };
                let a = (p >> 24) & 0xff;
                let bg = if x < w / 2 { 255 } else { 0 };
                let c = |sh: u32| ((p >> sh) & 0xff) + bg * (255 - a) / 255;
                bmp.extend([c(0) as u8, c(8) as u8, c(16) as u8]);
            }
            bmp.extend(std::iter::repeat_n(0u8, (row - w * 3) as usize));
        }
        std::fs::write(std::env::var("MT_LABEL_OUT").unwrap_or("label.bmp".into()), bmp).unwrap();
    }
}
