//! 截图会话的状态与输入：选区、模式、标注画布、鼠标键盘。

use super::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Mode {
    /// 还没有选区：鼠标经过时框出窗口。
    Idle,
    /// 按下了左键，还没拖动（松开就选中窗口）。
    Pending { start: (i32, i32) },
    Selecting { start: (i32, i32) },
    /// 有选区，没在拖。
    Selected,
    Adjust { handle: Handle, start: (i32, i32), from: Rect },
    Drawing,
    /// 文字工具正在输入（`drawing` 是这段文字）。
    Typing,
    /// 按住文字（`index` 是已有文字，`None` 是正在输入的这段）：拖动是挪位置，原地松开是编辑。
    MoveText { index: Option<usize>, start: (i32, i32), from: (i32, i32), moved: bool },
    /// 按住选中的矩形、椭圆或箭头：`handle` 为 `None` 是移动，否则改大小。
    EditShape { index: usize, handle: Option<model::ShapeHandle>, start: (i32, i32), moved: bool },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Finish {
    Cancel,
    Copy,
    SaveAs,
    QuickSave,
}

pub(super) struct Session {
    pub(super) hwnd: HWND,
    /// 虚拟屏（窗口位置与大小）。
    pub(super) vr: Rect,
    /// 各显示器及其缩放比例。
    pub(super) monitors: Vec<(Rect, f64)>,
    /// 可选的窗口，从前到后。
    pub(super) windows: Vec<Rect>,
    /// 冻结的画面（BGRA，虚拟屏大小）。
    pub(super) shot: Vec<u32>,
    pub(super) back: Dib,
    pub(super) sel: Option<Rect>,
    pub(super) hover: Option<Rect>,
    pub(super) mode: Mode,
    pub(super) tool: Option<Tool>,
    pub(super) color: u32,
    pub(super) size: Size,
    pub(super) marks: Marks,
    /// 选区原图、已提交的标注、正在画的这一笔（都是选区大小的画布）；第一次用标注工具时建立。
    pub(super) base: Option<sk::Pixmap>,
    pub(super) committed: Option<sk::Pixmap>,
    pub(super) work: Option<sk::Pixmap>,
    /// `work` 的 BGRA，合成屏幕时用。
    pub(super) shown: Vec<u32>,
    pub(super) drawing: Option<Mark>,
    pub(super) drawn: Rect,
    pub(super) cursor: (i32, i32),
    /// Alt 切换的放大镜（标注时默认不显示）。
    pub(super) magnifier: bool,
    pub(super) hex: bool,
    pub(super) bar_hover: Option<Button>,
    /// 等配对的 UTF-16 高位代理（输入增补字符时）。
    pub(super) surrogate: Option<u16>,
    /// 文字输入框里的光标。
    pub(super) caret: model::Caret,
    /// 正在编辑或拖动的已有文字（在 `marks.items` 里的位置）；编辑期间不画原来那段。
    pub(super) editing: Option<usize>,
    /// 选中的矩形、椭圆或箭头（在 `marks.items` 里的位置），显示手柄。
    pub(super) selected: Option<usize>,
    pub(super) overlays: Vec<Rect>,
    pub(super) folder: Option<String>,
    pub(super) finish: Option<Finish>,
    pub(super) fonts: Vec<(i32, HFONT)>,
}

thread_local! {
    pub(super) static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
}

pub(super) fn with<R>(f: impl FnOnce(&mut Session) -> R) -> Option<R> {
    SESSION.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

impl Session {
    pub(super) fn monitor_at(&self, (x, y): (i32, i32)) -> (Rect, f64) {
        self.monitors.iter().copied().find(|(r, _)| r.contains((x, y))).or_else(|| self.monitors.first().copied()).unwrap_or((self.vr, 1.0))
    }

    pub(super) fn scale_at(&self, x: i32, y: i32) -> f64 {
        self.monitor_at((x, y)).1
    }

    /// 某处的逻辑像素换算成物理像素。
    pub(super) fn px_at(&self, x: i32, y: i32, v: f64) -> i32 {
        (v * self.scale_at(x, y)).round() as i32
    }

    pub(super) fn pick(&self, p: (i32, i32)) -> Option<Rect> {
        let (screen, _) = self.monitor_at(p);
        model::pick_window(&self.windows, p, &screen).or(Some(screen))
    }

    /// 选区所在显示器的缩放（标注粗细按它算）。
    pub(super) fn sel_scale(&self) -> f64 {
        self.sel.map_or(1.0, |r| self.scale_at(r.x + r.w / 2, r.y + r.h / 2))
    }

    pub(super) fn set_sel(&mut self, r: Option<Rect>) {
        let old = self.sel.unwrap_or_default();
        self.sel = r;
        // 选区变了，标注画布按新选区重建
        self.selected = None;
        self.base = None;
        self.committed = None;
        self.work = None;
        self.shown.clear();
        self.refresh(Some(old.union(&r.unwrap_or_default())));
    }

    pub(super) fn bar(&self) -> Option<model::Toolbar> {
        let sel = self.sel?;
        if matches!(self.mode, Mode::Selected | Mode::Drawing | Mode::Typing | Mode::MoveText { .. } | Mode::EditShape { .. }) {
            let (screen, scale) = self.monitor_at((sel.x + sel.w / 2, sel.bottom() - 1));
            Some(model::toolbar_layout(&sel, &screen, scale))
        } else {
            None
        }
    }

    pub(super) fn style(&self, bar: &model::Toolbar) -> Option<(model::StylePanel, Tool)> {
        // 没选工具但选中了图形：面板用来改这个图形
        let tool = self.tool.or_else(|| self.selected.and_then(|i| self.marks.items.get(i)).map(draw::mark_tool))?;
        let (screen, scale) = self.monitor_at((bar.rect.x, bar.rect.y));
        Some((model::style_layout(bar, &screen, scale, !matches!(tool, Tool::Mosaic | Tool::Blur)), tool))
    }

    pub(super) fn magnifier_visible(&self, bar: Option<&model::Toolbar>) -> bool {
        let over_bar = bar.is_some_and(|b| b.rect.contains(self.cursor));
        let busy = match self.mode {
            Mode::Idle | Mode::Pending { .. } | Mode::Selecting { .. } => true,
            Mode::Adjust { handle, .. } => handle != Handle::Move,
            Mode::Selected | Mode::Drawing | Mode::Typing | Mode::MoveText { .. } | Mode::EditShape { .. } => false,
        };
        !over_bar && (busy || self.magnifier)
    }

    /// 第一次用标注工具时建立画布。
    pub(super) fn ensure_canvas(&mut self) -> bool {
        if self.base.is_some() {
            return true;
        }
        let Some(sel) = self.sel else { return false };
        let local = Rect::new(sel.x - self.vr.x, sel.y - self.vr.y, sel.w, sel.h);
        let Some(base) = draw::crop(&self.shot, self.vr.w, local) else { return false };
        self.committed = Some(base.clone());
        self.work = Some(base.clone());
        self.shown = vec![0; (sel.w * sel.h) as usize];
        if let Some(work) = &self.work {
            draw::to_bgra(work, Rect::new(0, 0, sel.w, sel.h), &mut self.shown);
        }
        self.base = Some(base);
        true
    }

    /// 已提交的标注全部重画一遍（撤销、重做、提交新的一笔后）。
    pub(super) fn rerender(&mut self) {
        let (Some(sel), Some(base)) = (self.sel, self.base.as_ref()) else { return };
        let scale = self.sel_scale();
        let mut committed = base.clone();
        for (i, m) in self.marks.items.iter().enumerate() {
            if Some(i) == self.editing {
                continue;
            }
            draw::draw_mark(&mut committed, m, (sel.x, sel.y), scale);
        }
        let mut work = committed.clone();
        if let Some(m) = &self.drawing {
            draw::draw_mark(&mut work, m, (sel.x, sel.y), scale);
            // 之后只重画这一笔时，要连这次画的位置一起擦掉（拖动文字时原位置在这里）
            self.drawn = draw::mark_bounds(m, (sel.x, sel.y), scale);
        }
        draw::to_bgra(&work, Rect::new(0, 0, sel.w, sel.h), &mut self.shown);
        self.committed = Some(committed);
        self.work = Some(work);
        self.refresh(Some(sel));
    }

    /// 正在画的这一笔变了：只重画它前后覆盖的范围。
    pub(super) fn redraw_stroke(&mut self) {
        let (Some(sel), Some(m)) = (self.sel, self.drawing.clone()) else { return };
        let scale = self.sel_scale();
        let now = draw::mark_bounds(&m, (sel.x, sel.y), scale);
        let region = now.union(&self.drawn);
        self.drawn = now;
        let (Some(committed), Some(work)) = (self.committed.as_ref(), self.work.as_mut()) else { return };
        draw::copy_region(committed, work, region);
        draw::draw_mark(work, &m, (sel.x, sel.y), scale);
        draw::to_bgra(work, region, &mut self.shown);
        self.refresh(Some(Rect::new(region.x + sel.x, region.y + sel.y, region.w, region.h)));
    }

    /// 最终图像：有标注用标注后的画布，否则直接裁选区。
    pub(super) fn image(&self) -> Option<sk::Pixmap> {
        let sel = self.sel?;
        if let Some(c) = &self.committed {
            return Some(c.clone());
        }
        draw::crop(&self.shot, self.vr.w, Rect::new(sel.x - self.vr.x, sel.y - self.vr.y, sel.w, sel.h))
    }

    /// 快速保存的文件夹：动作里设置的，或“图片\Mousetroke”。
    pub(super) fn save_dir(&self) -> Option<String> {
        match &self.folder {
            Some(f) => Some(expand_env(f)),
            None => pictures_dir().map(|p| format!("{p}\\Mousetroke")),
        }
    }

    pub(super) fn remember(&self) {
        if let (Ok(mut last), Some(sel)) = (LAST.lock(), self.sel) {
            *last = Some(sel);
        }
    }

    // ---------------------------------------------------------------- 输入

    pub(super) fn on_move(&mut self, p: (i32, i32)) {
        self.cursor = p;
        let shift = key_down(VK_SHIFT.0);
        match self.mode {
            Mode::MoveText { .. } => return self.drag_text(p),
            Mode::EditShape { .. } => return self.drag_shape(p, shift),
            Mode::Idle => {
                let hover = self.pick(p);
                if hover != self.hover {
                    let old = self.hover.unwrap_or_default();
                    self.hover = hover;
                    self.refresh(Some(old.union(&hover.unwrap_or_default())));
                    return;
                }
            }
            Mode::Pending { start } => {
                let moved = (p.0 - start.0).abs().max((p.1 - start.1).abs());
                if moved >= self.px_at(p.0, p.1, 3.0) {
                    let old = self.hover.take().unwrap_or_default();
                    self.mode = Mode::Selecting { start };
                    self.sel = Some(Rect::from_points(start, self.clamp(p)));
                    self.refresh(Some(old.union(&self.sel.unwrap_or_default())));
                    return;
                }
            }
            Mode::Selecting { start } => {
                let old = self.sel.unwrap_or_default();
                let r = Rect::from_points(start, self.clamp(p));
                self.sel = Some(r);
                self.refresh(Some(old.union(&r)));
                return;
            }
            Mode::Adjust { handle, start, from } => {
                let r = model::drag(&from, handle, start, p, &self.vr);
                if Some(r) != self.sel {
                    let old = self.sel.unwrap_or_default();
                    self.sel = Some(r);
                    self.refresh(Some(old.union(&r)));
                    return;
                }
            }
            Mode::Drawing => {
                let sel = self.sel.unwrap_or(self.vr);
                let q = (p.0.clamp(sel.x, sel.right() - 1), p.1.clamp(sel.y, sel.bottom() - 1));
                if let Some(m) = self.drawing.as_mut() {
                    m.shape.update(q, shift);
                }
                self.redraw_stroke();
                return;
            }
            Mode::Selected | Mode::Typing => {
                let hover = self.bar().and_then(|b| b.buttons.iter().find(|(_, r)| r.contains(p)).map(|(b, _)| *b));
                if hover != self.bar_hover {
                    self.bar_hover = hover;
                }
            }
        }
        self.refresh(None);
    }

    pub(super) fn clamp(&self, p: (i32, i32)) -> (i32, i32) {
        (p.0.clamp(self.vr.x, self.vr.right() - 1), p.1.clamp(self.vr.y, self.vr.bottom() - 1))
    }

    pub(super) fn on_down(&mut self, p: (i32, i32)) {
        // 输入中：按住文字框是挪位置或放光标；点粗细、颜色改这段文字；
        // 点别处先把文字定下来，这一下不再开新的标注
        let typing = self.mode == Mode::Typing;
        if typing {
            if self.typing_rect().is_some_and(|r| r.contains(p)) {
                self.press_text(None, p);
                return;
            }
            if let Some((panel, _)) = self.bar().and_then(|bar| self.style(&bar)) {
                let size = panel.sizes.iter().find(|(_, r)| r.contains(p)).map(|(s, _)| *s);
                let color = panel.colors.iter().find(|(_, r)| r.contains(p)).map(|(c, _)| *c);
                if panel.rect.contains(p) {
                    self.size = size.unwrap_or(self.size);
                    self.color = color.unwrap_or(self.color);
                    self.restyle_text();
                    return;
                }
            }
            self.commit_text();
        }
        if let Some(bar) = self.bar() {
            if let Some((b, _)) = bar.buttons.iter().find(|(_, r)| r.contains(p)) {
                self.click(*b);
                return;
            }
            if let Some((panel, _)) = self.style(&bar) {
                if let Some((s, _)) = panel.sizes.iter().find(|(_, r)| r.contains(p)) {
                    self.size = *s;
                    self.restyle_shape();
                    self.refresh(None);
                    return;
                }
                if let Some((c, _)) = panel.colors.iter().find(|(_, r)| r.contains(p)) {
                    self.color = *c;
                    self.restyle_shape();
                    self.refresh(None);
                    return;
                }
                if panel.rect.contains(p) {
                    return;
                }
            }
            if bar.rect.contains(p) {
                return;
            }
        }
        if typing {
            return;
        }
        match self.mode {
            Mode::Idle => self.mode = Mode::Pending { start: p },
            Mode::Selected => {
                let Some(sel) = self.sel else { return };
                if self.press_shape(p) {
                    return;
                }
                if self.tool == Some(Tool::Text) {
                    match self.text_hit(p) {
                        Some(i) => self.press_text(Some(i), p),
                        None if sel.contains(p) => self.begin_text(p),
                        None => {}
                    }
                    return;
                }
                if let Some(tool) = self.tool {
                    if sel.contains(p) && self.ensure_canvas() {
                        self.drawing = Some(Mark { shape: Shape::start(tool, p), color: self.color, size: self.size });
                        self.drawn = Rect::default();
                        self.mode = Mode::Drawing;
                        self.redraw_stroke();
                    }
                    return;
                }
                if !self.marks.items.is_empty() {
                    return;
                }
                let grip = self.px_at(p.0, p.1, 6.0);
                match model::hit_handle(&sel, p, grip) {
                    Some(handle) => self.mode = Mode::Adjust { handle, start: p, from: sel },
                    None => {
                        // 选区外按下：重新框选
                        self.set_sel(None);
                        self.mode = Mode::Pending { start: p };
                        self.hover = self.pick(p);
                    }
                }
                self.refresh(None);
            }
            _ => {}
        }
    }

    pub(super) fn on_up(&mut self, p: (i32, i32)) {
        match self.mode {
            Mode::MoveText { .. } => self.release_text(p),
            Mode::Pending { .. } => {
                let r = self.hover.or_else(|| self.pick(p));
                self.hover = None;
                self.mode = Mode::Selected;
                self.set_sel(r);
            }
            Mode::Selecting { .. } | Mode::Adjust { .. } => {
                self.mode = Mode::Selected;
                let sel = self.sel;
                self.set_sel(sel);
            }
            Mode::Drawing => {
                self.mode = Mode::Selected;
                if let Some(m) = self.drawing.take() {
                    if m.shape.is_visible() {
                        self.marks.push(m);
                        // 新画的矩形、椭圆、箭头直接选中，马上能调
                        self.selected = Some(self.marks.items.len() - 1).filter(|i| model::is_editable(&self.marks.items[*i].shape));
                    }
                }
                self.rerender();
            }
            Mode::EditShape { .. } => self.release_shape(),
            _ => {}
        }
    }

    pub(super) fn on_right(&mut self) {
        match self.mode {
            // 右键放弃正在输入的文字（编辑已有文字时恢复原样）
            Mode::Typing | Mode::MoveText { .. } => self.cancel_text(),
            Mode::Drawing => {
                self.drawing = None;
                self.mode = Mode::Selected;
                self.rerender();
            }
            Mode::EditShape { .. } => self.cancel_shape_drag(),
            Mode::Selected if self.selected.is_some() => self.select_shape(None),
            Mode::Selected if self.tool.is_some() => {
                self.tool = None;
                self.refresh(None);
            }
            Mode::Selected | Mode::Adjust { .. } | Mode::Selecting { .. } => {
                // 有选区时右键先取消选区，回到选窗口
                self.marks = Marks::default();
                self.mode = Mode::Idle;
                self.bar_hover = None;
                self.hover = self.pick(self.cursor);
                self.set_sel(None);
            }
            Mode::Idle | Mode::Pending { .. } => self.finish = Some(Finish::Cancel),
        }
    }

    pub(super) fn click(&mut self, b: Button) {
        match b {
            Button::Tool(t) => {
                self.tool = if self.tool == Some(t) { None } else { Some(t) };
                self.select_shape(None);
            }
            Button::Undo => self.undo(false),
            Button::Redo => self.undo(true),
            Button::Close => self.finish = Some(Finish::Cancel),
            Button::Save => self.finish = Some(if key_down(VK_SHIFT.0) { Finish::QuickSave } else { Finish::SaveAs }),
            Button::Copy => self.finish = Some(Finish::Copy),
        }
    }

    pub(super) fn on_key(&mut self, vk: u16, repeat: bool) {
        let ctrl = key_down(VK_CONTROL.0);
        // 输入文字时单键快捷键暂停：字符、Esc、回车、退格走 WM_CHAR，光标键等在这里
        match self.mode {
            Mode::Typing => return self.on_text_key(vk, ctrl),
            Mode::MoveText { .. } | Mode::EditShape { .. } => return,
            _ => {}
        }
        let shift = key_down(VK_SHIFT.0);
        let has_sel = self.sel.is_some() && self.mode == Mode::Selected;
        let bar = self.bar();
        let mag = self.magnifier_visible(bar.as_ref());
        match vk {
            // 选中图形时 Esc 先取消选中，Delete 删掉它
            0x1B if self.selected.is_some() => self.select_shape(None),
            0x2E if self.selected.is_some() => self.delete_shape(),
            0x1B => self.finish = Some(Finish::Cancel),
            0x0D if has_sel => self.finish = Some(Finish::Copy),
            0x43 if ctrl && has_sel => self.finish = Some(Finish::Copy),
            0x43 if !ctrl && mag => {
                let (x, y) = self.cursor;
                if self.vr.contains((x, y)) {
                    let rgb = self.shot[((y - self.vr.y) * self.vr.w + x - self.vr.x) as usize] & 0xFF_FFFF;
                    let text = model::color_text(rgb, self.hex);
                    crate::input::set_clipboard_text(&text);
                    mousetroke_engine::push_toast(tf(keys::SNIP_COLOR_COPIED, &[("color", &text)]), 1600);
                }
            }
            0x53 if ctrl && has_sel => self.finish = Some(if shift { Finish::QuickSave } else { Finish::SaveAs }),
            0x41 if ctrl => {
                let (screen, _) = self.monitor_at(self.cursor);
                self.reset_marks();
                self.mode = Mode::Selected;
                self.hover = None;
                self.set_sel(Some(screen));
            }
            0x52 if !ctrl => {
                if let Some(last) = LAST.lock().ok().and_then(|l| *l).and_then(|r| r.intersect(&self.vr)) {
                    self.reset_marks();
                    self.mode = Mode::Selected;
                    self.hover = None;
                    self.set_sel(Some(last));
                }
            }
            0x5A if ctrl => self.undo(false),
            0x59 if ctrl => self.undo(true),
            // WASD：光标移动 1 像素
            0x57 | 0x41 | 0x53 | 0x44 if !ctrl => {
                let (dx, dy) = match vk {
                    0x57 => (0, -1),
                    0x53 => (0, 1),
                    0x41 => (-1, 0),
                    _ => (1, 0),
                };
                unsafe {
                    let _ = SetCursorPos(self.cursor.0 + dx, self.cursor.1 + dy);
                }
            }
            0x25..=0x28 if has_sel && self.tool.is_none() && self.marks.items.is_empty() => {
                let dir = match vk {
                    0x25 => (-1, 0),
                    0x26 => (0, -1),
                    0x27 => (1, 0),
                    _ => (0, 1),
                };
                let kind = if ctrl { Nudge::Grow } else if shift { Nudge::Shrink } else { Nudge::Move };
                if let Some(sel) = self.sel {
                    self.set_sel(Some(model::nudge(&sel, kind, dir, &self.vr)));
                }
            }
            0x10 if !repeat && mag => {
                self.hex = !self.hex;
                self.refresh(None);
            }
            _ => {}
        }
    }

    /// 撤销或重做（`redo`）。下标会变，先取消选中。
    fn undo(&mut self, redo: bool) {
        self.selected = None;
        if if redo { self.marks.redo() } else { self.marks.undo() } {
            self.rerender();
        } else {
            self.refresh(None);
        }
    }

    pub(super) fn reset_marks(&mut self) {
        self.selected = None;
        self.marks = Marks::default();
        self.drawing = None;
        self.tool = None;
    }

    pub(super) fn on_wheel(&mut self, up: bool) {
        if self.tool.is_some() || self.selected.is_some() {
            self.size = self.size.step(up);
            if self.mode == Mode::Typing {
                self.restyle_text();
            } else {
                self.restyle_shape();
                self.refresh(None);
            }
        }
    }

    pub(super) fn cursor_for(&self, p: (i32, i32)) -> PCWSTR {
        if let Some(bar) = self.bar() {
            if bar.rect.contains(p) || self.style(&bar).is_some_and(|(s, _)| s.rect.contains(p)) {
                return IDC_ARROW;
            }
        }
        if let Some(c) = self.shape_cursor(p) {
            return c;
        }
        match (self.mode, self.sel) {
            (Mode::MoveText { moved: true, .. } | Mode::EditShape { handle: None, moved: true, .. }, _) => IDC_SIZEALL,
            (Mode::Selected | Mode::Typing, Some(_)) if self.tool == Some(Tool::Text) && self.text_hit(p).is_some() => IDC_SIZEALL,
            (Mode::Selected | Mode::Typing, Some(sel)) if self.tool == Some(Tool::Text) && sel.contains(p) => IDC_IBEAM,
            (Mode::Selected, Some(sel)) if self.tool.is_none() && self.marks.items.is_empty() => {
                match model::hit_handle(&sel, p, self.px_at(p.0, p.1, 6.0)) {
                    Some(Handle::Move) => IDC_SIZEALL,
                    Some(Handle::N | Handle::S) => IDC_SIZENS,
                    Some(Handle::E | Handle::W) => IDC_SIZEWE,
                    Some(Handle::NW | Handle::SE) => IDC_SIZENWSE,
                    Some(Handle::NE | Handle::SW) => IDC_SIZENESW,
                    None => IDC_CROSS,
                }
            }
            (Mode::Adjust { handle: Handle::Move, .. }, _) => IDC_SIZEALL,
            _ => IDC_CROSS,
        }
    }
}

pub(super) fn key_down(vk: u16) -> bool {
    unsafe { GetKeyState(vk as i32) < 0 }
}

pub(super) fn button_tip(b: Button) -> String {
    t(match b {
        Button::Tool(Tool::Rect) => keys::SNIP_TOOL_RECT,
        Button::Tool(Tool::Ellipse) => keys::SNIP_TOOL_ELLIPSE,
        Button::Tool(Tool::Arrow) => keys::SNIP_TOOL_ARROW,
        Button::Tool(Tool::Pen) => keys::SNIP_TOOL_PEN,
        Button::Tool(Tool::Marker) => keys::SNIP_TOOL_MARKER,
        Button::Tool(Tool::Mosaic) => keys::SNIP_TOOL_MOSAIC,
        Button::Tool(Tool::Blur) => keys::SNIP_TOOL_BLUR,
        Button::Tool(Tool::Text) => keys::SNIP_TOOL_TEXT,
        Button::Undo => keys::SNIP_UNDO,
        Button::Redo => keys::SNIP_REDO,
        Button::Close => keys::SNIP_CLOSE,
        Button::Save => keys::SNIP_SAVE,
        Button::Copy => keys::SNIP_COPY,
    })
    .to_string()
}
