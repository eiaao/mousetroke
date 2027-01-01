//! 放大镜始终读冻结的原始像素，不含遮罩、边框或标注。
use super::*;
use objc2_core_graphics::{kCGColorSpaceSRGB, CGBitmapContextCreate, CGColorSpace, CGContext, CGImageAlphaInfo, CGImageByteOrderInfo};
use objc2_quartz_core::kCAFilterNearest;

const COLS: usize = 15;
const ROWS: usize = 11;

pub(super) struct Magnifier {
    view: Retained<NSView>,
    zoom: Retained<CALayer>,
    label: Retained<NSTextField>,
    pub show: bool,
    pub hex: bool,
    pub at: CGPoint,
    pub value: Option<String>,
}

impl Magnifier {
    pub fn new(mtm: MainThreadMarker, at: CGPoint) -> Self {
        let view = NSView::initWithFrame(NSView::alloc(mtm), rect(0., 0., 152., 154.));
        let root = CALayer::layer();
        view.setLayer(Some(&root));
        view.setWantsLayer(true);
        root.setBackgroundColor(Some(&NSColor::blackColor().CGColor()));
        root.setCornerRadius(6.);
        let zoom = CALayer::layer();
        zoom.setFrame(rect(1., 43., 150., 110.));
        zoom.setMagnificationFilter(unsafe { kCAFilterNearest });
        root.addSublayer(&zoom);
        for (d, color) in [(1., NSColor::blackColor()), (0., NSColor::whiteColor())] {
            let ring = CALayer::layer();
            ring.setFrame(rect(71. - d, 93. - d, 10. + 2. * d, 10. + 2. * d));
            ring.setBorderWidth(1.);
            ring.setBorderColor(Some(&color.CGColor()));
            root.addSublayer(&ring);
        }
        let label = NSTextField::wrappingLabelWithString(ns_string!(""), mtm);
        label.setFont(Some(&NSFont::monospacedSystemFontOfSize_weight(12., 0.)));
        label.setTextColor(Some(&NSColor::whiteColor()));
        label.setMaximumNumberOfLines(2);
        add(&view, &label, rect(8., 3., 140., 36.));
        Self { view, zoom, label, show: false, hex: true, at, value: None }
    }

    pub fn hide(&self) {
        self.view.removeFromSuperview();
    }

    pub fn update(&mut self, cover: &Cover, frozen: &Frozen, visible: bool) -> Result<(), String> {
        self.value = None;
        if !visible {
            self.view.removeFromSuperview();
            return Ok(());
        }
        let (display, picture) = frozen.0.iter().find(|(d, _)| d.frame == cover.screen).ok_or("Missing screen image")?;
        let (x, y) = (self.at.x.floor() as i32, self.at.y.floor() as i32);
        let (px, py) =
            (((self.at.x - display.frame.x as f64) * display.scale).floor() as i32, ((self.at.y - display.frame.y as f64) * display.scale).floor() as i32);
        let (tile, rgb) = sample(picture, (px, py))?;
        let value = mousetroke_core::snip::color_text(rgb, self.hex);
        self.label.setStringValue(&NSString::from_str(&format!("({px}, {py})\n{value}")));
        self.value = Some(value);
        contents(&self.zoom, Some(&tile.0));
        let left = if x + 172 > cover.screen.right() { x - 172 } else { x + 20 };
        let top = if y + 174 > cover.screen.bottom() { y - 174 } else { y + 20 };
        self.view.setFrame(cover.local(Rect::new(left, top, 152, 154)));
        if self.view.window().as_deref() != Some(&*cover.window) {
            cover.window.contentView().unwrap().addSubview(&self.view);
        }
        Ok(())
    }
}

/// 只转换光标附近的 15 × 11 像素。颜色统一用 sRGB，屏幕边缘以外留空。
pub(super) fn sample(picture: &Picture, (x, y): Point) -> Result<(Picture, u32), String> {
    let mut pixels = [0u32; COLS * ROWS];
    let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB })).ok_or("Create sRGB")?;
    let info = CGImageAlphaInfo::PremultipliedFirst.0 | CGImageByteOrderInfo::Order32Little.0;
    // 安全：缓冲区每个像素 4 字节，直到上下文释放为止有效。
    let context = unsafe { CGBitmapContextCreate(pixels.as_mut_ptr().cast(), COLS, ROWS, 8, COLS * 4, Some(&space), info) }.ok_or("Create color sample")?;
    let w = CGImage::width(Some(&picture.0)) as f64;
    let h = CGImage::height(Some(&picture.0)) as f64;
    let frame = rect((7 - x) as f64, (6 + y) as f64 - h, w, h);
    CGContext::draw_image(Some(&context), frame, Some(&picture.0));
    drop(context);
    let tile = crate::labs::image(&pixels, COLS, ROWS).ok_or("Create magnifier")?;
    Ok((Picture(tile), pixels[pixels.len() / 2]))
}
