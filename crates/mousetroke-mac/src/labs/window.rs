//! AppKit and CALayer objects are created, updated and dropped on the main thread.
use super::*;
use mousetroke_core::schema::PetSettings;
use mousetroke_labs::{
    controls::{self, Drag, Pointer},
    render::Frame,
};
use objc2::define_class;
use std::cell::Cell;
thread_local! {
    static PRESS: Cell<Option<[i32; 2]>> = const {Cell::new(None)};
}

define_class!(
    // Safety: main-thread NSView subclass with the AppKit mouse selectors.
    #[unsafe(super = NSView)]
    #[thread_kind = MainThreadOnly]
    struct PetView;
    impl PetView {
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool { true }
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            let p = event.locationInWindow();
            PRESS.set(Some([p.x as i32, (self.bounds().size.height - p.y) as i32]));
            super::wake();
        }
    }
);
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{msg_send, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSScreen, NSScreenSaverWindowLevel, NSView, NSWindow,
    NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_app_kit::{NSEvent, NSFont};
use objc2_core_foundation::{CFData, CGPoint, CGRect};
use objc2_core_foundation::{CFString, CGSize};
use objc2_core_graphics::CGColor;
use objc2_core_graphics::{
    CGBitmapInfo, CGColorRenderingIntent, CGColorSpace, CGDataProvider, CGImage, CGImageAlphaInfo,
    CGImageByteOrderInfo,
};
use objc2_foundation::{ns_string, NSString};
use objc2_quartz_core::{CALayer, CATextLayer, CATransaction};

pub struct Screen {
    pub area: [i32; 4],
    pub name: String,
    pub scale: f32,
}
pub struct Displays {
    pub primary_height: f64,
    pub screens: Vec<Screen>,
    pub cursor: [i32; 2],
    pub under: usize,
}
impl Displays {
    pub fn current(mtm: MainThreadMarker) -> Option<Self> {
        let screens = NSScreen::screens(mtm);
        let primary_height = screens.firstObject()?.frame().size.height;
        let pt = crate::host::cursor_pos()?;
        let mut under = 0;
        let screens = screens
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let r = crate::overlay::rect(s.frame()).quartz(primary_height);
                if pt.x >= r.x && pt.x < r.x + r.w && pt.y >= r.y && pt.y < r.y + r.h {
                    under = i
                }
                let r = crate::overlay::rect(s.visibleFrame()).quartz(primary_height);
                Screen {
                    area: [
                        r.x as i32,
                        r.y as i32,
                        (r.x + r.w) as i32,
                        (r.y + r.h) as i32,
                    ],
                    name: s.localizedName().to_string(),
                    scale: s.backingScaleFactor().max(1.) as f32,
                }
            })
            .collect();
        Some(Self {
            primary_height,
            screens,
            cursor: [pt.x as i32, pt.y as i32],
            under,
        })
    }
}

struct NativeText {
    layer: Retained<CATextLayer>,
    // Only the immutable physical legends can be reused between frames.
    legend: Option<(String, i32, i32, i32, u32, f64)>,
}

pub struct Window {
    window: Retained<NSWindow>,
    layer: Retained<CALayer>,
    texts: Vec<NativeText>,
    _menu: Option<crate::menu::PetMenu>,
    pos: [i32; 2],
    size: [i32; 2],
    scale: f32,
    primary_height: f64,
}
impl Window {
    /// Pure geometry for the event tap. AppKit hit testing stays on the next frame.
    pub fn contains(&self, x: i32, y: i32) -> bool {
        [x, y]
            .into_iter()
            .enumerate()
            .all(|(i, v)| (0..self.size[i]).contains(&v.saturating_sub(self.pos[i])))
    }
    pub fn new(mtm: MainThreadMarker, cfg: Option<&PetSettings>) -> Self {
        let frame = CGRect::new(CGPoint::new(0., 0.), CGSize::new(1., 1.));
        // 安全：NSWindow 指定初始化器，参数为有效的屏幕点矩形。
        let window: Retained<NSWindow> = unsafe {
            msg_send![NSWindow::alloc(mtm), initWithContentRect: frame,
            styleMask: NSWindowStyleMask::Borderless, backing: NSBackingStoreType::Buffered, defer: false]
        };
        // 安全：窗口由 Retained 管理，close 时不能再由 AppKit 额外 release。
        unsafe { window.setReleasedWhenClosed(false) };
        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::clearColor()));
        window.setIgnoresMouseEvents(true);
        window.setHasShadow(false);
        window.setHidesOnDeactivate(false);
        // Keep the pet above normal windows but below its own context menu.
        window.setLevel(if cfg.is_some() {
            objc2_app_kit::NSFloatingWindowLevel
        } else {
            NSScreenSaverWindowLevel
        });
        window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        let bounds = CGRect::new(CGPoint::new(0.0, 0.0), frame.size);
        let menu = cfg.map(|p| crate::menu::PetMenu::new(mtm, p));
        let view: Retained<NSView> = if let Some(m) = &menu {
            let pet: Retained<PetView> =
                unsafe { msg_send![PetView::alloc(mtm), initWithFrame: bounds] };
            // Safety: the view and its menu target live together in Window.
            unsafe { pet.setMenu(Some(&m.menu)) };
            pet.into_super()
        } else {
            NSView::initWithFrame(NSView::alloc(mtm), bounds)
        };
        let layer = CALayer::layer();
        layer.setFrame(bounds);
        view.setLayer(Some(&layer));
        view.setWantsLayer(true);
        window.setContentView(Some(&view));
        Self {
            window,
            layer,
            texts: vec![],
            _menu: menu,
            pos: [0; 2],
            size: [0; 2],
            scale: 1.,
            primary_height: 0.,
        }
    }
    pub fn hide(&self) {
        if self.window.isVisible() {
            self.window.orderOut(None);
            // Remove transient native layers immediately on a privacy transition.
            unsafe {
                self.layer.setContents(None);
                for item in &self.texts {
                    if item.legend.is_none() {
                        item.layer.setString(None);
                    }
                }
            }
        }
    }
    pub fn rest_if_visible(&mut self, clean: Option<&Frame>) {
        if self.window.isVisible() {
            if let Some(frame) = clean {
                self.show(
                    frame,
                    self.pos,
                    self.scale,
                    self.primary_height,
                    true,
                    GATE.version(),
                );
            } else {
                self.hide();
            }
        }
    }
    pub fn show(
        &mut self,
        f: &Frame,
        pos: [i32; 2],
        scale: f32,
        height: f64,
        dirty: bool,
        generation: u64,
    ) {
        let size = logical(f, scale);
        if self.window.isVisible() && !dirty && pos == self.pos && size == self.size {
            return;
        }
        self.pos = pos;
        self.size = size;
        self.scale = scale;
        self.primary_height = height;
        let extent = CGSize::new(size[0] as f64, size[1] as f64);
        let frame = CGRect::new(
            CGPoint::new(pos[0] as f64, height - pos[1] as f64 - extent.height),
            extent,
        );
        let scale = scale as f64;
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.window.setFrame_display(frame, false);
        self.layer
            .setFrame(CGRect::new(CGPoint::new(0., 0.), extent));
        self.layer.setContentsScale(scale);
        if dirty || !self.window.isVisible() {
            let Some(bitmap) = image(&f.px, f.w as usize, f.h as usize) else {
                CATransaction::commit();
                self.hide();
                return;
            };
            unsafe {
                let obj: &AnyObject = &*(&*bitmap as *const CGImage as *const AnyObject);
                self.layer.setContents(Some(obj))
            }
            while self.texts.len() > f.labels.len() {
                if let Some(text) = self.texts.pop() {
                    text.layer.removeFromSuperlayer();
                }
            }
            let font = CFString::from_str(&NSFont::systemFontOfSize(16.).fontName().to_string());
            for (index, l) in f.labels.iter().enumerate() {
                if index == self.texts.len() {
                    let layer = CATextLayer::layer();
                    self.layer.addSublayer(&layer);
                    self.texts.push(NativeText {
                        layer,
                        legend: None,
                    });
                }
                let text = &mut self.texts[index];
                let label = &text.layer;
                label.setHidden(l.alpha == 0);
                if index < f.legends {
                    if text
                        .legend
                        .as_ref()
                        .is_some_and(|(name, x, y, size, color, dpi)| {
                            name == &l.text
                                && (*x, *y, *size, *color, *dpi)
                                    == (l.x, l.y, l.size, l.color, scale)
                        })
                    {
                        continue;
                    }
                    text.legend = Some((l.text.clone(), l.x, l.y, l.size, l.color, scale));
                } else {
                    text.legend = None;
                }
                let sz = l.size as f64 / scale;
                let w = sz * (l.text.chars().count() + 2) as f64;
                let color = |shift: u32| ((l.color >> shift) & 255) as f64 / 255.;
                let text = NSString::from_str(&l.text);
                unsafe {
                    label.setFont(Some(font.as_ref()));
                    label.setString(Some(&text))
                }
                label.setForegroundColor(Some(&CGColor::new_generic_rgb(
                    color(16),
                    color(8),
                    color(0),
                    if index < f.legends {
                        1.
                    } else {
                        l.alpha as f64 / 255.
                    },
                )));
                label.setContentsScale(scale);
                label.setAlignmentMode(ns_string!("center"));
                label.setFontSize(sz);
                label.setFrame(CGRect::new(
                    CGPoint::new(
                        l.x as f64 / scale - w / 2.,
                        extent.height - l.y as f64 / scale - sz * 0.72,
                    ),
                    CGSize::new(w, sz * 1.4),
                ));
            }
        }
        CATransaction::commit();
        if GATE.version() == generation && !self.window.isVisible() {
            self.window.orderFrontRegardless()
        }
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        self.hide();
        self.window.close()
    }
}
pub fn logical(f: &Frame, scale: f32) -> [i32; 2] {
    [
        (f.w as f32 / scale).ceil() as i32,
        (f.h as f32 / scale).ceil() as i32,
    ]
}

/// 预乘 ARGB（小端内存为 BGRA）→ CGImage。手势列表面板也用它。
pub(crate) fn image(px: &[u32], w: usize, h: usize) -> Option<objc2_core_foundation::CFRetained<CGImage>> {
    // 安全：u32 切片按字节重新解释，长度为 4 倍，生命周期不超过本函数（CFData 会复制）。
    let bytes =
        unsafe { std::slice::from_raw_parts(px.as_ptr().cast::<u8>(), std::mem::size_of_val(px)) };
    let data = CFData::from_bytes(bytes);
    let provider = CGDataProvider::with_cf_data(Some(&data))?;
    let space = CGColorSpace::new_device_rgb()?;
    let info = CGBitmapInfo::from_bits_retain(
        CGImageAlphaInfo::PremultipliedFirst.0 | CGImageByteOrderInfo::Order32Little.0,
    );
    // 安全：尺寸与数据长度一致；decode 为空指针。
    unsafe {
        CGImage::new(
            w,
            h,
            8,
            32,
            w * 4,
            Some(&space),
            info,
            Some(&provider),
            std::ptr::null(),
            false,
            CGColorRenderingIntent::RenderingIntentDefault,
        )
    }
}
impl Window {
    pub fn cancel(&self, drag: &mut Drag, cfg: &mut PetSettings) {
        PRESS.set(None);
        drag.cancel(cfg);
        self.window.setIgnoresMouseEvents(true);
        self.hide();
    }

    pub fn interact(
        &self,
        drag: &mut Drag,
        cfg: &mut PetSettings,
        d: &Displays,
        skin: Option<&mousetroke_labs::render::Skin>,
    ) -> bool {
        if let Some(local) = PRESS.take() {
            drag.press(cfg, self.pos, local, 1.);
        }
        let screen = &d.screens[d.under];
        let p = Pointer {
            cursor: d.cursor,
            area: screen.area,
            display: &screen.name,
            scale: 1.,
            down: NSEvent::pressedMouseButtons() & 1 != 0,
            escape: ESCAPE.swap(false, AcqRel),
        };
        if drag.update(cfg, p, Instant::now()) {
            if let Some(path) = PATH.with_borrow(Clone::clone) {
                if controls::save_position(&path, cfg).is_err() {
                    crate::log!("无法保存桌宠位置");
                }
            }
        }
        // AppKit hit-tests rectangular windows, including transparent pixels.
        let opaque = skin.is_some_and(|skin| {
            let local = [d.cursor[0] - self.pos[0], d.cursor[1] - self.pos[1]];
            if !self.contains(d.cursor[0], d.cursor[1]) {
                return false;
            }
            let f = &skin.frame;
            let x = local[0] as u32 * f.w / self.size[0] as u32;
            let y = local[1] as u32 * f.h / self.size[1] as u32;
            f.px[(y * f.w + x) as usize] >> 24 != 0
        });
        let ignore = !drag.active() && (cfg.click_through || !opaque);
        if self.window.ignoresMouseEvents() != ignore {
            self.window.setIgnoresMouseEvents(ignore);
        }
        drag.active()
    }
}
