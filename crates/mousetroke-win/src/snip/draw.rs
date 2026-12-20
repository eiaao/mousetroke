//! 自定义截图的绘制：标注画进选区大小的 tiny-skia 画布；工具条、粗细颜色面板画成小块图层，
//! 再叠到屏幕后台缓冲上。像素格式：屏幕缓冲是 GDI 的 BGRA（不透明），tiny-skia 是预乘 RGBA。

use mousetroke_core::snip::{Button, Mark, Rect, Shape, Size, StylePanel, Tool, Toolbar};
use resvg::tiny_skia as sk;

use super::text::{draw_text, text_layout, text_px};

/// 选区里的屏幕像素（BGRA）→ tiny-skia 画布。`stride`：整屏宽度；`r` 相对整屏左上角。
pub(super) fn crop(screen: &[u32], stride: i32, r: Rect) -> Option<sk::Pixmap> {
    let mut pm = sk::Pixmap::new(r.w as u32, r.h as u32)?;
    let data = pm.data_mut();
    for y in 0..r.h {
        let row = ((r.y + y) * stride + r.x) as usize;
        for x in 0..r.w as usize {
            let p = screen[row + x];
            let i = (y as usize * r.w as usize + x) * 4;
            data[i] = (p >> 16) as u8;
            data[i + 1] = (p >> 8) as u8;
            data[i + 2] = p as u8;
            data[i + 3] = 255;
        }
    }
    Some(pm)
}

/// 画布 `region`（画布坐标）里的像素转成 BGRA 写进 `out`（与画布同尺寸）。截图内容不透明。
pub(super) fn to_bgra(pm: &sk::Pixmap, region: Rect, out: &mut [u32]) {
    let w = pm.width() as i32;
    let Some(r) = region.intersect(&Rect::new(0, 0, w, pm.height() as i32)) else { return };
    let data = pm.data();
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            let i = (y * w + x) as usize;
            let (rr, g, b) = (data[i * 4] as u32, data[i * 4 + 1] as u32, data[i * 4 + 2] as u32);
            out[i] = 0xFF00_0000 | rr << 16 | g << 8 | b;
        }
    }
}

/// 把 `from` 的 `region` 拷到 `to`（同尺寸画布）。
pub(super) fn copy_region(from: &sk::Pixmap, to: &mut sk::Pixmap, region: Rect) {
    let w = from.width() as i32;
    let Some(r) = region.intersect(&Rect::new(0, 0, w, from.height() as i32)) else { return };
    let (src, dst) = (from.data(), to.data_mut());
    for y in r.y..r.bottom() {
        let (a, b) = (((y * w + r.x) * 4) as usize, ((y * w + r.right()) * 4) as usize);
        dst[a..b].copy_from_slice(&src[a..b]);
    }
}

fn color(rgb: u32, alpha: u8) -> sk::Color {
    sk::Color::from_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, alpha)
}

fn paint(rgb: u32) -> sk::Paint<'static> {
    let mut p = sk::Paint::default();
    p.set_color(color(rgb, 255));
    p.anti_alias = true;
    p
}

fn round_stroke(width: f32) -> sk::Stroke {
    sk::Stroke { width, line_cap: sk::LineCap::Round, line_join: sk::LineJoin::Round, ..Default::default() }
}

fn polyline(pts: &[(f32, f32)]) -> Option<sk::Path> {
    let mut pb = sk::PathBuilder::new();
    let (first, rest) = pts.split_first()?;
    pb.move_to(first.0, first.1);
    if rest.is_empty() {
        // 单击：画成一个极短的线段，圆头笔帽会画出一个点
        pb.line_to(first.0 + 0.01, first.1);
    }
    for p in rest {
        pb.line_to(p.0, p.1);
    }
    pb.finish()
}

/// 画这一笔用的工具。
pub(super) fn mark_tool(m: &Mark) -> Tool {
    match m.shape {
        Shape::Rect { .. } => Tool::Rect,
        Shape::Ellipse { .. } => Tool::Ellipse,
        Shape::Arrow { .. } => Tool::Arrow,
        Shape::Pen(_) => Tool::Pen,
        Shape::Marker(_) => Tool::Marker,
        Shape::Mosaic(_) => Tool::Mosaic,
        Shape::Blur { .. } => Tool::Blur,
        Shape::Text { .. } => Tool::Text,
    }
}

/// 一笔标注画多粗（物理像素）。
pub(super) fn mark_width(m: &Mark, scale: f64) -> f32 {
    (m.size.width(mark_tool(m)) * scale) as f32
}

/// 画这一笔会改动的范围（画布坐标），含线宽和箭头。
pub(super) fn mark_bounds(m: &Mark, origin: (i32, i32), scale: f64) -> Rect {
    if let Shape::Text { at, text } = &m.shape {
        let (w, h) = text_layout(text, text_px(m.size, scale)).map_or((1, 1), |l| (l.w, l.h));
        return Rect::new(at.0 - origin.0, at.1 - origin.1, w, h).inflate(2);
    }
    let b = m.shape.bounds();
    let pad = match m.shape {
        Shape::Arrow { .. } => (mark_width(m, scale) * 5.0) as i32 + 2,
        Shape::Blur { .. } => 0,
        _ => (mark_width(m, scale) / 2.0).ceil() as i32 + 2,
    };
    Rect::new(b.x - origin.0, b.y - origin.1, b.w, b.h).inflate(pad)
}

/// 把一笔标注画进画布。`origin`：画布左上角在屏幕上的位置。
pub(super) fn draw_mark(pm: &mut sk::Pixmap, m: &Mark, origin: (i32, i32), scale: f64) {
    let w = mark_width(m, scale);
    let local = |p: &(i32, i32)| ((p.0 - origin.0) as f32 + 0.5, (p.1 - origin.1) as f32 + 0.5);
    let id = sk::Transform::identity();
    match &m.shape {
        Shape::Rect { a, b } | Shape::Ellipse { a, b } => {
            let r = Rect::from_points(*a, *b);
            let (x0, y0) = local(&(r.x, r.y));
            let Some(rect) = sk::Rect::from_ltrb(x0, y0, x0 + (r.w - 1).max(1) as f32, y0 + (r.h - 1).max(1) as f32) else { return };
            let path = if matches!(m.shape, Shape::Rect { .. }) { Some(sk::PathBuilder::from_rect(rect)) } else { sk::PathBuilder::from_oval(rect) };
            if let Some(path) = path {
                let stroke = sk::Stroke { width: w, line_join: sk::LineJoin::Miter, ..Default::default() };
                pm.stroke_path(&path, &paint(m.color), &stroke, id, None);
            }
        }
        Shape::Arrow { a, b } => draw_arrow(pm, local(a), local(b), w, m.color),
        Shape::Pen(pts) => {
            let pts: Vec<_> = pts.iter().map(local).collect();
            if let Some(path) = polyline(&pts) {
                pm.stroke_path(&path, &paint(m.color), &round_stroke(w), id, None);
            }
        }
        Shape::Marker(pts) => {
            let pts: Vec<_> = pts.iter().map(local).collect();
            if let Some(path) = polyline(&pts) {
                // 正片叠底：底下的字仍看得清，像荧光笔
                let mut p = paint(m.color);
                p.blend_mode = sk::BlendMode::Multiply;
                let stroke = sk::Stroke { width: w, line_cap: sk::LineCap::Square, line_join: sk::LineJoin::Round, ..Default::default() };
                pm.stroke_path(&path, &p, &stroke, id, None);
            }
        }
        Shape::Mosaic(pts) => {
            let pts: Vec<_> = pts.iter().map(local).collect();
            if let Some(path) = polyline(&pts) {
                let block = ((9.0 * scale).round() as i32).max(4);
                mosaic(pm, &path, w, block, mark_bounds(m, origin, scale));
            }
        }
        Shape::Blur { a, b } => {
            let r = Rect::from_points(*a, *b);
            blur(pm, Rect::new(r.x - origin.0, r.y - origin.1, r.w, r.h), ((w as f64) * 1.0).round().max(2.0) as i32);
        }
        Shape::Text { at, text } => {
            if let Some(layout) = text_layout(text, text_px(m.size, scale)) {
                draw_text(pm, &layout, (at.0 - origin.0, at.1 - origin.1), m.color);
            }
        }
    }
}

fn draw_arrow(pm: &mut sk::Pixmap, a: (f32, f32), b: (f32, f32), w: f32, rgb: u32) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx.hypot(dy);
    if len < 1.0 {
        return;
    }
    let (ux, uy) = (dx / len, dy / len);
    // 箭头长度随粗细变化，短箭头时不超过总长的一半
    let head = (w * 4.0 + 8.0).min(len * 0.6);
    let half = head * 0.45;
    let base = (b.0 - ux * head, b.1 - uy * head);
    let mut line = sk::PathBuilder::new();
    line.move_to(a.0, a.1);
    line.line_to(base.0 + ux * 1.0, base.1 + uy * 1.0);
    if let Some(path) = line.finish() {
        let stroke = sk::Stroke { width: w, line_cap: sk::LineCap::Round, ..Default::default() };
        pm.stroke_path(&path, &paint(rgb), &stroke, sk::Transform::identity(), None);
    }
    let mut tri = sk::PathBuilder::new();
    tri.move_to(b.0, b.1);
    tri.line_to(base.0 - uy * half, base.1 + ux * half);
    tri.line_to(base.0 + uy * half, base.1 - ux * half);
    tri.close();
    if let Some(path) = tri.finish() {
        pm.fill_path(&path, &paint(rgb), sk::FillRule::Winding, sk::Transform::identity(), None);
    }
}

/// 马赛克：笔迹覆盖到的像素换成所在方块的平均色。方块按画布对齐，同一处多次涂抹结果一致。
fn mosaic(pm: &mut sk::Pixmap, path: &sk::Path, width: f32, block: i32, bounds: Rect) {
    let (pw, ph) = (pm.width() as i32, pm.height() as i32);
    let Some(area) = bounds.intersect(&Rect::new(0, 0, pw, ph)) else { return };
    let Some(stroked) = path.stroke(&round_stroke(width), 1.0) else { return };
    let Some(mut mask) = sk::Mask::new(area.w as u32, area.h as u32) else { return };
    mask.fill_path(&stroked, sk::FillRule::Winding, true, sk::Transform::from_translate(-area.x as f32, -area.y as f32));
    let cover = mask.data();
    let data = pm.data_mut();
    let (bx0, by0) = (area.x / block * block, area.y / block * block);
    let mut by = by0;
    while by < area.bottom() {
        let mut bx = bx0;
        while bx < area.right() {
            let cell = Rect::new(bx, by, block, block).intersect(&Rect::new(0, 0, pw, ph));
            bx += block;
            let Some(cell) = cell else { continue };
            let Some(hit) = cell.intersect(&area) else { continue };
            // 这个方块有没有被笔迹盖到
            let covered = (hit.y..hit.bottom()).any(|y| (hit.x..hit.right()).any(|x| cover[((y - area.y) * area.w + x - area.x) as usize] > 0));
            if !covered {
                continue;
            }
            let mut sum = [0u32; 3];
            for y in cell.y..cell.bottom() {
                for x in cell.x..cell.right() {
                    let i = ((y * pw + x) * 4) as usize;
                    for c in 0..3 {
                        sum[c] += data[i + c] as u32;
                    }
                }
            }
            let n = (cell.w * cell.h) as u32;
            let avg = [sum[0] / n, sum[1] / n, sum[2] / n];
            for y in hit.y..hit.bottom() {
                for x in hit.x..hit.right() {
                    let a = cover[((y - area.y) * area.w + x - area.x) as usize] as u32;
                    if a == 0 {
                        continue;
                    }
                    let i = ((y * pw + x) * 4) as usize;
                    for c in 0..3 {
                        data[i + c] = ((avg[c] * a + data[i + c] as u32 * (255 - a)) / 255) as u8;
                    }
                }
            }
        }
        by += block;
    }
}

/// 模糊：矩形区域做三遍盒式模糊（近似高斯）。
fn blur(pm: &mut sk::Pixmap, r: Rect, radius: i32) {
    let (pw, ph) = (pm.width() as i32, pm.height() as i32);
    let Some(r) = r.intersect(&Rect::new(0, 0, pw, ph)) else { return };
    let data = pm.data_mut();
    let mut buf: Vec<[u32; 3]> = Vec::with_capacity((r.w * r.h) as usize);
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            let i = ((y * pw + x) * 4) as usize;
            buf.push([data[i] as u32, data[i + 1] as u32, data[i + 2] as u32]);
        }
    }
    let (w, h) = (r.w as usize, r.h as usize);
    let mut tmp = buf.clone();
    for _ in 0..3 {
        box_pass(&buf, &mut tmp, w, h, radius as usize, true);
        box_pass(&tmp, &mut buf, w, h, radius as usize, false);
    }
    for y in 0..h {
        for x in 0..w {
            let i = ((r.y as usize + y) * pw as usize + r.x as usize + x) * 4;
            let v = buf[y * w + x];
            data[i] = v[0] as u8;
            data[i + 1] = v[1] as u8;
            data[i + 2] = v[2] as u8;
        }
    }
}

/// 一维滑动平均（边缘按夹紧取样）。
fn box_pass(src: &[[u32; 3]], dst: &mut [[u32; 3]], w: usize, h: usize, r: usize, horizontal: bool) {
    let (lines, len) = if horizontal { (h, w) } else { (w, h) };
    let at = |line: usize, k: usize| if horizontal { line * w + k } else { k * w + line };
    let n = (2 * r + 1) as u32;
    for line in 0..lines {
        let mut sum = [0u32; 3];
        for k in 0..=2 * r {
            let s = src[at(line, k.saturating_sub(r).min(len - 1))];
            for c in 0..3 {
                sum[c] += s[c];
            }
        }
        for k in 0..len {
            dst[at(line, k)] = [sum[0] / n, sum[1] / n, sum[2] / n];
            let out = src[at(line, k.saturating_sub(r))];
            let inn = src[at(line, (k + r + 1).min(len - 1))];
            for c in 0..3 {
                sum[c] = sum[c] + inn[c] - out[c];
            }
        }
    }
}

// ---------------------------------------------------------------- 工具条

const INK: u32 = 0x333333;
const ACCENT: u32 = 0x1E88E5;
const DISABLED: u32 = 0xB8B8B8;

/// 工具条的状态：当前工具、鼠标悬停的按钮、撤销重做能否用。
pub(super) struct BarState {
    pub tool: Option<Tool>,
    pub hover: Option<Button>,
    pub can_undo: bool,
    pub can_redo: bool,
}

fn rounded(r: sk::Rect, radius: f32) -> Option<sk::Path> {
    let mut pb = sk::PathBuilder::new();
    let (l, t, rr, b) = (r.left(), r.top(), r.right(), r.bottom());
    let k = radius.min(r.width() / 2.0).min(r.height() / 2.0);
    pb.move_to(l + k, t);
    pb.line_to(rr - k, t);
    pb.quad_to(rr, t, rr, t + k);
    pb.line_to(rr, b - k);
    pb.quad_to(rr, b, rr - k, b);
    pb.line_to(l + k, b);
    pb.quad_to(l, b, l, b - k);
    pb.line_to(l, t + k);
    pb.quad_to(l, t, l + k, t);
    pb.close();
    pb.finish()
}

fn panel_bg(pm: &mut sk::Pixmap, scale: f32) {
    let (w, h) = (pm.width() as f32, pm.height() as f32);
    if let Some(path) = sk::Rect::from_xywh(0.5, 0.5, w - 1.0, h - 1.0).and_then(|r| rounded(r, 6.0 * scale)) {
        pm.fill_path(&path, &paint(0xFFFFFF), sk::FillRule::Winding, sk::Transform::identity(), None);
        let mut border = paint(0x000000);
        border.set_color(color(0x000000, 40));
        pm.stroke_path(&path, &border, &sk::Stroke { width: 1.0, ..Default::default() }, sk::Transform::identity(), None);
    }
}

/// 工具条画成一块图层（预乘 RGBA），位置是 `bar.rect`。
pub(super) fn toolbar(bar: &Toolbar, st: &BarState, scale: f64) -> Option<sk::Pixmap> {
    let s = scale as f32;
    let mut pm = sk::Pixmap::new(bar.rect.w as u32, bar.rect.h as u32)?;
    panel_bg(&mut pm, s);
    let id = sk::Transform::identity();
    for x in &bar.separators {
        let lx = (x - bar.rect.x) as f32 + 0.5;
        let mut pb = sk::PathBuilder::new();
        pb.move_to(lx, 9.0 * s);
        pb.line_to(lx, bar.rect.h as f32 - 9.0 * s);
        if let Some(path) = pb.finish() {
            pm.stroke_path(&path, &paint(0xDDDDDD), &sk::Stroke { width: 1.0, ..Default::default() }, id, None);
        }
    }
    for (b, r) in &bar.buttons {
        let active = matches!(b, Button::Tool(t) if Some(*t) == st.tool);
        let disabled = (*b == Button::Undo && !st.can_undo) || (*b == Button::Redo && !st.can_redo);
        let cell = sk::Rect::from_xywh((r.x - bar.rect.x) as f32 + 2.0 * s, (r.y - bar.rect.y) as f32 + 2.0 * s, r.w as f32 - 4.0 * s, r.h as f32 - 4.0 * s);
        if let Some(path) = cell.and_then(|c| rounded(c, 4.0 * s)) {
            if active {
                pm.fill_path(&path, &paint(ACCENT), sk::FillRule::Winding, id, None);
            } else if st.hover == Some(*b) && !disabled {
                pm.fill_path(&path, &paint(0xEDEDED), sk::FillRule::Winding, id, None);
            }
        }
        let ink = if active { 0xFFFFFF } else if disabled { DISABLED } else if *b == Button::Copy { ACCENT } else { INK };
        // 图标按 20×20 的设计稿画，居中放进按钮
        let unit = s;
        let ox = (r.x - bar.rect.x) as f32 + (r.w as f32 - 20.0 * unit) / 2.0;
        let oy = (r.y - bar.rect.y) as f32 + (r.h as f32 - 20.0 * unit) / 2.0;
        icon(&mut pm, *b, sk::Transform::from_row(unit, 0.0, 0.0, unit, ox, oy), ink, s);
    }
    Some(pm)
}

fn icon(pm: &mut sk::Pixmap, b: Button, t: sk::Transform, ink: u32, s: f32) {
    let stroke = sk::Stroke { width: 1.6, line_cap: sk::LineCap::Round, line_join: sk::LineJoin::Round, ..Default::default() };
    let line = |pm: &mut sk::Pixmap, pts: &[(f32, f32)]| {
        if let Some(path) = polyline(pts) {
            pm.stroke_path(&path, &paint(ink), &stroke, t, None);
        }
    };
    let fill = |pm: &mut sk::Pixmap, path: Option<sk::Path>, alpha: u8| {
        if let Some(path) = path {
            let mut p = paint(ink);
            p.set_color(color(ink, alpha));
            pm.fill_path(&path, &p, sk::FillRule::Winding, t, None);
        }
    };
    let _ = s;
    match b {
        Button::Tool(Tool::Rect) => line(pm, &[(4.0, 5.0), (16.0, 5.0), (16.0, 15.0), (4.0, 15.0), (4.0, 5.0)]),
        Button::Tool(Tool::Ellipse) => {
            if let Some(path) = sk::Rect::from_xywh(3.5, 5.0, 13.0, 10.0).and_then(sk::PathBuilder::from_oval) {
                pm.stroke_path(&path, &paint(ink), &stroke, t, None);
            }
        }
        Button::Tool(Tool::Arrow) => {
            line(pm, &[(4.0, 16.0), (14.5, 5.5)]);
            line(pm, &[(9.0, 5.0), (15.0, 5.0), (15.0, 11.0)]);
        }
        Button::Tool(Tool::Pen) => {
            line(pm, &[(5.0, 15.0), (14.0, 6.0), (16.0, 8.0), (7.0, 17.0), (4.0, 17.0), (4.0, 14.0), (5.0, 15.0)]);
        }
        Button::Tool(Tool::Marker) => {
            fill(pm, sk::Rect::from_xywh(3.0, 11.0, 14.0, 5.0).map(sk::PathBuilder::from_rect), 110);
            line(pm, &[(7.0, 11.0), (12.0, 4.0), (15.0, 6.0), (11.0, 11.0)]);
        }
        Button::Tool(Tool::Text) => {
            line(pm, &[(4.5, 4.5), (15.5, 4.5)]);
            line(pm, &[(10.0, 4.5), (10.0, 16.0)]);
            line(pm, &[(7.5, 16.0), (12.5, 16.0)]);
        }
        Button::Tool(Tool::Mosaic) => {
            for (i, (x, y)) in [(4.0, 4.0), (10.0, 4.0), (4.0, 10.0), (10.0, 10.0)].into_iter().enumerate() {
                fill(pm, sk::Rect::from_xywh(x, y, 6.0, 6.0).map(sk::PathBuilder::from_rect), if i == 0 || i == 3 { 255 } else { 90 });
            }
        }
        Button::Tool(Tool::Blur) => {
            fill(pm, sk::PathBuilder::from_circle(10.0, 10.0, 7.0), 60);
            fill(pm, sk::PathBuilder::from_circle(10.0, 10.0, 4.5), 130);
            fill(pm, sk::PathBuilder::from_circle(10.0, 10.0, 2.0), 255);
        }
        Button::Undo | Button::Redo => {
            let flip = b == Button::Redo;
            let x = |v: f32| if flip { 20.0 - v } else { v };
            let mut pb = sk::PathBuilder::new();
            pb.move_to(x(5.0), 9.0);
            pb.line_to(x(12.0), 9.0);
            pb.quad_to(x(16.0), 9.0, x(16.0), 12.5);
            pb.quad_to(x(16.0), 16.0, x(12.0), 16.0);
            pb.line_to(x(8.0), 16.0);
            if let Some(path) = pb.finish() {
                pm.stroke_path(&path, &paint(ink), &stroke, t, None);
            }
            line(pm, &[(x(8.0), 6.0), (x(5.0), 9.0), (x(8.0), 12.0)]);
        }
        Button::Close => {
            line(pm, &[(5.0, 5.0), (15.0, 15.0)]);
            line(pm, &[(15.0, 5.0), (5.0, 15.0)]);
        }
        Button::Save => {
            line(pm, &[(10.0, 3.5), (10.0, 12.0)]);
            line(pm, &[(6.5, 8.5), (10.0, 12.0), (13.5, 8.5)]);
            line(pm, &[(4.0, 12.5), (4.0, 16.0), (16.0, 16.0), (16.0, 12.5)]);
        }
        Button::Copy => line(pm, &[(4.0, 10.5), (8.0, 14.5), (16.5, 5.5)]),
    }
}

/// 粗细和颜色面板画成一块图层，位置是 `panel.rect`。
pub(super) fn style_panel(panel: &StylePanel, size: Size, rgb: u32, tool: Tool, scale: f64) -> Option<sk::Pixmap> {
    let s = scale as f32;
    let mut pm = sk::Pixmap::new(panel.rect.w as u32, panel.rect.h as u32)?;
    panel_bg(&mut pm, s);
    let id = sk::Transform::identity();
    let local = |r: &Rect| ((r.x - panel.rect.x) as f32, (r.y - panel.rect.y) as f32, r.w as f32);
    for (i, (sz, r)) in panel.sizes.iter().enumerate() {
        let (x, y, w) = local(r);
        if *sz == size {
            if let Some(path) = sk::Rect::from_xywh(x + 2.0 * s, y + 2.0 * s, w - 4.0 * s, w - 4.0 * s).and_then(|c| rounded(c, 4.0 * s)) {
                pm.fill_path(&path, &paint(0xE3EEFB), sk::FillRule::Winding, id, None);
            }
        }
        let dot = [2.5, 4.0, 6.0][i] * s;
        let ink = if matches!(tool, Tool::Mosaic | Tool::Blur) { INK } else { rgb };
        if let Some(path) = sk::PathBuilder::from_circle(x + w / 2.0, y + w / 2.0, dot) {
            pm.fill_path(&path, &paint(ink), sk::FillRule::Winding, id, None);
            if ink == 0xFFFFFF {
                pm.stroke_path(&path, &paint(0xBBBBBB), &sk::Stroke { width: 1.0, ..Default::default() }, id, None);
            }
        }
    }
    for (c, r) in &panel.colors {
        let (x, y, w) = local(r);
        let inset = if *c == rgb { 3.0 } else { 6.0 } * s;
        if let Some(path) = sk::Rect::from_xywh(x + inset, y + inset, w - 2.0 * inset, w - 2.0 * inset).and_then(|c| rounded(c, 3.0 * s)) {
            pm.fill_path(&path, &paint(*c), sk::FillRule::Winding, id, None);
            if *c == 0xFFFFFF || *c == rgb {
                let ring = if *c == rgb { ACCENT } else { 0xBBBBBB };
                pm.stroke_path(&path, &paint(ring), &sk::Stroke { width: if *c == rgb { 1.5 * s } else { 1.0 }, ..Default::default() }, id, None);
            }
        }
    }
    Some(pm)
}

/// 预乘 RGBA 图层叠到不透明的 BGRA 屏幕缓冲上（`at` 为屏幕坐标，`stride`/`origin` 描述缓冲）。
pub(super) fn blend(dst: &mut [u32], stride: i32, rows: i32, layer: &sk::Pixmap, at: (i32, i32)) {
    let (w, h) = (layer.width() as i32, layer.height() as i32);
    let data = layer.data();
    for y in 0..h {
        let dy = at.1 + y;
        if dy < 0 || dy >= rows {
            continue;
        }
        for x in 0..w {
            let dx = at.0 + x;
            if dx < 0 || dx >= stride {
                continue;
            }
            let i = ((y * w + x) * 4) as usize;
            let a = data[i + 3] as u32;
            if a == 0 {
                continue;
            }
            let d = &mut dst[(dy * stride + dx) as usize];
            let inv = 255 - a;
            let ch = |shift: u32, src: u8| ((src as u32 + ((*d >> shift) & 255) * inv / 255).min(255)) << shift;
            *d = 0xFF00_0000 | ch(16, data[i]) | ch(8, data[i + 1]) | ch(0, data[i + 2]);
        }
    }
}

