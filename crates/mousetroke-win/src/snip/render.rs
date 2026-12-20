//! 屏幕绘制：底图（选区外压暗）与浮层（边框、手柄、尺寸、工具条、面板、提示、放大镜）。

use super::*;

/// 浮层：每一帧按状态重新算出来；位置用来确定重画范围。
pub(super) enum Overlay {
    Frame(Rect),
    Handles(Rect),
    /// 选中图形的手柄小方块。
    ShapeHandles(Vec<Rect>),
    Label(Rect, String),
    Toolbar(model::Toolbar),
    Style(model::StylePanel, Tool),
    Magnifier(Rect, (i32, i32)),
    /// 正在输入的文字框和末尾光标（屏幕坐标：框、光标顶点、光标高度）。
    TextBox(Rect, (i32, i32), i32),
}

impl Overlay {
    pub(super) fn bounds(&self, s: &Session) -> Rect {
        match self {
            Overlay::Frame(r) => r.inflate(s.px_at(r.x, r.y, 2.0) + 1),
            Overlay::Handles(r) => r.inflate(s.px_at(r.x, r.y, 5.0) + 1),
            Overlay::ShapeHandles(hs) => hs.iter().fold(Rect::default(), |a, h| a.union(&h.inflate(1))),
            Overlay::Label(r, _) | Overlay::Magnifier(r, _) => *r,
            Overlay::TextBox(r, (x, y), h) => r.inflate(1).union(&Rect::new(*x - 2, *y, 4, *h)),
            Overlay::Toolbar(tb) => tb.rect,
            Overlay::Style(p, _) => p.rect,
        }
    }
}

impl Session {
    /// 当前要显示的浮层。
    pub(super) fn layout(&mut self) -> Vec<Overlay> {
        let mut out = Vec::new();
        let lit = match self.mode {
            Mode::Idle | Mode::Pending { .. } => self.hover,
            _ => self.sel,
        };
        if let Some(r) = lit {
            out.push(Overlay::Frame(r));
            let s = self.scale_at(r.x, r.y);
            let text = format!("{} × {}", r.w, r.h);
            let size = self.text_size(&text, s);
            let pad = (6.0 * s) as i32;
            let (w, h) = (size.0 + 2 * pad, size.1 + pad);
            let (screen, _) = self.monitor_at((r.x, r.y));
            let y = if r.y - h - (4.0 * s) as i32 >= screen.y { r.y - h - (4.0 * s) as i32 } else { r.y + (4.0 * s) as i32 };
            let label = Rect::new(r.x.max(screen.x), y, w, h).clamp_into(&screen);
            out.push(Overlay::Label(label, text));
        }
        if self.mode == Mode::Selected && self.tool.is_none() && self.marks.items.is_empty() {
            if let Some(r) = self.sel {
                out.push(Overlay::Handles(r));
            }
        }
        let bar = self.bar();
        if let Some(bar) = &bar {
            if let Some((panel, tool)) = self.style(bar) {
                out.push(Overlay::Style(panel, tool));
            }
            if let Some(b) = self.bar_hover {
                if let Some((_, r)) = bar.buttons.iter().find(|(x, _)| *x == b) {
                    let text = button_tip(b);
                    let s = self.scale_at(r.x, r.y);
                    let size = self.text_size(&text, s);
                    let pad = (6.0 * s) as i32;
                    let (w, h) = (size.0 + 2 * pad, size.1 + pad);
                    let (screen, _) = self.monitor_at((r.x, r.y));
                    let y = if bar.above { bar.rect.y - h - (4.0 * s) as i32 } else { bar.rect.bottom() + (4.0 * s) as i32 };
                    let y = if self.tool.is_some() && !bar.above { y + (44.0 * s) as i32 } else if self.tool.is_some() { y - (44.0 * s) as i32 } else { y };
                    out.push(Overlay::Label(Rect::new(r.x + r.w / 2 - w / 2, y, w, h).clamp_into(&screen), text));
                }
            }
            out.push(Overlay::Toolbar(bar.clone()));
        }
        if self.magnifier_visible(bar.as_ref()) {
            let (screen, s) = self.monitor_at(self.cursor);
            let zoom = (8.0 * s).round() as i32;
            let (w, h) = (15 * zoom + 2, 11 * zoom + 2 + (44.0 * s) as i32);
            let off = (20.0 * s) as i32;
            let mut x = self.cursor.0 + off;
            let mut y = self.cursor.1 + off;
            if x + w > screen.right() {
                x = self.cursor.0 - off - w;
            }
            if y + h > screen.bottom() {
                y = self.cursor.1 - off - h;
            }
            out.push(Overlay::Magnifier(Rect::new(x, y, w, h).clamp_into(&screen), self.cursor));
        }
        let handles = self.shape_handle_rects();
        if !handles.is_empty() {
            out.push(Overlay::ShapeHandles(handles));
        }
        if let Some(caret) = self.text_box() {
            out.push(caret);
        }
        out
    }

    /// 重画：`content` 是底图有变化的范围；浮层新旧位置都一起重画。
    pub(super) fn refresh(&mut self, content: Option<Rect>) {
        let overlays = self.layout();
        let mut dirty: Vec<Rect> = std::mem::take(&mut self.overlays);
        let now: Vec<Rect> = overlays.iter().map(|o| o.bounds(self)).collect();
        dirty.extend(now.iter().copied());
        if let Some(c) = content {
            dirty.push(c);
        }
        self.overlays = now;
        let dirty: Vec<Rect> = dirty.iter().filter_map(|r| r.intersect(&self.vr)).collect();
        for r in &dirty {
            self.compose(*r);
        }
        for o in &overlays {
            unsafe { self.draw_overlay(o) };
        }
        for r in &dirty {
            let rc = RECT { left: r.x - self.vr.x, top: r.y - self.vr.y, right: r.right() - self.vr.x, bottom: r.bottom() - self.vr.y };
            unsafe {
                let _ = InvalidateRect(Some(self.hwnd), Some(&rc), false);
            }
        }
    }

    /// 底图：选区（或悬停的窗口）里是原样或标注后的画面，外面压暗。
    pub(super) fn compose(&mut self, r: Rect) {
        let lit = match self.mode {
            Mode::Idle | Mode::Pending { .. } => self.hover,
            _ => self.sel,
        };
        let marked = self.sel.filter(|_| !self.shown.is_empty());
        let (vw, vx, vy) = (self.vr.w, self.vr.x, self.vr.y);
        let px = self.back.px();
        for y in r.y..r.bottom() {
            let row = ((y - vy) * vw) as usize;
            for x in r.x..r.right() {
                let i = row + (x - vx) as usize;
                let p = self.shot[i];
                px[i] = if lit.is_some_and(|l| l.contains((x, y))) {
                    match marked {
                        Some(m) if m.contains((x, y)) => self.shown[((y - m.y) * m.w + (x - m.x)) as usize],
                        _ => p,
                    }
                } else {
                    0xFF00_0000 | (p >> 1) & 0x007F_7F7F
                };
            }
        }
    }

    pub(super) fn font(&mut self, px: i32) -> HFONT {
        if let Some((_, f)) = self.fonts.iter().find(|(s, _)| *s == px) {
            return *f;
        }
        let face: Vec<u16> = mousetroke_core::i18n::ui_font(mousetroke_core::i18n::lang()).encode_utf16().chain([0]).collect();
        let f = unsafe { CreateFontW(-px, 0, 0, 0, 400, 0, 0, 0, FONT_CHARSET(1), FONT_OUTPUT_PRECISION(0), FONT_CLIP_PRECISION(0), FONT_QUALITY(5), 0, PCWSTR(face.as_ptr())) };
        self.fonts.push((px, f));
        f
    }

    pub(super) fn text_size(&mut self, text: &str, scale: f64) -> (i32, i32) {
        let font = self.font((12.0 * scale).round() as i32);
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut size = SIZE::default();
        unsafe {
            let old = SelectObject(self.back.dc, font.into());
            let _ = GetTextExtentPoint32W(self.back.dc, &wide, &mut size);
            SelectObject(self.back.dc, old);
        }
        (size.cx, size.cy)
    }

    pub(super) fn text(&mut self, text: &str, at: (i32, i32), scale: f64, rgb: u32) {
        let font = self.font((12.0 * scale).round() as i32);
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let old = SelectObject(self.back.dc, font.into());
            SetBkMode(self.back.dc, TRANSPARENT);
            SetTextColor(self.back.dc, COLORREF(((rgb & 0xFF) << 16) | (rgb & 0xFF00) | ((rgb >> 16) & 0xFF)));
            let _ = TextOutW(self.back.dc, at.0 - self.vr.x, at.1 - self.vr.y, &wide);
            SelectObject(self.back.dc, old);
            let _ = GdiFlush();
        }
    }

    pub(super) fn fill(&mut self, r: Rect, rgb: u32) {
        let Some(r) = r.intersect(&self.vr) else { return };
        let (vw, vx, vy) = (self.vr.w, self.vr.x, self.vr.y);
        let px = self.back.px();
        for y in r.y..r.bottom() {
            let row = ((y - vy) * vw) as usize;
            px[row + (r.x - vx) as usize..row + (r.right() - vx) as usize].fill(0xFF00_0000 | rgb);
        }
    }

    pub(super) fn frame(&mut self, r: Rect, t: i32, rgb: u32) {
        self.fill(Rect::new(r.x, r.y, r.w, t), rgb);
        self.fill(Rect::new(r.x, r.bottom() - t, r.w, t), rgb);
        self.fill(Rect::new(r.x, r.y, t, r.h), rgb);
        self.fill(Rect::new(r.right() - t, r.y, t, r.h), rgb);
    }

    pub(super) unsafe fn draw_overlay(&mut self, o: &Overlay) {
        const ACCENT: u32 = 0x1E88E5;
        match o {
            Overlay::Frame(r) => {
                let t = self.px_at(r.x, r.y, 1.0).max(1);
                self.frame(r.inflate(t), t, ACCENT);
            }
            Overlay::ShapeHandles(hs) => {
                for h in hs {
                    self.fill(*h, 0xFFFFFF);
                    self.frame(*h, 1, ACCENT);
                }
            }
            Overlay::Handles(r) => {
                let k = self.px_at(r.x, r.y, 3.0).max(2);
                let (cx, cy) = (r.x + r.w / 2, r.y + r.h / 2);
                for (x, y) in [(r.x, r.y), (cx, r.y), (r.right() - 1, r.y), (r.x, cy), (r.right() - 1, cy), (r.x, r.bottom() - 1), (cx, r.bottom() - 1), (r.right() - 1, r.bottom() - 1)] {
                    let h = Rect::new(x - k, y - k, 2 * k + 1, 2 * k + 1);
                    self.fill(h, 0xFFFFFF);
                    self.frame(h, 1, ACCENT);
                }
            }
            Overlay::Label(r, text) => {
                let s = self.scale_at(r.x, r.y);
                self.fill(*r, 0x2B2B2B);
                let pad = (6.0 * s) as i32;
                self.text(text, (r.x + pad, r.y + pad / 2), s, 0xFFFFFF);
            }
            Overlay::Toolbar(bar) => {
                let st = BarState { tool: self.tool, hover: self.bar_hover, can_undo: self.marks.can_undo(), can_redo: self.marks.can_redo() };
                let scale = self.scale_at(bar.rect.x, bar.rect.y);
                if let Some(layer) = draw::toolbar(bar, &st, scale) {
                    let at = (bar.rect.x - self.vr.x, bar.rect.y - self.vr.y);
                    draw::blend(self.back.px(), self.vr.w, self.vr.h, &layer, at);
                }
            }
            Overlay::Style(panel, tool) => {
                let scale = self.scale_at(panel.rect.x, panel.rect.y);
                if let Some(layer) = draw::style_panel(panel, self.size, self.color, *tool, scale) {
                    let at = (panel.rect.x - self.vr.x, panel.rect.y - self.vr.y);
                    draw::blend(self.back.px(), self.vr.w, self.vr.h, &layer, at);
                }
            }
            Overlay::Magnifier(r, at) => self.draw_magnifier(*r, *at),
            Overlay::TextBox(r, (x, y), h) => {
                self.frame(*r, 1, 0x9E9E9E);
                let w = self.px_at(*x, *y, 1.5).max(1);
                self.fill(Rect::new(*x, *y, w, *h), ACCENT);
            }
        }
    }

    pub(super) fn draw_magnifier(&mut self, r: Rect, at: (i32, i32)) {
        let s = self.scale_at(at.0, at.1);
        let zoom = (8.0 * s).round() as i32;
        let (cols, rows) = (15, 11);
        self.fill(r, 0x2B2B2B);
        let (vw, vx, vy) = (self.vr.w, self.vr.x, self.vr.y);
        for j in 0..rows {
            for i in 0..cols {
                let (sx, sy) = (at.0 + i - cols / 2, at.1 + j - rows / 2);
                let rgb = if self.vr.contains((sx, sy)) { self.shot[((sy - vy) * vw + sx - vx) as usize] & 0xFF_FFFF } else { 0 };
                self.fill(Rect::new(r.x + 1 + i * zoom, r.y + 1 + j * zoom, zoom, zoom), rgb);
            }
        }
        // 十字准线：中间一行、一列淡蓝，中心格描边
        let center = Rect::new(r.x + 1 + cols / 2 * zoom, r.y + 1 + rows / 2 * zoom, zoom, zoom);
        self.frame(center.inflate(1), 1, 0x4FC3F7);
        let rgb = if self.vr.contains(at) { self.shot[((at.1 - vy) * vw + at.0 - vx) as usize] & 0xFF_FFFF } else { 0 };
        let line = (18.0 * s) as i32;
        let top = r.y + 2 + rows * zoom + (4.0 * s) as i32;
        let pad = (8.0 * s) as i32;
        self.text(&format!("({}, {})", at.0, at.1), (r.x + pad, top), s, 0xFFFFFF);
        let swatch = Rect::new(r.x + pad, top + line + (2.0 * s) as i32, (12.0 * s) as i32, (12.0 * s) as i32);
        self.fill(swatch.inflate(1), 0xFFFFFF);
        self.fill(swatch, rgb);
        let hint = model::color_text(rgb, self.hex);
        self.text(&hint, (swatch.right() + (6.0 * s) as i32, top + line), s, 0xFFFFFF);
    }

    // ---------------------------------------------------------------- 标注
}
