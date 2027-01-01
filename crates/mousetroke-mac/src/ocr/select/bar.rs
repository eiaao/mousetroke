//! 和 Windows 共用按钮顺序、布局、提示、粗细和色板，图标取自系统。
use super::*;
use mousetroke_core::snip::{style_layout, toolbar_layout, StylePanel, Toolbar, TOOLBAR};
use objc2_app_kit::{NSButton, NSImage};

pub(super) struct Bar {
    main: Retained<NSBox>,
    buttons: Vec<(Button, Retained<NSButton>)>,
    separators: Vec<Retained<NSBox>>,
    style: Retained<NSBox>,
    cells: Vec<Retained<NSButton>>,
    size: Retained<NSTextField>,
}

fn icon(b: Button) -> (&'static str, &'static str) {
    match b {
        Button::Tool(Tool::Rect) => ("rectangle", keys::SNIP_TOOL_RECT),
        Button::Tool(Tool::Ellipse) => ("oval", keys::SNIP_TOOL_ELLIPSE),
        Button::Tool(Tool::Arrow) => ("arrow.up.right", keys::SNIP_TOOL_ARROW),
        Button::Tool(Tool::Pen) => ("pencil", keys::SNIP_TOOL_PEN),
        Button::Tool(Tool::Marker) => ("highlighter", keys::SNIP_TOOL_MARKER),
        Button::Tool(Tool::Text) => ("textformat", keys::SNIP_TOOL_TEXT),
        Button::Tool(Tool::Mosaic) => ("square.grid.3x3.fill", keys::SNIP_TOOL_MOSAIC),
        Button::Tool(Tool::Blur) => ("drop.halffull", keys::SNIP_TOOL_BLUR),
        Button::Undo => ("arrow.uturn.backward", keys::SNIP_UNDO),
        Button::Redo => ("arrow.uturn.forward", keys::SNIP_REDO),
        Button::Close => ("xmark", keys::SNIP_CLOSE),
        Button::Ocr => ("text.viewfinder", keys::SNIP_OCR),
        Button::Save => ("square.and.arrow.down", keys::SNIP_SAVE),
        Button::Copy => ("checkmark", keys::SNIP_COPY),
        Button::Pin => ("pin", keys::SNIP_PIN),
    }
}

pub(super) fn layout(sel: Rect, screen: Rect, edit: &Edit) -> (Toolbar, Option<StylePanel>) {
    let bar = toolbar_layout(&sel, &screen, 1.0);
    let style = edit.current_tool().map(|tool| style_layout(&bar, &screen, 1.0, !matches!(tool, Tool::Mosaic | Tool::Blur)));
    (bar, style)
}

fn place(cover: &Cover, view: &NSView, r: Rect) {
    if view.window().as_deref() != Some(&*cover.window) {
        cover.window.contentView().unwrap().addSubview(view);
    }
    view.setFrame(cover.local(r));
}

fn highlight(button: &NSButton, on: bool) {
    let layer = button.layer().unwrap();
    layer.setCornerRadius(5.0);
    layer.setBorderWidth(if on { 2.0 } else { 0.0 });
    layer.setBorderColor(Some(&NSColor::controlAccentColor().CGColor()));
}

impl Bar {
    pub fn new(window: &KeyPanel, label: Option<&str>) -> Self {
        let mtm = window.mtm();
        let main = board(mtm);
        let style = board(mtm);
        let size = NSTextField::labelWithString(ns_string!(""), mtm);
        size.setFont(Some(&NSFont::systemFontOfSize(11.0)));
        size.setDrawsBackground(true);
        size.setBackgroundColor(Some(&NSColor::windowBackgroundColor()));
        let button = |parent: &NSBox, tag| {
            let b = window.button("", tag);
            b.setBordered(false);
            b.setWantsLayer(true);
            parent.addSubview(&b);
            b
        };
        let buttons = TOOLBAR.into_iter()
            .flatten()
            .enumerate()
            .map(|(i, b)| {
                let view = button(&main, i as isize);
                let (symbol, key) = icon(b);
                let tip = NSString::from_str(if b == Button::Ocr { label.unwrap_or(t(key)) } else { t(key) });
                let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(symbol), Some(&tip));
                view.setImage(image.as_deref());
                view.setImagePosition(objc2_app_kit::NSCellImagePosition::ImageOnly);
                view.setToolTip(Some(&tip));
                (b, view)
            })
            .collect();
        let separators = TOOLBAR.iter().filter(|b| b.is_none()).map(|_| {
            let line = NSBox::new(mtm);
            line.setBoxType(objc2_app_kit::NSBoxType::Separator);
            main.addSubview(&line);
            line
        }).collect();
        let cells = (0..3 + COLORS.len())
            .map(|i| {
                let view = button(&style, -1 - i as isize);
                let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(ns_string!("circle.fill"), None);
                view.setImage(image.as_deref());
                view.setImagePosition(objc2_app_kit::NSCellImagePosition::ImageOnly);
                view.setFont(Some(&NSFont::systemFontOfSize([9., 14., 20.].get(i).copied().unwrap_or(21.))));
                view
            })
            .collect();
        Self { main, buttons, separators, style, cells, size }
    }

    pub fn hide(&self) {
        self.main.removeFromSuperview();
        self.style.removeFromSuperview();
        self.size.removeFromSuperview();
    }

    pub fn show(&self, cover: &Cover, sel: Rect, edit: &Edit, label: Option<&str>) {
        let (bar, panel) = layout(sel, cover.screen, edit);
        place(cover, &self.main, bar.rect);
        let pos = |r: Rect, parent: Rect| rect((r.x - parent.x) as f64, (parent.bottom() - r.bottom()) as f64, r.w as f64, r.h as f64);
        for (line, x) in self.separators.iter().zip(bar.separators) {
            line.setFrame(rect((x - bar.rect.x) as f64, 9., 1., (bar.rect.h - 18) as f64));
        }
        for ((b, view), (_, r)) in self.buttons.iter().zip(bar.buttons) {
            view.setFrame(pos(r, bar.rect));
            let active = matches!(b, Button::Tool(t) if Some(*t) == edit.tool);
            highlight(view, active);
            view.setEnabled(match b {
                Button::Undo => edit.marks.can_undo(),
                Button::Redo => edit.marks.can_redo(),
                _ => true,
            });
            let primary = if label.is_some() { Button::Ocr } else { Button::Copy };
            let color = if active || *b == primary { NSColor::controlAccentColor() } else { NSColor::labelColor() };
            view.setContentTintColor(Some(&color));
        }
        let title = format!(" {} × {} {} ", sel.w, sel.h, label.unwrap_or(""));
        self.size.setStringValue(&NSString::from_str(&title));
        self.size.sizeToFit();
        let size = self.size.frame().size;
        let y = if bar.above { sel.y + 4 } else { sel.y - size.height as i32 - 4 };
        let at = Rect::new(sel.x, y, size.width.ceil() as i32, size.height.ceil() as i32);
        place(cover, &self.size, at.clamp_into(&cover.screen));
        let Some(panel) = panel else { return self.style.removeFromSuperview() };
        place(cover, &self.style, panel.rect);
        let ink = if panel.colors.is_empty() { NSColor::labelColor() } else { draw::color(edit.color) };
        for (i, view) in self.cells.iter().enumerate() {
            let (r, on, tint) = if i < 3 {
                let (size, r) = panel.sizes[i];
                (r, size == edit.size, ink.clone())
            } else if let Some(&(color, r)) = panel.colors.get(i - 3) {
                (r, color == edit.color, draw::color(color))
            } else {
                view.setHidden(true);
                continue;
            };
            view.setHidden(false);
            view.setFrame(pos(r, panel.rect));
            view.setContentTintColor(Some(&tint));
            highlight(view, on);
        }
    }

    pub fn contains(&self, p: Point, primary: f64) -> bool {
        [&self.main, &self.style].iter().any(|b| {
            let Some(window) = b.window() else { return false };
            let r = window.convertRectToScreen(b.frame());
            let (x, y) = global(CGPoint::new(r.origin.x, r.origin.y + r.size.height), primary);
            Rect::new(x, y, r.size.width as i32, r.size.height as i32).contains(p)
        })
    }
}

impl State {
    pub(super) fn command(&mut self, tag: isize, shift: bool) -> Option<Outcome> {
        if tag < 0 {
            let i = (-1 - tag) as usize;
            if i < 3 {
                self.edit.size = Size(i)
            } else {
                self.edit.color = COLORS[i - 3]
            }
            self.style();
            return None;
        }
        self.end_text(true);
        let area = self.session.selected()?;
        match self.bar.buttons[tag as usize].0 {
            Button::Tool(tool) => {
                self.edit.selected = None;
                self.edit.tool = (self.edit.tool != Some(tool)).then_some(tool);
            }
            Button::Undo => self.edit.undo(false),
            Button::Redo => self.edit.undo(true),
            Button::Copy => return Some(Outcome::Copy(area)),
            Button::Ocr => return Some(Outcome::Read(area)),
            Button::Save => return Some(Outcome::Save(area, shift)),
            Button::Close => return Some(Outcome::Cancel),
            Button::Pin => return Some(Outcome::Pin(area)),
        }
        None
    }
}
