//! 系统自带的文字识别（Windows.Media.Ocr），按用户的界面语言选识别语言。

use mousetroke_core::ocr::{join_words, Line};
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;

/// 识别 BGRA 图像（`w`×`h`）。小字识别不准，先放大到两倍（不超过引擎的尺寸上限）。
pub(super) fn recognize(bgra: &[u8], w: u32, h: u32) -> Result<Vec<Line>, String> {
    let engine = OcrEngine::TryCreateFromUserProfileLanguages().map_err(|_| super::Unavailable::SystemLanguage.message())?;
    let max = OcrEngine::MaxImageDimension().unwrap_or(0);
    let scale = if w.max(h) * 2 <= max { 2 } else { 1 };
    let pixels = if scale == 2 { super::upscale(bgra, w, h, 2.0).0 } else { bgra.to_vec() };
    let fail = |e: windows::core::Error| format!("Windows OCR: {e}");
    let writer = DataWriter::new().map_err(fail)?;
    writer.WriteBytes(&pixels).map_err(fail)?;
    let buffer = writer.DetachBuffer().map_err(fail)?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(&buffer, BitmapPixelFormat::Bgra8, (w * scale) as i32, (h * scale) as i32).map_err(fail)?;
    let result = engine.RecognizeAsync(&bitmap).map_err(fail)?.join().map_err(fail)?;
    let mut lines = Vec::new();
    for line in result.Lines().map_err(fail)? {
        let words: Vec<_> = line.Words().map_err(fail)?.into_iter().filter_map(|w| Some((w.Text().ok()?.to_string(), w.BoundingRect().ok()?))).collect();
        let Some(bounds) = words.iter().map(|(_, r)| [r.X, r.Y, r.X + r.Width, r.Y + r.Height]).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]) else { continue };
        let text = join_words(words.iter().map(|(t, _)| t.as_str()));
        lines.push(Line { text, bounds: bounds.map(|v| v / scale as f32) });
    }
    Ok(lines)
}
