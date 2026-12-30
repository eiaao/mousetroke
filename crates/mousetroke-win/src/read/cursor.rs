//! 截图上的放大镜光标：带加号的放大，带减号的缩小。系统没有现成的，按缩放比例现画。

use resvg::tiny_skia as sk;
use windows::core::Result;
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows::Win32::UI::HiDpi::GetSystemMetricsForDpi;
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, DestroyCursor, GetCursor, LoadCursorW, SetCursor, HCURSOR, ICONINFO, IDC_ARROW, SM_CXCURSOR};

/// 镜片的中心，也是热点；按 32 像素的光标算。
const CENTER: f32 = 12.0;

/// 放大、缩小两个光标，用完自己收回。
pub(super) struct Lens([HCURSOR; 2]);

impl Lens {
    pub(super) unsafe fn new(scale: f64) -> Result<Self> {
        let size = GetSystemMetricsForDpi(SM_CXCURSOR, (96.0 * scale).round() as u32).max(16) as u32;
        // 先放进去，第二个失败时第一个也会收回
        let mut lens = Self([create(size, true)?, HCURSOR::default()]);
        lens.0[1] = create(size, false)?;
        Ok(lens)
    }

    pub(super) fn get(&self, zoomed: bool) -> HCURSOR {
        self.0[zoomed as usize]
    }
}

impl Drop for Lens {
    fn drop(&mut self) {
        unsafe {
            // 正在用的不能销毁
            if self.0.contains(&GetCursor()) {
                SetCursor(LoadCursorW(None, IDC_ARROW).ok());
            }
            for cursor in self.0.into_iter().filter(|c| !c.is_invalid()) {
                let _ = DestroyCursor(cursor);
            }
        }
    }
}

unsafe fn create(size: u32, plus: bool) -> Result<HCURSOR> {
    let bgra: Vec<u8> = draw(size, plus).map(|pm| pm.pixels().iter().map(|p| p.demultiply()).flat_map(|p| [p.blue(), p.green(), p.red(), p.alpha()]).collect()).unwrap_or_else(|| vec![0; (size * size * 4) as usize]);
    // 有透明度时遮罩不起作用，但必须有；每行按 16 位对齐
    let mask = vec![0u8; (size.div_ceil(16) * 2 * size) as usize];
    let (color, mask) = (CreateBitmap(size as i32, size as i32, 1, 32, Some(bgra.as_ptr().cast())), CreateBitmap(size as i32, size as i32, 1, 1, Some(mask.as_ptr().cast())));
    let hot = (CENTER * size as f32 / 32.0) as u32;
    let icon = CreateIconIndirect(&ICONINFO { fIcon: false.into(), xHotspot: hot, yHotspot: hot, hbmMask: mask, hbmColor: color });
    let _ = DeleteObject(color.into());
    let _ = DeleteObject(mask.into());
    icon.map(|i| HCURSOR(i.0))
}

/// 白色镜片、黑线，外面一圈白边：深浅背景上都看得清。
fn draw(size: u32, plus: bool) -> Option<sk::Pixmap> {
    let mut pm = sk::Pixmap::new(size, size)?;
    let scale = sk::Transform::from_scale(size as f32 / 32.0, size as f32 / 32.0);
    let circle = sk::PathBuilder::from_circle(CENTER, CENTER, 8.5)?;
    let line = |from: (f32, f32), to: (f32, f32)| {
        let mut p = sk::PathBuilder::new();
        p.move_to(from.0, from.1);
        p.line_to(to.0, to.1);
        p.finish()
    };
    let handle = line((18.5, 18.5), (26.5, 26.5))?;
    let mut sign = vec![line((CENTER - 4.0, CENTER), (CENTER + 4.0, CENTER))?];
    if plus {
        sign.push(line((CENTER, CENTER - 4.0), (CENTER, CENTER + 4.0))?);
    }
    let mut stroke = |path: &sk::Path, width: f32, color: sk::Color| {
        let mut paint = sk::Paint { anti_alias: true, ..Default::default() };
        paint.set_color(color);
        pm.stroke_path(path, &paint, &sk::Stroke { width, line_cap: sk::LineCap::Round, ..Default::default() }, scale, None);
    };
    // 中心的一点画得够粗就是实心的镜片
    stroke(&line((CENTER, CENTER), (CENTER + 0.01, CENTER))?, 22.0, sk::Color::WHITE);
    stroke(&handle, 7.0, sk::Color::WHITE);
    stroke(&circle, 2.0, sk::Color::BLACK);
    stroke(&handle, 4.0, sk::Color::BLACK);
    for path in &sign {
        stroke(path, 2.0, sk::Color::BLACK);
    }
    Some(pm)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{GetIconInfo, HICON};

    #[test]
    fn hot_spot_is_the_center_of_the_lens() {
        for scale in [1.0, 1.5, 2.0] {
            let lens = unsafe { Lens::new(scale) }.unwrap();
            for zoomed in [false, true] {
                let mut info = ICONINFO::default();
                unsafe {
                    GetIconInfo(HICON(lens.get(zoomed).0), &mut info).unwrap();
                    let _ = DeleteObject(info.hbmColor.into());
                    let _ = DeleteObject(info.hbmMask.into());
                    let size = GetSystemMetricsForDpi(SM_CXCURSOR, (96.0 * scale) as u32) as u32;
                    assert_eq!((info.xHotspot, info.yHotspot, info.fIcon.as_bool()), (size * 3 / 8, size * 3 / 8, false));
                    // 加号的竖线只在放大的光标上有
                    let pm = draw(size, !zoomed).unwrap();
                    assert_eq!(pm.pixel(size * 3 / 8, size * 9 / 32).unwrap().red() < 128, !zoomed);
                }
            }
        }
    }
}
