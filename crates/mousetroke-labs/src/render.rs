//! SVGs are rasterized on a skin/scale change only. All animation uses a
//! cached backing store, premultiplied pixels and small paths/sprites.
mod typing;
use crate::{
    assets,
    keyviz::Keyviz,
    pet::{self, Layout, Pet},
};
use mousetroke_core::schema::{KeyvizSettings, PetSettings};
use resvg::{tiny_skia as sk, usvg};
use serde::Deserialize;
use sk::{Color, LineCap, Paint, PathBuilder, Pixmap, Stroke, Transform};
use std::{collections::BTreeMap, sync::OnceLock};
use typing::TypingArt;
pub struct Label {
    pub text: String,
    pub x: i32,
    pub y: i32,
    pub size: i32,
    pub color: u32,
    pub alpha: u8,
}
pub struct Frame {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u32>,
    pub labels: Vec<Label>,
    /// Immutable keycap labels precede transient text in the native pass.
    pub legends: usize,
}
impl Frame {
    pub fn new(w: u32, h: u32) -> Self {
        Self {
            w,
            h,
            px: vec![0; (w * h) as usize],
            labels: vec![],
            legends: 0,
        }
    }
    fn copy(&mut self, pm: &Pixmap, first: usize, last: usize) {
        let a = first.min(self.h as usize) * self.w as usize;
        let b = last.min(self.h as usize) * self.w as usize;
        for (dst, p) in self.px[a..b].iter_mut().zip(&pm.pixels()[a..b]) {
            *dst = u32::from_be_bytes([p.alpha(), p.red(), p.green(), p.blue()]);
        }
    }
    pub fn text(&mut self, text: String, x: f32, y: f32, size: f32, color: u32, alpha: u8) {
        if !text.is_empty() && (size >= 4.5 || size >= 3.3 && text.chars().count() == 1) {
            self.labels.push(Label {
                text,
                x: x as i32,
                y: y as i32,
                size: size.round() as i32,
                color,
                alpha,
            })
        }
    }
}
#[derive(Deserialize)]
struct Part {
    id: String,
    name: String,
    #[serde(default)]
    series: String,
    tile: Option<[u32; 4]>,
    moods: Option<typing::Poses>,
    #[serde(default)]
    accent: Vec<String>,
    layers: Vec<String>,
    #[serde(default)]
    coat: String,
    #[serde(default)]
    shade: String,
    #[serde(default)]
    colors: Vec<String>,
    anchors: PartAnchors,
}
#[derive(Deserialize, Default)]
struct PartAnchors {
    #[serde(default)]
    tip: [f32; 2],
    #[serde(default)]
    eyes: [[f32; 2]; 2],
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Anchors {
    shoulders: [[f32; 2]; 2],
    rest_paws: [[f32; 2]; 2],
    portrait_base: [f32; 2],
}
#[derive(Deserialize)]
struct Manifest {
    anchors: Anchors,
    characters: Vec<Part>,
    mouse: Vec<Part>,
    pad: Vec<Part>,
    board: Vec<Part>,
}
fn manifest() -> &'static Manifest {
    static M: OnceLock<Manifest> = OnceLock::new();
    M.get_or_init(|| serde_json::from_slice(assets::MANIFEST).expect("pet manifest"))
}
pub fn characters() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    manifest()
        .characters
        .iter()
        .map(|p| (p.id.as_str(), p.name.as_str(), p.series.as_str()))
}
pub(crate) fn moves_with_keys(character: &str) -> bool {
    part(&manifest().characters, character).moods.is_some()
}
pub fn boards() -> impl Iterator<Item = (&'static str, &'static str)> {
    manifest()
        .board
        .iter()
        .map(|p| (p.id.as_str(), p.name.as_str()))
}
fn part(list: &'static [Part], id: &str) -> &'static Part {
    list.iter().find(|p| p.id == id).unwrap_or(&list[0])
}
fn color(s: &str) -> u32 {
    u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0)
}
fn paint(c: u32, a: u8) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(Color::from_rgba8(
        (c >> 16) as u8,
        (c >> 8) as u8,
        c as u8,
        a,
    ));
    p
}
fn rect(pm: &mut Pixmap, r: [f32; 4], c: u32, a: u8, tr: Transform) {
    if let Some(r) = sk::Rect::from_xywh(r[0], r[1], r[2], r[3]) {
        pm.fill_rect(r, &paint(c, a), tr, None)
    }
}
fn path(pm: &mut Pixmap, p: PathBuilder, c: u32, width: f32, tr: Transform) {
    if let Some(p) = p.finish() {
        pm.stroke_path(
            &p,
            &paint(c, 255),
            &Stroke {
                width,
                line_cap: LineCap::Round,
                line_join: sk::LineJoin::Round,
                ..Default::default()
            },
            tr,
            None,
        )
    }
}
fn pill(pm: &mut Pixmap, r: [f32; 4], color: u32, a: u8) {
    let [x, y, w, h] = r;
    let mut p = PathBuilder::new();
    p.move_to(x + h / 2., y + h / 2.);
    p.line_to(x + w - h / 2., y + h / 2.);
    if let Some(p) = p.finish() {
        pm.stroke_path(
            &p,
            &paint(color, a),
            &Stroke {
                width: h,
                line_cap: LineCap::Round,
                ..Default::default()
            },
            Transform::identity(),
            None,
        )
    }
}
fn raster(pm: &mut Pixmap, file: &str, tr: Transform) {
    if let Ok(tree) = usvg::Tree::from_data(assets::layer(file), &usvg::Options::default(), &usvg::Resolvers::default()) {
        resvg::render(&tree, tr, &mut pm.as_mut())
    }
}
// Reduced motion indicates mouse clicks with a stationary contact glint.
fn contact(pm: &mut Pixmap, [x, y]: [f32; 2], tr: Transform) {
    let mut p = PathBuilder::new();
    p.move_to(x, y - 9.);
    p.quad_to(x + 2., y + 4., x + 12., y + 5.);
    p.quad_to(x + 2., y + 6., x, y + 19.);
    p.quad_to(x - 2., y + 6., x - 12., y + 5.);
    p.quad_to(x - 2., y + 4., x, y - 9.);
    p.close();
    let shape = p.finish().unwrap();
    pm.stroke_path(
        &shape,
        &paint(0xc5683d, 245),
        &Stroke {
            width: 3.5,
            line_join: sk::LineJoin::Round,
            ..Default::default()
        },
        tr,
        None,
    );
    pm.fill_path(
        &shape,
        &paint(0xfff4ac, 255),
        sk::FillRule::Winding,
        tr,
        None,
    );
}

// Decode only at skin creation. Keep the source rectangles in the manifest
// in pixel coordinates, shared with the settings preview.
fn cutout(atlas: &Pixmap, [x, y, w, h]: [u32; 4]) -> Pixmap {
    let bounds = sk::IntRect::from_xywh(x as i32, y as i32, w, h).unwrap();
    let mut face = atlas.clone_rect(bounds).expect("portrait tile");
    // Use a soft alpha cutoff for the transparent margins, matching
    // the SVG filter in Wardrobe. Scale premultiplied channels together.
    for pixel in face.data_mut().chunks_exact_mut(4) {
        let a = pixel[3] as u16;
        if a <= 128 {
            pixel.fill(0);
        } else {
            let opacity = ((a - 128) * 21 / 10).min(255);
            for c in pixel {
                *c = ((*c as u16 * opacity + a / 2) / a) as u8;
            }
        }
    }
    face
}

// Each companion keeps its original coat, muzzle, whiskers and moving paws.
// Only a 300 x 200 area changes. The last cell is a brief idle blink.
struct Faces {
    expression: typing::Expression,
    images: [Pixmap; 7],
    blend: Pixmap,
    origin: (i32, i32),
}

impl Faces {
    fn new(path: &str, scale: f32) -> Self {
        let w = (300. * scale).ceil() as u32;
        let h = (200. * scale).ceil() as u32;
        let mut strip = Pixmap::new(7 * w, h).unwrap();
        raster(
            &mut strip,
            path,
            Transform::from_scale(w as f32 / 300., h as f32 / 200.),
        );
        Self {
            expression: typing::Expression::default(),
            images: std::array::from_fn(|i| {
                strip
                    .clone_rect(sk::IntRect::from_xywh((i as u32 * w) as i32, 0, w, h).unwrap())
                    .unwrap()
            }),
            blend: Pixmap::new(w, h).unwrap(),
            origin: ((220. * scale).round() as i32, (70. * scale).round() as i32),
        }
    }

    // The blink cell closes the eyes while the original paws travel to them.
    fn draw(&mut self, pm: &mut Pixmap, pet: &Pet, now: u64, blink: bool, reduced: bool) -> f32 {
        let weights = self.expression.update(pet.mood(now), now, reduced);
        let cover = weights[pet::Mood::Cover as usize];
        let (x, y) = self.origin;
        let paint = sk::PixmapPaint::default();
        if let Some(i) = weights.iter().position(|&a| a >= 1.) {
            let cell = if i == 0 && blink && !reduced { 6 } else { i };
            pm.draw_pixmap(
                x,
                y,
                self.images[cell].as_ref(),
                &paint,
                Transform::identity(),
                None,
            );
            return cover;
        }
        self.blend.fill(Color::TRANSPARENT);
        for (face, opacity) in self.images.iter().zip(weights) {
            if opacity > 0. {
                let weighted = sk::PixmapPaint {
                    opacity,
                    blend_mode: sk::BlendMode::Plus,
                    ..Default::default()
                };
                self.blend
                    .draw_pixmap(0, 0, face.as_ref(), &weighted, Transform::identity(), None);
            }
        }
        pm.draw_pixmap(
            x,
            y,
            self.blend.as_ref(),
            &paint,
            Transform::identity(),
            None,
        );
        cover
    }
}

fn cap(pm: &mut Pixmap, layout: &Layout, k: &pet::Cap, c: u32, tr: Transform) {
    let [x, y, w, h] = layout.rect(k);
    if k.5 == "iso" {
        let cut = w / 6.;
        rect(pm, [x + 1., y + 1., w - 2., h / 2.], c, 255, tr);
        rect(
            pm,
            [x + 1. + cut, y + h / 2., w - 2. - cut, h / 2. - 1.],
            c,
            255,
            tr,
        );
    } else {
        rect(pm, [x + 1., y + 1., w - 2., h - 2.], c, 255, tr)
    }
}
pub type Caps = BTreeMap<String, String>;
enum Foreground {
    Typing(Box<TypingArt>),
    Paws(Pixmap, Box<Faces>),
}
pub struct Skin {
    base: Pixmap,
    work: Pixmap,
    foreground: Foreground,
    character: &'static Part,
    scale: f32,
    pub frame: Frame,
    labels: usize,
    layout: &'static Layout,
}
impl Skin {
    pub(crate) fn blinks(&self) -> bool {
        self.character.tile.is_none()
    }
    pub(crate) fn has_typing_poses(&self) -> bool {
        matches!(self.foreground, Foreground::Typing(_))
    }
    pub(crate) fn mood_needs_frame(&self, pet: &Pet, now: u64, reduced: bool) -> bool {
        match &self.foreground {
            Foreground::Typing(art) => art.needs_frame(pet, now, reduced),
            Foreground::Paws(_, faces) => faces.expression.needs_frame(pet.mood(now)),
        }
    }
    pub fn matches(&self, layout: &Layout, width: u32) -> bool {
        std::ptr::eq(self.layout, layout) && self.frame.w == width
    }
    pub fn new(
        cfg: &PetSettings,
        layout: &'static Layout,
        width: u32,
        caps: &Caps,
        mac: bool,
    ) -> Self {
        let m = manifest();
        let character = part(&m.characters, &cfg.character);
        let board = part(&m.board, &cfg.board);
        let scale = width as f32 / 920.;
        let height = (454. * scale).ceil() as u32;
        let mut base = Pixmap::new(width, height).unwrap();
        let mut frame = Frame::new(width, height);
        let tr = Transform::from_scale(scale, scale);
        if character.tile.is_none() {
            raster(&mut base, &character.layers[0], tr);
        }
        if cfg.show_pad {
            raster(&mut base, &part(&m.pad, &cfg.pad).layers[0], tr)
        }
        if cfg.show_mouse {
            raster(&mut base, &part(&m.mouse, &cfg.mouse).layers[0], tr)
        }
        let scale_x = (layout.bounds[2] + 22.) / 632.;
        raster(
            &mut base,
            &board.layers[0],
            Transform::from_row(
                scale * scale_x,
                0.,
                0.,
                scale,
                (889. - 889. * scale_x) * scale,
                0.,
            ),
        );
        let colors: Vec<_> = board.colors.iter().map(|s| color(s)).collect();
        for k in &layout.keys {
            let simple = k.0.starts_with("Key")
                || k.0.starts_with("Digit")
                || k.0.starts_with("Numpad")
                || k.0 == "Space";
            let c = if board.accent.contains(&k.0) {
                colors[3]
            } else if simple {
                colors[1]
            } else {
                colors[2]
            };
            cap(&mut base, layout, k, c, tr);
            let [x, y, w, h] = layout.rect(k);
            let label = caps
                .get(&k.0)
                .cloned()
                .unwrap_or_else(|| pet::legend(&k.0, &cfg.legends, mac));
            let size = (h * 0.71)
                .min((w - 4.) / (label.chars().count().max(1) as f32 * 0.70))
                .min(12.);
            frame.text(
                label,
                (x + w / 2.) * scale,
                (y + h / 2.) * scale,
                size * scale,
                colors[4],
                255,
            )
        }
        let foreground = if let Some(poses) = &character.moods {
            Foreground::Typing(Box::new(TypingArt::new(character, poses, scale)))
        } else {
            let mut paw =
                Pixmap::new((72. * scale).ceil() as u32, (60. * scale).ceil() as u32).unwrap();
            raster(&mut paw, &character.layers[1], tr);
            Foreground::Paws(paw, Box::new(Faces::new(&character.layers[4], scale)))
        };
        frame.copy(&base, 0, height as usize);
        let labels = frame.labels.len();
        frame.legends = labels;
        Self {
            work: base.clone(),
            base,
            scale,
            character,
            foreground,
            frame,
            labels,
            layout,
        }
    }
    /// Drop transient text and pixels without parsing SVGs again after each focus change.
    pub fn clear(&mut self) {
        self.frame.labels.truncate(self.labels);
        self.frame.copy(&self.base, 0, self.frame.h as usize);
        self.work.data_mut().copy_from_slice(self.base.data());
        self.draw(&Pet::default(), 0, false, true, false);
    }
    pub fn draw(&mut self, pet: &Pet, now: u64, blink: bool, reduced: bool, drag: bool) {
        let s = self.scale;
        let tr = Transform::from_scale(s, s);
        let pm = &mut self.work;
        self.frame.labels.truncate(self.labels);
        // Both typed expressions and paw motion can change in the same frame.
        pm.data_mut().copy_from_slice(self.base.data());
        let ch = self.character;
        let cover = match &mut self.foreground {
            Foreground::Paws(_, faces) => faces.draw(pm, pet, now, blink, reduced),
            Foreground::Typing(_) => 0.,
        };
        for k in &self.layout.keys {
            if pet.held.iter().any(|p| p.code == k.0 && p.up > now) {
                cap(pm, self.layout, k, 0x18c8ff, tr)
            }
        }
        if let Foreground::Typing(art) = &mut self.foreground {
            art.draw(pm, pet, self.layout, now, reduced);
        }
        let anchors = &manifest().anchors;
        for side in 0..2 {
            match &self.foreground {
                Foreground::Typing(_) => break,
                Foreground::Paws(paw, _) => {
                    let [sx, sy] = anchors.shoulders[side];
                    let [px, py] =
                        pet.paw(self.layout, side, now, anchors.rest_paws[side], reduced);
                    let [ex, ey] = ch.anchors.eyes[side];
                    let dir = if side == 0 { -1. } else { 1. };
                    let x = px + (ex - px) * cover;
                    let y = py + (ey - py) * cover;
                    let elbow = sx + (x - sx) * 0.58;
                    let elbow = elbow + (sx + dir * 32. - elbow) * cover;
                    for (c, w, dy) in [
                        (0x1d2c53, 51., 0.),
                        (color(&ch.shade), 40., 0.),
                        (color(&ch.coat), 34., -3.),
                    ] {
                        let mut p = PathBuilder::new();
                        p.move_to(sx, sy + dy);
                        p.quad_to(elbow, 274. + dy - 56. * cover, x, y + dy);
                        path(pm, p, c, w, tr)
                    }
                    // Turn the toes inward about the paw centre as it rises.
                    let tr = if cover > 0. {
                        let k = 1. + 0.22 * cover;
                        let (sin, cos) = (dir * 150_f32.to_radians() * cover).sin_cos();
                        let (a, b) = (k * cos, k * sin);
                        let (cx, cy) = (paw.width() as f32 / 2., paw.height() as f32 / 2.);
                        Transform::from_row(
                            a,
                            b,
                            -b,
                            a,
                            x * s - a * cx + b * cy,
                            y * s - b * cx - a * cy,
                        )
                    } else {
                        Transform::from_translate(((x - 36.) * s).trunc(), ((y - 30.) * s).trunc())
                    };
                    pm.draw_pixmap(
                        0,
                        0,
                        paw.as_ref(),
                        &sk::PixmapPaint {
                            quality: sk::FilterQuality::Bilinear,
                            ..Default::default()
                        },
                        tr,
                        None,
                    );
                }
            }
        }
        if pet.wheel_until > now || pet.click_until > now {
            let mut p = PathBuilder::new();
            p.move_to(146., 332.);
            p.line_to(148., 332.);
            path(pm, p, 0x00cbff, 18., tr)
        }
        if let Some((g, t)) = pet.gesture {
            let [mut x, mut y] = ch.anchors.tip;
            let mut p = PathBuilder::new();
            p.move_to(x, y);
            let period = if reduced {
                16
            } else {
                (now.saturating_sub(t) / 70 + 1) as usize
            };
            for c in g.directions.iter().take(period) {
                let (dx, dy) = match c {
                    '→' => (1, 0),
                    '←' => (-1, 0),
                    '↑' => (0, -1),
                    '↓' => (0, 1),
                    '↗' => (1, -1),
                    '↖' => (-1, -1),
                    '↘' => (1, 1),
                    '↙' => (-1, 1),
                    _ => break,
                };
                x = (x + dx as f32 * 49.).clamp(10., 910.);
                y = (y + dy as f32 * 49.).clamp(9., 293.);
                p.line_to(x, y)
            }
            path(pm, p, 0x16c9ff, 10., tr)
        }
        if let Some(bubble) = &pet.bubble {
            let text = &bubble.text;
            let left = !reduced
                && matches!(&self.foreground, Foreground::Typing(_))
                && bubble
                    .key
                    .as_deref()
                    .is_some_and(|key| typing::bubble_on_left(self.layout, key));
            let x = if left { 10. } else { 610. };
            pill(pm, [x * s, 30. * s, 300. * s, 64. * s], 0x057ebc, 246);
            self.frame.text(
                text.clone(),
                (x + 150.) * s,
                62. * s,
                (430. / text.chars().count().max(1) as f32).min(36.) * s,
                0xffffff,
                255,
            )
        }
        if drag {
            pill(pm, [650. * s, 120. * s, 220. * s, 72. * s], 0x166384, 255);
            self.frame
                .text("✥".into(), 760. * s, 156. * s, 50. * s, 0xffffff, 255);
        }
        // The native label pass happens last. Keep key legends behind paws.
        for label in &mut self.frame.labels[..self.labels] {
            let i = label.y as usize * self.frame.w as usize + label.x as usize;
            let pixel = pm.pixels()[i];
            let lit = [pixel.red(), pixel.green(), pixel.blue()] == [0x18, 0xc8, 0xff];
            label.alpha = if lit || pixel == self.base.pixels()[i] {
                255
            } else {
                0
            };
        }
        self.frame.copy(pm, 0, pm.height() as usize);
    }
}
pub fn keys(model: &Keyviz, cfg: &KeyvizSettings, now: u64, scale: f32) -> Frame {
    let font = [18., 25., 34.][cfg.size.min(2) as usize] * scale;
    let row = (font * 1.8).ceil();
    let h = (row * model.rows.len().max(1) as f32) as u32;
    let size = |s: &str| {
        (font
            * (s.chars()
                .map(|c| if c.is_ascii() { 0.68 } else { 1. })
                .sum::<f32>()
                + 1.7))
            .max(row * 1.4)
    };
    let w = model
        .rows
        .iter()
        .map(|r| size(&r.label()).ceil() as u32)
        .max()
        .unwrap_or(1);
    let mut frame = Frame::new(w, h);
    let mut pm = Pixmap::new(w, h).unwrap();
    for (i, r) in model.rows.iter().enumerate() {
        let label = r.label();
        let width = size(&label);
        let x = if cfg.position == "bottom_center" {
            (w as f32 - width) / 2.
        } else if cfg.position.ends_with("right") {
            w as f32 - width
        } else {
            0.
        };
        let y = row * i as f32;
        let a = (r.alpha(now, cfg) as u32 * cfg.opacity.clamp(15, 100) as u32 / 100) as u8;
        pill(
            &mut pm,
            [x, y, width, row - 3. * scale],
            if cfg.light { 0xf2f6fc } else { 0x172439 },
            a,
        );
        frame.text(
            label,
            x + width / 2.,
            y + (row - 3. * scale) / 2.,
            font,
            if cfg.light { 0x15263b } else { 0xffffff },
            a,
        )
    }
    frame.copy(&pm, 0, h as usize);
    frame
}
