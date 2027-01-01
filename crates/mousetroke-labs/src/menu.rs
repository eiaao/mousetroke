//! 弹出菜单的绘制（#328）：tiny-skia 画卡片，文字只记录位置，由各平台用系统字体画（同手势列表面板）。
//! 位置来自 `mousetroke_core::menu`，颜色来自样式数据；这里不认识具体是哪种样式。

use std::collections::HashMap;
use std::path::Path;

use mousetroke_core::menu::{Card, ARROW_W, PAD, STRIP_H};
use mousetroke_core::menu_icon::{self, MenuIcon};
use mousetroke_core::menu_style::{Colors, Metrics};
use mousetroke_core::panel::MARGIN;
use resvg::tiny_skia::{FillRule, FilterQuality, IntSize, Pixmap, PixmapPaint, Stroke, Transform};
use resvg::usvg;

use crate::panel::{fill, image, line, paint, rounded, shadow, Align, Icon, Image, Text};

const RADIUS: f32 = 8.0;
const ROW_RADIUS: f32 = 4.0;
/// 深色菜单里，偏暗的网站图标下面垫的底色（设置界面 `styles.css` 的 `.dark-icon` 相同）。
const PLATE: u32 = 0xf2f4f7;

/// 菜单用到的图片图标：程序图标、上传的图片、网站图标。取不到的不在里面，绘制时换成备用的样子。
pub type Icons = HashMap<MenuIcon, Icon>;

/// 取出 `icons` 里的图片图标，边长 `size` 像素。`sites` 是存网站图标的文件夹（只读本机文件，不联网），
/// `app` 取程序图标。
pub fn load_icons<'a>(icons: impl IntoIterator<Item = &'a MenuIcon>, size: u32, sites: &Path, mut app: impl FnMut(&str) -> Option<Icon>) -> Icons {
    let mut loaded = Icons::new();
    for icon in icons {
        let mut next = Some(icon);
        while let Some(icon) = next.take() {
            if loaded.contains_key(icon) {
                break;
            }
            let image = match icon {
                MenuIcon::App { id, or } => {
                    let image = app(id);
                    next = image.is_none().then_some(&**or);
                    image
                }
                MenuIcon::Image(data) => crate::floater::decode(data).and_then(|pm| resize(&pm, size)),
                MenuIcon::Site { host, .. } => std::fs::read(sites.join(format!("{host}.png"))).ok().and_then(|png| resize(&Pixmap::decode_png(&png).ok()?, size)),
                MenuIcon::None | MenuIcon::Builtin(_) => None,
            };
            loaded.extend(image.map(|image| (icon.clone(), image)));
        }
    }
    loaded
}

/// 图片放进 `size` 见方的图标里居中。缩小时按面积平均，细节不会断开。
pub fn resize(pm: &Pixmap, size: u32) -> Option<Icon> {
    let longest = pm.width().max(pm.height());
    if longest <= size {
        let mut target = Pixmap::new(size, size)?;
        let k = size as f32 / longest as f32;
        let center = |v: u32| (size as f32 - v as f32 * k) / 2.0;
        let paint = PixmapPaint { quality: FilterQuality::Bicubic, ..Default::default() };
        target.draw_pixmap(0, 0, pm.as_ref(), &paint, Transform::from_row(k, 0.0, 0.0, k, center(pm.width()), center(pm.height())), None);
        return Some(Icon { size, px: image(&target, Vec::new()).px });
    }
    let (left, top) = ((longest - pm.width()) as f32 / 2.0, (longest - pm.height()) as f32 / 2.0);
    let k = longest as f32 / size as f32;
    // 目标像素 i 盖住的源像素和各自的份额
    let cover = |i: u32, offset: f32, len: u32| {
        let (from, to) = (i as f32 * k - offset, (i + 1) as f32 * k - offset);
        (from.max(0.0) as u32..(to.ceil().max(0.0) as u32).min(len)).map(move |p| (p, (to.min(p as f32 + 1.0) - from.max(p as f32)).max(0.0)))
    };
    let pixels = pm.pixels();
    let px = (0..size * size).map(|i| {
        let mut sum = [0.0f32; 4];
        for (y, wy) in cover(i / size, top, pm.height()) {
            for (x, wx) in cover(i % size, left, pm.width()) {
                let c = pixels[(y * pm.width() + x) as usize];
                for (sum, v) in sum.iter_mut().zip([c.alpha(), c.red(), c.green(), c.blue()]) {
                    *sum += v as f32 * wx * wy;
                }
            }
        }
        u32::from_be_bytes(sum.map(|v| (v / (k * k)).round() as u8))
    });
    Some(Icon { size, px: px.collect() })
}

/// 内置线条图标，左上角在 (x, y)。
fn glyph(pm: &mut Pixmap, name: &str, (x, y, size): (f32, f32, f32), color: u32, tr: Transform) {
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="{}" fill="none" stroke="#{color:06x}" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/></svg>"##,
        menu_icon::path(name)
    );
    if let Ok(tree) = usvg::Tree::from_str(&svg, &usvg::Options::default(), &usvg::Resolvers::default()) {
        let k = size / 16.0;
        resvg::render(&tree, tr.pre_translate(x, y).pre_scale(k, k), &mut pm.as_mut());
    }
}

fn luma(r: u32, g: u32, b: u32) -> u32 {
    (r * 299 + g * 587 + b * 114) / 1000
}

/// 图标整体偏暗，放在深色底上看不清：不透明部分的平均亮度低于 64（设置界面 `siteIcons.ts` 同一规则）。
fn is_dark(icon: &Icon) -> bool {
    let (mut light, mut alpha) = (0, 0);
    for p in &icon.px {
        let [a, r, g, b] = p.to_be_bytes().map(u32::from);
        light += luma(r, g, b);
        alpha += a;
    }
    light < alpha / 255 * 64
}

/// 画一个图标，左上角在 (x, y)，都是未缩放的坐标；首字色块的字由平台画。`dark` 为菜单底色是深色。
#[allow(clippy::too_many_arguments)]
fn icon(pm: &mut Pixmap, icon: &MenuIcon, icons: &Icons, (x, y, size): (f32, f32, f32), color: u32, opacity: f32, dark: bool, s: f32) -> Option<Text> {
    let tr = Transform::from_scale(s, s);
    if let Some(image) = icons.get(icon) {
        let plate = dark && matches!(icon, MenuIcon::Site { .. }) && is_dark(image);
        let px = image.px.iter().flat_map(|p| {
            let [a, r, g, b] = p.to_be_bytes();
            [r, g, b, a]
        });
        let image = Pixmap::from_vec(px.collect(), IntSize::from_wh(image.size, image.size)?)?;
        let (left, top) = ((x * s).round(), (y * s).round());
        if plate {
            // 图标缩小一圈放在底上
            fill(pm, rounded(left, top, size * s, size * s, size * s * 0.22), PLATE, (opacity * 255.0) as u8, Transform::identity());
            let (inset, k) = (image.width() as f32 * 0.12, 0.76);
            let paint = PixmapPaint { opacity, quality: FilterQuality::Bilinear, ..Default::default() };
            pm.draw_pixmap(0, 0, image.as_ref(), &paint, Transform::from_row(k, 0.0, 0.0, k, left + inset, top + inset), None);
            return None;
        }
        pm.draw_pixmap(left as i32, top as i32, image.as_ref(), &PixmapPaint { opacity, ..Default::default() }, Transform::identity(), None);
        return None;
    }
    match icon {
        MenuIcon::None => None,
        MenuIcon::Builtin(name) => {
            glyph(pm, name, (x, y, size), color, tr);
            None
        }
        MenuIcon::App { or, .. } => self::icon(pm, or, icons, (x, y, size), color, opacity, dark, s),
        // 图片解不开
        MenuIcon::Image(_) => {
            glyph(pm, "image", (x, y, size), color, tr);
            None
        }
        MenuIcon::Site { host, letter } => {
            if let Some(path) = rounded(x, y, size, size, size * 0.22) {
                pm.fill_path(&path, &paint(menu_icon::tile(host), 255), FillRule::Winding, tr, None);
            }
            Some(Text { text: letter.clone(), x: x * s, y: (y + size / 2.0) * s, w: size * s, size: size * 0.66 * s, color: 0xffffff, align: Align::Center, bold: true })
        }
    }
}

/// 画出来是不是单色线条（Mac 交给系统着色）。
pub fn is_line(icon: &MenuIcon, icons: &Icons) -> bool {
    match icon {
        _ if icons.contains_key(icon) => false,
        MenuIcon::App { or, .. } => is_line(or, icons),
        MenuIcon::Builtin(_) | MenuIcon::Image(_) => true,
        MenuIcon::None | MenuIcon::Site { .. } => false,
    }
}

/// 单独画一个图标（Mac 的系统菜单用），边长 `size` 像素，内置图标为黑色；`dark` 为菜单是深色。
pub fn icon_image(which: &MenuIcon, icons: &Icons, size: u32, dark: bool) -> Option<Image> {
    let mut pm = Pixmap::new(size, size)?;
    let text = icon(&mut pm, which, icons, (0.0, 0.0, 16.0), 0, 1.0, dark, size as f32 / 16.0);
    Some(image(&pm, text.into_iter().collect()))
}

/// 画一张卡片，四周含 [`MARGIN`] 宽的阴影；`s` 为屏幕缩放。
pub fn render(card: &Card, m: &Metrics, colors: &Colors, icons: &Icons, s: f32) -> Image {
    let (w, h) = (card.width as f32, card.height as f32);
    let pixels = |v: f32| ((v + MARGIN * 2.0) * s).ceil() as u32;
    let mut pm = Pixmap::new(pixels(w), pixels(h)).expect("card size is never zero");
    // 左上角对准整像素，边框才清晰
    let (left, tr) = ((MARGIN * s).round() / s, Transform::from_scale(s, s));
    let snap = |v: f64| ((left + v as f32) * s).round() / s;
    let hair = s.round().max(1.0) / s;
    shadow(&mut pm, (left, left, w, h), RADIUS, tr);
    fill(&mut pm, rounded(left, left, w, h, RADIUS), colors.background, 255, tr);
    if let Some(path) = rounded(left + hair / 2.0, left + hair / 2.0, w - hair, h - hair, RADIUS - hair / 2.0) {
        pm.stroke_path(&path, &paint(colors.border, 255), &Stroke { width: hair, ..Default::default() }, tr, None);
    }
    let (pad, start) = (PAD as f32, (PAD + m.pad_x) as f32);
    let text_x = start + if card.icons { (m.icon + m.icon_gap) as f32 } else { 0.0 };
    let [_, r, g, b] = colors.background.to_be_bytes().map(u32::from);
    let dark = luma(r, g, b) < 128;
    let mut texts = Vec::new();
    for row in &card.rows {
        // 行的上下边落在整像素上，每行的高亮一样高
        let (top, bottom) = (snap(row.y), snap(row.y + row.height));
        let mid = (top + bottom) / 2.0;
        if let Some(y) = row.divider {
            fill(&mut pm, rounded(left + pad, snap(y), w - pad * 2.0, hair, 0.0), colors.divider, 255, tr);
        }
        let (text, dim) = if row.disabled { (colors.disabled, colors.disabled) } else if row.selected { (colors.hover_text, colors.hover_dim) } else { (colors.text, colors.dim) };
        if row.selected {
            fill(&mut pm, rounded(left + pad, top, w - pad * 2.0, bottom - top, ROW_RADIUS), colors.hover, 255, tr);
        }
        let size = m.icon as f32;
        let (color, opacity) = if row.disabled { (colors.disabled, 0.45) } else { (colors.icon, 1.0) };
        texts.extend(icon(&mut pm, &row.icon, icons, (left + start, ((mid - size / 2.0) * s).round() / s, size), color, opacity, dark, s));
        let mut width = w - text_x - start;
        if row.sub {
            width -= ARROW_W as f32;
            let x = left + w - start - 4.5;
            line(&mut pm, &[(x - 4.0, mid - 4.0), (x, mid), (x - 4.0, mid + 4.0)], dim, 255, 1.3, tr);
        }
        texts.push(Text { text: row.label.clone(), x: (left + text_x) * s, y: mid * s, w: width * s, size: m.font * s, color: text, align: Align::Left, bold: false });
    }
    if let Some((up, down)) = card.scroll {
        let (x, half) = (left + w / 2.0, STRIP_H as f32 / 2.0);
        for (y, tip, more) in [(left + pad + half, -2.0, up), (left + h - pad - half, 2.0, down)] {
            line(&mut pm, &[(x - 4.0, y - tip), (x, y + tip), (x + 4.0, y - tip)], colors.dim, if more { 255 } else { 70 }, 1.3, tr);
        }
    }
    image(&pm, texts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn images_shrink_by_area_and_missing_apps_use_the_fallback() {
        // 左半红、右半透明的 4×4 图缩成 2×2
        let mut pm = Pixmap::new(4, 4).unwrap();
        fill(&mut pm, rounded(0.0, 0.0, 2.0, 4.0, 0.0), 0xff0000, 255, Transform::identity());
        assert_eq!(resize(&pm, 2).unwrap().px, [0xffff0000, 0, 0xffff0000, 0]);
        let data = crate::floater::data_url(&pm).unwrap();
        let app = MenuIcon::App { id: "gone.exe".into(), or: Box::new(MenuIcon::Image(data.clone())) };
        let icons = load_icons([&app], 2, Path::new(""), |_| None);
        assert!(icons.contains_key(&MenuIcon::Image(data)) && icons.len() == 1);
        let drawn = icon_image(&app, &icons, 2, false).unwrap();
        assert_eq!(drawn.px, [0xffff0000, 0, 0xffff0000, 0]);
        // 没有存下的网站：首字色块
        let tile = icon_image(&MenuIcon::Site { host: "a.com".into(), letter: "A".into() }, &icons, 32, true).unwrap();
        assert_eq!((tile.px[16 * 32 + 16], tile.texts[0].text.as_str()), (0xff000000 | menu_icon::tile("a.com"), "A"));
    }

    #[test]
    fn dark_site_icons_get_a_light_plate_on_dark_menus_only() {
        let site = MenuIcon::Site { host: "a.com".into(), letter: "A".into() };
        // 左边中点：浅色菜单是图标本身，深色菜单露出底
        let edge = |color: u32, dark| {
            let icons = Icons::from([(site.clone(), Icon { size: 32, px: vec![color; 32 * 32] })]);
            icon_image(&site, &icons, 32, dark).unwrap().px[16 * 32 + 1]
        };
        assert_eq!((edge(0xff1b1f23, false), edge(0xff1b1f23, true)), (0xff1b1f23, 0xff000000 | PLATE));
        assert_eq!(edge(0xffe60012, true), 0xffe60012);
    }
}
