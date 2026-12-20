//! 文字工具：GDI 排版画字、输入法位置、输入中的编辑。

use super::*;
use mousetroke_core::snip::{Caret, CaretMove};

impl Session {
    /// 正在输入或拖动的文字（屏幕坐标的左上角、内容、字号）。
    fn text_parts(&self) -> Option<((i32, i32), &str, Size)> {
        match &self.drawing {
            Some(Mark { shape: Shape::Text { at, text }, size, .. }) => Some((*at, text.as_str(), *size)),
            _ => None,
        }
    }

    fn layout_of(&self, text: &str, size: Size) -> Option<TextLayout> {
        text_layout(text, text_px(size, self.sel_scale()))
    }

    /// 已有文字的范围（屏幕坐标），从上往下找点中的那段。
    pub(super) fn text_hit(&self, p: (i32, i32)) -> Option<usize> {
        let scale = self.sel_scale();
        self.marks.items.iter().enumerate().rev().find_map(|(i, m)| {
            (matches!(m.shape, Shape::Text { .. }) && Some(i) != self.editing && draw::mark_bounds(m, (0, 0), scale).contains(p)).then_some(i)
        })
    }

    /// 正在输入的文字框（屏幕坐标）。
    pub(super) fn typing_rect(&self) -> Option<Rect> {
        let (at, text, size) = self.text_parts()?;
        let l = self.layout_of(text, size)?;
        Some(Rect::new(at.0, at.1, l.w, l.h).inflate(2))
    }

    /// 在 `p` 新建一段文字。
    pub(super) fn begin_text(&mut self, p: (i32, i32)) {
        if !self.ensure_canvas() {
            return;
        }
        self.drawing = Some(Mark { shape: Shape::start(Tool::Text, p), color: self.color, size: self.size });
        self.caret = Caret::default();
        self.editing = None;
        self.drawn = Rect::default();
        self.start_typing();
        self.redraw_stroke();
        self.place_ime();
    }

    /// 编辑第 `index` 段已有文字：拿出来放进输入框（原来那段先藏起来），光标放在点中的位置。
    pub(super) fn edit_text(&mut self, index: usize, p: (i32, i32)) {
        let Some(m) = self.marks.items.get(index).cloned() else { return };
        self.color = m.color;
        self.size = m.size;
        self.drawing = Some(m);
        self.editing = Some(index);
        self.start_typing();
        self.caret_to(p);
        self.rerender();
        self.place_ime();
    }

    fn start_typing(&mut self) {
        self.mode = Mode::Typing;
        self.surrogate = None;
        ime_enable(self.hwnd, true);
    }

    /// 光标放到点中的字之间。
    pub(super) fn caret_to(&mut self, p: (i32, i32)) {
        let Some((at, text, size)) = self.text_parts() else { return };
        let Some(l) = self.layout_of(text, size) else { return };
        let pos = l.hit((p.0 - at.0, p.1 - at.1));
        let text = text.to_string();
        self.caret.set(&text, pos);
    }

    /// 输入的字符（WM_CHAR，UTF-16 单元）。Esc 定下文字。
    pub(super) fn on_char(&mut self, unit: u16) {
        if self.mode != Mode::Typing {
            return;
        }
        // 表情等增补字符分两个 UTF-16 单元来
        let ch = match (self.surrogate.take(), unit) {
            (None, 0xD800..=0xDBFF) => {
                self.surrogate = Some(unit);
                return;
            }
            (Some(hi), 0xDC00..=0xDFFF) => char::decode_utf16([hi, unit]).next().and_then(Result::ok),
            (_, u) => char::from_u32(u as u32),
        };
        let Some(ch) = ch else { return };
        if ch == '\u{1b}' {
            self.commit_text();
            return;
        }
        if self.edit(|caret, text| caret.type_char(text, ch)) {
            self.redraw_stroke();
        }
        self.place_ime();
    }

    /// 输入中的按键：方向键、Home、End、Delete、Ctrl+V。其余快捷键暂停（字符走 WM_CHAR）。
    pub(super) fn on_text_key(&mut self, vk: u16, ctrl: bool) {
        let mv = match vk {
            0x25 => Some(CaretMove::Left),
            0x27 => Some(CaretMove::Right),
            0x24 => Some(CaretMove::Home),
            0x23 => Some(CaretMove::End),
            _ => None,
        };
        let changed = match vk {
            0x2E => self.edit(|caret, text| caret.delete(text)),
            0x56 if ctrl => {
                let Some(clip) = crate::input::get_clipboard_text() else { return };
                self.edit(|caret, text| caret.paste(text, &clip))
            }
            0x26 | 0x28 => {
                let Some((_, text, size)) = self.text_parts() else { return };
                let Some(l) = self.layout_of(text, size) else { return };
                let pos = l.vertical(self.caret.0, if vk == 0x26 { -1 } else { 1 });
                let text = text.to_string();
                self.caret.set(&text, pos);
                false
            }
            _ => {
                let Some(mv) = mv else { return };
                let Some((_, text, _)) = self.text_parts() else { return };
                let text = text.to_string();
                self.caret.step(&text, mv);
                false
            }
        };
        if changed {
            self.redraw_stroke();
        } else {
            self.refresh(None);
        }
        self.place_ime();
    }

    /// 改正在输入的文字；返回是否变了。
    fn edit(&mut self, f: impl FnOnce(&mut Caret, &mut String) -> bool) -> bool {
        match self.drawing.as_mut().map(|m| &mut m.shape) {
            Some(Shape::Text { text, .. }) => f(&mut self.caret, text),
            _ => false,
        }
    }

    /// 定下正在输入的文字。新文字空的不留；编辑已有文字时，改了算一次修改，清空算删掉，都能撤销。
    pub(super) fn commit_text(&mut self) {
        if !matches!(self.mode, Mode::Typing | Mode::MoveText { .. }) {
            return;
        }
        self.mode = Mode::Selected;
        self.surrogate = None;
        ime_enable(self.hwnd, false);
        let editing = self.editing.take();
        if let Some(m) = self.drawing.take() {
            match (editing, m.shape.is_visible()) {
                (Some(i), true) => self.marks.replace(i, m),
                (Some(i), false) => self.marks.remove(i),
                (None, true) => self.marks.push(m),
                (None, false) => {}
            }
        }
        self.rerender();
    }

    /// 放弃这次输入（右键）：新文字丢掉，编辑中的已有文字恢复原样。
    pub(super) fn cancel_text(&mut self) {
        self.drawing = None;
        self.editing = None;
        self.mode = Mode::Selected;
        self.surrogate = None;
        ime_enable(self.hwnd, false);
        self.rerender();
    }

    /// 输入中改了粗细或颜色：套到这段文字上。
    pub(super) fn restyle_text(&mut self) {
        if let Some(m) = self.drawing.as_mut() {
            m.color = self.color;
            m.size = self.size;
        }
        self.redraw_stroke();
        self.place_ime();
    }

    /// 按住文字开始拖：`index` 是已有文字，`None` 是正在输入的这段。
    pub(super) fn press_text(&mut self, index: Option<usize>, p: (i32, i32)) {
        let at = match index {
            Some(i) => match self.marks.items.get(i).map(|m| &m.shape) {
                Some(Shape::Text { at, .. }) => *at,
                _ => return,
            },
            None => match self.text_parts() {
                Some((at, ..)) => at,
                None => return,
            },
        };
        self.mode = Mode::MoveText { index, start: p, from: at, moved: false };
    }

    /// 拖动文字；超过一点距离才算拖，免得单击时手抖。
    pub(super) fn drag_text(&mut self, p: (i32, i32)) {
        let Mode::MoveText { index, start, from, moved } = self.mode else { return };
        if !moved {
            if (p.0 - start.0).abs().max((p.1 - start.1).abs()) < self.px_at(p.0, p.1, 3.0) {
                return;
            }
            self.mode = Mode::MoveText { index, start, from, moved: true };
            if let Some(i) = index {
                // 拿出已有文字来拖，原来那段先藏起来
                self.drawing = self.marks.items.get(i).cloned();
                self.editing = Some(i);
                self.rerender();
            }
        }
        let Some(sel) = self.sel else { return };
        let to = ((from.0 + p.0 - start.0).clamp(sel.x, sel.right() - 1), (from.1 + p.1 - start.1).clamp(sel.y, sel.bottom() - 1));
        if let Some(Mark { shape: Shape::Text { at, .. }, .. }) = self.drawing.as_mut() {
            *at = to;
        }
        self.redraw_stroke();
    }

    /// 松开：拖过就定下新位置；没拖就是单击，进入编辑并把光标放在点中的位置。
    pub(super) fn release_text(&mut self, p: (i32, i32)) {
        let Mode::MoveText { index, moved, .. } = self.mode else { return };
        match (index, moved) {
            (None, _) => {
                self.start_typing();
                if !moved {
                    self.caret_to(p);
                }
                self.refresh(None);
                self.place_ime();
            }
            (Some(_), true) => {
                // 拖动已有文字：只是挪位置，直接定下
                self.mode = Mode::Typing;
                self.commit_text();
            }
            (Some(i), false) => self.edit_text(i, p),
        }
    }

    /// 输入框和光标的浮层（屏幕坐标）。拖动时只有框。
    pub(super) fn text_box(&self) -> Option<Overlay> {
        if !matches!(self.mode, Mode::Typing | Mode::MoveText { .. }) {
            return None;
        }
        let (at, text, size) = self.text_parts()?;
        let l = self.layout_of(text, size)?;
        let (cx, cy) = l.caret_xy(self.caret.0);
        let h = if self.mode == Mode::Typing { l.line_h } else { 0 };
        Some(Overlay::TextBox(Rect::new(at.0, at.1, l.w, l.h).inflate(2), (at.0 + cx, at.1 + cy), h))
    }

    /// 让输入法的组字和候选窗口跟着光标。
    pub(super) fn place_ime(&self) {
        let Some(Overlay::TextBox(_, (x, y), h)) = self.text_box() else { return };
        ime_place(self.hwnd, (x - self.vr.x, y - self.vr.y), h.max(1));
    }
}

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

/// 用 GDI 排版并画出文字遮罩：白字画在黑底上，取亮度当不透明度。用灰度抗锯齿，
/// 不用 ClearType（彩色边缘叠到截图上会发花）。字体跟界面语言走。
pub(super) fn text_layout(text: &str, px: i32) -> Option<TextLayout> {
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
            let width = |s: &str| {
                let wide: Vec<u16> = s.encode_utf16().collect();
                let mut size = SIZE::default();
                let _ = GetTextExtentPoint32W(probe.dc, &wide, &mut size);
                size.cx
            };
            let stops: Vec<Vec<(usize, i32)>> = lines
                .iter()
                .map(|(start, l)| l.char_indices().map(|(i, _)| i).chain([l.len()]).map(|i| (start + i, pad + width(&l[..i]))).collect())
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
    let (r, g, b) = ((rgb >> 16) & 255, (rgb >> 8) & 255, rgb & 255);
    let mut data = Vec::with_capacity(layout.mask.len() * 4);
    for &a in &layout.mask {
        let a = a as u32;
        data.extend_from_slice(&[(r * a / 255) as u8, (g * a / 255) as u8, (b * a / 255) as u8, a as u8]);
    }
    let Some(size) = sk::IntSize::from_wh(layout.w as u32, layout.h as u32) else { return };
    let Some(src) = sk::Pixmap::from_vec(data, size) else { return };
    pm.draw_pixmap(at.0, at.1, src.as_ref(), &sk::PixmapPaint::default(), sk::Transform::identity(), None);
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
