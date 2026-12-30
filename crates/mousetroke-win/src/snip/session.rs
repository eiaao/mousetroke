//! 截图会话：状态、选区、鼠标键盘。标注的画布与编辑在 `edit`。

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
    /// 按住一笔：`index` 是已有的标注（`None` 是正在输入的文字），`grip` 是手柄（`None` 是整体移动）。
    /// 拖动就挪位置或改大小，原地松开是单击。
    Grab { index: Option<usize>, grip: Option<Grip>, start: (i32, i32), moved: bool },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Finish {
    Cancel,
    Copy,
    SaveAs,
    QuickSave,
    /// 识别选区里的文字并复制。
    Ocr,
    /// 把截图钉在屏幕上。
    Pin,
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
    /// 第一次标注时建立的选区画布。
    pub(super) canvas: Option<Canvas>,
    /// 正在画、输入或拖动的这一笔，和它上次画到的范围（画布坐标）。
    pub(super) drawing: Option<Mark>,
    pub(super) drawn: Rect,
    /// 正在编辑或拖动的已有标注（在 `marks.items` 里的位置）；期间不画原来那笔。
    pub(super) editing: Option<usize>,
    /// 选中的矩形、椭圆或箭头，显示手柄。
    pub(super) selected: Option<usize>,
    /// 按住时那一笔原来的样子。
    pub(super) grabbed: Option<Mark>,
    pub(super) caret: Caret,
    /// 等配对的 UTF-16 高位代理（输入增补字符时）。
    pub(super) surrogate: Option<u16>,
    pub(super) cursor: (i32, i32),
    /// Alt 切换的放大镜（标注时默认不显示）。
    pub(super) magnifier: bool,
    pub(super) hex: bool,
    pub(super) bar_hover: Option<Button>,
    /// 上一帧画出的浮层，用来只重画变了的部分。
    pub(super) overlays: Vec<Overlay>,
    pub(super) folder: Option<String>,
    pub(super) finish: Option<Finish>,
    pub(super) fonts: Vec<(i32, HFONT)>,
    /// 识别文字、交给大模型的动作：复制（回车、双击）改为做这件事。
    pub(super) job: Option<Job>,
    /// 选好区域就直接做这件事（钉住、复制），不显示工具条。
    pub(super) instant: Option<Finish>,
}

impl Drop for Session {
    fn drop(&mut self) {
        for (_, f) in &self.fonts {
            unsafe {
                let _ = DeleteObject((*f).into());
            }
        }
    }
}

thread_local! {
    pub(super) static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
}

/// 在窗口过程里取会话；对话框等重入时借不到就跳过。
pub(super) fn with<R>(f: impl FnOnce(&mut Session) -> R) -> Option<R> {
    SESSION.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

pub(super) fn key_down(vk: u16) -> bool {
    unsafe { GetKeyState(vk as i32) < 0 }
}

impl Session {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(hwnd: HWND, vr: Rect, monitors: Vec<(Rect, f64)>, windows: Vec<Rect>, shot: Vec<u32>, back: Dib, sel: Option<Rect>, folder: Option<String>, job: Option<Job>, instant: Option<Finish>) -> Self {
        let mut p = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut p);
        }
        let mode = if sel.is_some() { Mode::Selected } else { Mode::Idle };
        Session {
            hwnd,
            vr,
            monitors,
            windows,
            shot,
            back,
            sel,
            mode,
            folder,
            hover: None,
            tool: None,
            color: COLORS[0],
            size: Size::MEDIUM,
            marks: Marks::default(),
            canvas: None,
            drawing: None,
            drawn: Rect::default(),
            editing: None,
            selected: None,
            grabbed: None,
            caret: Caret::default(),
            surrogate: None,
            cursor: (p.x, p.y),
            magnifier: false,
            hex: true,
            bar_hover: None,
            overlays: Vec::new(),
            finish: None,
            fonts: Vec::new(),
            job,
            instant,
        }
    }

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

    /// 换选区：标注画布按新选区重建。
    /// 只在还没有标注时换选区，撤销重做记录跟着画布一起清掉。
    pub(super) fn set_sel(&mut self, r: Option<Rect>) {
        let old = self.sel.unwrap_or_default();
        self.sel = r;
        if self.instant.is_some() && r.is_some() {
            self.finish = self.instant;
            return;
        }
        self.selected = None;
        self.canvas = None;
        self.marks = Marks::default();
        self.refresh(Some(old.union(&r.unwrap_or_default())));
    }

    /// 选好区域、清掉标注（Ctrl+A、R）。
    fn reselect(&mut self, r: Rect) {
        self.drawing = None;
        self.tool = None;
        self.mode = Mode::Selected;
        self.hover = None;
        self.set_sel(Some(r));
    }

    /// 有选区、不在框选时显示工具条。
    pub(super) fn bar(&self) -> Option<model::Toolbar> {
        let sel = self.sel.filter(|_| !matches!(self.mode, Mode::Idle | Mode::Pending { .. } | Mode::Selecting { .. } | Mode::Adjust { .. }))?;
        let (screen, scale) = self.monitor_at((sel.x + sel.w / 2, sel.bottom() - 1));
        Some(model::toolbar_layout(&sel, &screen, scale))
    }

    /// 粗细颜色面板：选了工具时显示；没选工具但选中了图形时用来改这个图形。
    pub(super) fn style(&self, bar: &model::Toolbar) -> Option<(model::StylePanel, Tool)> {
        let tool = self.tool.or_else(|| self.selected.and_then(|i| self.marks.items.get(i)).map(|m| m.tool))?;
        let (screen, scale) = self.monitor_at((bar.rect.x, bar.rect.y));
        Some((model::style_layout(bar, &screen, scale, !matches!(tool, Tool::Mosaic | Tool::Blur)), tool))
    }

    pub(super) fn magnifier_visible(&self, bar: Option<&model::Toolbar>) -> bool {
        let busy = match self.mode {
            Mode::Idle | Mode::Pending { .. } | Mode::Selecting { .. } => true,
            Mode::Adjust { handle, .. } => handle != Handle::MOVE,
            _ => false,
        };
        !bar.is_some_and(|b| b.rect.contains(self.cursor)) && (busy || self.magnifier)
    }

    /// 最终图像：有标注用标注后的画布，否则直接裁选区。
    pub(super) fn image(&self) -> Option<sk::Pixmap> {
        self.canvas.as_ref().map(|c| c.committed.clone()).or_else(|| self.original())
    }

    /// 选区的原图（不含标注）。
    pub(super) fn original(&self) -> Option<sk::Pixmap> {
        let sel = self.sel?;
        draw::crop(&self.shot, self.vr.w, Rect::new(sel.x - self.vr.x, sel.y - self.vr.y, sel.w, sel.h))
    }

    /// 交给动作处理的画面。发给大模型的是标注后的：打了码的内容不能传出去；本机识别用原图，标注不碍事。
    pub(super) fn to_read(&self) -> Option<sk::Pixmap> {
        match &self.job {
            Some(Job::Ask { .. } | Job::Read { engine: OcrEngine::Llm, .. }) => self.image(),
            _ => self.original(),
        }
    }

    /// 快速保存的文件夹：动作里设置的，或“图片\Mousetroke”。
    pub(super) fn save_dir(&self) -> Option<String> {
        match &self.folder {
            Some(f) => Some(crate::input::expand_environment(f)),
            None => pictures_dir().map(|p| format!("{p}\\Mousetroke")),
        }
    }

    // ---------------------------------------------------------------- 鼠标

    pub(super) fn on_move(&mut self, p: (i32, i32)) {
        self.cursor = p;
        let old = self.sel.unwrap_or_default();
        match self.mode {
            Mode::Grab { .. } => return self.drag_grab(p, key_down(VK_SHIFT.0)),
            Mode::Drawing => {
                let sel = self.sel.unwrap_or(self.vr);
                if let Some(m) = self.drawing.as_mut() {
                    m.update(sel.clamp_point(p), key_down(VK_SHIFT.0));
                }
                return self.redraw_stroke();
            }
            Mode::Idle => {
                let hover = self.pick(p);
                if hover != self.hover {
                    let before = std::mem::replace(&mut self.hover, hover);
                    return self.refresh_changed(before.unwrap_or_default(), hover.unwrap_or_default());
                }
            }
            Mode::Pending { start } if (p.0 - start.0).abs().max((p.1 - start.1).abs()) >= self.px_at(p.0, p.1, 3.0) => {
                let hover = self.hover.take().unwrap_or_default();
                self.mode = Mode::Selecting { start };
                let r = Rect::from_points(start, self.vr.clamp_point(p));
                self.sel = Some(r);
                return self.refresh_changed(hover, r);
            }
            Mode::Selecting { start } => {
                let r = Rect::from_points(start, self.vr.clamp_point(p));
                self.sel = Some(r);
                return self.refresh_changed(old, r);
            }
            Mode::Adjust { handle, start, from } => {
                let r = model::drag(&from, handle, start, p, &self.vr);
                self.sel = Some(r);
                return self.refresh_changed(old, r);
            }
            _ => self.bar_hover = self.bar().and_then(|b| b.buttons.iter().find(|(_, r)| r.contains(p)).map(|(b, _)| *b)),
        }
        self.refresh(None);
    }

    pub(super) fn on_down(&mut self, p: (i32, i32)) {
        let typing = self.mode == Mode::Typing;
        // 输入中按住文字框：拖动挪位置，原地松开放光标
        if typing && self.typing_rect().is_some_and(|r| r.contains(p)) {
            return self.grab(None, None, p);
        }
        let bar = self.bar();
        if let Some((panel, _)) = bar.as_ref().and_then(|b| self.style(b)).filter(|(panel, _)| panel.rect.contains(p)) {
            self.size = panel.sizes.iter().find(|(_, r)| r.contains(p)).map_or(self.size, |(s, _)| *s);
            self.color = panel.colors.iter().find(|(_, r)| r.contains(p)).map_or(self.color, |(c, _)| *c);
            return self.restyle();
        }
        // 输入中点别处：先把文字定下来，这一下不再开新的标注
        self.commit_text();
        if let Some(bar) = bar {
            if let Some((b, _)) = bar.buttons.iter().find(|(_, r)| r.contains(p)) {
                return self.click(*b);
            }
            if bar.rect.contains(p) {
                return;
            }
        }
        if typing {
            return;
        }
        let sel = match self.mode {
            Mode::Idle => return self.mode = Mode::Pending { start: p },
            Mode::Selected => self.sel.unwrap_or_default(),
            _ => return,
        };
        if let Some((i, grip)) = self.mark_at(p) {
            if self.tool != Some(Tool::Text) {
                self.select(Some(i));
            }
            return self.grab(Some(i), grip, p);
        }
        if self.selected.is_some() {
            self.select(None);
        }
        match self.tool {
            Some(tool) if sel.contains(p) => self.begin(tool, p),
            None if self.marks.items.is_empty() => {
                match model::hit_handle(&sel, p, self.px_at(p.0, p.1, 6.0)) {
                    Some(handle) => self.mode = Mode::Adjust { handle, start: p, from: sel },
                    // 选区外按下：重新框选
                    None => {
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
            Mode::Grab { .. } => self.release_grab(p),
            Mode::Drawing => self.end_stroke(),
            // 选区没变（原地单击）：不重建画布，撤销重做记录留着
            Mode::Adjust { from, .. } if self.sel == Some(from) => {
                self.mode = Mode::Selected;
                self.refresh(None);
            }
            Mode::Pending { .. } | Mode::Selecting { .. } | Mode::Adjust { .. } => {
                let r = if matches!(self.mode, Mode::Pending { .. }) { self.hover.take().or_else(|| self.pick(p)) } else { self.sel };
                self.mode = Mode::Selected;
                self.set_sel(r);
            }
            _ => {}
        }
    }

    /// 双击选区（没选工具、没选中图形）：复制并退出；其余当成单击。
    pub(super) fn on_double(&mut self, p: (i32, i32)) {
        if self.mode == Mode::Selected && self.tool.is_none() && self.selected.is_none() && self.sel.is_some_and(|r| r.contains(p)) && !self.over_bar(p) {
            self.finish = Some(self.copy());
        } else {
            self.on_down(p);
        }
    }

    /// 右键一层层退：放弃正在画、输入或拖动的，取消选中，放下工具，取消选区，最后退出。
    pub(super) fn on_right(&mut self) {
        match self.mode {
            Mode::Typing | Mode::Drawing => self.cancel_text(),
            Mode::Grab { .. } => self.cancel_grab(),
            Mode::Selected if self.selected.is_some() => self.select(None),
            Mode::Selected if self.tool.is_some() => {
                self.tool = None;
                self.refresh(None);
            }
            Mode::Idle | Mode::Pending { .. } => self.finish = Some(Finish::Cancel),
            _ => {
                self.mode = Mode::Idle;
                self.bar_hover = None;
                self.hover = self.pick(self.cursor);
                self.set_sel(None);
            }
        }
    }

    pub(super) fn click(&mut self, b: Button) {
        match b {
            Button::Tool(t) => {
                self.tool = if self.tool == Some(t) { None } else { Some(t) };
                self.select(None);
            }
            Button::Undo | Button::Redo => self.undo(b == Button::Redo),
            Button::Close => self.finish = Some(Finish::Cancel),
            Button::Save => self.finish = Some(if key_down(VK_SHIFT.0) { Finish::QuickSave } else { Finish::SaveAs }),
            Button::Pin => self.finish = Some(Finish::Pin),
            Button::Ocr => self.finish = Some(Finish::Ocr),
            Button::Copy => self.finish = Some(Finish::Copy),
        }
    }

    /// 回车、双击、Ctrl+C：识别文字动作里是识别，否则复制图片。
    fn copy(&self) -> Finish {
        if self.job.is_some() {
            Finish::Ocr
        } else {
            Finish::Copy
        }
    }

    pub(super) fn on_wheel(&mut self, up: bool) {
        // 拖动中不改：松手时会按拖动前的样子写回
        if matches!(self.mode, Mode::Grab { .. }) {
            return;
        }
        if self.tool.is_some() || self.selected.is_some() {
            self.size = self.size.step(up);
            self.restyle();
        }
    }

    // ---------------------------------------------------------------- 键盘

    pub(super) fn on_key(&mut self, vk: u16, repeat: bool) {
        let (ctrl, shift) = (key_down(VK_CONTROL.0), key_down(VK_SHIFT.0));
        // 输入文字时单键快捷键暂停：字符、Esc、回车、退格走 WM_CHAR，光标键等在这里；拖动时不响应
        match self.mode {
            Mode::Typing => return self.on_text_key(vk, ctrl),
            Mode::Grab { .. } => return,
            _ => {}
        }
        let has_sel = self.sel.is_some() && self.mode == Mode::Selected;
        let mag = self.magnifier_visible(self.bar().as_ref());
        let dir = match vk {
            0x25 | 0x41 => (-1, 0),
            0x26 | 0x57 => (0, -1),
            0x27 | 0x44 => (1, 0),
            _ => (0, 1),
        };
        match vk {
            // 选中图形时 Esc 先取消选中，Delete 删掉它
            0x1B if self.selected.is_some() => self.select(None),
            0x2E if self.selected.is_some() => self.delete_selected(),
            0x1B => self.finish = Some(Finish::Cancel),
            0x0D if has_sel => self.finish = Some(self.copy()),
            0x43 if ctrl && has_sel => self.finish = Some(self.copy()),
            0x54 if ctrl && has_sel => self.finish = Some(Finish::Ocr),
            0x72 if has_sel => self.finish = Some(Finish::Pin),
            0x43 if !ctrl && mag && self.vr.contains(self.cursor) => {
                let text = model::color_text(self.pixel(self.cursor), self.hex);
                crate::input::set_clipboard_text(&text);
                mousetroke_engine::push_toast(tf(keys::SNIP_COLOR_COPIED, &[("color", &text)]), 1600);
            }
            0x53 if ctrl && has_sel => self.finish = Some(if shift { Finish::QuickSave } else { Finish::SaveAs }),
            0x41 if ctrl => self.reselect(self.monitor_at(self.cursor).0),
            0x52 if !ctrl => {
                if let Some(last) = LAST.lock().ok().and_then(|l| *l).and_then(|r| r.intersect(&self.vr)) {
                    self.reselect(last);
                }
            }
            0x5A | 0x59 if ctrl => self.undo(vk == 0x59),
            // WASD：光标移动 1 像素
            0x57 | 0x41 | 0x53 | 0x44 if !ctrl => unsafe {
                let _ = SetCursorPos(self.cursor.0 + dir.0, self.cursor.1 + dir.1);
            },
            // 方向键微调选区：Ctrl 往外扩，Shift 往里收
            0x25..=0x28 if has_sel && self.tool.is_none() && self.marks.items.is_empty() => {
                let kind = if ctrl { Nudge::Grow } else if shift { Nudge::Shrink } else { Nudge::Move };
                let r = self.sel.map(|s| model::nudge(&s, kind, dir, &self.vr));
                if r != self.sel {
                    self.set_sel(r);
                }
            }
            0x10 if !repeat && mag => {
                self.hex = !self.hex;
                self.refresh(None);
            }
            _ => {}
        }
    }

    /// 鼠标在工具条或粗细颜色面板上。
    fn over_bar(&self, p: (i32, i32)) -> bool {
        self.bar().is_some_and(|b| b.rect.contains(p) || self.style(&b).is_some_and(|(s, _)| s.rect.contains(p)))
    }

    pub(super) fn cursor_for(&self, p: (i32, i32)) -> PCWSTR {
        if self.over_bar(p) {
            return IDC_ARROW;
        }
        let text_tool = self.tool == Some(Tool::Text);
        match (self.mode, self.sel) {
            (Mode::Grab { grip, moved: true, .. }, _) => handle_cursor(match grip {
                Some(Grip::Box(h)) => h,
                _ => Handle::MOVE,
            }),
            (Mode::Adjust { handle: Handle::MOVE, .. }, _) => IDC_SIZEALL,
            (Mode::Selected | Mode::Typing, Some(sel)) => match self.mark_at(p) {
                Some((_, Some(Grip::Box(h)))) => handle_cursor(h),
                Some(_) => IDC_SIZEALL,
                None if text_tool && sel.contains(p) => IDC_IBEAM,
                None if self.mode == Mode::Selected && self.tool.is_none() && self.marks.items.is_empty() => model::hit_handle(&sel, p, self.px_at(p.0, p.1, 6.0)).map_or(IDC_CROSS, handle_cursor),
                None => IDC_CROSS,
            },
            _ => IDC_CROSS,
        }
    }
}

/// 拖动某个部位时的光标。
pub(super) fn handle_cursor(Handle(x, y): Handle) -> PCWSTR {
    match x * y {
        _ if x == y && x == 0 => IDC_SIZEALL,
        1 => IDC_SIZENWSE,
        -1 => IDC_SIZENESW,
        _ if x == 0 => IDC_SIZENS,
        _ => IDC_SIZEWE,
    }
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
        Button::Pin => keys::SNIP_PIN,
        Button::Ocr => keys::SNIP_OCR,
        Button::Save => keys::SNIP_SAVE,
        Button::Copy => keys::SNIP_COPY,
    })
    .to_string()
}
