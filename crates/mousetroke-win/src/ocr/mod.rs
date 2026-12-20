//! 文字识别：把图像交给所选的引擎，整理成文字。
//!
//! 引擎：系统自带（[`system`]）和本机微信的识别组件（[`wechat`]）。“自动”时微信可用就用微信，
//! 微信识别失败再退回系统自带的。图像和识别出的文字都不写进日志。

mod system;
mod wechat;

use mousetroke_core::i18n::{keys, t};
use mousetroke_core::ocr::{arrange, OcrEngine};
use resvg::tiny_skia as sk;

/// 引擎用不了的原因（给用户看的提示）。
#[derive(Debug, Clone, Copy, PartialEq)]
enum Unavailable {
    /// 系统没装用户语言的识别语言包。
    SystemLanguage,
    /// 没找到微信或它的识别组件。
    WeChat,
}

impl Unavailable {
    fn message(self) -> String {
        t(match self {
            Unavailable::SystemLanguage => keys::OCR_NO_SYSTEM_LANGUAGE,
            Unavailable::WeChat => keys::OCR_NO_WECHAT,
        })
        .to_string()
    }
}

/// 识别 BGRA 图像（`w`×`h`）里的文字，按行排好。没有文字时返回空串。
pub(crate) fn recognize(bgra: &[u8], w: u32, h: u32, engine: OcrEngine) -> Result<String, String> {
    let started = std::time::Instant::now();
    let (name, lines) = match engine {
        OcrEngine::System => ("system", system::recognize(bgra, w, h)?),
        OcrEngine::WeChat => ("wechat", wechat::recognize(bgra, w, h)?),
        OcrEngine::Auto if wechat::available() => match wechat::recognize(bgra, w, h) {
            Ok(lines) => ("wechat", lines),
            Err(e) => {
                crate::log!("文字识别：微信识别失败（{e}），改用系统自带的");
                ("system", system::recognize(bgra, w, h)?)
            }
        },
        OcrEngine::Auto => ("system", system::recognize(bgra, w, h)?),
    };
    crate::log!("文字识别：{name}，{w}×{h}，{} 行，{} ms", lines.len(), started.elapsed().as_millis());
    Ok(arrange(lines))
}

/// 双线性放大到两倍（BGRA 各通道一样处理）。
fn upscale2(bgra: &[u8], w: u32, h: u32) -> Vec<u8> {
    let (Some(size), Some(mut out)) = (sk::IntSize::from_wh(w, h), sk::Pixmap::new(w * 2, h * 2)) else { return bgra.to_vec() };
    let Some(src) = sk::Pixmap::from_vec(bgra.to_vec(), size) else { return bgra.to_vec() };
    let paint = sk::PixmapPaint { quality: sk::FilterQuality::Bilinear, ..Default::default() };
    out.draw_pixmap(0, 0, src.as_ref(), &paint, sk::Transform::from_scale(2.0, 2.0), None);
    out.take()
}

/// 编成 PNG（BGRA 转回 RGBA）。
fn png(bgra: &[u8], w: u32, h: u32) -> Result<Vec<u8>, String> {
    let mut rgba = bgra.to_vec();
    rgba.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
    let pm = sk::Pixmap::from_vec(rgba, sk::IntSize::from_wh(w, h).ok_or("Empty image")?).ok_or("Bad image size")?;
    pm.encode_png().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 用 GDI 写几行字，交给引擎识别。本机要有中文识别语言包、微信识别组件：
    /// `cargo test -p mousetroke-win ocr -- --ignored --nocapture`
    fn sample() -> (Vec<u8>, u32, u32) {
        use windows::core::PCWSTR;
        use windows::Win32::Graphics::Gdi::*;
        let (w, h) = (520u32, 110u32);
        let mut dib = unsafe { crate::labs::window::Dib::new(w, h) }.unwrap();
        dib.px().fill(0xFFFF_FFFF);
        unsafe {
            let face: Vec<u16> = "Microsoft YaHei UI\0".encode_utf16().collect();
            let font = CreateFontW(-18, 0, 0, 0, 400, 0, 0, 0, FONT_CHARSET(1), FONT_OUTPUT_PRECISION(0), FONT_CLIP_PRECISION(0), FONT_QUALITY(5), 0, PCWSTR(face.as_ptr()));
            let old = SelectObject(dib.dc, font.into());
            for (i, line) in ["订单 MT-2026-0918 金额 128.50 元", "Mousetroke 0.4.7 支持画圈取词"].iter().enumerate() {
                let wide: Vec<u16> = line.encode_utf16().collect();
                let _ = TextOutW(dib.dc, 12, 16 + i as i32 * 44, &wide);
            }
            SelectObject(dib.dc, old);
            let _ = DeleteObject(font.into());
            let _ = GdiFlush();
        }
        let bytes = dib.px().iter().flat_map(|p| (p | 0xFF00_0000).to_le_bytes()).collect();
        (bytes, w, h)
    }

    #[test]
    #[ignore = "需要本机的识别引擎"]
    fn live_engines() {
        println!("max {:?}", windows::Media::Ocr::OcrEngine::MaxImageDimension());
        let (img, w, h) = sample();
        for engine in [OcrEngine::System, OcrEngine::WeChat, OcrEngine::WeChat, OcrEngine::Auto] {
            let started = std::time::Instant::now();
            let text = recognize(&img, w, h, engine);
            println!("{engine:?} {} ms: {text:?}", started.elapsed().as_millis());
        }
    }
}
