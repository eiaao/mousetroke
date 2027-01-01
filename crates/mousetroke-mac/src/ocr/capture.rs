//! 截图（ScreenCaptureKit，macOS 14 起）。图只在内存里，不写日志、不落盘。
//!
//! 只能在已授权时调用：没授权时一碰 ScreenCaptureKit，系统就可能弹出授权提示。
//! 先列出屏幕内容再截；授权被收回时这一步会明确报错，不会像按矩形截图的接口那样返回一整块纯色。
use super::coords::{plan, Display, Plan};
use super::Task;
use block2::RcBlock;
use mousetroke_core::snip::Rect;
use objc2::{rc::Retained, AnyThread, Message};
use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGBitmapContextCreate, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo, CGImageByteOrderInfo};
use objc2_foundation::{NSArray, NSError};
use objc2_screen_capture_kit::{SCContentFilter, SCScreenshotManager, SCShareableContent, SCWindow, SCStreamConfiguration};
use std::{sync::mpsc, time::Duration};

#[derive(Debug, PartialEq)]
pub enum Error {
    /// 用户没有允许屏幕录制，或者拒绝了系统的再次确认。
    Denied,
    Failed(String),
}

impl From<&str> for Error {
    fn from(text: &str) -> Self {
        Error::Failed(text.into())
    }
}

/// BGRA 图像，每个像素一个 `u32`。
pub struct Image {
    pub px: Vec<u32>,
    pub w: usize,
    pub h: usize,
}

/// 冻结的画面：每块屏一张。
#[derive(Clone)]
pub struct Frozen(pub Vec<(Display, Picture)>);

/// 可以跨线程传的 `CGImage`。
#[derive(Clone)]
pub struct Picture(pub CFRetained<CGImage>);
// 安全：CGImage 创建后不可变，引用计数是原子的。
unsafe impl Send for Picture {}

/// 只用来把系统回调里的对象交给等它的线程。
struct Handoff<T>(Retained<T>);
// 安全：对象由系统在回调里交出，之后只有等待的线程使用它。
unsafe impl<T> Send for Handoff<T> {}

const USER_DECLINED: isize = -3801;

fn error(domain: &str, code: isize) -> Error {
    if domain == "com.apple.ScreenCaptureKit.SCStreamErrorDomain" && code == USER_DECLINED {
        Error::Denied
    } else {
        Error::Failed(format!("{domain} {code}"))
    }
}

/// 发起一次系统调用并等它的回调。
fn wait<T: Message + 'static>(call: impl FnOnce(&block2::DynBlock<dyn Fn(*mut T, *mut NSError)>)) -> Result<Retained<T>, Error> {
    let (tx, rx) = mpsc::sync_channel(1);
    call(&RcBlock::new(move |value: *mut T, failure: *mut NSError| {
        // 安全：两个指针在回调期间有效或为空；对象在这里取得自己的引用。
        let result = unsafe {
            match failure.as_ref() {
                Some(e) => Err(error(&e.domain().to_string(), e.code())),
                None => Retained::retain(value).map(Handoff).ok_or("ScreenCaptureKit returned nothing".into()),
            }
        };
        let _ = tx.send(result);
    }));
    rx.recv_timeout(Duration::from_secs(8)).map_err(|_| Error::from("ScreenCaptureKit timed out"))?.map(|v| v.0)
}

pub struct Screen<F> {
    display: Display,
    filter: F,
}

/// 系统的截图接口；测试时换成假的。
pub trait System {
    type Filter;
    /// 列出各块屏。没有权限时在这一步就报错。
    fn list(&self) -> Result<Vec<Screen<Self::Filter>>, Error>;
    /// 截一块屏上的 `source`（屏内逻辑点），输出 `size` 像素。没有权限时可能“成功”返回一整块纯色。
    fn shoot(&self, filter: &Self::Filter, source: Rect, size: (i32, i32)) -> Result<Picture, Error>;
}

/// 排除本程序的轨迹、提示和辅助面板。钉图和部分辅助窗同层，按窗口编号区分。
fn exclude(layer: isize, pid: i32, id: u32, pins: &[u32]) -> bool {
    layer != 0 && pid == std::process::id() as i32 && !pins.contains(&id)
}

struct Kit;

impl System for Kit {
    type Filter = Retained<SCContentFilter>;

    /// 每次现查：缓存过期会漏掉新窗口，轨迹又会截进图里。
    fn list(&self) -> Result<Vec<Screen<Self::Filter>>, Error> {
        let pins = super::on_main(|| Ok(super::pin::window_ids())).map_err(Error::Failed)?;
        // 安全：均为公开接口，参数有效；回调由 `wait` 接住。
        unsafe {
            let content = wait::<SCShareableContent>(|done| SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(false, false, done))?;
            let omit = |w: &SCWindow| w.owningApplication().is_some_and(|app| exclude(w.windowLayer(), app.processID(), w.windowID(), &pins));
            let windows: Vec<_> = content.windows().iter().filter(|w| omit(w)).collect();
            let windows = NSArray::from_retained_slice(&windows);
            Ok(content
                .displays()
                .iter()
                .map(|d| {
                    let filter = SCContentFilter::initWithDisplay_excludingWindows(SCContentFilter::alloc(), &d, &windows);
                    let f = d.frame();
                    let frame = Rect::new(f.origin.x as i32, f.origin.y as i32, f.size.width as i32, f.size.height as i32);
                    Screen { display: Display { frame, scale: filter.pointPixelScale() as f64 }, filter }
                })
                .collect())
        }
    }

    fn shoot(&self, filter: &Self::Filter, source: Rect, size: (i32, i32)) -> Result<Picture, Error> {
        // 安全：同上；配置对象只在本次调用里使用。
        unsafe {
            let config = SCStreamConfiguration::new();
            config.setSourceRect(cg(source));
            config.setWidth(size.0 as usize);
            config.setHeight(size.1 as usize);
            config.setShowsCursor(false);
            wait::<CGImage>(|done| SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(filter, &config, Some(done))).map(|image| Picture(image.into()))
        }
    }
}

/// 截全局逻辑点 `area` 这一块。
pub fn region(area: Rect, task: &Task) -> Result<Image, Error> {
    region_from(&Kit, area, task)
}

pub fn region_from(system: &impl System, area: Rect, task: &Task) -> Result<Image, Error> {
    let screens = system.list()?;
    let plan = plan(area, &screens.iter().map(|s| s.display).collect::<Vec<_>>()).ok_or("The area is outside every display")?;
    let parts = plan
        .parts
        .iter()
        .map(|p| {
            task.live().map_err(Error::Failed)?;
            system.shoot(&screens[p.display].filter, p.source, (p.at.w, p.at.h))
        })
        .collect::<Result<Vec<_>, _>>()?;
    compose(&plan, &parts)
}

/// 截下所有屏幕，供框选。
pub fn freeze(task: &Task) -> Result<Frozen, Error> {
    let shot = |s: Screen<_>| {
        task.live().map_err(Error::Failed)?;
        let Rect { w, h, .. } = s.display.frame;
        let px = |v: i32| (v as f64 * s.display.scale).round() as i32;
        Ok((s.display, Kit.shoot(&s.filter, Rect::new(0, 0, w, h), (px(w), px(h)))?))
    };
    Kit.list()?.into_iter().map(shot).collect::<Result<_, _>>().map(Frozen)
}

impl Frozen {
    /// 从冻结的画面里取出一块。
    pub fn crop(&self, area: Rect) -> Result<Image, Error> {
        let plan = plan(area, &self.0.iter().map(|(d, _)| *d).collect::<Vec<_>>()).ok_or("The area is outside every display")?;
        let parts = plan
            .parts
            .iter()
            .map(|p| {
                let (display, picture) = &self.0[p.display];
                let source = cg(p.source);
                let k = display.scale;
                let source = CGRect::new(CGPoint::new(source.origin.x * k, source.origin.y * k), CGSize::new(source.size.width * k, source.size.height * k));
                CGImage::with_image_in_rect(Some(&picture.0), source).map(Picture).ok_or("Crop the screenshot".into())
            })
            .collect::<Result<Vec<_>, Error>>()?;
        compose(&plan, &parts)
    }
}

fn cg(r: Rect) -> CGRect {
    CGRect::new(CGPoint::new(r.x as f64, r.y as f64), CGSize::new(r.w as f64, r.h as f64))
}

/// 按 `plan` 把各部分画进一张图。
pub(super) fn compose(plan: &Plan, parts: &[Picture]) -> Result<Image, Error> {
    let (w, h) = (plan.size.0 as usize, plan.size.1 as usize);
    let mut px = vec![0u32; w * h];
    let space = CGColorSpace::new_device_rgb().ok_or("Create color space")?;
    let info = CGImageAlphaInfo::PremultipliedFirst.0 | CGImageByteOrderInfo::Order32Little.0;
    // 安全：缓冲区按 w×h×4 字节分配，在上下文释放之前一直有效。
    let context = unsafe { CGBitmapContextCreate(px.as_mut_ptr().cast(), w, h, 8, w * 4, Some(&space), info) }.ok_or("Create bitmap")?;
    for (part, picture) in plan.parts.iter().zip(parts) {
        // 位图上下文以左下为原点
        let at = Rect::new(part.at.x, h as i32 - part.at.bottom(), part.at.w, part.at.h);
        CGContext::draw_image(Some(&context), cg(at), Some(&picture.0));
    }
    drop(context);
    Ok(Image { px, w, h })
}

#[cfg(test)]
pub mod tests {
    use super::super::coords::Part;
    use super::*;

    /// 一张 `w`×`h` 的图，每个像素的颜色由位置决定。
    fn picture(w: usize, h: usize, color: impl Fn(usize, usize) -> u32) -> Picture {
        let px: Vec<u32> = (0..w * h).map(|i| 0xFF00_0000 | color(i % w, i / w)).collect();
        Picture(crate::labs::image(&px, w, h).unwrap())
    }

    /// 列出屏幕时被拒绝，硬截却会“成功”得到一整块纯色的系统。
    pub struct Refused;
    impl System for Refused {
        type Filter = ();
        fn list(&self) -> Result<Vec<Screen<()>>, Error> {
            Err(Error::Denied)
        }
        fn shoot(&self, _: &(), _: Rect, _: (i32, i32)) -> Result<Picture, Error> {
            panic!("列不出屏幕就不能再截")
        }
    }

    #[test]
    fn capture_keeps_pins_but_excludes_our_other_overlays() {
        use objc2_app_kit::NSFloatingWindowLevel;
        let me = std::process::id() as i32;
        let pins = [41, 42];
        assert!(!exclude(NSFloatingWindowLevel, me, 42, &pins), "再次截图时保留钉图");
        assert!(exclude(NSFloatingWindowLevel, me, 43, &pins), "同层的辅助窗仍排除");
        assert!(exclude(1000, me, 44, &pins) && exclude(25, me, 45, &pins), "轨迹、提示和面板");
        assert!(!exclude(0, me, 46, &pins), "设置窗口照样截");
        assert!(!exclude(1000, me + 1, 47, &pins), "别的应用的浮层照样截");
    }

    #[test]
    fn only_the_systems_refusal_counts_as_denied() {
        let domain = "com.apple.ScreenCaptureKit.SCStreamErrorDomain";
        assert_eq!(error(domain, -3801), Error::Denied);
        assert!(matches!(error(domain, -3802), Error::Failed(_)));
        assert!(matches!(error("NSCocoaErrorDomain", -3801), Error::Failed(_)));
    }

    #[test]
    fn parts_land_where_the_plan_puts_them() {
        let plan = Plan {
            size: (4, 3),
            parts: vec![
                Part { display: 0, source: Rect::default(), at: Rect::new(0, 0, 2, 3) },
                Part { display: 1, source: Rect::default(), at: Rect::new(2, 1, 2, 2) },
            ],
        };
        let image = compose(&plan, &[picture(2, 3, |_, y| [0xFF, 0xFF00, 0xFF0000][y]), picture(2, 2, |x, _| [0xFFFFFF, 0x808080][x])]).ok().unwrap();
        // 右上角不属于任何屏幕，留空
        assert_eq!(image.px, [
            0xFF0000FF, 0xFF0000FF, 0, 0,
            0xFF00FF00, 0xFF00FF00, 0xFFFFFFFF, 0xFF808080,
            0xFFFF0000, 0xFFFF0000, 0xFFFFFFFF, 0xFF808080,
        ]);
    }

    #[test]
    fn cropping_a_frozen_retina_screen_takes_the_right_pixels() {
        let display = Display { frame: Rect::new(-10, 5, 10, 10), scale: 2.0 };
        let frozen = Frozen(vec![(display, picture(20, 20, |x, y| (x * 256 + y) as u32))]);
        let image = frozen.crop(Rect::new(-7, 6, 2, 1)).ok().unwrap();
        assert_eq!((image.w, image.h), (4, 2));
        assert_eq!(image.px, [0x602, 0x702, 0x802, 0x902, 0x603, 0x703, 0x803, 0x903].map(|c| c | 0xFF00_0000));
        assert!(frozen.crop(Rect::new(500, 500, 10, 10)).is_err());
    }
}
