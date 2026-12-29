//! 文字识别：把图像交给所选的引擎，整理成文字。
//!
//! 引擎：系统自带（[`system`]）和本机微信的识别组件（[`wechat`]）。“自动”时微信可用就用微信，
//! 微信识别失败再退回系统自带的。大模型（[`crate::llm`]）只在用户选了时使用。图像和识别出的文字都不写进日志。

mod system;
mod wechat;

use mousetroke_core::i18n::{keys, t};
use mousetroke_core::llm::Error;
use mousetroke_core::ocr::{arrange, OcrEngine};
use resvg::tiny_skia as sk;

/// 发给大模型的截图，短边至少这么多像素。
const LLM_MIN_SIDE: u32 = 64;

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
    recognize_with(bgra, w, h, engine, &Default::default()).map(|(text, _)| text)
}

/// 同 [`recognize`]，另外返回实际用的引擎。`cancel` 只对大模型有效。
pub(crate) fn recognize_with(bgra: &[u8], w: u32, h: u32, engine: OcrEngine, cancel: &crate::http::Cancel) -> Result<(String, OcrEngine), String> {
    let started = std::time::Instant::now();
    if engine == OcrEngine::Llm {
        // 有的服务不收太小的图：短边不足 64 像素时先等比放大
        let scale = (LLM_MIN_SIDE as f32 / w.min(h).max(1) as f32).max(1.0);
        let image = if scale > 1.0 { upscale(bgra, w, h, scale) } else { (bgra.to_vec(), w, h) };
        let result = crate::llm::load().settings().and_then(|s| crate::llm::recognize(&s, &png(&image.0, image.1, image.2).map_err(|_| Error::BadReply)?, cancel));
        crate::log!("文字识别：大模型，{w}×{h}，{}，{} ms", result.as_ref().map_or_else(|e| format!("{e:?}"), |_| "成功".into()), started.elapsed().as_millis());
        return result.map(|text| (text, OcrEngine::Llm)).map_err(|e| e.message());
    }
    let (used, lines) = match engine {
        OcrEngine::System => (OcrEngine::System, system::recognize(bgra, w, h)?),
        OcrEngine::WeChat => (OcrEngine::WeChat, wechat::recognize(bgra, w, h)?),
        OcrEngine::Auto if wechat::available() => match wechat::recognize(bgra, w, h) {
            Ok(lines) => (OcrEngine::WeChat, lines),
            Err(e) => {
                crate::log!("文字识别：微信识别失败（{e}），改用系统自带的");
                (OcrEngine::System, system::recognize(bgra, w, h)?)
            }
        },
        OcrEngine::Auto | OcrEngine::Llm => (OcrEngine::System, system::recognize(bgra, w, h)?),
    };
    crate::log!("文字识别：{used:?}，{w}×{h}，{} 行，{} ms", lines.len(), started.elapsed().as_millis());
    Ok((arrange(lines), used))
}

/// 双线性等比放大（BGRA 各通道一样处理），返回放大后的图和尺寸。
fn upscale(bgra: &[u8], w: u32, h: u32, scale: f32) -> (Vec<u8>, u32, u32) {
    let (w2, h2) = ((w as f32 * scale).ceil() as u32, (h as f32 * scale).ceil() as u32);
    let same = || (bgra.to_vec(), w, h);
    let (Some(size), Some(mut out)) = (sk::IntSize::from_wh(w, h), sk::Pixmap::new(w2, h2)) else { return same() };
    let Some(src) = sk::Pixmap::from_vec(bgra.to_vec(), size) else { return same() };
    // 先铺白底：放大后边上那排像素是半透明的
    out.fill(sk::Color::WHITE);
    let paint = sk::PixmapPaint { quality: sk::FilterQuality::Bilinear, ..Default::default() };
    out.draw_pixmap(0, 0, src.as_ref(), &paint, sk::Transform::from_scale(w2 as f32 / w as f32, h2 as f32 / h as f32), None);
    (out.take(), w2, h2)
}

/// 编成 PNG（BGRA 转回 RGBA）。
pub(crate) fn png(bgra: &[u8], w: u32, h: u32) -> Result<Vec<u8>, String> {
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
    fn small_images_are_enlarged_in_proportion() {
        let (w, h) = (200u32, 40u32);
        let (out, w2, h2) = upscale(&[0x20, 0x40, 0x60, 0xFF].repeat((w * h) as usize), w, h, 1.6);
        assert_eq!((w2, h2, out.len()), (320, 64, 320 * 64 * 4));
        assert_eq!(out[(32 * 320 + 160) * 4..][..4], [0x20, 0x40, 0x60, 0xFF], "颜色不变");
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
