//! 「显示手势列表」面板窗口（#210）。tap 回调里只记下要显示的面板，绘制计时器里再画
//! （同 canvas.rs），程序图标和显示名也在计时器里读取并按程序缓存（tap 回调内不查询其他应用）。
//! 窗口不抢焦点，点击和按键由引擎在 tap 里吞下处理，窗口本身不收事件。
use mousetroke_core::panel::Panel;
use mousetroke_labs::panel::{render, Align, AppInfo, Icon, ICON};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{msg_send, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSApplication, NSBackingStoreType, NSColor, NSFont, NSImage, NSScreen, NSView, NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask, NSWorkspace};
use objc2_core_foundation::{CFString, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGBitmapContextCreate, CGColor, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo, CGImageByteOrderInfo};
use objc2_foundation::{ns_string, NSFileManager, NSString};
use std::collections::HashMap;
use objc2_quartz_core::{CALayer, CATextLayer, CATransaction};
use std::cell::RefCell;

thread_local! {
    /// 下一次计时器要做的事：Some(Some) 显示/重画，Some(None) 关闭。
    static PENDING: RefCell<Option<Option<Panel>>> = const { RefCell::new(None) };
    static WINDOW: RefCell<Option<PanelWindow>> = const { RefCell::new(None) };
    /// (程序标识, 图标像素边长) → 显示名和图标。
    static APPS: RefCell<HashMap<(String, u32), AppInfo>> = RefCell::new(HashMap::new());
}

/// 程序在访达里的显示名和图标；标识是 bundle id 或可执行文件路径。找不到程序时都为空。
fn app_info(identity: &str, size: u32) -> AppInfo {
    APPS.with(|cache| {
        cache
            .borrow_mut()
            .entry((identity.to_string(), size))
            .or_insert_with(|| {
                let path = match identity.starts_with('/') {
                    true => Some(std::path::PathBuf::from(identity)),
                    false => crate::targeting::app_path(identity),
                };
                let Some(path) = path else { return AppInfo { name: None, icon: None } };
                let path = NSString::from_str(&path.to_string_lossy());
                let name = NSFileManager::defaultManager().displayNameAtPath(&path).to_string();
                let name = name.strip_suffix(".app").unwrap_or(&name).trim().to_string();
                AppInfo { name: (!name.is_empty()).then_some(name), icon: icon(&NSWorkspace::sharedWorkspace().iconForFile(&path), size) }
            })
            .clone()
    })
}

/// 程序图标（弹出菜单也用）。
pub(crate) fn app_icon(identity: &str, size: u32) -> Option<Icon> {
    app_info(identity, size).icon
}

/// NSImage → size×size 的预乘 ARGB 像素（小端内存为 BGRA，与面板图像同格式）。
fn icon(image: &NSImage, size: u32) -> Option<Icon> {
    let mut rect = CGRect::new(CGPoint::new(0., 0.), CGSize::new(size as f64, size as f64));
    // 安全：rect 是有效指针；不传上下文和提示。
    let image = unsafe { image.CGImageForProposedRect_context_hints(&mut rect, None, None) }?;
    let mut px = vec![0u32; (size * size) as usize];
    let space = CGColorSpace::new_device_rgb()?;
    let info = CGImageAlphaInfo::PremultipliedFirst.0 | CGImageByteOrderInfo::Order32Little.0;
    // 安全：缓冲区按 size×size×4 字节分配，在上下文释放之前一直有效。
    let context = unsafe { CGBitmapContextCreate(px.as_mut_ptr().cast(), size as usize, size as usize, 8, size as usize * 4, Some(&space), info) }?;
    CGContext::draw_image(Some(&context), rect, Some(&image));
    drop(context);
    Some(Icon { size, px })
}

/// tap 回调：记下要显示的面板，唤醒计时器。
pub(crate) fn show(panel: &Panel) {
    PENDING.with(|slot| *slot.borrow_mut() = Some(Some(panel.clone())));
    crate::app::wake();
}

pub(crate) fn hide() {
    PENDING.with(|slot| *slot.borrow_mut() = Some(None));
    crate::app::wake();
}

/// 绘制计时器（主线程）。
pub(crate) fn tick(mtm: MainThreadMarker) {
    let Some(next) = PENDING.with(|slot| slot.borrow_mut().take()) else { return };
    WINDOW.with(|slot| {
        let mut window = slot.borrow_mut();
        match next {
            Some(panel) => window.get_or_insert_with(|| PanelWindow::new(mtm)).draw(&panel, mtm),
            None => {
                if let Some(window) = window.as_ref() {
                    window.window.orderOut(None);
                }
            }
        }
    });
}

/// 系统是否为深色外观。
pub(crate) fn dark(mtm: MainThreadMarker) -> bool {
    let app = NSApplication::sharedApplication(mtm);
    // 安全：effectiveAppearance 与 name 都是无参只读属性，返回非空对象。
    let name: Retained<NSString> = unsafe {
        let appearance: Retained<AnyObject> = msg_send![&app, effectiveAppearance];
        msg_send![&appearance, name]
    };
    name.to_string().contains("Dark")
}

struct PanelWindow {
    window: Retained<NSWindow>,
    layer: Retained<CALayer>,
    texts: Vec<Retained<CATextLayer>>,
}

impl PanelWindow {
    fn new(mtm: MainThreadMarker) -> Self {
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
        // 阴影画在图像里；光标在面板上时显示箭头，不让下面的程序响应悬停
        window.setHasShadow(false);
        window.setIgnoresMouseEvents(false);
        window.setHidesOnDeactivate(false);
        window.setLevel(objc2_app_kit::NSPopUpMenuWindowLevel);
        window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        let view = NSView::initWithFrame(NSView::alloc(mtm), frame);
        let layer = CALayer::layer();
        layer.setFrame(frame);
        view.setLayer(Some(&layer));
        view.setWantsLayer(true);
        window.setContentView(Some(&view));
        Self { window, layer, texts: Vec::new() }
    }

    fn draw(&mut self, panel: &Panel, mtm: MainThreadMarker) {
        let size = (ICON * panel.area.scale).ceil() as u32;
        let app = panel.app.as_deref().map_or(AppInfo { name: None, icon: None }, |identity| app_info(identity, size));
        let img = render(panel, dark(mtm), &app);
        let Some(bitmap) = crate::labs::image(&img.px, img.w as usize, img.h as usize) else {
            crate::log!("手势列表面板：生成图像失败");
            self.window.orderOut(None);
            return;
        };
        let scale = panel.area.scale as f64;
        let extent = CGSize::new(img.w as f64 / scale, img.h as f64 / scale);
        // Quartz 全局点（左上原点）→ AppKit（主屏左下原点）
        let primary_height = NSScreen::screens(mtm).firstObject().map_or(0., |s| s.frame().size.height);
        let (x, y) = panel.origin;
        let frame = CGRect::new(CGPoint::new(x as f64, primary_height - y as f64 - extent.height), extent);
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.window.setFrame_display(frame, false);
        self.layer.setFrame(CGRect::new(CGPoint::new(0., 0.), extent));
        self.layer.setContentsScale(scale);
        // 安全：CGImage 是 CF 对象，可作为 CALayer.contents。
        unsafe { self.layer.setContents(Some(&*(&*bitmap as *const CGImage as *const AnyObject))) };
        for old in self.texts.drain(..) {
            old.removeFromSuperlayer();
        }
        let regular = CFString::from_str(&NSFont::systemFontOfSize(13.).fontName().to_string());
        let bold = CFString::from_str(&NSFont::boldSystemFontOfSize(13.).fontName().to_string());
        for t in &img.texts {
            let layer = CATextLayer::layer();
            let size = t.size as f64 / scale;
            let color = |shift: u32| ((t.color >> shift) & 255) as f64 / 255.;
            // 安全：字体为 CFString 字体名，字符串为 NSString，均为 CATextLayer 接受的类型。
            unsafe {
                layer.setFont(Some(if t.bold { bold.as_ref() } else { regular.as_ref() }));
                layer.setString(Some(&NSString::from_str(&t.text)));
            }
            layer.setFontSize(size);
            layer.setForegroundColor(Some(&CGColor::new_generic_rgb(color(16), color(8), color(0), 1.)));
            layer.setContentsScale(scale);
            layer.setAlignmentMode(match t.align {
                Align::Left => ns_string!("left"),
                Align::Center => ns_string!("center"),
                Align::Right => ns_string!("right"),
            });
            layer.setTruncationMode(ns_string!("end"));
            // 与桌宠的文字层同样的竖直对齐：框高 1.4 倍字号，中线在 y
            layer.setFrame(CGRect::new(
                CGPoint::new(t.x as f64 / scale, extent.height - t.y as f64 / scale - size * 0.72),
                CGSize::new(t.w as f64 / scale, size * 1.4),
            ));
            self.layer.addSublayer(&layer);
            self.texts.push(layer);
        }
        CATransaction::commit();
        if !self.window.isVisible() {
            self.window.orderFrontRegardless();
        }
    }
}

#[cfg(test)]
mod tests {
    /// 系统自带的程序：显示名非空，图标是按要求大小的预乘像素，中间不透明。
    #[test]
    fn reads_a_system_app_name_and_icon() {
        let app = super::app_info("/System/Applications/Calculator.app", 40);
        assert!(app.name.as_deref().is_some_and(|n| !n.is_empty() && !n.ends_with(".app")), "{:?}", app.name);
        let icon = app.icon.expect("计算器有图标");
        assert_eq!((icon.size, icon.px.len()), (40, 1600));
        assert_eq!(icon.px[20 * 40 + 20] >> 24, 255);
        assert!(icon.px.iter().all(|p| (p >> 16 & 255) <= p >> 24), "颜色不超过 alpha：是预乘的");
        assert_eq!(super::app_info("com.example.not-installed", 40), mousetroke_labs::panel::AppInfo { name: None, icon: None });
    }
}
