//! 在冻结画面的裁剪上按顺序画标注。预览和输出使用同一张位图，手柄等界面元素不画进来。
use super::*;
use objc2_app_kit::{NSFontAttributeName, NSForegroundColorAttributeName, NSGraphicsContext, NSStringDrawingOptions, NSStringNSExtendedStringDrawing};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGBitmapContextCreateImage, CGBlendMode, CGColorSpace, CGContext as G, CGImageAlphaInfo, CGImageByteOrderInfo, CGLineCap, CGLineJoin,
};
use objc2_core_image::{CIContext, CIImage};
use objc2_foundation::{ns_string, NSDictionary, NSNumber};

pub(super) fn color(rgb: u32) -> Retained<NSColor> {
    let [r, g, b] = [16, 8, 0].map(|n| ((rgb >> n) & 255) as f64 / 255.0);
    NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, 1.0)
}

fn attributes(mark: &Mark) -> Retained<NSDictionary<NSString, AnyObject>> {
    let font = NSFont::systemFontOfSize(mark.size.font());
    let ink = color(mark.color);
    // 安全：系统属性名分别对应字体和颜色。
    unsafe { NSDictionary::from_slices(&[NSFontAttributeName, NSForegroundColorAttributeName], &[font.as_ref(), ink.as_ref()]) }
}

pub(super) fn text_rect(mark: &Mark, area: Rect) -> Rect {
    let (x, y) = mark.pts[0];
    let limit = objc2_core_foundation::CGSize::new((area.right() - x) as f64, (area.bottom() - y) as f64);
    // 安全：同绘制时的字体、颜色和换行方式。
    let size = unsafe {
        NSString::from_str(&mark.text).boundingRectWithSize_options_attributes_context(
            limit,
            NSStringDrawingOptions::UsesLineFragmentOrigin,
            Some(&attributes(mark)),
            None,
        )
    }
    .size;
    Rect::new(x, y, size.width.ceil() as i32, size.height.ceil() as i32)
}

pub(super) fn render(frozen: &Frozen, area: Rect, edit: &Edit) -> Result<Option<Image>, String> {
    if edit.marks.items.is_empty() && edit.draft.is_none() {
        return Ok(None);
    }
    let mut image = frozen.crop(area).map_err(|e| format!("{e:?}"))?;
    let scale = image.w as f64 / area.w as f64;
    let space = CGColorSpace::new_device_rgb().ok_or("Create color space")?;
    let info = CGImageAlphaInfo::PremultipliedFirst.0 | CGImageByteOrderInfo::Order32Little.0;
    // 安全：图像是连续的 w × h 个 BGRA 像素，绘制期间由上下文独占。
    let context =
        unsafe { CGBitmapContextCreate(image.px.as_mut_ptr().cast(), image.w, image.h, 8, image.w * 4, Some(&space), info) }.ok_or("Create bitmap")?;
    let c = Some(&*context);
    G::scale_ctm(c, scale, scale);
    let marks = edit.marks.items.iter().enumerate().filter_map(|(i, m)| (Some(i) != edit.editing).then_some(m));
    for m in marks.chain(edit.draft.iter().filter(|m| m.tool != Tool::Text || edit.drag.is_some())) {
        G::save_g_state(c);
        paint(&context, m, area, scale)?;
        G::restore_g_state(c);
    }
    drop(context);
    Ok(Some(image))
}

fn paint(context: &G, m: &Mark, area: Rect, scale: f64) -> Result<(), String> {
    let c = Some(context);
    let point = |&(x, y): &(i32, i32)| ((x - area.x) as f64 + 0.5, (area.bottom() - y) as f64 - 0.5);
    let (x, y) = point(&m.pts[0]);
    let (u, v) = point(m.pts.last().unwrap());
    let width = m.size.width(m.tool);
    let ink = color(m.color).CGColor();
    G::set_stroke_color_with_color(c, Some(&ink));
    G::set_fill_color_with_color(c, Some(&ink));
    G::set_line_width(c, width);
    G::set_line_cap(c, CGLineCap::Round);
    let bounds = rect(x.min(u), y.min(v), (x - u).abs().max(1.0), (y - v).abs().max(1.0));
    match m.tool {
        Tool::Rect => G::stroke_rect(c, bounds),
        Tool::Ellipse => G::stroke_ellipse_in_rect(c, bounds),
        Tool::Arrow => {
            let len = (u - x).hypot(v - y);
            if len < 1.0 {
                return Ok(());
            }
            let (dx, dy) = ((u - x) / len, (v - y) / len);
            let head = (width * 4.0 + 8.0).min(len * 0.6);
            let (cx, cy, half) = (u - dx * head, v - dy * head, head * 0.45);
            G::move_to_point(c, x, y);
            G::add_line_to_point(c, cx + dx, cy + dy);
            G::stroke_path(c);
            G::move_to_point(c, u, v);
            G::add_line_to_point(c, cx - dy * half, cy + dx * half);
            G::add_line_to_point(c, cx + dy * half, cy - dx * half);
            G::fill_path(c);
        }
        Tool::Pen | Tool::Marker | Tool::Mosaic => {
            G::set_line_join(c, CGLineJoin::Round);
            if m.tool == Tool::Marker {
                G::set_blend_mode(c, CGBlendMode::Multiply);
                G::set_line_cap(c, CGLineCap::Square);
            }
            G::move_to_point(c, x, y);
            for p in &m.pts[1..] {
                let (a, b) = point(p);
                G::add_line_to_point(c, a, b);
            }
            if m.pts.len() == 1 {
                G::add_line_to_point(c, x + 0.01, y);
            }
            if m.tool == Tool::Mosaic {
                G::replace_path_with_stroked_path(c);
                G::clip(c);
            } else {
                G::stroke_path(c);
            }
        }
        Tool::Blur => G::clip_to_rect(c, bounds),
        Tool::Text => {
            let (x, y) = m.pts[0];
            let frame = rect((x - area.x) as f64, 0., (area.right() - x) as f64, (area.bottom() - y) as f64);
            NSGraphicsContext::saveGraphicsState_class();
            NSGraphicsContext::setCurrentContext(Some(&NSGraphicsContext::graphicsContextWithCGContext_flipped(context, false)));
            // 安全：属性字典中的字体和颜色类型与键名一致。
            unsafe {
                NSString::from_str(&m.text).drawWithRect_options_attributes_context(
                    frame,
                    NSStringDrawingOptions::UsesLineFragmentOrigin,
                    Some(&attributes(m)),
                    None,
                )
            };
            NSGraphicsContext::restoreGraphicsState_class();
        }
    }
    if matches!(m.tool, Tool::Mosaic | Tool::Blur) {
        // 对已有画面滤镜处理，只回填矩形或笔迹覆盖的部分。
        let source = CGBitmapContextCreateImage(c).ok_or("Snapshot annotation")?;
        G::scale_ctm(c, 1.0 / scale, 1.0 / scale);
        let region = G::clip_bounding_box(c);
        if region.size.width <= 0.0 || region.size.height <= 0.0 {
            return Ok(());
        }
        // 安全：CGImage 在本次渲染内有效，CIPixellate 的 inputScale 接受 NSNumber。
        let result = unsafe {
            let input = CIImage::imageWithCGImage(&source).imageByClampingToExtent();
            let effect = if m.tool == Tool::Blur {
                input.imageByApplyingGaussianBlurWithSigma(width * scale)
            } else {
                let params = NSDictionary::from_slices(&[ns_string!("inputScale")], &[NSNumber::new_f64(9.0 * scale).as_ref()]);
                input.imageByApplyingFilter_withInputParameters(ns_string!("CIPixellate"), &params)
            };
            CIContext::context().createCGImage_fromRect(&effect, region)
        }
        .ok_or("Render screen filter")?;
        G::draw_image(c, region, Some(&result));
    }
    Ok(())
}
