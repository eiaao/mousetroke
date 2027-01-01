use super::*;
use objc2_app_kit::{NSTextInputClient, NSTextView};
use objc2_foundation::NSRange;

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
