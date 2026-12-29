//! 圈出文字：松手后读出圈里的文字，在旁边的面板里显示，由用户决定复制、翻译还是搜索。
//!
//! 记事本、Notepad++ 直接读（[`native`]），其他程序只抓圈内一块来识别（[`crate::ocr`]）。
//! 读取、识别和面板都在自己的线程里，不占用引擎线程。文字和截图不写进日志。

mod native;
mod panel;

use mousetroke_core::i18n::{keys, t, Lang};
use mousetroke_core::ocr::OcrEngine;
use mousetroke_core::snip::Rect;
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN};

/// 圈的最小边长（物理像素），更小的不像是在圈文字。
const MIN_SIZE: i32 = 10;
/// 识别前四周加的留白：文字贴着图边时，两种引擎都容易漏字。
const MARGIN: usize = 12;

#[derive(Clone)]
pub(crate) struct Options {
    pub(crate) engine: OcrEngine,
    pub(crate) translate_url: String,
    pub(crate) search_url: String,
    /// 大模型翻译成哪种语言。
    pub(crate) language: Lang,
}

/// 圈内的一块截图（BGRA）。
struct Image {
    bgra: Vec<u8>,
    w: u32,
    h: u32,
}

pub(crate) fn start(options: Options, area: Option<Rect>) -> Result<(), String> {
    let screen = unsafe { Rect::new(GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN)) };
    let Some(area) = area.and_then(|a| a.intersect(&screen)).filter(|a| a.w >= MIN_SIZE && a.h >= MIN_SIZE) else {
        mousetroke_engine::push_toast(t(keys::READ_TOO_SMALL).into(), 2400);
        return Ok(());
    };
    // 上一个面板可能正挡着要圈的地方，但圈的时候它已经失去焦点关掉了；没关掉的在这里关
    panel::close_current();
    std::thread::Builder::new()
        .name("read-text".into())
        .spawn(move || {
            if let Err(e) = run(options, area) {
                crate::log!("圈出文字失败：{e}");
                mousetroke_engine::push_toast(mousetroke_core::i18n::tf(keys::OCR_FAILED, &[("error", &e)]), 3200);
            }
        })
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn run(options: Options, area: Rect) -> Result<(), String> {
    let started = std::time::Instant::now();
    if let Some(text) = native::read(area) {
        crate::log!("圈出文字：直接读取，{} ms", started.elapsed().as_millis());
        return panel::show(options, area, panel::Input::Text(text));
    }
    let pixels = unsafe { crate::snip::capture::capture(area)? };
    crate::log!("圈出文字：抓取 {}×{}，{} ms", area.w, area.h, started.elapsed().as_millis());
    panel::show(options, area, panel::Input::Image(pad(&pixels, area.w as usize)))
}

/// 四周加留白，颜色取图边上最多的那种。
fn pad(pixels: &[u32], w: usize) -> Image {
    let h = pixels.len() / w;
    let border = pixels[..w].iter().chain(&pixels[w * (h - 1)..]).chain(pixels.iter().step_by(w));
    let mut count = std::collections::HashMap::new();
    border.for_each(|p| *count.entry(*p).or_insert(0) += 1);
    let fill = count.into_iter().max_by_key(|(_, n)| *n).map_or(0xFFFF_FFFF, |(p, _)| p);
    let (pw, ph) = (w + 2 * MARGIN, h + 2 * MARGIN);
    let mut out = vec![fill; pw * ph];
    for (row, line) in pixels.chunks_exact(w).enumerate() {
        let at = (row + MARGIN) * pw + MARGIN;
        out[at..at + w].copy_from_slice(line);
    }
    Image { bgra: out.iter().flat_map(|p| p.to_le_bytes()).collect(), w: pw as u32, h: ph as u32 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn margin_uses_the_most_common_edge_color() {
        let (bg, ink) = (0xFF20_3040, 0xFFFF_FFFF);
        let mut pixels = vec![bg; 5 * 4];
        pixels[7] = ink;
        pixels[0] = ink;
        let image = pad(&pixels, 5);
        assert_eq!((image.w, image.h), (5 + 24, 4 + 24));
        let px = |x: usize, y: usize| u32::from_le_bytes(image.bgra[(y * image.w as usize + x) * 4..][..4].try_into().unwrap());
        assert_eq!((px(0, 0), px(28, 27)), (bg, bg));
        assert_eq!((px(12, 12), px(14, 13), px(13, 13)), (ink, ink, bg));
    }
}
