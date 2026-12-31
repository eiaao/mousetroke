//! 绘制：标注画进选区画布，工具条和粗细颜色面板画到屏幕缓冲上，形状都写成 SVG 交给 resvg 画。
//!
//! 画布和屏幕缓冲都用 GDI 的 BGRA 字节顺序，tiny-skia 当 RGBA 用：截图、合成、复制到剪贴板都不用转换，
//! 只在着色时把红蓝对调（[`hex`]），存 PNG 时转一次（[`png`]）。模糊、马赛克、正片叠底各通道一样处理，不受影响。

use super::*;
use resvg::usvg;

const INK: u32 = 0x333333;
const ACCENT: u32 = 0x1E88E5;

/// 工具条的状态：当前工具、鼠标悬停的按钮、撤销重做能否用。
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct BarState {
    pub tool: Option<Tool>,
    pub hover: Option<Button>,
    pub can_undo: bool,
    pub can_redo: bool,
}

/// 0xRRGGBB 写成 SVG 颜色，红蓝对调。
pub(crate) fn hex(rgb: u32) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb & 255, (rgb >> 8) & 255, (rgb >> 16) & 255)
}

/// 把一段 SVG 画到 `pm` 上，`at` 是它的左上角。
pub(crate) fn svg(pm: &mut sk::PixmapMut, at: (i32, i32), body: &str) {
    let doc = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}">{body}</svg>"#, pm.width(), pm.height());
    if let Ok(tree) = usvg::Tree::from_str(&doc, &usvg::Options::default(), &usvg::Resolvers::default()) {
        resvg::render(&tree, sk::Transform::from_translate(at.0 as f32, at.1 as f32), pm);
    }
}

/// 截图里 `r`（相对整屏左上角，`stride` 是整屏宽）这块做成画布。
pub(super) fn crop(shot: &[u32], stride: i32, r: Rect) -> Option<sk::Pixmap> {
    let rows = (r.y..r.bottom()).map(|y| (y * stride + r.x) as usize);
    let data = rows.flat_map(|i| shot[i..i + r.w as usize].iter().flat_map(|p| p.to_le_bytes())).collect();
    sk::Pixmap::from_vec(data, sk::IntSize::from_wh(r.w as u32, r.h as u32)?)
}

/// 把 `from` 的 `region` 拷到 `to`（同尺寸画布）。
pub(super) fn copy_region(from: &sk::Pixmap, to: &mut sk::Pixmap, region: Rect) {
    let w = from.width() as i32;
    let Some(r) = region.intersect(&Rect::new(0, 0, w, from.height() as i32)) else { return };
    for y in r.y..r.bottom() {
        let (a, b) = (((y * w + r.x) * 4) as usize, ((y * w + r.right()) * 4) as usize);
        to.data_mut()[a..b].copy_from_slice(&from.data()[a..b]);
    }
}

/// 编成 PNG（转回 RGBA）。
pub(super) fn png(pm: &sk::Pixmap) -> Result<Vec<u8>, String> {
    let mut rgba = pm.clone();
    rgba.data_mut().chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
    rgba.encode_png().map_err(|e| e.to_string())
}

/// 一笔标注画多粗（物理像素）。
pub(super) fn width(m: &Mark, scale: f64) -> f32 {
    (m.size.width(m.tool) * scale) as f32
}

/// 画这一笔会改动的范围（画布坐标），含线宽和箭头。
pub(super) fn mark_bounds(m: &Mark, origin: (i32, i32), scale: f64) -> Rect {
    let w = width(m, scale);
    let (b, pad) = match m.tool {
        Tool::Text => {
            let (tw, th) = text_layout(&m.text, text_px(m.size, scale)).map_or((1, 1), |l| (l.w, l.h));
            (Rect::new(m.pts[0].0, m.pts[0].1, tw, th), 2)
        }
        Tool::Arrow => (m.bounds(), (w * 5.0) as i32 + 2),
        Tool::Blur => (m.bounds(), 0),
        // 方头笔帽斜放时伸出半个对角线
        Tool::Marker => (m.bounds(), (w * std::f32::consts::FRAC_1_SQRT_2).ceil() as i32 + 2),
        _ => (m.bounds(), (w / 2.0).ceil() as i32 + 2),
    };
    Rect::new(b.x - origin.0, b.y - origin.1, b.w, b.h).inflate(pad)
}

/// 把一笔标注画进画布。`origin`：画布左上角在屏幕上的位置。
pub(super) fn draw_mark(pm: &mut sk::Pixmap, m: &Mark, origin: (i32, i32), scale: f64) {
    let (w, c) = (width(m, scale), hex(m.color));
    let mut pts: Vec<(f32, f32)> = m.pts.iter().map(|p| ((p.0 - origin.0) as f32 + 0.5, (p.1 - origin.1) as f32 + 0.5)).collect();
    let ((ax, ay), (bx, by)) = (pts[0], pts[pts.len() - 1]);
    if pts.len() == 1 {
        // 单击只有一个点：补一段极短的线，圆头笔帽会画出一个点
        pts.push((ax + 0.01, ay));
    }
    let points: String = pts.iter().map(|(x, y)| format!("{x},{y} ")).collect();
    let line = |cap: &str| format!(r#"<polyline points="{points}" fill="none" stroke="{c}" stroke-width="{w}" stroke-linecap="{cap}" stroke-linejoin="round""#);
    let body = match m.tool {
        Tool::Rect => format!(r#"<rect x="{}" y="{}" width="{}" height="{}" fill="none" stroke="{c}" stroke-width="{w}"/>"#, ax.min(bx), ay.min(by), (bx - ax).abs().max(1.0), (by - ay).abs().max(1.0)),
        Tool::Ellipse => format!(r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" fill="none" stroke="{c}" stroke-width="{w}"/>"#, (ax + bx) / 2.0, (ay + by) / 2.0, ((bx - ax).abs() / 2.0).max(0.5), ((by - ay).abs() / 2.0).max(0.5)),
        Tool::Arrow => {
            let len = (bx - ax).hypot(by - ay);
            if len < 1.0 {
                return;
            }
            // 箭头长度随粗细变化，短箭头时不超过总长的六成
            let (ux, uy, head) = ((bx - ax) / len, (by - ay) / len, (w * 4.0 + 8.0).min(len * 0.6));
            let (half, cx, cy) = (head * 0.45, bx - ux * head, by - uy * head);
            let (l, r) = ((cx - uy * half, cy + ux * half), (cx + uy * half, cy - ux * half));
            format!(r#"<line x1="{ax}" y1="{ay}" x2="{}" y2="{}" stroke="{c}" stroke-width="{w}" stroke-linecap="round"/><polygon points="{bx},{by} {},{} {},{}" fill="{c}"/>"#, cx + ux, cy + uy, l.0, l.1, r.0, r.1)
        }
        Tool::Pen => line("round") + "/>",
        // 正片叠底：底下的字仍看得清，像荧光笔
        Tool::Marker => line("square") + r#" style="mix-blend-mode:multiply"/>"#,
        Tool::Mosaic => return mosaic(pm, &(line("round") + "/>"), mark_bounds(m, origin, scale), ((9.0 * scale).round() as i32).max(4)),
        Tool::Blur => return blur(pm, Rect::new(m.bounds().x - origin.0, m.bounds().y - origin.1, m.bounds().w, m.bounds().h), w.round().max(2.0) as usize),
        Tool::Text => {
            if let Some(l) = text_layout(&m.text, text_px(m.size, scale)) {
                draw_text(pm, &l, (m.pts[0].0 - origin.0, m.pts[0].1 - origin.1), m.color);
            }
            return;
        }
    };
    svg(&mut pm.as_mut(), (0, 0), &body);
}

/// 马赛克：笔迹（`stroke`，SVG）盖到的像素换成所在方块的平均色。方块按画布对齐，同一处多次涂抹结果一致。
fn mosaic(pm: &mut sk::Pixmap, stroke: &str, bounds: Rect, block: i32) {
    let full = Rect::new(0, 0, pm.width() as i32, pm.height() as i32);
    let Some(area) = bounds.intersect(&full) else { return };
    let Some(mut cover) = sk::Pixmap::new(area.w as u32, area.h as u32) else { return };
    svg(&mut cover.as_mut(), (-area.x, -area.y), stroke);
    let a = |x: i32, y: i32| cover.data()[(((y - area.y) * area.w + x - area.x) * 4 + 3) as usize] as u32;
    let cells = |r: Rect| (r.y..r.bottom()).flat_map(move |y| (r.x..r.right()).map(move |x| (x, y, ((y * full.w + x) * 4) as usize)));
    let data = pm.data_mut();
    for by in (area.y / block * block..area.bottom()).step_by(block as usize) {
        for bx in (area.x / block * block..area.right()).step_by(block as usize) {
            let Some(cell) = Rect::new(bx, by, block, block).intersect(&full) else { continue };
            let Some(hit) = cell.intersect(&area).filter(|h| cells(*h).any(|(x, y, _)| a(x, y) > 0)) else { continue };
            let mut sum = [0u32; 3];
            for (_, _, i) in cells(cell) {
                (0..3).for_each(|c| sum[c] += data[i + c] as u32);
            }
            let n = (cell.w * cell.h) as u32;
            for (x, y, i) in cells(hit) {
                let k = a(x, y);
                (0..3).for_each(|c| data[i + c] = ((sum[c] / n * k + data[i + c] as u32 * (255 - k)) / 255) as u8);
            }
        }
    }
}

/// 模糊：矩形区域横竖各做三遍滑动平均（近似高斯），边缘按夹紧取样。
fn blur(pm: &mut sk::Pixmap, r: Rect, radius: usize) {
    let pw = pm.width() as i32;
    let Some(r) = r.intersect(&Rect::new(0, 0, pw, pm.height() as i32)) else { return };
    let (w, h) = (r.w as usize, r.h as usize);
    let at = |x: usize, y: usize| ((r.y as usize + y) * pw as usize + r.x as usize + x) * 4;
    let data = pm.data_mut();
    let mut buf: Vec<[u32; 3]> = (0..w * h).map(|k| at(k % w, k / w)).map(|i| [data[i] as u32, data[i + 1] as u32, data[i + 2] as u32]).collect();
    for _ in 0..3 {
        for horizontal in [true, false] {
            let (lines, len) = if horizontal { (h, w) } else { (w, h) };
            let idx = |line: usize, k: usize| if horizontal { line * w + k } else { k * w + line };
            let src = buf.clone();
            for line in 0..lines {
                let px = |k: usize| src[idx(line, k.min(len - 1))];
                let mut sum = (0..=2 * radius).fold([0u32; 3], |s, k| add(s, px(k.saturating_sub(radius)), 1));
                for k in 0..len {
                    buf[idx(line, k)] = sum.map(|v| v / (2 * radius as u32 + 1));
                    sum = add(add(sum, px(k + radius + 1), 1), px(k.saturating_sub(radius)), -1);
                }
            }
        }
    }
    for (k, v) in buf.iter().enumerate() {
        let i = at(k % w, k / w);
        (0..3).for_each(|c| data[i + c] = v[c] as u8);
    }
}

fn add(a: [u32; 3], b: [u32; 3], sign: i32) -> [u32; 3] {
    [0, 1, 2].map(|c| (a[c] as i32 + sign * b[c] as i32) as u32)
}

// ---------------------------------------------------------------- 工具条与面板

/// 按钮图标：20×20 设计稿上的 SVG，线条用 `currentColor`。
fn icon(b: Button) -> &'static str {
    match b {
        Button::Tool(Tool::Rect) => r#"<path d="M4 5H16V15H4Z"/>"#,
        Button::Tool(Tool::Ellipse) => r#"<ellipse cx="10" cy="10" rx="6.5" ry="5"/>"#,
        Button::Tool(Tool::Arrow) => r#"<path d="M4 16L14.5 5.5M9 5H15V11"/>"#,
        Button::Tool(Tool::Pen) => r#"<path d="M5 15L14 6L16 8L7 17H4V14Z"/>"#,
        Button::Tool(Tool::Marker) => r#"<rect x="3" y="11" width="14" height="5" fill="currentColor" stroke="none" opacity=".43"/><path d="M7 11L12 4L15 6L11 11"/>"#,
        Button::Tool(Tool::Text) => r#"<path d="M4.5 4.5H15.5M10 4.5V16M7.5 16H12.5"/>"#,
        Button::Tool(Tool::Mosaic) => r#"<g fill="currentColor" stroke="none"><path d="M4 4h6v6H4zM10 10h6v6h-6z"/><path d="M10 4h6v6h-6zM4 10h6v6H4z" opacity=".35"/></g>"#,
        Button::Tool(Tool::Blur) => r#"<g fill="currentColor" stroke="none"><circle cx="10" cy="10" r="7" opacity=".24"/><circle cx="10" cy="10" r="4.5" opacity=".51"/><circle cx="10" cy="10" r="2"/></g>"#,
        Button::Undo => r#"<path d="M5 9H12Q16 9 16 12.5Q16 16 12 16H8M8 6L5 9L8 12"/>"#,
        Button::Redo => r#"<path d="M15 9H8Q4 9 4 12.5Q4 16 8 16H12M12 6L15 9L12 12"/>"#,
        Button::Close => r#"<path d="M5 5L15 15M15 5L5 15"/>"#,
        Button::Pin => r#"<path d="M7.5 3.5H12.5M8.5 3.5L8 9L5.5 11.5H14.5L12 9L11.5 3.5M10 11.5V16.5"/>"#,
        Button::Ocr => r#"<path d="M3.5 7V3.5H7M13 3.5H16.5V7M16.5 13V16.5H13M7 16.5H3.5V13M7 7H13M10 7V13.5"/>"#,
        Button::Save => r#"<path d="M10 3.5V12M6.5 8.5L10 12L13.5 8.5M4 12.5V16H16V12.5"/>"#,
        Button::Copy => r#"<path d="M4 10.5L8 14.5L16.5 5.5"/>"#,
    }
}

/// 圆角矩形（`attrs` 是填充、描边等属性）。
pub(crate) fn rounded(x: f64, y: f64, w: f64, h: f64, radius: f64, attrs: &str) -> String {
    format!(r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{radius}" {attrs}/>"#)
}

/// 白底圆角面板，`r` 是面板的屏幕位置。
fn panel(r: Rect, s: f64) -> String {
    rounded(0.5, 0.5, r.w as f64 - 1.0, r.h as f64 - 1.0, 6.0 * s, r##"fill="#FFFFFF" stroke="#000000" stroke-opacity=".16""##)
}

/// 工具条的 SVG（相对 `bar.rect` 左上角）。
pub(super) fn toolbar(bar: &model::Toolbar, st: &BarState, s: f64) -> String {
    let mut out = panel(bar.rect, s);
    for x in &bar.separators {
        out += &format!(r##"<path d="M{0} {1}V{2}" stroke="#DDDDDD"/>"##, (x - bar.rect.x) as f64 + 0.5, 9.0 * s, bar.rect.h as f64 - 9.0 * s);
    }
    for (b, r) in &bar.buttons {
        let (x, y, w) = ((r.x - bar.rect.x) as f64, (r.y - bar.rect.y) as f64, r.w as f64);
        let active = matches!(b, Button::Tool(t) if Some(*t) == st.tool);
        let disabled = (*b == Button::Undo && !st.can_undo) || (*b == Button::Redo && !st.can_redo);
        let bg = if active { Some(ACCENT) } else if st.hover == Some(*b) && !disabled { Some(0xEDEDED) } else { None };
        if let Some(bg) = bg {
            out += &rounded(x + 2.0 * s, y + 2.0 * s, w - 4.0 * s, w - 4.0 * s, 4.0 * s, &format!(r#"fill="{}""#, hex(bg)));
        }
        let ink = if active { 0xFFFFFF } else if disabled { 0xB8B8B8 } else if *b == Button::Copy { ACCENT } else { INK };
        let (ox, oy) = (x + (w - 20.0 * s) / 2.0, y + (w - 20.0 * s) / 2.0);
        out += &format!(r#"<g transform="translate({ox} {oy}) scale({s})" color="{}" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">{}</g>"#, hex(ink), icon(*b));
    }
    out
}

/// 粗细和颜色面板的 SVG（相对 `p.rect` 左上角）。马赛克、模糊的粗细点用深灰。
pub(super) fn style_panel(p: &model::StylePanel, size: Size, rgb: u32, tool: Tool, s: f64) -> String {
    let mut out = panel(p.rect, s);
    let local = |r: &Rect| ((r.x - p.rect.x) as f64, (r.y - p.rect.y) as f64, r.w as f64);
    let ink = if matches!(tool, Tool::Mosaic | Tool::Blur) { INK } else { rgb };
    for (i, (sz, r)) in p.sizes.iter().enumerate() {
        let (x, y, w) = local(r);
        if *sz == size {
            out += &rounded(x + 2.0 * s, y + 2.0 * s, w - 4.0 * s, w - 4.0 * s, 4.0 * s, &format!(r#"fill="{}""#, hex(0xE3EEFB)));
        }
        let ring = if ink == 0xFFFFFF { r##" stroke="#BBBBBB""## } else { "" };
        out += &format!(r#"<circle cx="{}" cy="{}" r="{}" fill="{}"{ring}/>"#, x + w / 2.0, y + w / 2.0, [2.5, 4.0, 6.0][i] * s, hex(ink));
    }
    for (c, r) in &p.colors {
        let (x, y, w) = local(r);
        let inset = if *c == rgb { 3.0 } else { 6.0 } * s;
        let ring = if *c == rgb { format!(r#" stroke="{}" stroke-width="{}""#, hex(ACCENT), 1.5 * s) } else if *c == 0xFFFFFF { r##" stroke="#BBBBBB""##.into() } else { String::new() };
        out += &rounded(x + inset, y + inset, w - 2.0 * inset, w - 2.0 * inset, 3.0 * s, &format!(r#"fill="{}"{ring}"#, hex(*c)));
    }
    out
}
