//! 提示文字的光栅化。用系统的 fontconfig（`fc-match`）选字体，逐字取轮廓；不做连字和双向排版。
//! 选字体、读字体要几毫秒，都在单独的线程里，不耽误按键裁决。
use std::collections::HashSet;
use std::fs::File;
use std::process::Command;
use std::sync::mpsc::{channel, Sender};

use ab_glyph::{point, Font, FontRef, GlyphId, PxScale, ScaleFont};
use memmap2::Mmap;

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
struct Fonts {
    lang: &'static str,
    faces: Vec<Face>,
    /// 系统里没有字体能显示的字符，不再反复查找。
    missing: HashSet<char>,
}

impl Fonts {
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
        // 字号指字身高度，ab_glyph 的缩放指上下缘之间的高度
        let scale = |i: usize, size: f32| PxScale::from(size * fonts[i].height_unscaled() / fonts[i].units_per_em().unwrap_or(1000.0));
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
        let pattern = format!("sans-serif:bold:lang={}:charset={}", self.lang.to_ascii_lowercase(), set.join(" "));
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
