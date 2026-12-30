//! 标注的画布与编辑：画新的一笔，选中、拖动、改大小，文字输入与再编辑，撤销重做。

use super::*;

/// 选区大小的画布（BGRA 字节顺序，见 `draw`）：原图、画好已提交的标注、再加上正在画的这一笔。
pub(super) struct Canvas {
    base: sk::Pixmap,
    pub(super) committed: sk::Pixmap,
    pub(super) work: sk::Pixmap,
}

impl Session {
    /// 第一次标注时建立画布。
    fn ensure_canvas(&mut self) -> bool {
        if self.canvas.is_none() {
            let Some(sel) = self.sel else { return false };
            let Some(base) = draw::crop(&self.shot, self.vr.w, Rect::new(sel.x - self.vr.x, sel.y - self.vr.y, sel.w, sel.h)) else { return false };
            self.canvas = Some(Canvas { committed: base.clone(), work: base.clone(), base });
        }
        true
    }

    /// 已提交的标注全部重画（撤销、重做、提交、开始编辑已有的一笔时），正在编辑的那笔不画原样。
    pub(super) fn rerender(&mut self) {
        let scale = self.sel_scale();
        let (Some(sel), Some(c)) = (self.sel, self.canvas.as_mut()) else { return self.refresh(None) };
        let origin = (sel.x, sel.y);
        c.committed = c.base.clone();
        for (_, m) in self.marks.items.iter().enumerate().filter(|(i, _)| Some(*i) != self.editing) {
            draw::draw_mark(&mut c.committed, m, origin, scale);
        }
        c.work = c.committed.clone();
        if let Some(m) = &self.drawing {
            draw::draw_mark(&mut c.work, m, origin, scale);
            // 之后只重画这一笔时，连这次画的位置一起擦掉
            self.drawn = draw::mark_bounds(m, origin, scale);
        }
        self.refresh(Some(sel));
    }

    /// 正在画的这一笔变了：只重画它前后覆盖的范围。
    pub(super) fn redraw_stroke(&mut self) {
        let scale = self.sel_scale();
        let (Some(sel), Some(m), Some(c)) = (self.sel, self.drawing.as_ref(), self.canvas.as_mut()) else { return };
        let origin = (sel.x, sel.y);
        let now = draw::mark_bounds(m, origin, scale);
        let region = now.union(&self.drawn);
        self.drawn = now;
        draw::copy_region(&c.committed, &mut c.work, region);
        draw::draw_mark(&mut c.work, m, origin, scale);
        self.refresh(Some(Rect::new(region.x + sel.x, region.y + sel.y, region.w, region.h)));
    }

    /// 在 `p` 开始画一笔（文字工具是开始输入）。
    pub(super) fn begin(&mut self, tool: Tool, p: (i32, i32)) {
        if !self.ensure_canvas() {
            return;
        }
        self.drawing = Some(Mark::new(tool, p, self.color, self.size));
        self.drawn = Rect::default();
        self.editing = None;
        if tool == Tool::Text {
            self.caret = Caret::default();
            self.start_typing();
        } else {
            self.mode = Mode::Drawing;
        }
        self.redraw_stroke();
        self.place_ime();
    }

    /// 画完一笔：看不出来的不留；新画的矩形、椭圆、箭头直接选中，马上能调。
    pub(super) fn end_stroke(&mut self) {
        self.mode = Mode::Selected;
        if let Some(m) = self.drawing.take().filter(Mark::is_visible) {
            let editable = m.tool.editable();
            self.marks.push(m);
            self.selected = editable.then(|| self.marks.items.len() - 1);
        }
        self.rerender();
    }

    /// 撤销或重做（`redo`）。下标会变，先取消选中。
    pub(super) fn undo(&mut self, redo: bool) {
        self.selected = None;
        if if redo { self.marks.redo() } else { self.marks.undo() } {
            self.rerender();
        } else {
            self.refresh(None);
        }
    }

    // ---------------------------------------------------------------- 选中与拖动

    fn hits(&self, m: &Mark, p: (i32, i32)) -> bool {
        let scale = self.sel_scale();
        match m.tool {
            Tool::Text => draw::mark_bounds(m, (0, 0), scale).contains(p),
            // 容差：半个线宽再放宽几像素，好点中
            _ => m.hit(p, draw::width(m, scale) as f64 / 2.0 + 4.0 * scale),
        }
    }

    fn grip_radius(&self) -> i32 {
        (5.0 * self.sel_scale()).round() as i32
    }

    /// 点中的标注和手柄：文字工具点文字；不选工具或选着矩形、椭圆、箭头时点这几种图形（先看选中图形的手柄）。
    pub(super) fn mark_at(&self, p: (i32, i32)) -> Option<(usize, Option<Grip>)> {
        let text = self.tool == Some(Tool::Text);
        if !text && !self.tool.is_none_or(Tool::editable) {
            return None;
        }
        if let Some(g) = self.selected.and_then(|i| self.marks.items.get(i)).and_then(|m| m.grip_at(p, self.grip_radius())) {
            return self.selected.map(|i| (i, Some(g)));
        }
        let pickable = |m: &Mark| if text { m.tool == Tool::Text } else { m.tool.editable() };
        self.marks.items.iter().enumerate().rev().find(|(i, m)| pickable(m) && Some(*i) != self.editing && self.hits(m, p)).map(|(i, _)| (i, None))
    }

    /// 选中第 `index` 个图形，面板显示它的颜色和粗细。
    pub(super) fn select(&mut self, index: Option<usize>) {
        self.selected = index;
        if let Some(m) = index.and_then(|i| self.marks.items.get(i)) {
            (self.color, self.size) = (m.color, m.size);
        }
        self.refresh(None);
    }

    /// 面板或滚轮改了颜色、粗细：套到正在输入的文字或选中的图形上（能撤销）。
    pub(super) fn restyle(&mut self) {
        let (color, size) = (self.color, self.size);
        if let Some(m) = self.drawing.as_mut().filter(|_| self.mode == Mode::Typing) {
            (m.color, m.size) = (color, size);
            self.redraw_stroke();
            self.place_ime();
        } else if let Some(i) = self.selected {
            let m = Mark { color, size, ..self.marks.items[i].clone() };
            self.marks.replace(i, m);
            self.rerender();
        } else {
            self.refresh(None);
        }
    }

    pub(super) fn delete_selected(&mut self) {
        if let Some(i) = self.selected.take() {
            self.marks.remove(i);
            self.rerender();
        }
    }

    /// 按住一笔。
    pub(super) fn grab(&mut self, index: Option<usize>, grip: Option<Grip>, p: (i32, i32)) {
        self.grabbed = match index {
            Some(i) => self.marks.items.get(i).cloned(),
            None => self.drawing.clone(),
        };
        self.mode = Mode::Grab { index, grip, start: p, moved: false };
    }

    /// 拖动：超过一点距离才算拖，免得单击时手抖挪了位置。
    pub(super) fn drag_grab(&mut self, p: (i32, i32), shift: bool) {
        let (Mode::Grab { index, grip, start, moved }, Some(from), Some(sel)) = (self.mode, self.grabbed.clone(), self.sel) else { return };
        if !moved {
            if (p.0 - start.0).abs().max((p.1 - start.1).abs()) < self.px_at(p.0, p.1, 3.0) {
                return;
            }
            self.mode = Mode::Grab { index, grip, start, moved: true };
            if index.is_some() {
                // 拿出来拖，原来那笔先藏起来
                self.drawing = Some(from.clone());
                self.editing = index;
                self.rerender();
            }
        }
        self.drawing = Some(from.edited(grip, start, p, shift, &sel));
        self.redraw_stroke();
    }

    /// 松开：拖过的已有标注记一次修改；单击已有文字进入编辑；正在输入的文字挪完或点完继续输入。
    pub(super) fn release_grab(&mut self, p: (i32, i32)) {
        let Mode::Grab { index, moved, .. } = self.mode else { return };
        let text = self.grabbed.take().is_some_and(|m| m.tool == Tool::Text);
        match index {
            None => {
                self.mode = Mode::Typing;
                if !moved {
                    self.caret_to(p);
                }
                self.refresh(None);
                self.place_ime();
            }
            Some(i) if moved => {
                self.mode = Mode::Selected;
                if let Some(m) = self.drawing.take() {
                    self.marks.replace(i, m);
                }
                self.editing = None;
                self.rerender();
            }
            Some(i) if text => self.edit_text(i, p),
            Some(_) => {
                self.mode = Mode::Selected;
                self.refresh(None);
            }
        }
    }

    /// 拖动中右键：放回原处。
    pub(super) fn cancel_grab(&mut self) {
        let Mode::Grab { index, .. } = self.mode else { return };
        if index.is_none() {
            self.drawing = self.grabbed.take();
            self.mode = Mode::Typing;
            self.redraw_stroke();
        } else {
            self.grabbed = None;
            self.cancel_text();
        }
    }

    /// 选中图形的手柄（屏幕坐标的小方块）。
    pub(super) fn grip_rects(&self) -> Vec<Rect> {
        let m = match (self.mode, self.selected) {
            (Mode::Grab { moved: true, .. }, Some(_)) => self.drawing.as_ref(),
            (Mode::Selected | Mode::Grab { .. }, Some(i)) => self.marks.items.get(i),
            _ => None,
        };
        let k = self.grip_radius().max(3) - 1;
        m.map(|m| m.grips().into_iter().map(|(_, p)| Rect::around(p, k)).collect()).unwrap_or_default()
    }

    // ---------------------------------------------------------------- 文字

    fn start_typing(&mut self) {
        self.mode = Mode::Typing;
        self.surrogate = None;
        ime_enable(self.hwnd, true);
    }

    /// 编辑第 `index` 段已有文字：拿出来放进输入框（原来那段先藏起来），光标放在点中的位置。
    pub(super) fn edit_text(&mut self, index: usize, p: (i32, i32)) {
        let Some(m) = self.marks.items.get(index).cloned() else { return };
        (self.color, self.size) = (m.color, m.size);
        self.drawing = Some(m);
        self.editing = Some(index);
        self.start_typing();
        self.caret_to(p);
        self.rerender();
        self.place_ime();
    }

    /// 正在输入的文字和它的排版。
    fn typing_layout(&self) -> Option<(&Mark, std::rc::Rc<TextLayout>)> {
        let m = self.drawing.as_ref().filter(|m| m.tool == Tool::Text)?;
        Some((m, text_layout(&m.text, text_px(m.size, self.sel_scale()))?))
    }

    /// 正在输入的文字框（屏幕坐标）。
    pub(super) fn typing_rect(&self) -> Option<Rect> {
        let (m, l) = self.typing_layout()?;
        Some(Rect::new(m.pts[0].0, m.pts[0].1, l.w, l.h).inflate(2))
    }

    /// 光标放到点中的字之间。
    fn caret_to(&mut self, p: (i32, i32)) {
        if let Some((m, l)) = self.typing_layout() {
            let pos = l.hit((p.0 - m.pts[0].0, p.1 - m.pts[0].1));
            let text = m.text.clone();
            self.caret.set(&text, pos);
        }
    }

    /// 改正在输入的文字；返回是否变了。
    fn edit(&mut self, f: impl FnOnce(&mut Caret, &mut String) -> bool) -> bool {
        self.drawing.as_mut().is_some_and(|m| f(&mut self.caret, &mut m.text))
    }

    /// 输入的字符（WM_CHAR，UTF-16 单元）。Esc 定下文字。
    pub(super) fn on_char(&mut self, unit: u16) {
        if self.mode != Mode::Typing {
            return;
        }
        // 表情等增补字符分两个 UTF-16 单元来
        let ch = match (self.surrogate.take(), unit) {
            (None, 0xD800..=0xDBFF) => return self.surrogate = Some(unit),
            (Some(hi), 0xDC00..=0xDFFF) => char::decode_utf16([hi, unit]).next().and_then(Result::ok),
            (_, u) => char::from_u32(u as u32),
        };
        match ch {
            Some('\u{1b}') => self.commit_text(),
            Some(ch) => {
                if self.edit(|caret, text| caret.type_char(text, ch)) {
                    self.redraw_stroke();
                }
                self.place_ime();
            }
            None => {}
        }
    }

    /// 输入中的按键：方向键、Home、End、Delete、Ctrl+V（字符走 WM_CHAR）。
    pub(super) fn on_text_key(&mut self, vk: u16, ctrl: bool) {
        // 只挪光标，文字不变
        let step = |m| {
            move |caret: &mut Caret, text: &mut String| {
                caret.step(text, m);
                false
            }
        };
        let changed = match vk {
            0x2E => self.edit(|caret, text| caret.delete(text)),
            0x56 if ctrl => match crate::input::get_clipboard_text() {
                Some(clip) => self.edit(|caret, text| caret.paste(text, &clip)),
                None => return,
            },
            0x25 => self.edit(step(CaretMove::Left)),
            0x27 => self.edit(step(CaretMove::Right)),
            0x24 => self.edit(step(CaretMove::Home)),
            0x23 => self.edit(step(CaretMove::End)),
            0x26 | 0x28 => {
                let Some((m, l)) = self.typing_layout() else { return };
                let (text, pos) = (m.text.clone(), l.vertical(self.caret.0, if vk == 0x26 { -1 } else { 1 }));
                self.caret.set(&text, pos);
                false
            }
            _ => return,
        };
        if changed {
            self.redraw_stroke();
        } else {
            self.refresh(None);
        }
        self.place_ime();
    }

    /// 定下正在输入的文字。新文字空的不留；编辑已有文字时，改了算一次修改，清空算删掉，都能撤销。
    pub(super) fn commit_text(&mut self) {
        if self.mode != Mode::Typing {
            return;
        }
        self.mode = Mode::Selected;
        ime_enable(self.hwnd, false);
        match (self.editing.take(), self.drawing.take().filter(Mark::is_visible)) {
            (Some(i), Some(m)) => self.marks.replace(i, m),
            (Some(i), None) => self.marks.remove(i),
            (None, Some(m)) => self.marks.push(m),
            (None, None) => {}
        }
        self.rerender();
    }

    /// 放弃正在画、输入或拖动的这一笔：新的丢掉，编辑中的已有标注恢复原样。
    pub(super) fn cancel_text(&mut self) {
        self.drawing = None;
        self.editing = None;
        self.mode = Mode::Selected;
        ime_enable(self.hwnd, false);
        self.rerender();
    }

    /// 输入框和光标的浮层（屏幕坐标）。拖动时只有框。
    pub(super) fn text_box(&self) -> Option<Overlay> {
        if !matches!(self.mode, Mode::Typing | Mode::Grab { .. }) {
            return None;
        }
        let (m, l) = self.typing_layout()?;
        let ((x, y), (cx, cy)) = (m.pts[0], l.caret_xy(self.caret.0));
        let h = if self.mode == Mode::Typing { l.line_h } else { 0 };
        Some(Overlay::TextBox(Rect::new(x, y, l.w, l.h).inflate(2), (x + cx, y + cy), h))
    }

    /// 让输入法的组字和候选窗口跟着光标。
    pub(super) fn place_ime(&self) {
        if let Some(Overlay::TextBox(_, (x, y), h)) = self.text_box().filter(|_| self.mode == Mode::Typing) {
            ime_place(self.hwnd, (x - self.vr.x, y - self.vr.y), h);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_model_gets_the_marked_up_picture_and_local_ocr_the_original() {
        let area = Rect::new(0, 0, 40, 40);
        let shot: Vec<u32> = (0..1600).map(|i| if i % 3 == 0 { 0xFFFFFF } else { 0x102030 }).collect();
        let mut s = Session::new(HWND::default(), area, vec![(area, 1.0)], Vec::new(), shot, unsafe { Dib::new(40, 40) }.unwrap(), Some(area), None, None, None);
        assert!(s.ensure_canvas());
        s.canvas.as_mut().unwrap().committed.fill(sk::Color::BLACK);
        let (plain, marked) = (s.original().unwrap(), s.image().unwrap());
        assert!(plain != marked);
        let ask = Ask { prompt: String::new(), name: String::new(), language: mousetroke_core::i18n::Lang::ZhCn };
        for (job, sent) in [
            (Job::Ask { ask, panel: true }, &marked),
            (Job::Read { engine: OcrEngine::Llm, panel: None }, &marked),
            (Job::Read { engine: OcrEngine::System, panel: None }, &plain),
        ] {
            s.job = Some(job);
            assert!(s.to_read().as_ref() == Some(sent));
        }
    }
}
