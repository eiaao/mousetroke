//! 文字工具的排版与输入法：GDI 量字、画字遮罩，输入法窗口跟着光标。输入与编辑在 `edit`。

use super::*;

pub(super) fn ime_enable(hwnd: HWND, on: bool) {
    use windows::Win32::UI::Input::Ime::{ImmAssociateContextEx, IACE_DEFAULT};
    unsafe {
        let _ = ImmAssociateContextEx(hwnd, Default::default(), if on { IACE_DEFAULT } else { 0 });
    }
}

/// 组字窗口放在光标处（窗口客户区坐标），候选窗口放在光标下方。
pub(super) fn ime_place(hwnd: HWND, (x, y): (i32, i32), line_h: i32) {
    use windows::Win32::UI::Input::Ime::{ImmGetContext, ImmReleaseContext, ImmSetCandidateWindow, ImmSetCompositionWindow, CANDIDATEFORM, CFS_CANDIDATEPOS, CFS_POINT, COMPOSITIONFORM};
    unsafe {
        let himc = ImmGetContext(hwnd);
        if himc.is_invalid() {
            return;
        }
        let comp = COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: POINT { x, y }, ..Default::default() };
        let _ = ImmSetCompositionWindow(himc, &comp);
        let cand = CANDIDATEFORM { dwIndex: 0, dwStyle: CFS_CANDIDATEPOS, ptCurrentPos: POINT { x, y: y + line_h }, ..Default::default() };
        let _ = ImmSetCandidateWindow(himc, &cand);
        let _ = ImmReleaseContext(hwnd, himc);
    }
}

/// 排好的文字：灰度遮罩（0 透明到 255 实心）、大小、行高（物理像素），以及每行各个字之间的位置。
pub(super) struct TextLayout {
    pub(super) mask: Vec<u8>,
    pub(super) w: i32,
    pub(super) h: i32,
    pub(super) line_h: i32,
    /// 每行的字间位置：（在全文里的字节位置，横坐标），含行首和行尾。
    stops: Vec<Vec<(usize, i32)>>,
}

impl TextLayout {
    /// 光标（字节位置）在框里的坐标：左上角是光标顶端。
    pub(super) fn caret_xy(&self, caret: usize) -> (i32, i32) {
        for (i, line) in self.stops.iter().enumerate() {
            if let Some(&(_, x)) = line.iter().find(|(pos, _)| *pos == caret) {
                return (x, i as i32 * self.line_h);
            }
        }
        let last = self.stops.len().saturating_sub(1);
        (self.stops.last().and_then(|l| l.last()).map_or(0, |s| s.1), last as i32 * self.line_h)
    }

    /// 框里一点最近的字间位置（字节位置）。
    pub(super) fn hit(&self, (x, y): (i32, i32)) -> usize {
        let line = (y.max(0) / self.line_h).min(self.stops.len() as i32 - 1).max(0) as usize;
        nearest(&self.stops[line], x)
    }

    /// 上下移一行，横向尽量对齐；到头了不动。
    pub(super) fn vertical(&self, caret: usize, dir: i32) -> usize {
        let (x, y) = self.caret_xy(caret);
        let line = y / self.line_h + dir;
        if line < 0 || line >= self.stops.len() as i32 {
            return caret;
        }
        nearest(&self.stops[line as usize], x)
    }
}

fn nearest(stops: &[(usize, i32)], x: i32) -> usize {
    stops.iter().min_by_key(|(_, sx)| (sx - x).abs()).map_or(0, |s| s.0)
}

/// 文字字号（物理像素）。
pub(super) fn text_px(size: Size, scale: f64) -> i32 {
    (size.font() * scale).round().max(8.0) as i32
}

thread_local! {
    /// 最近排过的文字。输入、移动鼠标、撤销时同样的文字会反复用到；截图线程结束就释放。
    static LAYOUTS: std::cell::RefCell<Vec<(String, i32, std::rc::Rc<TextLayout>)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// 排版文字（带缓存）。
pub(super) fn text_layout(text: &str, px: i32) -> Option<std::rc::Rc<TextLayout>> {
    const KEEP: usize = 32;
    LAYOUTS.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(i) = cache.iter().position(|(t, p, _)| *p == px && t == text) {
            let hit = cache.remove(i);
            let layout = hit.2.clone();
            cache.push(hit);
            return Some(layout);
        }
        let layout = std::rc::Rc::new(render_text(text, px)?);
        if cache.len() >= KEEP {
            cache.remove(0);
        }
        cache.push((text.to_string(), px, layout.clone()));
        Some(layout)
    })
}

/// 用 GDI 排版并画出文字遮罩：白字画在黑底上，取亮度当不透明度。用灰度抗锯齿，
/// 不用 ClearType（彩色边缘叠到截图上会发花）。字体跟界面语言走。
fn render_text(text: &str, px: i32) -> Option<TextLayout> {
    use crate::labs::window::Dib;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{COLORREF, SIZE};
    use windows::Win32::Graphics::Gdi::*;
    let face: Vec<u16> = mousetroke_core::i18n::ui_font(mousetroke_core::i18n::lang()).encode_utf16().chain([0]).collect();
    // 每行：起始字节位置、内容
    let mut lines = Vec::new();
    let mut start = 0;
    for l in text.split('\n') {
        lines.push((start, l));
        start += l.len() + 1;
    }
    unsafe {
        let font = CreateFontW(-px, 0, 0, 0, 500, 0, 0, 0, FONT_CHARSET(1), FONT_OUTPUT_PRECISION(0), FONT_CLIP_PRECISION(0), ANTIALIASED_QUALITY, 0, PCWSTR(face.as_ptr()));
        if font.is_invalid() {
            return None;
        }
        let draw = || -> Option<TextLayout> {
            // 斜体、悬挑字形会伸出一点，留边
            let pad = (px / 6).max(2);
            let probe = Dib::new(1, 1)?;
            let old = SelectObject(probe.dc, font.into());
            let mut tm = TEXTMETRICW::default();
            let _ = GetTextMetricsW(probe.dc, &mut tm);
            let line_h = tm.tmHeight.max(1);
            // 一次量出一行里每个 UTF-16 单元结束处的横坐标，再换算到各字的边界
            let stops: Vec<Vec<(usize, i32)>> = lines
                .iter()
                .map(|(start, l)| {
                    let wide: Vec<u16> = l.encode_utf16().collect();
                    let mut ends = vec![0i32; wide.len()];
                    let mut size = SIZE::default();
                    if !wide.is_empty() {
                        let _ = GetTextExtentExPointW(probe.dc, PCWSTR(wide.as_ptr()), wide.len() as i32, 0, None, Some(ends.as_mut_ptr()), &mut size);
                    }
                    let mut unit = 0;
                    let mut out = Vec::with_capacity(l.len() + 1);
                    for (i, c) in l.char_indices() {
                        out.push((start + i, pad + if unit == 0 { 0 } else { ends[unit - 1] }));
                        unit += c.len_utf16();
                    }
                    out.push((start + l.len(), pad + if unit == 0 { 0 } else { ends[unit - 1] }));
                    out
                })
                .collect();
            SelectObject(probe.dc, old);
            let w = stops.iter().filter_map(|l| l.last().map(|s| s.1)).max().unwrap_or(pad) + pad;
            let h = line_h * lines.len() as i32;
            let mut dib = Dib::new(w as u32, h as u32)?;
            let old = SelectObject(dib.dc, font.into());
            SetBkMode(dib.dc, TRANSPARENT);
            SetTextColor(dib.dc, COLORREF(0xFFFFFF));
            for (i, (_, l)) in lines.iter().enumerate() {
                let wide: Vec<u16> = l.encode_utf16().collect();
                let _ = TextOutW(dib.dc, pad, i as i32 * line_h, &wide);
            }
            let _ = GdiFlush();
            SelectObject(dib.dc, old);
            let mask = dib.px().iter().map(|p| ((p >> 8) & 0xFF) as u8).collect();
            Some(TextLayout { mask, w, h, line_h, stops })
        };
        let layout = draw();
        let _ = DeleteObject(font.into());
        layout
    }
}

pub(super) fn draw_text(pm: &mut sk::Pixmap, layout: &TextLayout, at: (i32, i32), rgb: u32) {
    // 画布是 BGRA 字节顺序：蓝在前
    let bgr = [rgb & 255, (rgb >> 8) & 255, (rgb >> 16) & 255];
    let data = layout.mask.iter().flat_map(|&a| [bgr[0], bgr[1], bgr[2], 255].map(|v| (v * a as u32 / 255) as u8)).collect();
    if let Some(src) = sk::IntSize::from_wh(layout.w as u32, layout.h as u32).and_then(|size| sk::Pixmap::from_vec(data, size)) {
        pm.draw_pixmap(at.0, at.1, src.as_ref(), &sk::PixmapPaint::default(), sk::Transform::identity(), None);
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_layout_draws_lines_and_maps_the_caret() {
        let one = text_layout("截图 ok", 20).unwrap();
        assert!(one.mask.iter().any(|&a| a > 200), "glyphs should be drawn");
        assert_eq!(one.h, one.line_h);
        let text = "截图 ok\nab";
        let two = text_layout(text, 20).unwrap();
        assert_eq!(two.h, 2 * two.line_h);
        let end = two.caret_xy(text.len());
        assert_eq!(end.1, two.line_h);
        assert!(end.0 < one.caret_xy("截图 ok".len()).0, "第二行更短");
        // 点在第一行末尾之外 → 行尾；从第二行末尾上移 → 第一行对齐处
        assert_eq!(two.hit((9999, 1)), "截图 ok".len());
        assert_eq!(two.hit((0, two.line_h + 1)), "截图 ok\n".len());
        let up = two.vertical(text.len(), -1);
        assert!(up > 0 && up < "截图 ok".len());
        assert_eq!(two.vertical(0, -1), 0, "第一行再上移不动");
        let empty = text_layout("", 20).unwrap();
        assert!(empty.w > 0 && empty.mask.iter().all(|&a| a == 0));
        assert_eq!(empty.caret_xy(0).1, 0);
    }
}
