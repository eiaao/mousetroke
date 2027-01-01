//! 选区内的标注。拖动期间只改草稿，松手才记为一次操作。
use super::*;
use objc2_app_kit::{NSTextInputClient, NSTextView};
use objc2_foundation::NSRange;

pub(super) struct Edit {
    pub tool: Option<Tool>,
    pub color: u32,
    pub size: Size,
    pub marks: Marks,
    pub selected: Option<usize>,
    pub editing: Option<usize>,
    pub draft: Option<Mark>,
    pub drag: Option<(Point, Option<Grip>)>,
    pub dirty: bool,
}

impl Default for Edit {
    fn default() -> Self {
        Self { tool: None, color: COLORS[0], size: Size::MEDIUM, marks: Marks::default(), selected: None, editing: None, draft: None, drag: None, dirty: true }
    }
}

impl Edit {
    pub fn adjustable(&self) -> bool {
        self.tool.is_none() && self.marks.items.is_empty()
    }

    pub fn current_tool(&self) -> Option<Tool> {
        self.tool.or_else(|| self.selected.map(|i| self.marks.items[i].tool))
    }

    pub fn hit(&self, p: Point, area: Rect) -> Option<(usize, Option<Grip>)> {
        if let Some(i) = self.selected {
            if let Some(grip) = self.marks.items[i].grip_at(p, 5) {
                return Some((i, Some(grip)));
            }
        }
        self.marks
            .items
            .iter()
            .enumerate()
            .rev()
            .find(|(_, m)| {
                if self.tool == Some(Tool::Text) {
                    m.tool == Tool::Text && draw::text_rect(m, area).inflate(2).contains(p)
                } else {
                    self.tool.is_none_or(Tool::editable) && m.hit(p, m.size.width(m.tool) / 2.0 + 4.0)
                }
            })
            .map(|(i, _)| (i, None))
    }

    pub fn down(&mut self, p: Point, area: Rect) {
        let hit = self.hit(p, area);
        self.selected = None;
        if let Some((i, grip)) = hit {
            let m = &self.marks.items[i];
            (self.size, self.color) = (m.size, m.color);
            self.selected = m.tool.editable().then_some(i);
            self.editing = Some(i);
            self.drag = Some((p, grip));
        } else if let Some(tool) = self.tool {
            self.draft = Some(Mark::new(tool, p, self.color, self.size));
            self.dirty = true;
        }
    }

    pub fn update(&mut self, p: Point, shift: bool, sel: Rect) {
        if let (Some((start, grip)), Some(i)) = (self.drag, self.editing) {
            if self.draft.is_none() && (start.0 - p.0).abs().max((start.1 - p.1).abs()) < 3 {
                return;
            }
            self.draft = Some(self.marks.items[i].edited(grip, start, p, shift, &sel));
        } else if let Some(m) = &mut self.draft {
            m.update(sel.clamp_point(p), shift);
        }
        self.dirty = true;
    }

    pub fn up(&mut self) {
        if let Some(i) = self.editing.filter(|_| self.draft.is_none()) {
            self.drag = None;
            if self.marks.items[i].tool == Tool::Text {
                self.draft = Some(self.marks.items[i].clone());
                self.dirty = true;
            } else {
                self.editing = None;
            }
            return;
        }
        self.commit();
    }

    pub fn commit(&mut self) {
        self.drag = None;
        let draft = self.draft.take().filter(Mark::is_visible);
        match (self.editing.take(), draft) {
            (Some(i), Some(mark)) => self.marks.replace(i, mark),
            (Some(i), None) if self.marks.items[i].tool == Tool::Text => self.marks.remove(i),
            (None, Some(mark)) => {
                self.selected = mark.tool.editable().then_some(self.marks.items.len());
                self.marks.push(mark);
            }
            _ => {}
        }
        self.dirty = true;
    }

    pub fn cancel(&mut self) {
        self.drag = None;
        self.editing = None;
        self.draft = None;
        self.dirty = true;
    }

    pub fn undo(&mut self, redo: bool) {
        self.selected = None;
        self.dirty |= if redo { self.marks.redo() } else { self.marks.undo() };
    }

    pub fn restyle(&mut self) {
        if let Some(mark) = &mut self.draft {
            (mark.size, mark.color) = (self.size, self.color);
            self.dirty = true;
        } else if let Some(i) = self.selected {
            self.marks.replace(i, Mark { size: self.size, color: self.color, ..self.marks.items[i].clone() });
            self.dirty = true;
        }
    }
}

impl State {
    /// 用原生文字框接输入法和多行文字。编辑时暂不画这一笔。
    pub(super) fn start_text(&mut self) {
        let Some(mark) = self.edit.draft.as_ref().filter(|m| m.tool == Tool::Text) else { return };
        let (x, y) = mark.pts[0];
        let cover = self.cover_at((x, y));
        let sel = self.session.sel.unwrap();
        let frame = cover.local(Rect::new(x, y, sel.right() - x, sel.bottom() - y));
        let view = NSTextView::initWithFrame(NSTextView::alloc(cover.window.mtm()), frame);
        view.setRichText(false);
        view.setDrawsBackground(false);
        view.setAllowsUndo(true);
        view.setHorizontallyResizable(false);
        view.setVerticallyResizable(false);
        // 安全：只更改此文字框自己的排版对象。
        if let Some(container) = unsafe { view.textContainer() } {
            container.setLineFragmentPadding(0.0);
        }
        view.setString(&NSString::from_str(&mark.text));
        view.setFont(Some(&NSFont::systemFontOfSize(mark.size.font())));
        view.setTextColor(Some(&draw::color(mark.color)));
        view.setInsertionPointColor(Some(&draw::color(mark.color)));
        view.setSelectedRange(NSRange::new(view.string().length(), 0));
        // 全屏标注时按钮可能在选区里，重放到输入框上方。
        self.bar.hide();
        cover.window.contentView().unwrap().addSubview(&view);
        if !std::ptr::eq(&*self.key, &*cover.window) {
            self.key.transfer_key_to(&cover.window);
            self.key = cover.window.clone();
        }
        self.key.makeFirstResponder(Some(&view));
        self.text = Some(view);
    }

    pub(super) fn end_text(&mut self, commit: bool) {
        let Some(text) = self.text.take() else { return };
        text.window().unwrap().makeFirstResponder(None);
        if commit {
            self.edit.draft.as_mut().unwrap().text = text.string().to_string();
            self.edit.commit();
        } else {
            self.edit.cancel();
        }
        text.removeFromSuperview();
    }

    pub(super) fn style(&mut self) {
        self.edit.restyle();
        if let Some(text) = &self.text {
            text.setFont(Some(&NSFont::systemFontOfSize(self.edit.size.font())));
            text.setTextColor(Some(&draw::color(self.edit.color)));
            text.setInsertionPointColor(Some(&draw::color(self.edit.color)));
        }
    }

    pub(super) fn text_key(&mut self, event: &NSEvent) {
        let view = self.text.as_ref().unwrap();
        let code = crate::keycapture::dom_code(event.keyCode());
        let code = code.as_deref();
        if code == Some("Escape") && !view.hasMarkedText() {
            return self.end_text(true);
        }
        let flags = event.modifierFlags();
        if flags.intersects(Flags::Command | Flags::Control) {
            match code {
                // 安全：标准文字编辑命令，发送者为空。
                Some("KeyA") => unsafe { view.selectAll(None) },
                Some("KeyV") => unsafe { view.pasteAsPlainText(None) },
                Some("KeyC" | "KeyX") => super::super::panel::copy_selection(view.clone(), code == Some("KeyX")),
                Some("KeyZ" | "KeyY") => {
                    if let Some(undo) = view.undoManager() {
                        if flags.contains(Flags::Shift) || code == Some("KeyY") {
                            undo.redo();
                        } else {
                            undo.undo();
                        }
                    }
                }
                _ => view.keyDown(event),
            }
        } else {
            view.keyDown(event);
        }
    }
}
