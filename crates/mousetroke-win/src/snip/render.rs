//! 屏幕绘制：底图（选区外压暗）与浮层（边框、手柄、尺寸、工具条、面板、提示、放大镜）。

use super::*;

/// 浮层：每一帧按状态重新算出来。带上影响外观的全部状态，和上一帧比较就知道哪些变了。
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Overlay {
    Frame(Rect),
    /// 选区或选中图形的手柄小方块。
    Handles(Vec<Rect>),
    Label(Rect, String),
    Toolbar(model::Toolbar, BarState),
    Style(model::StylePanel, Tool, Size, u32),
    /// 位置、对准的像素、颜色值是否用十六进制。
    Magnifier(Rect, (i32, i32), bool),
    /// 正在输入的文字框和光标（屏幕坐标：框、光标顶点、光标高度）。
    TextBox(Rect, (i32, i32), i32),
}

impl Overlay {
    /// 实际画到的几块区域。边框、手柄只算线和小方块，不算中间，免得一动就整块重画。
    pub(super) fn parts(&self, s: &Session) -> Vec<Rect> {
        match self {
            Overlay::Frame(r) => {
                let t = s.px_at(r.x, r.y, 1.0).max(1);
                r.inflate(t).edges(t).to_vec()
            }
            Overlay::Handles(hs) => hs.clone(),
            Overlay::Label(r, _) | Overlay::Magnifier(r, ..) => vec![*r],
            Overlay::TextBox(r, (x, y), h) => [r.edges(1).as_slice(), &[Rect::new(*x, *y, s.px_at(*x, *y, 1.5).max(1), *h)]].concat(),
            Overlay::Toolbar(tb, _) => vec![tb.rect],
            Overlay::Style(p, ..) => vec![p.rect],
        }
    }
}

/// 屏幕缓冲（u32 像素）按字节看。
fn bytes(px: &mut [u32]) -> &mut [u8] {
    // SAFETY: 同一块内存，长度乘 4；u8 的对齐要求更低
    unsafe { std::slice::from_raw_parts_mut(px.as_mut_ptr().cast::<u8>(), px.len() * 4) }
}

impl Session {
    /// 文字标签：`place` 按标签宽高、间距和所在显示器给出左上角，最后收进这块显示器。
    fn label(&mut self, text: String, at: (i32, i32), place: impl FnOnce(i32, i32, i32, &Rect) -> (i32, i32)) -> Overlay {
        let (screen, s) = self.monitor_at(at);
        let (w, h) = self.text_size(&text, s);
        let pad = (6.0 * s) as i32;
        let (w, h) = (w + 2 * pad, h + pad);
        let (x, y) = place(w, h, (4.0 * s) as i32, &screen);
        Overlay::Label(Rect::new(x, y, w, h).clamp_into(&screen), text)
    }

    /// 屏幕上某个像素的颜色（RGB）；虚拟屏外是黑色。
    pub(super) fn pixel(&self, (x, y): (i32, i32)) -> u32 {
        let vr = self.vr;
        if vr.contains((x, y)) { self.shot[((y - vr.y) * vr.w + x - vr.x) as usize] & 0xFF_FFFF } else { 0 }
    }

    /// 当前要显示的浮层（画的顺序从下到上）。
    pub(super) fn layout(&mut self) -> Vec<Overlay> {
        let mut out = Vec::new();
        let lit = match self.mode {
            Mode::Idle | Mode::Pending { .. } => self.hover,
            _ => self.sel,
        };
        if let Some(r) = lit {
            out.push(Overlay::Frame(r));
            out.push(self.label(format!("{} × {}", r.w, r.h), (r.x, r.y), |_, h, gap, screen| (r.x.max(screen.x), if r.y - h - gap >= screen.y { r.y - h - gap } else { r.y + gap })));
        }
        if self.mode == Mode::Selected && self.tool.is_none() && self.marks.items.is_empty() {
            if let Some(r) = self.sel {
                let k = self.px_at(r.x, r.y, 3.0).max(2);
                out.push(Overlay::Handles(Handle::around(&r).map(|(_, p)| Rect::around(p, k)).to_vec()));
            }
        }
        let bar = self.bar();
        if let Some(bar) = &bar {
            let panel = self.style(bar);
            if let Some((panel, tool)) = &panel {
                out.push(Overlay::Style(panel.clone(), *tool, self.size, self.color));
            }
            if let Some(b) = self.bar_hover {
                if let Some((_, r)) = bar.buttons.iter().find(|(x, _)| *x == b) {
                    // 放在工具条外侧，有粗细颜色面板时放在面板外面
                    let outer = panel.as_ref().map_or(bar.rect, |(p, _)| bar.rect.union(&p.rect));
                    let r = *r;
                    out.push(self.label(button_tip(b), (r.x, r.y), |w, h, gap, _| (r.x + r.w / 2 - w / 2, if bar.above { outer.y - h - gap } else { outer.bottom() + gap })));
                }
            }
            let st = BarState { tool: self.tool, hover: self.bar_hover, can_undo: self.marks.can_undo(), can_redo: self.marks.can_redo() };
            out.push(Overlay::Toolbar(bar.clone(), st));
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
            out.push(Overlay::Magnifier(Rect::new(x, y, w, h).clamp_into(&screen), self.cursor, self.hex));
        }
        let handles = self.grip_rects();
        if !handles.is_empty() {
            out.push(Overlay::Handles(handles));
        }
        if let Some(caret) = self.text_box() {
            out.push(caret);
        }
        out
    }

    /// 重画：`content` 是底图有变化的范围。
    pub(super) fn refresh(&mut self, content: Option<Rect>) {
        self.refresh_rects(content.into_iter().collect());
    }

    /// 选区或悬停的窗口从 `old` 变成 `new`：只有两者不重叠的部分明暗变了。
    pub(super) fn refresh_changed(&mut self, old: Rect, new: Rect) {
        self.refresh_rects(Rect::changed(&old, &new));
    }

    /// 底图在 `dirty` 里有变化。浮层和上一帧比，变了的新旧位置也算进来；
    /// 和要重画的区域有重叠的浮层整个重画，它占的地方也一起重铺底图，保证上下层顺序不乱。
    /// 什么都没变就直接返回。
    fn refresh_rects(&mut self, mut dirty: Vec<Rect>) {
        let now = self.layout();
        let before = std::mem::take(&mut self.overlays);
        for o in before.iter().filter(|o| !now.contains(o)).chain(now.iter().filter(|o| !before.contains(o))) {
            dirty.extend(o.parts(self));
        }
        let vr = self.vr;
        let mut dirty: Vec<Rect> = dirty.iter().filter_map(|r| r.intersect(&vr)).collect();
        let parts: Vec<Vec<Rect>> = now.iter().map(|o| o.parts(self)).collect();
        let mut redraw = vec![false; now.len()];
        loop {
            let mut grew = false;
            for (i, ps) in parts.iter().enumerate() {
                if !redraw[i] && ps.iter().any(|p| dirty.iter().any(|d| d.intersect(p).is_some())) {
                    redraw[i] = true;
                    dirty.extend(ps.iter().filter_map(|r| r.intersect(&vr)));
                    grew = true;
                }
            }
            if !grew {
                break;
            }
        }
        self.overlays = now;
        if dirty.is_empty() {
            return;
        }
        for r in &dirty {
            self.compose(*r);
        }
        let overlays = std::mem::take(&mut self.overlays);
        for (o, _) in overlays.iter().zip(&redraw).filter(|(_, r)| **r) {
            unsafe { self.draw_overlay(o) };
        }
        self.overlays = overlays;
        for r in &dirty {
            let rc = RECT { left: r.x - vr.x, top: r.y - vr.y, right: r.right() - vr.x, bottom: r.bottom() - vr.y };
            unsafe {
                let _ = InvalidateRect(Some(self.hwnd), Some(&rc), false);
            }
        }
    }

    /// 屏幕缓冲当成 tiny-skia 画布用（BGRA 字节顺序，见 `draw`）。
    pub(super) fn screen(&mut self) -> Option<sk::PixmapMut<'_>> {
        let (w, h) = (self.vr.w as u32, self.vr.h as u32);
        sk::PixmapMut::from_bytes(bytes(self.back.px()), w, h)
    }

    /// 底图：选区（或悬停的窗口）里是原样或标注后的画面，外面压暗。按行分段处理：
    /// 亮区左右两段压暗，亮区整段复制，有标注的部分用画布上的像素。
    pub(super) fn compose(&mut self, r: Rect) {
        let lit = match self.mode {
            Mode::Idle | Mode::Pending { .. } => self.hover,
            _ => self.sel,
        };
        let marked = self.sel.zip(self.canvas.as_ref().map(|c| c.work.data()));
        let (vw, vx, vy) = (self.vr.w, self.vr.x, self.vr.y);
        let (x0, x1) = (r.x, r.right());
        let px = self.back.px();
        let span = |a: i32, b: i32, row: usize| row + (a - vx) as usize..row + (b - vx) as usize;
        for y in r.y..r.bottom() {
            let row = ((y - vy) * vw) as usize;
            let (lx0, lx1) = match lit {
                Some(l) if y >= l.y && y < l.bottom() => (l.x.clamp(x0, x1), l.right().clamp(x0, x1)),
                _ => (x1, x1),
            };
            for (a, b) in [(x0, lx0), (lx1, x1)] {
                if a < b {
                    for (d, s) in px[span(a, b, row)].iter_mut().zip(&self.shot[span(a, b, row)]) {
                        *d = 0xFF00_0000 | (s >> 1) & 0x007F_7F7F;
                    }
                }
            }
            if lx0 < lx1 {
                px[span(lx0, lx1, row)].copy_from_slice(&self.shot[span(lx0, lx1, row)]);
                if let Some((m, work)) = marked.filter(|(m, _)| y >= m.y && y < m.bottom()) {
                    let (mx0, mx1) = (m.x.max(lx0), m.right().min(lx1));
                    if mx0 < mx1 {
                        let k = (((y - m.y) * m.w + mx0 - m.x) * 4) as usize;
                        bytes(&mut px[span(mx0, mx1, row)]).copy_from_slice(&work[k..k + (mx1 - mx0) as usize * 4]);
                    }
                }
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

    fn paint_svg(&mut self, r: Rect, svg: &str) {
        let at = (r.x - self.vr.x, r.y - self.vr.y);
        if let Some(mut pm) = self.screen() {
            draw::svg(&mut pm, at, svg);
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
        for e in r.edges(t) {
            self.fill(e, rgb);
        }
    }

    pub(super) unsafe fn draw_overlay(&mut self, o: &Overlay) {
        const ACCENT: u32 = 0x1E88E5;
        match o {
            Overlay::Frame(r) => {
                let t = self.px_at(r.x, r.y, 1.0).max(1);
                self.frame(r.inflate(t), t, ACCENT);
            }
            Overlay::Handles(hs) => {
                for h in hs {
                    self.fill(*h, 0xFFFFFF);
                    self.frame(*h, 1, ACCENT);
                }
            }
            Overlay::Label(r, text) => {
                let s = self.scale_at(r.x, r.y);
                self.fill(*r, 0x2B2B2B);
                let pad = (6.0 * s) as i32;
                self.text(text, (r.x + pad, r.y + pad / 2), s, 0xFFFFFF);
            }
            Overlay::Toolbar(bar, st) => {
                let svg = draw::toolbar(bar, st, self.scale_at(bar.rect.x, bar.rect.y));
                self.paint_svg(bar.rect, &svg);
            }
            Overlay::Style(panel, tool, size, color) => {
                let svg = draw::style_panel(panel, *size, *color, *tool, self.scale_at(panel.rect.x, panel.rect.y));
                self.paint_svg(panel.rect, &svg);
            }
            Overlay::Magnifier(r, at, _) => self.draw_magnifier(*r, *at),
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
        for j in 0..rows {
            for i in 0..cols {
                let rgb = self.pixel((at.0 + i - cols / 2, at.1 + j - rows / 2));
                self.fill(Rect::new(r.x + 1 + i * zoom, r.y + 1 + j * zoom, zoom, zoom), rgb);
            }
        }
        // 十字准线：中间一行、一列淡蓝，中心格描边
        let center = Rect::new(r.x + 1 + cols / 2 * zoom, r.y + 1 + rows / 2 * zoom, zoom, zoom);
        self.frame(center.inflate(1), 1, 0x4FC3F7);
        let rgb = self.pixel(at);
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
