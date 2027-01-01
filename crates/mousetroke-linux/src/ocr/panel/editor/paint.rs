//! 预览和 PNG 共用底图与标注；遮罩、手柄、放大镜和工具条只画进预览。
use super::*;
use cairo::{Filter, LineCap, LineJoin};
use std::f64::consts::TAU;

fn line(ctx: &Context, a: Point, b: Point) {
    ctx.move_to(a.0.into(), a.1.into());
    ctx.line_to(b.0.into(), b.1.into());
}
fn dot(ctx: &Context, (x, y): Point, r: f64) {
    ctx.new_sub_path();
    ctx.arc(x.into(), y.into(), r, 0., TAU);
}
fn text_layout(ctx: &Context, m: &Mark, area: Rect) -> Layout {
    let l = layout(ctx, &escaped(&m.text), (area.right() - m.pts[0].0).max(1));
    let mut font = l.font_description().unwrap();
    font.set_absolute_size(m.size.font() * pango::SCALE as f64);
    l.set_font_description(Some(&font));
    l
}
pub(super) fn text_rect(m: &Mark, area: Rect) -> Rect {
    let (x, y) = m.pts[0];
    let surface = ImageSurface::create(Format::Rgb24, 1, 1).unwrap();
    let (w, h) = text_layout(&Context::new(&surface).unwrap(), m, area).pixel_size();
    Rect::new(x, y, w, h)
}

// 从已绘制的区域缩小取样。马赛克保留色块，模糊用插值放大，不覆盖前一笔打码。
fn filter(ctx: &Context, m: &Mark, width: f64) -> Result<(), String> {
    let mosaic = m.tool == Tool::Mosaic;
    let r = m.bounds().inflate(width.ceil() as i32);
    let step = if mosaic { width / 2. } else { width };
    let small = ImageSurface::create(Format::Rgb24, (r.w as f64 / step).ceil() as i32, (r.h as f64 / step).ceil() as i32).map_err(err)?;
    let down = Context::new(&small).map_err(err)?;
    let (x, y) = ctx.user_to_device(r.x.into(), r.y.into());
    let (sx, sy) = ctx.user_to_device_distance(step, step).map_err(err)?;
    down.scale(1. / sx, 1. / sy);
    down.set_source_surface(ctx.target(), -x, -y).map_err(err)?;
    down.source().set_filter(Filter::Best);
    down.source().set_extend(cairo::Extend::Pad);
    down.paint().map_err(err)?;
    ctx.save().map_err(err)?;
    ctx.translate(r.x.into(), r.y.into());
    ctx.scale(step, step);
    ctx.set_source_surface(&small, 0., 0.).map_err(err)?;
    ctx.source().set_filter(if mosaic { Filter::Nearest } else { Filter::Bilinear });
    ctx.source().set_extend(cairo::Extend::Pad);
    if mosaic {
        ctx.set_line_width(width / step);
        ctx.stroke().map_err(err)?
    } else {
        ctx.fill().map_err(err)?
    }
    ctx.restore().map_err(err)
}

fn mark(ctx: &Context, m: &Mark, area: Rect, typing: Option<&(Caret, String)>) -> Result<(), String> {
    let width = m.size.width(m.tool);
    ctx.set_line_width(width);
    ctx.set_line_cap(LineCap::Round);
    ctx.set_line_join(LineJoin::Round);
    color(ctx, m.color);
    let (x, y) = m.pts[0];
    let r = m.bounds();
    match m.tool {
        Tool::Rect => rect(ctx, r),
        Tool::Ellipse => {
            ctx.save().map_err(err)?;
            let (a, b) = (r.w as f64 / 2., r.h as f64 / 2.);
            ctx.translate(r.x as f64 + a, r.y as f64 + b);
            ctx.scale(a, b);
            ctx.arc(0., 0., 1., 0., TAU);
            ctx.restore().map_err(err)?;
        }
        Tool::Arrow => {
            let (a, b) = m.pts[1];
            let (dx, dy) = ((a - x) as f64, (b - y) as f64);
            let len = dx.hypot(dy).max(1.);
            let head = (width * 4.).min(len);
            let (u, v) = (dx / len * head, dy / len * head);
            let (a, b) = (a as f64, b as f64);
            ctx.move_to(x.into(), y.into());
            ctx.line_to(a - u * 0.7, b - v * 0.7);
            ctx.stroke().map_err(err)?;
            ctx.move_to(a, b);
            ctx.line_to(a - u + v * 0.45, b - v - u * 0.45);
            ctx.line_to(a - u - v * 0.45, b - v + u * 0.45);
            ctx.close_path();
            return ctx.fill().map_err(err);
        }
        Tool::Text => {
            let l = text_layout(ctx, m, area);
            if let Some((caret, pre)) = typing {
                let mut composed = m.text.clone();
                composed.insert_str(caret.0, pre);
                l.set_text(&composed);
                let pos = l.index_to_pos((caret.0 + pre.len()) as i32);
                let x = x + pos.x() / pango::SCALE;
                let y = y + pos.y() / pango::SCALE;
                ctx.set_line_width(1.);
                line(ctx, (x, y), (x, y + pos.height() / pango::SCALE));
                ctx.stroke().map_err(err)?;
            }
            draw(ctx, &l, x, y);
            return Ok(());
        }
        Tool::Blur => {
            rect(ctx, r);
            return filter(ctx, m, width);
        }
        Tool::Mosaic | Tool::Pen | Tool::Marker => {
            ctx.move_to(x.into(), y.into());
            for &(a, b) in &m.pts {
                ctx.line_to(a.into(), b.into());
            }
            if m.tool == Tool::Mosaic {
                return filter(ctx, m, width);
            }
            if m.tool == Tool::Marker {
                let c = |v: u32| (v & 255) as f64 / 255.;
                ctx.set_source_rgba(c(m.color >> 16), c(m.color >> 8), c(m.color), 0.42);
            }
        }
    }
    ctx.stroke().map_err(err)
}

impl Board {
    fn scale(&self) -> (f64, f64) {
        (self.bg.width() as f64 / self.bounds.w as f64, self.bg.height() as f64 / self.bounds.h as f64)
    }
    fn picture(&self, ctx: &Context) -> Result<(), String> {
        let (sx, sy) = self.scale();
        ctx.save().map_err(err)?;
        ctx.translate(self.bounds.x.into(), self.bounds.y.into());
        ctx.scale(1. / sx, 1. / sy);
        ctx.set_source_surface(&self.bg, 0., 0.).map_err(err)?;
        ctx.paint().map_err(err)?;
        ctx.restore().map_err(err)?;
        ctx.save().map_err(err)?;
        rect(ctx, self.sel);
        ctx.clip();
        for (i, m) in self.edit.marks.items.iter().enumerate() {
            if self.edit.editing != Some(i) || self.edit.draft.is_none() {
                mark(ctx, m, self.sel, None)?;
            }
        }
        if let Some(m) = &self.edit.draft {
            mark(ctx, m, self.sel, self.typing.as_ref())?;
        }
        ctx.restore().map_err(err)
    }
    pub(super) fn png(&self) -> Result<Vec<u8>, String> {
        let (sx, sy) = self.scale();
        let surface =
            ImageSurface::create(Format::Rgb24, (self.sel.w as f64 * sx).round() as i32, (self.sel.h as f64 * sy).round() as i32).map_err(err)?;
        let ctx = Context::new(&surface).map_err(err)?;
        ctx.scale(sx, sy);
        ctx.translate(-f64::from(self.sel.x), -f64::from(self.sel.y));
        self.picture(&ctx)?;
        let mut bytes = vec![];
        surface.write_to_png(&mut bytes).map_err(err)?;
        Ok(bytes)
    }
    pub(super) fn show_lens(&self) -> bool {
        self.snip && (self.lens || self.sel.is_empty() || matches!(self.drag, Some((_, _, None)))) && self.typing.is_none()
    }
    fn pixel(&self) -> Point {
        let (sx, sy) = self.scale();
        (((self.at.0 - self.bounds.x) as f64 * sx) as i32, ((self.at.1 - self.bounds.y) as f64 * sy) as i32)
    }
    pub(super) fn sample(&self) -> String {
        let (x, y) = self.pixel();
        let offset = (y * self.bg.stride() + x * 4) as usize;
        let mut value = 0;
        self.bg.with_data(|data| value = u32::from_ne_bytes(data[offset..offset + 4].try_into().unwrap())).unwrap();
        color_text(value, self.hex)
    }
    fn magnifier(&self, ctx: &Context, s: &Style) -> Result<(), String> {
        let (x, y) = self.at;
        let r = Rect::new(
            if x + 188 < self.bounds.right() { x + 20 } else { x - 188 },
            if y + 148 < self.bounds.bottom() { y + 20 } else { y - 148 },
            168,
            128,
        );
        s.frame(ctx, r)?;
        let (px, py) = self.pixel();
        ctx.save().map_err(err)?;
        rect(ctx, Rect::new(r.x + 8, r.y + 8, 152, 88));
        ctx.clip();
        ctx.translate((r.x + 80).into(), (r.y + 48).into());
        ctx.scale(8., 8.);
        ctx.set_source_surface(&self.bg, -f64::from(px), -f64::from(py)).map_err(err)?;
        ctx.source().set_filter(Filter::Nearest);
        ctx.source().set_extend(cairo::Extend::Pad);
        ctx.paint().map_err(err)?;
        ctx.restore().map_err(err)?;
        for (c, w) in [(0, 3.), (0xffffff, 1.)] {
            color(ctx, c);
            ctx.set_line_width(w);
            rect(ctx, Rect::new(r.x + 80, r.y + 48, 8, 8));
            ctx.stroke().map_err(err)?;
        }
        color(ctx, s.text);
        label(ctx, &self.sample(), Rect::new(r.x, r.y + 96, r.w, 31));
        Ok(())
    }
    pub(super) fn paint(&self, ctx: &Context, s: &Style) -> Result<(), String> {
        self.picture(ctx)?;
        let area = if self.sel.is_empty() { pick_window(&self.windows, self.at, &self.bounds).unwrap_or_default() } else { self.sel };
        ctx.set_source_rgba(0., 0., 0., 0.42);
        rect(ctx, self.bounds);
        rect(ctx, area);
        ctx.set_fill_rule(cairo::FillRule::EvenOdd);
        ctx.fill().map_err(err)?;
        ctx.set_fill_rule(cairo::FillRule::Winding);
        if !area.is_empty() {
            color(ctx, s.accent);
            ctx.set_line_width(2.);
            rect(ctx, area);
            ctx.stroke().map_err(err)?;
            if self.usable() && self.edit.adjustable() {
                for (_, p) in Handle::around(&area) {
                    grip(ctx, p, s)?;
                }
            }
            if let Some(i) = self.edit.selected {
                for (_, p) in self.edit.draft.as_ref().unwrap_or(&self.edit.marks.items[i]).grips() {
                    grip(ctx, p, s)?;
                }
            }
            if self.snip && self.edit.adjustable() {
                let (sx, sy) = self.scale();
                let size = format!("{} × {}", (area.w as f64 * sx).round(), (area.h as f64 * sy).round());
                let r = Rect::new(area.x.max(self.bounds.x + 8), if area.y - self.bounds.y < 40 { area.y + 8 } else { area.y - 36 }, 118, 28)
                    .clamp_into(&self.bounds);
                s.frame(ctx, r)?;
                color(ctx, s.text);
                label(ctx, &size, r);
            }
        }
        if !self.snip {
            let (hint, ok) = self.hint();
            s.frame(ctx, hint)?;
            color(ctx, s.text);
            label(ctx, t(keys::LINUX_OCR_SELECT), Rect { x: hint.x + 8, w: hint.w - 112, ..hint });
            s.button(ctx, ok, t(keys::COMMON_OK), true, false)?;
        }
        if let Some((bar, style)) = self.bar() {
            self.tools(ctx, s, &bar, style.as_ref())?;
        }
        if self.show_lens() {
            self.magnifier(ctx, s)?;
        }
        if !self.notice.is_empty() {
            let r = self.hint().0;
            s.frame(ctx, r)?;
            color(ctx, s.text);
            label(ctx, &self.notice, r);
        }
        Ok(())
    }
}
fn grip(ctx: &Context, p: Point, s: &Style) -> Result<(), String> {
    dot(ctx, p, 4.);
    color(ctx, 0xffffff);
    ctx.fill_preserve().map_err(err)?;
    color(ctx, s.accent);
    ctx.set_line_width(1.5);
    ctx.stroke().map_err(err)
}

impl Board {
    fn tools(&self, ctx: &Context, s: &Style, bar: &Toolbar, panel: Option<&StylePanel>) -> Result<(), String> {
        s.frame(ctx, bar.rect)?;
        color(ctx, s.divider);
        ctx.set_line_width(1.);
        for &x in &bar.separators {
            line(ctx, (x, bar.rect.y + 9), (x, bar.rect.bottom() - 9));
        }
        ctx.stroke().map_err(err)?;
        if let Some(p) = panel {
            s.frame(ctx, p.rect)?;
            for (size, r) in &p.sizes {
                if *size == self.edit.size || r.contains(self.at) {
                    color(ctx, s.hover);
                    rounded(ctx, *r, 4.);
                    ctx.fill().map_err(err)?;
                }
                color(ctx, if *size == self.edit.size { s.accent } else { s.text });
                dot(ctx, (r.x + 14, r.y + 14), 3. + 2. * size.0 as f64);
                ctx.fill().map_err(err)?;
            }
            for &(rgb, r) in &p.colors {
                let mid = (r.x + 14, r.y + 14);
                dot(ctx, mid, 9.);
                color(ctx, rgb);
                ctx.fill_preserve().map_err(err)?;
                color(ctx, s.edge);
                ctx.set_line_width(1.);
                ctx.stroke().map_err(err)?;
                if rgb == self.edit.color || r.contains(self.at) {
                    dot(ctx, mid, 11.5);
                    color(ctx, if rgb == self.edit.color { s.accent } else { s.muted });
                    ctx.set_line_width(2.);
                    ctx.stroke().map_err(err)?;
                }
            }
        }
        for &(b, r) in &bar.buttons {
            let hover = r.contains(self.at);
            let active = matches!(b,Button::Tool(t) if Some(t)==self.edit.tool);
            let disabled = match b {
                Button::Undo => !self.edit.marks.can_undo(),
                Button::Redo => !self.edit.marks.can_redo(),
                _ => false,
            };
            if hover || active || b == Button::Copy {
                color(ctx, if b == Button::Copy { s.accent } else { s.hover });
                rounded(ctx, r.inflate(-1), 5.);
                ctx.fill().map_err(err)?;
            }
            color(
                ctx,
                if b == Button::Copy {
                    s.on_accent
                } else if active {
                    s.accent
                } else if disabled {
                    s.divider
                } else {
                    s.text
                },
            );
            ctx.save().map_err(err)?;
            ctx.translate((r.x + 16).into(), (r.y + 16).into());
            let tip = icon(ctx, b)?;
            ctx.restore().map_err(err)?;
            if hover {
                let text = t(tip);
                let width = layout(ctx, &escaped(text), 320).pixel_size().0 + 20;
                let y = if bar.above { r.bottom() + 10 } else { r.y - 40 };
                let tip = Rect::new(r.x + 16 - width / 2, y, width, 30).clamp_into(&self.bounds);
                s.frame(ctx, tip)?;
                color(ctx, s.text);
                label(ctx, text, tip);
            }
        }
        Ok(())
    }
}

fn icon(ctx: &Context, b: Button) -> Result<&'static str, String> {
    ctx.set_line_cap(LineCap::Round);
    ctx.set_line_join(LineJoin::Round);
    ctx.set_line_width(1.8);
    let path = |points: &[Point]| {
        ctx.move_to(points[0].0.into(), points[0].1.into());
        for &(x, y) in &points[1..] {
            ctx.line_to(x.into(), y.into());
        }
    };
    let tip = match b {
        Button::Tool(Tool::Rect) => {
            rect(ctx, Rect::new(-8, -6, 16, 12));
            keys::SNIP_TOOL_RECT
        }
        Button::Tool(Tool::Ellipse) => {
            dot(ctx, (0, 0), 7.5);
            keys::SNIP_TOOL_ELLIPSE
        }
        Button::Tool(Tool::Arrow) => {
            line(ctx, (-7, 7), (7, -7));
            path(&[(-2, -7), (7, -7), (7, 2)]);
            keys::SNIP_TOOL_ARROW
        }
        Button::Tool(Tool::Pen) => {
            path(&[(-8, 8), (-7, 3), (4, -8), (8, -4), (-3, 7), (-8, 8)]);
            line(ctx, (1, -5), (5, -1));
            keys::SNIP_TOOL_PEN
        }
        Button::Tool(Tool::Marker) => {
            path(&[(-6, 1), (3, -8), (8, -3), (-1, 6), (-6, 1)]);
            line(ctx, (-6, 4), (-4, 6));
            line(ctx, (-9, 9), (7, 9));
            keys::SNIP_TOOL_MARKER
        }
        Button::Tool(Tool::Text) => {
            path(&[(-7, -4), (-7, -7), (7, -7), (7, -4)]);
            line(ctx, (0, -7), (0, 7));
            line(ctx, (-4, 7), (4, 7));
            keys::SNIP_TOOL_TEXT
        }
        Button::Tool(Tool::Mosaic) => {
            for i in 0..3 {
                for j in 0..3 {
                    if (i + j) % 2 == 0 {
                        rect(ctx, Rect::new(i * 6 - 8, j * 6 - 8, 5, 5));
                    }
                }
            }
            ctx.fill().map_err(err)?;
            keys::SNIP_TOOL_MOSAIC
        }
        Button::Tool(Tool::Blur) => {
            ctx.move_to(0., -9.);
            ctx.curve_to(-2., -5., -7., -2., -7., 2.);
            ctx.arc_negative(0., 2., 7., TAU / 2., 0.);
            ctx.line_to(0., -9.);
            ctx.move_to(-3., 2.);
            ctx.curve_to(-3., 4., -2., 5., 0., 5.);
            keys::SNIP_TOOL_BLUR
        }
        Button::Undo | Button::Redo => {
            if b == Button::Redo {
                ctx.scale(-1., 1.)
            }
            path(&[(-3, -8), (-8, -3), (-3, 2)]);
            line(ctx, (-8, -3), (2, -3));
            ctx.arc(2., 2., 5., -TAU / 4., TAU / 4.);
            ctx.line_to(-3., 7.);
            if b == Button::Undo {
                keys::SNIP_UNDO
            } else {
                keys::SNIP_REDO
            }
        }
        Button::Close => {
            line(ctx, (-6, -6), (6, 6));
            line(ctx, (6, -6), (-6, 6));
            keys::SNIP_CLOSE
        }
        Button::Ocr => {
            for _ in 0..4 {
                path(&[(-8, -4), (-8, -8), (-4, -8)]);
                ctx.rotate(TAU / 4.);
            }
            line(ctx, (-4, -3), (4, -3));
            line(ctx, (0, -3), (0, 4));
            keys::SNIP_OCR
        }
        Button::Save => {
            path(&[(-8, 3), (-8, 8), (8, 8), (8, 3)]);
            line(ctx, (0, -8), (0, 3));
            path(&[(-4, -1), (0, 3), (4, -1)]);
            keys::SNIP_SAVE
        }
        Button::Copy => {
            ctx.set_line_width(2.6);
            path(&[(-7, 0), (-2, 5), (7, -5)]);
            keys::SNIP_COPY
        }
        Button::Pin => unreachable!(),
    };
    ctx.stroke().map_err(err)?;
    Ok(tip)
}
