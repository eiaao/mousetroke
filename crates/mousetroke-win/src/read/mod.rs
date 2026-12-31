//! 识别文字：在选区旁边的面板里显示识别出的文字，由用户决定复制、翻译还是搜索；或者直接复制。
//!
//! 交给大模型的截图也用这个面板显示回答，回答是表格时画成表格（[`table`]），
//! 是 Markdown 时按格式显示（[`markdown`]、[`rich`]）。
//!
//! 按手势范围识别时，记事本、Notepad++ 直接读（[`native`]），其他程序只抓圈内一块来识别
//! （[`crate::ocr`]）；自己框选的由截图界面（[`crate::snip`]）交来图像。
//! 读取、识别和面板都在自己的线程里，不占用引擎线程。文字和截图不写进日志。

mod cursor;
mod markdown;
mod native;
mod panel;
mod rich;
mod table;

pub(crate) use mousetroke_core::llm::markdown::as_tabs;

use mousetroke_core::i18n::keys;
use mousetroke_core::ocr::OcrEngine;
use mousetroke_core::presets::native::{Ask, ReadPanel};
use mousetroke_core::snip::Rect;
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN};

/// 手势范围的最小边长（物理像素），更小的不像是在圈文字，改为自己框选。
const MIN_SIZE: i32 = 10;
/// 识别前四周加的留白：文字贴着图边时，两种引擎都容易漏字。
const MARGIN: usize = 12;

/// 面板要做的事。
#[derive(Clone)]
pub(crate) enum Job {
    /// 识别文字，再复制、翻译或搜索。
    Read { engine: OcrEngine, links: ReadPanel },
    /// 按要求交给大模型。
    Ask(Ask),
}

/// 要处理的一块截图（BGRA）。
struct Image {
    bgra: Vec<u8>,
    w: u32,
    h: u32,
}

/// 手势范围在屏幕内的部分；太小的不能用。
pub(crate) fn usable(area: Rect) -> Option<Rect> {
    let screen = unsafe { Rect::new(GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN)) };
    area.intersect(&screen).filter(|a| a.w >= MIN_SIZE && a.h >= MIN_SIZE)
}

/// 识别手势圈出的文字，显示在面板里。
pub(crate) fn start(engine: OcrEngine, links: ReadPanel, area: Rect) -> Result<(), String> {
    spawn(move || run(Job::Read { engine, links }, area))
}

/// 处理截图界面里选好的图像（BGRA），结果显示在面板里。
pub(crate) fn show_image(job: Job, area: Rect, bgra: &[u8]) -> Result<(), String> {
    let image = match job {
        Job::Read { .. } => pad(&bgra.chunks_exact(4).map(|p| u32::from_le_bytes([p[0], p[1], p[2], p[3]])).collect::<Vec<_>>(), area.w as usize),
        Job::Ask(_) => Image { bgra: bgra.to_vec(), w: area.w as u32, h: area.h as u32 },
    };
    spawn(move || panel::show(job, area, panel::Input::Image(image)))
}

/// 关掉上一个面板。截图之前调用，见 [`panel::close_current`]。
pub(crate) fn close_panel() {
    panel::close_current();
}

fn spawn(job: impl FnOnce() -> Result<(), String> + Send + 'static) -> Result<(), String> {
    std::thread::Builder::new()
        .name("read-text".into())
        .spawn(move || {
            // 上一个面板可能还开着：先关掉，不能识别到它上面的字
            panel::close_current();
            if let Err(e) = job() {
                crate::log!("识别文字失败：{e}");
                mousetroke_engine::push_toast(mousetroke_core::i18n::tf(keys::OCR_FAILED, &[("error", &e)]), 3200);
            }
        })
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn run(job: Job, area: Rect) -> Result<(), String> {
    let started = std::time::Instant::now();
    if let Some(text) = native::read(area) {
        crate::log!("识别文字：直接读取，{} ms", started.elapsed().as_millis());
        return panel::show(job, area, panel::Input::Text(text));
    }
    let pixels = unsafe { crate::snip::capture::capture(area)? };
    crate::log!("识别文字：抓取 {}×{}，{} ms", area.w, area.h, started.elapsed().as_millis());
    let image = pad(&pixels, area.w as usize);
    // 面板开着的时候用不着原图了
    drop(pixels);
    panel::show(job, area, panel::Input::Image(image))
}

/// 四周加留白。
fn pad(pixels: &[u32], w: usize) -> Image {
    let (bgra, w, h) = crate::ocr::margin(pixels, w, (MARGIN, MARGIN));
    Image { bgra, w, h }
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
