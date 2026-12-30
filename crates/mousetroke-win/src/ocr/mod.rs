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
/// 长边最多这么多像素。
const LLM_MAX_SIDE: u32 = 2560;
const LLM_JPEG_QUALITY: f32 = 0.85;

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
        let result = crate::llm::load().settings().and_then(|s| crate::llm::recognize(&s, &llm_image(bgra, w, h).map_err(|_| Error::BadReply)?, cancel));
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

/// 发给大模型的图，PNG 或 JPEG，选小的。太大的先等比缩小；有的服务不收太小的图，短边不足 64 像素时放大，
/// 但长边不超过上限，还不够就补上边缘的颜色。
pub(crate) fn llm_image(bgra: &[u8], w: u32, h: u32) -> Result<Vec<u8>, String> {
    let scale = (LLM_MIN_SIDE as f32 / w.min(h).max(1) as f32).max(1.0).min(LLM_MAX_SIDE as f32 / w.max(h).max(1) as f32);
    let short = |side: u32| ((LLM_MIN_SIDE as f32 / scale).ceil() as usize).saturating_sub(side as usize).div_ceil(2);
    let gap = (short(w), short(h));
    let padded = (gap != (0, 0)).then(|| margin(&bgra.chunks_exact(4).map(|p| u32::from_le_bytes([p[0], p[1], p[2], p[3]])).collect::<Vec<_>>(), w as usize, gap));
    let (bgra, w, h) = padded.as_ref().map_or((bgra, w, h), |(bgra, w, h)| (bgra.as_slice(), *w, *h));
    let size = ((w as f32 * scale).round() as u32, (h as f32 * scale).round() as u32);
    // 界面和文档通常 PNG 更小，照片 JPEG 更小
    let png = encode(bgra, (w, h), size, None).map_err(|e| e.message())?;
    let jpeg = encode(bgra, (w, h), size, Some(LLM_JPEG_QUALITY)).map_err(|e| e.message())?;
    Ok(if jpeg.len() < png.len() { jpeg } else { png })
}

/// 左右、上下各加 `gap` 像素留白，颜色取图边上最多的那种；返回 BGRA 和宽高。
pub(crate) fn margin(pixels: &[u32], w: usize, gap: (usize, usize)) -> (Vec<u8>, u32, u32) {
    let h = pixels.len() / w;
    let border = pixels[..w].iter().chain(&pixels[w * (h - 1)..]).chain(pixels.iter().step_by(w));
    let mut count = std::collections::HashMap::new();
    border.for_each(|p| *count.entry(*p).or_insert(0) += 1);
    let fill = count.into_iter().max_by_key(|(_, n)| *n).map_or(0xFFFF_FFFF, |(p, _)| p);
    let (pw, ph) = (w + 2 * gap.0, h + 2 * gap.1);
    let mut out = vec![fill; pw * ph];
    for (row, line) in pixels.chunks_exact(w).enumerate() {
        let at = (row + gap.1) * pw + gap.0;
        out[at..at + w].copy_from_slice(line);
    }
    (out.iter().flat_map(|p| p.to_le_bytes()).collect(), pw as u32, ph as u32)
}

/// 用系统的编码器缩放到 `size` 并编成 JPEG（`quality` 是质量），没给质量就编成 PNG。
fn encode(bgra: &[u8], (w, h): (u32, u32), size: (u32, u32), quality: Option<f32>) -> windows::core::Result<Vec<u8>> {
    use windows::Foundation::PropertyValue;
    use windows::Graphics::Imaging::*;
    use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};
    let stream = InMemoryRandomAccessStream::new()?;
    let encoder = if let Some(quality) = quality {
        let options = BitmapPropertySet::new()?;
        options.Insert(&"ImageQuality".into(), &BitmapTypedValue::Create(&PropertyValue::CreateSingle(quality)?, windows::Foundation::PropertyType::Single)?)?;
        // 3 是 4:4:4：不压缩颜色的分辨率，彩色小字才不糊
        options.Insert(&"JpegYCrCbSubsampling".into(), &BitmapTypedValue::Create(&PropertyValue::CreateUInt8(3)?, windows::Foundation::PropertyType::UInt8)?)?;
        BitmapEncoder::CreateWithEncodingOptionsAsync(BitmapEncoder::JpegEncoderId()?, &stream, &options)?.join()?
    } else {
        BitmapEncoder::CreateAsync(BitmapEncoder::PngEncoderId()?, &stream)?.join()?
    };
    let transform = encoder.BitmapTransform()?;
    transform.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
    transform.SetScaledWidth(size.0)?;
    transform.SetScaledHeight(size.1)?;
    encoder.SetPixelData(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Ignore, w, h, 96.0, 96.0, bgra)?;
    encoder.FlushAsync()?.join()?;
    let mut out = vec![0; stream.Size()? as usize];
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    reader.LoadAsync(out.len() as u32)?.join()?;
    reader.ReadBytes(&mut out)?;
    Ok(out)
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
    fn long_strips_stay_within_the_limit_and_get_edge_color_instead() {
        for ((w, h), size) in [((3000u32, 50u32), (2560, 64)), ((3840, 32), (2560, 64)), ((1800, 30), (2560, 64)), ((20, 5120), (64, 2560)), ((200, 40), (320, 64)), ((800, 600), (800, 600)), ((5120, 2880), (2560, 1440))] {
            let bgra = [30, 30, 200, 255].repeat((w * h) as usize);
            let png = llm_image(&bgra, w, h).unwrap();
            assert!(png.starts_with(b"\x89PNG"), "纯色图 PNG 更小");
            let pm = sk::Pixmap::decode_png(&png).unwrap();
            // 两边补得一样宽，短边可能多出 1 像素
            assert!((0..2).contains(&(pm.width() - size.0)) && (0..2).contains(&(pm.height() - size.1)), "{w}×{h}：{}×{}", pm.width(), pm.height());
            let corner = pm.pixels()[0];
            assert_eq!((corner.red(), corner.green(), corner.blue()), (200, 30, 30), "补的是边缘的颜色");
        }
    }

    /// 量 `MOUSETROKE_IMAGES` 里各张 PNG 压缩前后的大小和耗时，压缩后的图写在旁边。
    #[test]
    #[ignore = "要指定图片目录"]
    fn live_compress() {
        let dir = std::path::PathBuf::from(std::env::var("MOUSETROKE_IMAGES").unwrap());
        for path in std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "png")) {
            let pm = sk::Pixmap::load_png(&path).unwrap();
            let (w, h) = (pm.width(), pm.height());
            let mut bgra = pm.take();
            bgra.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
            let timed = |f: &dyn Fn() -> Vec<u8>| {
                let started = std::time::Instant::now();
                (f(), started.elapsed().as_millis())
            };
            let (before, before_ms) = timed(&|| png(&bgra, w, h).unwrap());
            let (after, after_ms) = timed(&|| llm_image(&bgra, w, h).unwrap());
            let name = path.file_stem().unwrap().to_string_lossy();
            println!("{name} {w}x{h}: PNG {} KB {before_ms} ms -> {} {} KB {after_ms} ms", before.len() / 1024, if after.starts_with(&[0xFF, 0xD8]) { "JPEG" } else { "PNG" }, after.len() / 1024);
            let out = dir.join("out");
            std::fs::create_dir_all(&out).unwrap();
            for quality in [0.8, 0.85, 0.9, 0.95] {
                for side in [2048, 2576] {
                    let k = (side as f32 / w.max(h) as f32).min(1.0);
                    let size = ((w as f32 * k) as u32, (h as f32 * k) as u32);
                    let (data, ms) = timed(&|| encode(&bgra, (w, h), size, Some(quality)).unwrap());
                    println!("    {side} q{quality}: {} KB {ms} ms", data.len() / 1024);
                    std::fs::write(out.join(format!("{name}-{side}-{quality}.jpg")), data).unwrap();
                }
            }
        }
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
