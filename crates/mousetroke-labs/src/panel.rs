//! 「显示手势列表」面板的绘制（#210）：tiny-skia 画底色、阴影、悬停、缩略图和滚动条，
//! 文字只记录位置，由各平台用系统字体画（同按键显示、桌宠）。布局来自 `mousetroke_core::panel`。

use mousetroke_core::cheatsheet::{glyph, Glyph, GroupKind};
use mousetroke_core::i18n::{t, tf};
pub use mousetroke_core::panel::Panel;
use mousetroke_core::panel::{Row, MARGIN, PAD, ROW_H, SEARCH_H, TITLE_H, WIDTH};
use resvg::tiny_skia::{Color, FillRule, FilterQuality, IntSize, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform};

/// 以下是卡片内的逻辑像素。缩略图列：左边距、列宽、方框边长。
const GLYPH_X: f32 = 12.;
const GLYPH_COL: f32 = 64.;
const GLYPH: f32 = 22.;
/// 手势名的左边距与右边距。
const NAME_X: f32 = GLYPH_X + GLYPH_COL + 10.;
const RIGHT_PAD: f32 = 14.;
/// 标题行右侧专属数量的宽度。
const COUNT_W: f32 = 110.;
const RADIUS: f32 = 10.;
/// 标题行左侧程序图标的边长。
pub const ICON: f32 = 20.;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// 一段文字：在 `[x, x + w]` 内按 `align` 对齐，竖直居中于 `y`，放不下时末尾省略。单位为图像像素。
#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub size: f32,
    /// 0xRRGGBB。
    pub color: u32,
    pub align: Align,
    pub bold: bool,
}

/// 绘制结果：预乘 ARGB 像素（`A<<24 | R<<16 | G<<8 | B`）和待平台绘制的文字。
pub struct Image {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u32>,
    pub texts: Vec<Text>,
}

/// 正方形图标：预乘 ARGB 像素，边长 `size`。
#[derive(Debug, Clone, PartialEq)]
pub struct Icon {
    pub size: u32,
    pub px: Vec<u32>,
}

impl Icon {
    /// Windows 图标位图（BGRA、非预乘、自上而下）→ 预乘图标。老式没有 alpha 的图标
    /// 按 AND 掩码（同样展开成 32 位，非 0 = 透明）补透明。
    pub fn from_bgra(size: u32, bgra: &[u8], mask: Option<&[u8]>) -> Self {
        let has_alpha = bgra.chunks_exact(4).any(|p| p[3] != 0);
        let px = bgra
            .chunks_exact(4)
            .enumerate()
            .map(|(i, p)| {
                let a = match (has_alpha, mask) {
                    (true, _) => p[3] as u32,
                    (false, Some(mask)) if mask[i * 4] != 0 => 0,
                    (false, _) => 255,
                };
                let pre = |c: u8| c as u32 * a / 255;
                a << 24 | pre(p[2]) << 16 | pre(p[1]) << 8 | pre(p[0])
            })
            .collect();
        Self { size, px }
    }
}

/// 平台取到的目标程序信息；取不到的项为空。
#[derive(Debug, Clone, PartialEq)]
pub struct AppInfo {
    /// 系统显示名（如“Google Chrome”）。
    pub name: Option<String>,
    pub icon: Option<Icon>,
}

/// 配色与按键显示的浅色/深色胶囊一致。
struct Theme {
    bg: u32,
    text: u32,
    dim: u32,
    accent: u32,
    /// 边框、分隔线、悬停底色的颜色（各自用不同透明度）。
    ink: u32,
}

const LIGHT: Theme = Theme { bg: 0xf2f6fc, text: 0x15263b, dim: 0x5b6b80, accent: 0x057ebc, ink: 0x15263b };
const DARK: Theme = Theme { bg: 0x172439, text: 0xffffff, dim: 0x9fb3cc, accent: 0x18c8ff, ink: 0xffffff };

pub fn paint(c: u32, a: u8) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(Color::from_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, a));
    p.anti_alias = true;
    p
}

/// 圆角矩形（三次曲线近似圆弧）。
pub fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let k = r * (1. - 0.5523);
    let mut p = PathBuilder::new();
    p.move_to(x + r, y);
    p.line_to(x + w - r, y);
    p.cubic_to(x + w - k, y, x + w, y + k, x + w, y + r);
    p.line_to(x + w, y + h - r);
    p.cubic_to(x + w, y + h - k, x + w - k, y + h, x + w - r, y + h);
    p.line_to(x + r, y + h);
    p.cubic_to(x + k, y + h, x, y + h - k, x, y + h - r);
    p.line_to(x, y + r);
    p.cubic_to(x, y + k, x + k, y, x + r, y);
    p.close();
    p.finish()
}

pub fn fill(pm: &mut Pixmap, path: Option<Path>, c: u32, a: u8, tr: Transform) {
    if let Some(path) = path {
        pm.fill_path(&path, &paint(c, a), FillRule::Winding, tr, None);
    }
}

pub fn line(pm: &mut Pixmap, points: &[(f32, f32)], c: u32, a: u8, width: f32, tr: Transform) {
    let mut p = PathBuilder::new();
    p.move_to(points[0].0, points[0].1);
    for &(x, y) in &points[1..] {
        p.line_to(x, y);
    }
    if let Some(path) = p.finish() {
        let stroke = Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
        pm.stroke_path(&path, &paint(c, a), &stroke, tr, None);
    }
}

/// 卡片 (x, y, w, h) 的阴影：向外逐圈变淡，略向下偏。
pub fn shadow(pm: &mut Pixmap, (x, y, w, h): (f32, f32, f32, f32), radius: f32, tr: Transform) {
    for i in 0..6 {
        let e = (6 - i) as f32 * 2.;
        fill(pm, rounded(x - e, y - e + 3., w + e * 2., h + e * 2., radius + e), 0, 7, tr);
    }
}

pub fn image(pm: &Pixmap, texts: Vec<Text>) -> Image {
    let px = pm.pixels().iter().map(|p| u32::from_be_bytes([p.alpha(), p.red(), p.green(), p.blue()])).collect();
    Image { w: pm.width(), h: pm.height(), px, texts }
}

/// 缩略图折线：起点实心圆、终点箭头，同设置界面的 `TraceGlyph`。
fn trace(pm: &mut Pixmap, points: &[(f32, f32)], c: u32, tr: Transform) {
    let width = 1.8;
    line(pm, points, c, 255, width, tr);
    fill(pm, PathBuilder::from_circle(points[0].0, points[0].1, width * 1.2), c, 255, tr);
    let [.., (x1, y1), (x2, y2)] = points else { return };
    let angle = (y2 - y1).atan2(x2 - x1);
    let l = width * 3.2;
    let mut head = PathBuilder::new();
    head.move_to(*x2, *y2);
    for t in [0.5f32, -0.5] {
        head.line_to(x2 - l * (angle + t).cos(), y2 - l * (angle + t).sin());
    }
    head.close();
    fill(pm, head.finish(), c, 255, tr);
}

/// 按面板的布局和状态画一帧；`dark` 跟随系统深浅色，`app` 是平台取到的程序图标和系统显示名。
pub fn render(p: &Panel, dark: bool, app: &AppInfo) -> Image {
    let theme = if dark { &DARK } else { &LIGHT };
    let s = p.area.scale;
    let (w, h) = p.size();
    let (pw, ph) = ((w * s).ceil() as u32, (h * s).ceil() as u32);
    let mut pm = Pixmap::new(pw, ph).expect("panel size is never zero");
    let tr = Transform::from_scale(s, s);
    let (cw, ch) = (WIDTH, h - MARGIN * 2.);
    shadow(&mut pm, (MARGIN, MARGIN, cw, ch), RADIUS, tr);
    fill(&mut pm, rounded(MARGIN, MARGIN, cw, ch, RADIUS), theme.bg, 255, tr);
    if let Some(border) = rounded(MARGIN + 0.5, MARGIN + 0.5, cw - 1., ch - 1., RADIUS - 0.5) {
        pm.stroke_path(&border, &paint(theme.ink, 36), &Stroke { width: 1., ..Default::default() }, tr, None);
    }
    let mut texts = Vec::new();
    let mut text = |text: String, x: f32, y: f32, w: f32, size: f32, color: u32, align: Align, bold: bool| {
        texts.push(Text { text, x: x * s, y: y * s, w: w * s, size: size * s, color, align, bold });
    };
    // 标题行：程序图标和名称（用户起的名字 > 系统显示名 > 文件名），右侧专属数量
    let mut title_x = MARGIN + 14.;
    if let Some(icon) = &app.icon {
        let image = IntSize::from_wh(icon.size, icon.size).and_then(|size| Pixmap::from_vec(icon.px.iter().flat_map(|p| {
            let [a, r, g, b] = p.to_be_bytes();
            [r, g, b, a]
        }).collect(), size));
        if let Some(image) = image {
            let k = ICON * s / icon.size as f32;
            let (x, y) = (title_x * s, (MARGIN + (TITLE_H - ICON) / 2.) * s);
            pm.draw_pixmap(0, 0, image.as_ref(), &PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() }, Transform::from_row(k, 0., 0., k, x, y), None);
            title_x += ICON + 8.;
        }
    }
    let title = match (&app.name, p.named) {
        (Some(name), false) => name.clone(),
        _ => p.title.clone(),
    };
    let own = p.sheet.own().len();
    let count_w = if own > 0 { COUNT_W } else { 0. };
    text(title, title_x, MARGIN + TITLE_H / 2., MARGIN + WIDTH - RIGHT_PAD - count_w - title_x, 14., theme.text, Align::Left, true);
    if own > 0 {
        text(tf("cheatsheet.own_count", &[("n", &own.to_string())]), MARGIN + WIDTH - RIGHT_PAD - COUNT_W, MARGIN + TITLE_H / 2., COUNT_W, 12., theme.dim, Align::Right, false);
    }
    line(&mut pm, &[(MARGIN, MARGIN + TITLE_H), (MARGIN + WIDTH, MARGIN + TITLE_H)], theme.ink, 28, 1., tr);
    // 搜索框：放大镜 + 输入的文字（没有输入时是提示）
    let (field_y, field_h) = (MARGIN + TITLE_H + 5., SEARCH_H - 10.);
    fill(&mut pm, rounded(MARGIN + 10., field_y, WIDTH - 20., field_h, 6.), theme.ink, if dark { 26 } else { 14 }, tr);
    let mid = field_y + field_h / 2.;
    if let Some(lens) = PathBuilder::from_circle(MARGIN + 23., mid - 1., 4.5) {
        pm.stroke_path(&lens, &paint(theme.dim, 255), &Stroke { width: 1.5, ..Default::default() }, tr, None);
    }
    line(&mut pm, &[(MARGIN + 26.5, mid + 2.5), (MARGIN + 29.5, mid + 5.5)], theme.dim, 255, 1.5, tr);
    match p.query.is_empty() {
        true => text(t("cheatsheet.search_placeholder").into(), MARGIN + 36., mid, WIDTH - 36. - RIGHT_PAD, 13., theme.dim, Align::Left, false),
        false => text(p.query.clone(), MARGIN + 36., mid, WIDTH - 36. - RIGHT_PAD, 13., theme.text, Align::Left, false),
    }
    line(&mut pm, &[(MARGIN, MARGIN + TITLE_H + SEARCH_H), (MARGIN + WIDTH, MARGIN + TITLE_H + SEARCH_H)], theme.ink, 28, 1., tr);
    for (k, (row, top)) in p.rows().into_iter().enumerate() {
        if p.selected == Some(row) {
            fill(&mut pm, rounded(MARGIN + 6., top + 2., WIDTH - 12., ROW_H - 4., 6.), theme.accent, if dark { 46 } else { 30 }, tr);
        }
        let mid = top + ROW_H / 2.;
        match row {
            Row::Entry(i) => {
                let entry = p.entry(i);
                match glyph(&entry.pattern, GLYPH, 3.) {
                    Glyph::Path(points) => {
                        let (gx, gy) = (MARGIN + GLYPH_X + (GLYPH_COL - GLYPH) / 2., top + (ROW_H - GLYPH) / 2.);
                        trace(&mut pm, &points, theme.accent, tr.pre_translate(gx, gy));
                    }
                    Glyph::Text(pattern) => text(pattern, MARGIN + GLYPH_X, mid, GLYPH_COL, 11., theme.dim, Align::Center, false),
                }
                text(entry.label(), MARGIN + NAME_X, mid, WIDTH - NAME_X - RIGHT_PAD, 13., theme.text, Align::Left, false);
            }
            Row::Header(g) => {
                if k > 0 {
                    line(&mut pm, &[(MARGIN + 12., top + 0.5), (MARGIN + WIDTH - 12., top + 0.5)], theme.ink, 28, 1., tr);
                }
                let group = &p.sheet.groups[g];
                let n = group.entries.len().to_string();
                let mut label = match &group.kind {
                    GroupKind::Group(name) => tf("cheatsheet.group", &[("name", name), ("n", &n)]),
                    GroupKind::Own | GroupKind::Global => tf("cheatsheet.shared", &[("n", &n)]),
                };
                label.push_str(if p.visible(g) > 0 { " ▾" } else { " ▸" });
                text(label, MARGIN + 14., mid, WIDTH - 14. - RIGHT_PAD, 12., theme.dim, Align::Left, true);
            }
            Row::More(g) => {
                let rest = p.sheet.groups[g].entries.len() - p.visible(g);
                text(format!("{} ▾", tf("cheatsheet.more", &[("n", &rest.to_string())])), MARGIN + NAME_X, mid, WIDTH - NAME_X - RIGHT_PAD, 12., theme.dim, Align::Left, false);
            }
            Row::Empty => text(t("cheatsheet.no_match").into(), MARGIN + 14., mid, WIDTH - 14. - RIGHT_PAD, 13., theme.dim, Align::Left, false),
        }
    }
    // 滚动条
    let (scroll, shown, total) = p.scroll_state();
    if total > shown {
        let (body_top, body_h) = (MARGIN + TITLE_H + SEARCH_H + PAD, shown as f32 * ROW_H);
        let thumb = (body_h * shown as f32 / total as f32).max(16.);
        let y = body_top + (body_h - thumb) * scroll as f32 / (total - shown) as f32;
        fill(&mut pm, rounded(MARGIN + WIDTH - 7., y, 3., thumb, 1.5), theme.ink, 90, tr);
    }
    image(&pm, texts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mousetroke_core::cheatsheet::{Entry, Group, GroupKind, Sheet};
    use mousetroke_core::i18n::{t, tf};
    use mousetroke_core::panel::{Area, Row, MARGIN, ROW_H, TITLE_H, WIDTH};
    use mousetroke_core::schema::{Action, MouseButton, PatternKey, Step};

    fn entry(name: &str, pattern: Vec<Step>) -> Entry {
        Entry { name: name.into(), pattern, action: Action::Shell { script: String::new() } }
    }

    const NO_APP: AppInfo = AppInfo { name: None, icon: None };

    fn panel(scale: f32) -> Panel {
        let right = Step::Press { key: PatternKey::Mouse(MouseButton::Right) };
        let sheet = Sheet {
            groups: vec![
                Group { kind: GroupKind::Own, entries: vec![entry("Close tab", vec![right.clone(), Step::Trace { points: vec![0, 0, 0, 50, 50, 50] }])] },
                Group { kind: GroupKind::Global, entries: vec![entry("Corner", vec![Step::Edge { edge: mousetroke_core::edge::RIGHT_TOP }]), entry("Down", vec![right, Step::Trace { points: vec![0, 0, 0, 50] }])] },
            ],
        };
        let mut p = Panel::new("Chrome".into(), sheet, (200, 200), Area { work: (0, 0, 1920, 1080), unit: scale, scale });
        p.named = true;
        p
    }

    fn alpha(img: &Image, x: f32, y: f32) -> u32 {
        img.px[y as usize * img.w as usize + x as usize] >> 24
    }

    fn texts(img: &Image) -> Vec<&str> {
        img.texts.iter().map(|t| t.text.as_str()).collect()
    }

    #[test]
    fn draws_title_search_box_groups_and_text_glyphs() {
        let p = panel(1.);
        let img = render(&p, false, &NO_APP);
        let (w, h) = p.size();
        assert_eq!((img.w, img.h), (w.ceil() as u32, h.ceil() as u32));
        assert_eq!(alpha(&img, 1., 1.), 0, "四角是透明的阴影留边");
        assert_eq!(alpha(&img, w / 2., MARGIN + TITLE_H / 2.), 255, "卡片不透明");
        let own = tf("cheatsheet.own_count", &[("n", "1")]);
        let shared = format!("{} ▾", tf("cheatsheet.shared", &[("n", "2")]));
        let corner = t("edge.3");
        assert_eq!(texts(&img), ["Chrome", own.as_str(), t("cheatsheet.search_placeholder"), "Close tab", shared.as_str(), corner, "Corner", "Down"]);
        // 标题靠左、数量靠右；没有轨迹的手势在缩略图位置居中显示模式文字；手势名在缩略图右边
        assert_eq!((img.texts[0].align, img.texts[1].align, img.texts[5].align), (Align::Left, Align::Right, Align::Center));
        assert!(img.texts[3].x > MARGIN + 60. && img.texts[3].x + img.texts[3].w <= MARGIN + WIDTH);
        // 轨迹缩略图画在行首
        let (_, top) = p.rows()[0];
        let bg = |x: u32| img.px[((MARGIN + TITLE_H / 2.) as u32 * img.w + x) as usize];
        assert!((MARGIN as u32 + 12..MARGIN as u32 + 76).any(|x| (top as u32..(top + ROW_H) as u32).any(|y| img.px[(y * img.w + x) as usize] != bg(x))));
    }

    #[test]
    fn group_titles_more_rows_and_search_states() {
        let sheet = Sheet { groups: vec![Group { kind: GroupKind::Group("Browsers".into()), entries: (0..20).map(|i| entry(&format!("g{i}"), Vec::new())).collect() }] };
        let mut p = Panel::new("notepad.exe".into(), sheet, (0, 0), Area { work: (0, 0, 1920, 1080), unit: 1., scale: 1. });
        let header = format!("{} ▾", tf("cheatsheet.group", &[("name", "Browsers"), ("n", "20")]));
        let more = format!("{} ▾", tf("cheatsheet.more", &[("n", "5")]));
        let img = render(&p, false, &NO_APP);
        assert!(texts(&img).contains(&header.as_str()) && texts(&img).contains(&more.as_str()));
        p.toggle_group(0);
        let collapsed = format!("{} ▸", tf("cheatsheet.group", &[("name", "Browsers"), ("n", "20")]));
        assert!(texts(&render(&p, false, &NO_APP)).contains(&collapsed.as_str()));
        // 输入后显示输入的文字而不是提示；没有结果时显示提示行
        p.push_char('g');
        p.push_char('7');
        let t2 = render(&p, false, &NO_APP);
        assert!(texts(&t2).contains(&"g7") && !texts(&t2).contains(&t("cheatsheet.search_placeholder")));
        p.push_char('x');
        assert!(texts(&render(&p, false, &NO_APP)).contains(&t("cheatsheet.no_match")));
    }

    #[test]
    fn title_uses_the_system_name_and_icon_unless_the_user_named_the_app() {
        let red = Icon { size: 4, px: vec![0xffff0000; 16] };
        let app = AppInfo { name: Some("Google Chrome".into()), icon: Some(red) };
        let mut p = panel(2.);
        let named = render(&p, false, &app);
        assert_eq!(named.texts[0].text, "Chrome", "用户起的名字优先");
        p.named = false;
        let img = render(&p, false, &app);
        assert_eq!(img.texts[0].text, "Google Chrome");
        // 图标画在标题左边（20×20 逻辑像素，按缩放放大），名称右移
        let (x, y) = ((MARGIN + 14. + 10.) * 2., (MARGIN + TITLE_H / 2.) * 2.);
        assert_eq!(img.px[y as usize * img.w as usize + x as usize], 0xffff0000);
        let plain = render(&p, false, &NO_APP);
        assert_eq!(plain.texts[0].text, "Chrome", "取不到系统名称时用文件名");
        assert!(img.texts[0].x > plain.texts[0].x);
        assert_ne!(plain.px[y as usize * plain.w as usize + x as usize], 0xffff0000);
    }

    #[test]
    fn selection_highlights_the_row_and_follows_the_theme() {
        let mut p = panel(1.);
        let (_, top) = p.rows()[1];
        let at = |img: &Image| img.px[(top + ROW_H / 2.) as usize * img.w as usize + (MARGIN + WIDTH - 30.) as usize];
        let plain = render(&p, false, &NO_APP);
        p.selected = Some(Row::Header(1));
        let selected = render(&p, false, &NO_APP);
        assert_ne!(at(&plain), at(&selected));
        let dark = render(&p, true, &NO_APP);
        assert_ne!(at(&dark), at(&selected));
        assert_ne!(dark.texts[0].color, selected.texts[0].color);
    }

    #[test]
    fn high_dpi_scales_pixels_and_text_positions() {
        let (one, two) = (render(&panel(1.), false, &NO_APP), render(&panel(2.), false, &NO_APP));
        assert_eq!((two.w, two.h), (one.w * 2, one.h * 2));
        for (a, b) in one.texts.iter().zip(&two.texts) {
            assert_eq!((b.x, b.y, b.w, b.size), (a.x * 2., a.y * 2., a.w * 2., a.size * 2.));
        }
    }

    #[test]
    fn scrollbar_appears_only_for_long_lists() {
        let entries: Vec<Entry> = (0..60).map(|i| entry(&format!("g{i}"), Vec::new())).collect();
        let mut long = Panel::new("Notepad".into(), Sheet { groups: vec![Group { kind: GroupKind::Global, entries }] }, (0, 0), Area { work: (0, 0, 1920, 1080), unit: 1., scale: 1. });
        long.toggle_group(0);
        long.toggle_group(0);
        long.scroll = 0;
        let short = panel(1.);
        let bar = |p: &Panel| {
            let img = render(p, false, &NO_APP);
            let x = (MARGIN + WIDTH - 5.) as usize;
            let (_, top) = p.rows()[0];
            // 同一列在标题行是卡片底色
            img.px[(top + 4.) as usize * img.w as usize + x] != img.px[(MARGIN + TITLE_H / 2.) as usize * img.w as usize + x]
        };
        assert!(bar(&long));
        assert!(!bar(&short));
    }

    #[test]
    fn windows_icon_bitmaps_become_premultiplied_icons() {
        // 半透明红：预乘后颜色减半
        let icon = Icon::from_bgra(1, &[0, 0, 255, 128], None);
        assert_eq!(icon.px, [0x80800000]);
        // 老式图标没有 alpha：按掩码补透明（掩码非 0 = 透明）
        let icon = Icon::from_bgra(2, &[255, 0, 0, 0, 0, 255, 0, 0, 1, 2, 3, 0, 9, 9, 9, 0], Some(&[0, 0, 0, 0, 255, 255, 255, 0, 0, 0, 0, 0, 255, 255, 255, 0]));
        assert_eq!(icon.px, [0xff0000ff, 0, 0xff030201, 0]);
    }
}
