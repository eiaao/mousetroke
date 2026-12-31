//! 提示文字、菜单和面板文字的光栅化。用系统的 fontconfig（`fc-match`）选字体，逐字取轮廓；不做连字和双向排版。
//! 选字体、读字体要几毫秒，都在单独的线程里，不耽误按键裁决。
use std::collections::HashSet;
use std::fs::File;
use std::process::Command;
use std::sync::mpsc::{channel, Sender};

use ab_glyph::{point, Font, FontRef, GlyphId, PxScale, ScaleFont};
use memmap2::Mmap;
use mousetroke_labs::panel::{Align, Text};

use crate::overlay::paint::{over, premultiplied};

/// 同一个汉字或标点在不同地区有不同字形，优先选用对应的 Noto CJK 字体。
pub fn fallback(lang: &str) -> &'static str {
    match lang {
        "zh-CN" => "Noto Sans CJK SC,sans-serif",
        "zh-TW" => "Noto Sans CJK TC,sans-serif",
        "ja-JP" => "Noto Sans CJK JP,sans-serif",
        "ko-KR" => "Noto Sans CJK KR,sans-serif",
        _ => "sans-serif",
    }
}

pub struct Request {
    pub generation: u32,
    pub text: String,
    /// 字号（物理像素）；整行超过 `max_width` 时缩小。
    pub size: f32,
    pub max_width: f32,
    pub lang: &'static str,
}

/// 文字的覆盖率，行优先。
pub struct Mask {
    pub generation: u32,
    pub width: usize,
    pub height: usize,
    pub alpha: Vec<u8>,
}

/// 启动文字线程；画好后在该线程里调用 `done`。
pub fn spawn(done: impl Fn(Mask) + Send + 'static) -> std::io::Result<Sender<Request>> {
    let (tx, rx) = channel::<Request>();
    std::thread::Builder::new().name("text".into()).spawn(move || {
        let mut fonts = Fonts::default();
        for mut request in rx.iter() {
            // 只画最新的一条
            while let Ok(newer) = rx.try_recv() {
                request = newer;
            }
            done(fonts.draw(&request));
        }
    })?;
    Ok(tx)
}

/// 字号指字身高度，ab_glyph 的缩放指上下缘之间的高度。
fn em(font: &FontRef, size: f32) -> PxScale {
    PxScale::from(size * font.height_unscaled() / font.units_per_em().unwrap_or(1000.0))
}

struct Face {
    data: Mmap,
    index: u32,
}

impl Face {
    /// 字体文件损坏时返回 None。
    fn font(&self) -> Option<FontRef<'_>> {
        FontRef::try_from_slice_and_index(&self.data, self.index).ok()
    }
}

#[derive(Default)]
pub struct Fonts {
    lang: &'static str,
    /// 首选字体与粗细；空 = 系统的无衬线粗体。
    family: String,
    weight: &'static str,
    faces: Vec<Face>,
    /// 系统里没有字体能显示的字符，不再反复查找。
    missing: HashSet<char>,
}

/// 排好的一个字：字体、字形、横向位置。
type Placed = (usize, GlyphId, f32);

impl Fonts {
    /// 选定界面字体；没变时保留已载入的。
    pub fn select(&mut self, family: &str, weight: &'static str, lang: &'static str) {
        if (self.family.as_str(), self.weight, self.lang) != (family, weight, lang) {
            *self = Self { lang, family: family.into(), weight, ..Self::default() };
            // 先载入首选字体，它没有的字再另找，否则英文也会用中文字体画
            self.load(&[]);
        }
    }

    /// 从 0 开始排一行字；返回各字的位置与总宽。
    fn line(&self, fonts: &[FontRef], text: &str, size: f32) -> (Vec<Placed>, f32) {
        let mut x = 0.0;
        let placed = text.chars().filter_map(|c| fonts.iter().enumerate().map(|(i, f)| (i, f.glyph_id(c))).find(|(_, id)| id.0 != 0)).map(|(i, id)| {
            let at = x;
            x += fonts[i].as_scaled(em(&fonts[i], size)).h_advance(id);
            (i, id, at)
        });
        (placed.collect(), x)
    }

    pub fn width(&mut self, text: &str, size: f32) -> f32 {
        self.cover(text);
        let fonts: Vec<FontRef> = self.faces.iter().filter_map(Face::font).collect();
        self.line(&fonts, text, size).1
    }

    /// 按 `mousetroke_labs` 的约定画一段文字：竖直居中，放不下时末尾省略。`pixels` 为不透明底色上的预乘像素。
    pub fn draw_line(&mut self, pixels: &mut [u32], (width, height): (usize, usize), text: &Text) {
        self.cover(&text.text);
        self.cover("…");
        let fonts: Vec<FontRef> = self.faces.iter().filter_map(Face::font).collect();
        let Some(first) = fonts.first() else { return };
        let (mut glyphs, mut total) = self.line(&fonts, &text.text, text.size);
        // 卡片宽度就是按文字量的，留一点误差
        if total > text.w + 1.0 {
            let (dots, dots_width) = self.line(&fonts, "…", text.size);
            let keep = |(i, id, x): &Placed| x + fonts[*i].as_scaled(em(&fonts[*i], text.size)).h_advance(*id) + dots_width <= text.w;
            glyphs.truncate(glyphs.iter().take_while(|g| keep(g)).count());
            total = glyphs.last().map_or(0.0, |(i, id, x)| x + fonts[*i].as_scaled(em(&fonts[*i], text.size)).h_advance(*id));
            glyphs.extend(dots.into_iter().map(|(i, id, x)| (i, id, x + total)));
            total += dots_width;
        }
        let left = match text.align {
            Align::Left => text.x,
            Align::Center => text.x + (text.w - total) / 2.0,
            Align::Right => text.x + text.w - total,
        };
        // 基线都按首选字体算，中英文各行高低一致
        let metrics = first.as_scaled(em(first, text.size));
        let baseline = (text.y + (metrics.ascent() + metrics.descent()) / 2.0).round();
        let [_, r, g, b] = text.color.to_be_bytes();
        for (i, id, x) in glyphs {
            let Some(outline) = fonts[i].outline_glyph(id.with_scale_and_position(em(&fonts[i], text.size), point(left + x, baseline))) else { continue };
            let at = outline.px_bounds().min;
            outline.draw(|gx, gy, cover| {
                let (px, py) = (at.x as i32 + gx as i32, at.y as i32 + gy as i32);
                if (0..width as i32).contains(&px) && (0..height as i32).contains(&py) {
                    let pixel = &mut pixels[py as usize * width + px as usize];
                    *pixel = over(premultiplied((cover.min(1.0) * 255.0) as u8, [255, r, g, b]), *pixel);
                }
            });
        }
    }

    fn draw(&mut self, request: &Request) -> Mask {
        if self.lang != request.lang {
            // 同一个汉字在中日韩字体里写法不同
            *self = Self { lang: request.lang, ..Self::default() };
        }
        self.cover(&request.text);
        let fonts: Vec<FontRef> = self.faces.iter().filter_map(Face::font).collect();
        let glyphs: Vec<(usize, GlyphId)> = request
            .text
            .chars()
            .filter_map(|c| fonts.iter().enumerate().map(|(i, f)| (i, f.glyph_id(c))).find(|(_, id)| id.0 != 0))
            .collect();
        let scale = |i: usize, size: f32| em(&fonts[i], size);
        let advance = |size: f32| glyphs.iter().map(|(i, id)| fonts[*i].as_scaled(scale(*i, size)).h_advance(*id)).sum::<f32>();
        let mut size = request.size;
        let mut width = advance(size);
        if width > request.max_width {
            size *= request.max_width / width;
            width = advance(size);
        }
        let edge = |of: fn(&ab_glyph::PxScaleFont<&FontRef>) -> f32| glyphs.iter().map(|(i, _)| of(&fonts[*i].as_scaled(scale(*i, size)))).fold(0.0, f32::max);
        let ascent = edge(|f| f.ascent()).ceil();
        let descent = edge(|f| -f.descent()).ceil();
        let (w, h) = (width.ceil() as usize, (ascent + descent) as usize);
        let mut alpha = vec![0u8; w * h];
        let mut x = 0.0;
        for (i, id) in glyphs {
            let scale = scale(i, size);
            if let Some(outline) = fonts[i].outline_glyph(id.with_scale_and_position(scale, point(x, ascent))) {
                let at = outline.px_bounds().min;
                outline.draw(|gx, gy, cover| {
                    let (px, py) = (at.x as i32 + gx as i32, at.y as i32 + gy as i32);
                    if (0..w as i32).contains(&px) && (0..h as i32).contains(&py) {
                        let a = &mut alpha[py as usize * w + px as usize];
                        *a = (*a).max((cover * 255.0) as u8);
                    }
                });
            }
            x += fonts[i].as_scaled(scale).h_advance(id);
        }
        Mask { generation: request.generation, width: w, height: h, alpha }
    }

    /// 补上显示 `text` 还缺的字体：先找一个全能显示的，剩下的再逐字找。
    fn cover(&mut self, text: &str) {
        let uncovered = self.uncovered(text);
        if uncovered.is_empty() {
            return;
        }
        self.load(&uncovered);
        for c in self.uncovered(text) {
            self.load(&[c]);
        }
        let still = self.uncovered(text);
        if !still.is_empty() {
            crate::log!("系统里没有能显示这些字符的字体: {still:?}");
            self.missing.extend(still);
        }
    }

    fn uncovered(&self, text: &str) -> Vec<char> {
        let fonts: Vec<FontRef> = self.faces.iter().filter_map(Face::font).collect();
        text.chars().filter(|c| !c.is_whitespace() && !self.missing.contains(c) && fonts.iter().all(|f| f.glyph_id(*c).0 == 0)).collect()
    }

    fn load(&mut self, characters: &[char]) {
        let set: Vec<String> = characters.iter().map(|c| format!("{:x}", *c as u32)).collect();
        // 名称里的这些字符在 fontconfig 的写法里有特殊含义
        let mut family = String::new();
        for c in self.family.chars() {
            if "\\-:,=".contains(c) {
                family.push('\\');
            }
            family.push(c);
        }
        let fallback = fallback(self.lang);
        let family = if family.is_empty() { format!("Noto Sans,{fallback}") } else { format!("{family},{fallback}") };
        let weight = if self.weight.is_empty() { "bold" } else { self.weight };
        let mut pattern = format!("{family}:{weight}:lang={}", self.lang.to_ascii_lowercase());
        if !set.is_empty() {
            pattern += &format!(":charset={}", set.join(" "));
        }
        let found = Command::new("fc-match").args(["-f", "%{index}\n%{file}", &pattern]).output();
        let found = match found {
            Ok(output) => String::from_utf8_lossy(&output.stdout).into_owned(),
            Err(e) => return crate::log!("运行 fc-match 失败: {e}"),
        };
        let Some((index, path)) = found.split_once('\n') else { return };
        // 高 16 位是可变字体的预设编号
        let index = index.parse::<u32>().unwrap_or(0) & 0xffff;
        let face = File::open(path).and_then(|file| {
            // 安全：只读映射系统字体；升级字体包是新建文件再替换，不会改动已映射的内容。
            Ok(Face { data: unsafe { Mmap::map(&file)? }, index })
        });
        match face {
            Ok(face) => self.faces.push(face),
            Err(e) => crate::log!("打开字体 {path} 失败: {e}"),
        }
    }
}
