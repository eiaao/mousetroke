//! 在冻结的单屏画面上框选。识字与提问只显示确认条，截图使用标注工具条。
mod paint;
use super::*;
use mousetroke_core::{
    i18n::tf,
    presets::native::{NativeAction, SnipSelection},
    snip::*,
};
use mousetroke_engine::push_toast;
use std::{io::Write, sync::Mutex, time::Instant};
type Point = (i32, i32);
static LAST: Mutex<Option<Rect>> = Mutex::new(None);

pub(in crate::ocr) fn copy_png(data: Vec<u8>) -> Result<(), String> {
    clipboard::set_png(data).map_err(err)?;
    push_toast(t(keys::SNIP_COPIED).into(), 1600);
    Ok(())
}

fn windows() -> Vec<Rect> {
    // 轨迹透明后窗口仍短暂存在，不能把它当成可点选的全屏窗口。
    let script = r#"
        reply(JSON.stringify(workspace.stackingOrder.filter(w => (w.normalWindow || w.dialog || w.utility) &&
            w.pid !== @PID@ && !w.minimized && (w.onAllDesktops || w.desktops.includes(workspace.currentDesktop))).reverse().map(w => {
                const g = w.frameGeometry;
                return [g.x,g.y,g.width,g.height].map(Math.round);
            })));
    "#;
    let data = crate::kwin::query(&script.replace("@PID@", &std::process::id().to_string())).unwrap_or_default();
    serde_json::from_str::<Vec<[i32; 4]>>(&data).unwrap_or_default().into_iter().map(|[x, y, w, h]| Rect::new(x, y, w, h)).collect()
}

impl Session {
    /// 框选或标注。返回选区，识字按钮在有标注时同时带回合成的标注图（PNG 字节），盖住的文字不被识别。
    pub(in crate::ocr) fn select(&self, image: Pixbuf, bounds: Rect, initial: Option<Rect>, action: &NativeAction) -> Result<Option<(Rect, Option<Vec<u8>>)>, String> {
        let mut display = Display::connect(Default::default(), Default::default()).map_err(err)?;
        let mut pixels = Vec::with_capacity((image.width() * image.height() * 4) as usize);
        for row in image.read_pixel_bytes().chunks(image.rowstride() as usize) {
            for p in row.chunks_exact(image.n_channels() as usize).take(image.width() as usize) {
                pixels.extend_from_slice(&[p[2], p[1], p[0], 255]);
            }
        }
        let bg = ImageSurface::create_for_data(pixels, Format::Rgb24, image.width(), image.height(), image.width() * 4).map_err(err)?;
        let (snip, instant, folder) = match action {
            NativeAction::Snip { selection, folder } => {
                (true, matches!(selection, SnipSelection::ManualCopy | SnipSelection::GestureCopy), folder.as_deref())
            }
            _ => (false, false, None),
        };
        let mut keyboard = if snip { display.annotation_keyboard() } else { None };
        let mut board = Board {
            bounds,
            bg,
            windows: if snip { windows() } else { vec![] },
            at: (bounds.x, bounds.y),
            sel: initial.unwrap_or_default(),
            drag: None,
            edit: Edit::default(),
            typing: None,
            snip,
            instant,
            lens: false,
            hex: true,
            last_click: None,
            notice: String::new(),
        };
        let mut dirty = true;
        while self.active() {
            if dirty {
                display.capture(&self.screen, vec![self.card(bounds, |ctx| board.paint(ctx, self.style))?]);
                dirty = false;
            }
            let events = self.poll(&mut display, 150)?;
            if !self.active() || events.contains(&Input::Leave) {
                break;
            }
            if let Some(k) = keyboard.as_mut() {
                let [a, b, c, d] = display.keyboard_masks();
                k.update_mask(a, b, c, 0, 0, d);
            }
            if let Some((caret, pre)) = &mut board.typing {
                let (commit, current) = display.composition();
                dirty |= caret.paste(&mut board.edit.draft.as_mut().unwrap().text, &commit) || current != pre;
                current.clone_into(pre);
            }
            for input in events {
                let typing = board.typing.is_some();
                let [mods, ..] = display.keyboard_masks();
                // KWin 的 XKB 核心修饰键位：Shift 和 Control。
                let shift = mods & 1 != 0;
                let ctrl = mods & 4 != 0;
                let result = board.event(input, ctrl, shift, keyboard.as_ref());
                dirty = true;
                if typing != board.typing.is_some() {
                    display.text_input(board.typing.as_ref().map(|_| (board.at.0 - bounds.x, board.at.1 - bounds.y)));
                }
                let Some(button) = result else { continue };
                let area = board.sel;
                if button == Button::Close {
                    return Ok(None);
                }
                if !board.usable() {
                    continue;
                }
                if snip {
                    *LAST.lock().unwrap() = Some(area);
                }
                match button {
                    Button::Ocr => {
                        let marked = if board.edit.marks.items.is_empty() { None } else { Some(board.png()?) };
                        return Ok(Some((area, marked)));
                    }
                    Button::Copy => {
                        copy_png(board.png()?)?;
                        return Ok(None);
                    }
                    Button::Save => {
                        // 保存对话框接管焦点。取消时恢复原选区和所有标注。
                        drop(display);
                        let saved = save(&board, folder, shift);
                        if !self.active() {
                            return Ok(None);
                        }
                        match saved {
                            Ok(Some(path)) => {
                                push_toast(tf(keys::SNIP_SAVED, &[("path", &path)]), 2000);
                                return Ok(None);
                            }
                            Ok(None) => {}
                            Err(reason) => board.notice = tf(keys::SNIP_FAILED, &[("error", &reason)]),
                        }
                        display = Display::connect(Default::default(), Default::default()).map_err(err)?;
                        keyboard = display.annotation_keyboard();
                        break;
                    }
                    _ => {}
                }
            }
        }
        Ok(None)
    }
}

fn save(board: &Board, folder: Option<&str>, quick: bool) -> Result<Option<String>, String> {
    use gdk_pixbuf::glib;
    use std::{fs, path::PathBuf, process::Command};
    let home = std::env::home_dir().ok_or("HOME")?;
    let dir = match folder {
        Some(p) if p.starts_with("~/") => home.join(&p[2..]),
        Some(p) => PathBuf::from(p),
        None => glib::user_special_dir(glib::UserDirectory::Pictures).unwrap_or_else(|| home.join("Pictures")).join("Mousetroke"),
    };
    let name = file_name(crate::system::local_now());
    let path = if quick {
        fs::create_dir_all(&dir).map_err(err)?;
        dir.join(name)
    } else {
        let out = Command::new("kdialog")
            .args(["--title", t(keys::SNIP_SAVE_TITLE), "--getsavefilename"])
            .arg(dir.join(name))
            .arg(format!("{} (*.png)", t(keys::SNIP_PNG_FILTER)))
            .output()
            .map_err(|e| format!("kdialog: {e}"))?;
        if !out.status.success() {
            return Ok(None);
        }
        PathBuf::from(String::from_utf8(out.stdout).map_err(err)?.trim_end_matches('\n'))
    };
    let data = board.png()?;
    if quick {
        fs::File::create_new(&path).and_then(|mut f| f.write_all(&data)).map_err(err)?;
    } else {
        glib::file_set_contents(&path, &data).map_err(err)?;
    }
    Ok(Some(path.display().to_string()))
}

struct Board {
    bounds: Rect,
    bg: ImageSurface,
    windows: Vec<Rect>,
    at: Point,
    sel: Rect,
    drag: Option<(Point, Rect, Option<Handle>)>,
    edit: Edit,
    typing: Option<(Caret, String)>,
    snip: bool,
    instant: bool,
    lens: bool,
    hex: bool,
    last_click: Option<(Instant, Point)>,
    notice: String,
}

impl Board {
    fn usable(&self) -> bool {
        self.sel.w >= 10 && self.sel.h >= 10
    }
    fn confirm(&self) -> Button {
        if self.snip {
            Button::Copy
        } else {
            Button::Ocr
        }
    }
    fn hint(&self) -> (Rect, Rect) {
        let hint = Rect::new(self.bounds.x + (self.bounds.w - 520) / 2, self.bounds.y + 25, 520, 50);
        (hint, Rect::new(hint.right() - 96, hint.y + 8, 88, 34))
    }
    fn bar(&self) -> Option<(Toolbar, Option<StylePanel>)> {
        if !self.snip
            || self.instant
            || !self.usable()
            || self.typing.is_some()
            || self.drag.is_some()
            || self.edit.draft.is_some()
            || self.edit.drag.is_some()
        {
            return None;
        }
        let items: Vec<_> = TOOLBAR.into_iter().filter(|b| *b != Some(Button::Pin)).collect();
        let bar = layout_buttons(&self.sel, &self.bounds, 1., &items);
        let style = self.edit.current_tool().map(|tool| style_layout(&bar, &self.bounds, 1., !matches!(tool, Tool::Mosaic | Tool::Blur)));
        Some((bar, style))
    }
    fn left(&mut self) -> Option<Button> {
        let p = self.at;
        if !self.snip && self.hint().1.contains(p) {
            return Some(Button::Ocr);
        }
        if let Some((bar, style)) = self.bar() {
            if let Some(panel) = style.filter(|s| s.rect.contains(p)) {
                for (size, r) in panel.sizes {
                    if r.contains(p) {
                        self.edit.size = size;
                        self.edit.restyle()
                    }
                }
                for (color, r) in panel.colors {
                    if r.contains(p) {
                        self.edit.color = color;
                        self.edit.restyle()
                    }
                }
                return None;
            }
            if bar.rect.contains(p) {
                let (button, _) = bar.buttons.into_iter().find(|(_, r)| r.contains(p))?;
                match button {
                    Button::Tool(tool) => {
                        self.edit.selected = None;
                        self.edit.tool = (self.edit.tool != Some(tool)).then_some(tool)
                    }
                    Button::Undo | Button::Redo => self.edit.undo(button == Button::Redo),
                    _ => return Some(button),
                }
                return None;
            }
        }
        if self.usable() && self.sel.contains(p) && self.edit.tool.is_none() && self.edit.selected.is_none() {
            let last = self.last_click.replace((Instant::now(), p));
            if last.is_some_and(|(time, q)| time.elapsed().as_millis() < 400 && Rect::around(q, 4).contains(p)) {
                return Some(self.confirm());
            }
        }
        if self.edit.adjustable() {
            let h = self.usable().then(|| hit_handle(&self.sel, p, 6)).flatten();
            self.drag = Some((p, self.sel, h));
            if h.is_none() {
                self.sel = Rect::default()
            }
        } else if self.sel.contains(p) {
            self.edit.down(p, self.sel, paint::text_rect);
            self.begin_text();
        }
        None
    }
    fn begin_text(&mut self) {
        if self.edit.drag.is_none() {
            if let Some(m) = self.edit.draft.as_ref().filter(|m| m.tool == Tool::Text) {
                self.typing = Some((Caret::end_of(&m.text), String::new()))
            }
        }
    }
    fn event(&mut self, input: Input, ctrl: bool, shift: bool, keyboard: Option<&xkbcommon::xkb::State>) -> Option<Button> {
        use MouseButton::{Left, Right};
        if let Some((caret, _)) = &mut self.typing {
            let text = &mut self.edit.draft.as_mut().unwrap().text;
            match input {
                Input::Move(x, y) => self.at = (x as i32, y as i32),
                Input::Button(Right, true) => {
                    self.edit.cancel();
                    self.typing = None;
                }
                Input::Button(Left, true) | Input::Key(1, true) => {
                    self.edit.commit();
                    self.typing = None;
                }
                Input::Key(k, true) => match k {
                    47 if ctrl => {
                        caret.paste(text, &clipboard::text().unwrap_or_default());
                    }
                    14 => {
                        caret.backspace(text);
                    }
                    111 => {
                        caret.delete(text);
                    }
                    105 | 106 | 102 | 107 => {
                        caret.step(
                            text,
                            match k {
                                105 => CaretMove::Left,
                                106 => CaretMove::Right,
                                102 => CaretMove::Home,
                                _ => CaretMove::End,
                            },
                        );
                    }
                    28 | 96 => {
                        caret.type_char(text, '\n');
                    }
                    _ if !ctrl => {
                        for ch in keyboard?.key_get_utf8((k as u32 + 8).into()).chars() {
                            caret.type_char(text, ch);
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
            return None;
        }
        match input {
            Input::Move(x, y) => {
                self.notice.clear();
                self.at = self.bounds.clamp_point((x as i32, y as i32));
                if let Some((p, r, h)) = self.drag {
                    self.sel = match h {
                        Some(h) => drag(&r, h, p, self.at, &self.bounds),
                        None => Rect::from_points(p, self.at),
                    };
                } else if self.edit.draft.is_some() || self.edit.drag.is_some() {
                    self.edit.update(self.at, shift, self.sel);
                }
            }
            Input::Button(Left, true) => {
                self.notice.clear();
                return self.left();
            }
            Input::Button(Left, false) => {
                if let Some((p, _, h)) = self.drag.take() {
                    if h.is_none() && Rect::around(p, 3).contains(self.at) {
                        self.sel = pick_window(&self.windows, p, &self.bounds).unwrap_or_default()
                    }
                    if !self.usable() {
                        self.sel = Rect::default()
                    }
                    if self.instant && self.usable() {
                        return Some(Button::Copy);
                    }
                } else if self.edit.draft.is_some() || self.edit.drag.is_some() {
                    self.edit.up();
                    self.begin_text();
                }
            }
            Input::Button(Right, true) => {
                if !self.snip {
                    return Some(Button::Close);
                }
                if self.edit.draft.is_some() || self.edit.drag.is_some() {
                    self.edit.cancel()
                } else if self.edit.selected.take().is_none() && self.edit.tool.take().is_none() {
                    if self.sel.is_empty() && self.drag.is_none() {
                        return Some(Button::Close);
                    }
                    self.drag = None;
                    self.sel = Rect::default();
                    self.edit = Edit::default();
                }
            }
            Input::Wheel(n) if self.edit.current_tool().is_some() => {
                self.edit.size = self.edit.size.step(n < 0);
                self.edit.restyle()
            }
            Input::Key(1, true) => {
                if self.edit.selected.take().is_none() {
                    return Some(Button::Close);
                }
            }
            Input::Key(k, true) if self.edit.draft.is_none() && self.edit.drag.is_none() && self.drag.is_none() => {
                match k {
                    28 | 96 => return Some(self.confirm()),
                    46 if ctrl => return Some(self.confirm()),
                    30 if ctrl => {
                        self.sel = self.bounds;
                        self.edit = Edit::default();
                    }
                    103 | 108 | 105 | 106 if self.usable() && self.edit.adjustable() => {
                        let dir = match k {
                            103 => (0, -1),
                            108 => (0, 1),
                            105 => (-1, 0),
                            _ => (1, 0),
                        };
                        let kind = if ctrl {
                            Nudge::Grow
                        } else if shift {
                            Nudge::Shrink
                        } else {
                            Nudge::Move
                        };
                        self.sel = nudge(&self.sel, kind, dir, &self.bounds);
                    }
                    _ if !self.snip => return None,
                    19 => {
                        if let Some(area) = LAST.lock().unwrap().and_then(|r| r.intersect(&self.bounds)) {
                            self.sel = area;
                            self.edit = Edit::default()
                        }
                    }
                    20 if ctrl => return Some(Button::Ocr),
                    31 if ctrl => return Some(Button::Save),
                    44 | 21 if ctrl => self.edit.undo(k == 21 || shift),
                    14 | 111 => {
                        if let Some(i) = self.edit.selected.take() {
                            self.edit.marks.remove(i)
                        }
                    }
                    56 | 100 => self.lens = !self.lens,
                    42 | 54 if self.show_lens() => self.hex = !self.hex,
                    46 if self.show_lens() => {
                        let value = self.sample();
                        self.notice = match clipboard::set_text(&value) {
                            Ok(()) => tf(keys::SNIP_COLOR_COPIED, &[("color", &value)]),
                            Err(e) => tf(keys::SNIP_FAILED, &[("error", &e.to_string())]),
                        }
                    }
                    17 | 30 | 31 | 32 if !ctrl => {
                        let (x, y) = self.at;
                        self.at = self.bounds.clamp_point(match k {
                            17 => (x, y - 1),
                            30 => (x - 1, y),
                            31 => (x, y + 1),
                            _ => (x + 1, y),
                        });
                    }
                    _ => {}
                }
                if self.instant && self.usable() {
                    return Some(Button::Copy);
                }
            }
            _ => {}
        }
        None
    }
}
