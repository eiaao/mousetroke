//! 轨迹与标签的软件绘制。像素为预乘 ARGB，观感与 Windows 覆盖层一致。
use mousetroke_core::label;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Rect {
    pub fn union(self, other: Rect) -> Rect {
        Rect { left: self.left.min(other.left), top: self.top.min(other.top), right: self.right.max(other.right), bottom: self.bottom.max(other.bottom) }
    }

    pub fn meets(self, other: Rect) -> bool {
        self.left < other.right && other.left < self.right && self.top < other.bottom && other.top < self.bottom
    }

    /// 与 `width`×`height` 的画布相交的整数像素范围 (l, t, r, b)；不相交时为空。
    pub fn pixels(self, width: usize, height: usize) -> [usize; 4] {
        let clamp = |v: f64, max: usize| v.clamp(0.0, max as f64) as usize;
        [clamp(self.left.floor(), width), clamp(self.top.floor(), height), clamp(self.right.ceil(), width), clamp(self.bottom.ceil(), height)]
    }
}

/// "#RRGGBBAA" → [a, r, g, b]；6 位视为不透明。
pub fn parse_color(s: &str) -> [u8; 4] {
    let hex = s.trim_start_matches('#');
    let v = u32::from_str_radix(hex, 16).unwrap_or(0x30);
    match hex.len() {
        8 => [v as u8, (v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8],
        6 => [0xff, (v >> 16) as u8, (v >> 8) as u8, v as u8],
        _ => [0x30, 0, 0, 0],
    }
}

pub fn premultiplied(a: u8, [_, r, g, b]: [u8; 4]) -> u32 {
    let k = a as u32;
    (k << 24) | ((r as u32 * k / 255) << 16) | ((g as u32 * k / 255) << 8) | (b as u32 * k / 255)
}

/// 预乘合成：src 盖在 dst 上。
pub fn over(src: u32, dst: u32) -> u32 {
    let k = 255 - (src >> 24);
    let channel = |shift: u32| (((src >> shift) & 0xff) + ((dst >> shift) & 0xff) * k / 255).min(255) << shift;
    channel(24) | channel(16) | channel(8) | channel(0)
}

/// 轨迹画笔（像素单位）。
pub struct Pen {
    pub half: f64,
    pub glow: bool,
    pub color: [u8; 4],
}

impl Pen {
    /// `width` 为设定粗细；带光晕时核心线略加粗，与 Windows 一致。
    pub fn new(width: f64, glow: bool, color: [u8; 4]) -> Self {
        Self { half: if glow { (width / 2.0 + 0.4).max(1.0) } else { (width / 2.0).max(0.5) }, glow, color }
    }

    /// 离中心线多远还会着色。
    pub fn reach(&self) -> f64 {
        if self.glow { self.half * 4.0 + 1.5 } else { self.half + 1.5 }
    }

    /// 画一小段，只写 `clip` 以内。与已有像素取最大而不叠加，拐角和重叠处浓淡一致。
    pub fn stroke(&self, pixels: &mut [u32], width: usize, [l, t, r, b]: [usize; 4], from: (f64, f64), to: (f64, f64)) {
        let reach = self.reach();
        let bounds = Rect { left: from.0.min(to.0) - reach, top: from.1.min(to.1) - reach, right: from.0.max(to.0) + reach, bottom: from.1.max(to.1) + reach };
        let [x0, y0, x1, y1] = bounds.pixels(r, b);
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let length = dx * dx + dy * dy;
        for y in y0.max(t)..y1 {
            for x in x0.max(l)..x1 {
                let (cx, cy) = (x as f64 + 0.5 - from.0, y as f64 + 0.5 - from.1);
                let along = if length > 0.0 { ((cx * dx + cy * dy) / length).clamp(0.0, 1.0) } else { 0.0 };
                let distance = (cx - along * dx).hypot(cy - along * dy);
                let cover = |radius: f64| (radius + 0.5 - distance).clamp(0.0, 1.0);
                let mut value = 255.0 * cover(self.half);
                if self.glow {
                    value = value.max(110.0 * cover(self.half * 2.0)).max(36.0 * cover(self.half * 4.0));
                }
                let a = (value * self.color[0] as f64 / 255.0) as u32;
                let pixel = &mut pixels[y * width + x];
                if a > *pixel >> 24 {
                    *pixel = premultiplied(a as u8, self.color);
                }
            }
        }
    }
}

/// 画好的标签：圆角底板 + 文字，底板太淡时给文字描边。
pub struct Label {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u32>,
}

impl Label {
    /// `outline` 是决定描边粗细的字号；`None` 为关掉描边。
    pub fn new(mask: &crate::text::Mask, color: [u8; 4], background: [u8; 4], outline: Option<u32>, scale: f64) -> Self {
        let (pad_x, pad_y) = ((12.0 * scale).round() as usize, (5.0 * scale).round() as usize);
        let (width, height) = (mask.width + pad_x * 2, mask.height + pad_y * 2);
        let radius = 9.0 * scale;
        let (hw, hh) = (width as f64 / 2.0, height as f64 / 2.0);
        let edge = outline
            .zip(label::outline_color(color, background[0]))
            .map(|(size, color)| (color, label::spread(&mask.alpha, mask.width, (pad_x, pad_y), label::outline_width(size as f64) * scale)));
        let mut pixels = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let (qx, qy) = ((x as f64 + 0.5 - hw).abs() - (hw - radius), (y as f64 + 0.5 - hh).abs() - (hh - radius));
                let outside = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius;
                let cover = (0.5 - outside).clamp(0.0, 1.0);
                let mut pixel = premultiplied((background[0] as f64 * cover) as u8, background);
                if let Some((color, cover)) = &edge {
                    let a = cover[y * width + x] as u32 * color[0] as u32 / 255;
                    pixel = over(premultiplied(a as u8, *color), pixel);
                }
                if (pad_x..pad_x + mask.width).contains(&x) && (pad_y..pad_y + mask.height).contains(&y) {
                    let a = mask.alpha[(y - pad_y) * mask.width + x - pad_x] as u32 * color[0] as u32 / 255;
                    pixel = over(premultiplied(a as u8, color), pixel);
                }
                pixels.push(pixel);
            }
        }
        Self { width, height, pixels }
    }

    /// 左上角放在 `at`，只写 `clip` 以内。
    pub fn draw(&self, pixels: &mut [u32], width: usize, [l, t, r, b]: [usize; 4], at: (usize, usize)) {
        for y in t.max(at.1)..b.min(at.1 + self.height) {
            for x in l.max(at.0)..r.min(at.0 + self.width) {
                let pixel = &mut pixels[y * width + x];
                *pixel = over(self.pixels[(y - at.1) * self.width + x - at.0], *pixel);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 分两块重画和一次画完必须一样：覆盖层只重画变化的区域。
    #[test]
    fn clipped_redraw_matches_a_full_draw() {
        let pen = Pen::new(3.0, true, [0xE0, 0, 0xC2, 0xFF]);
        let (w, h) = (80, 40);
        let segments = [((5.0, 5.0), (60.0, 30.0)), ((60.0, 30.0), (75.0, 2.0))];
        let draw = |clips: &[[usize; 4]]| {
            let mut pixels = vec![0u32; w * h];
            for clip in clips {
                for (a, b) in segments {
                    pen.stroke(&mut pixels, w, *clip, a, b);
                }
            }
            pixels
        };
        let whole = draw(&[[0, 0, w, h]]);
        assert!(whole.iter().any(|p| p >> 24 == 0xE0));
        assert_eq!(whole, draw(&[[0, 0, 33, h], [33, 0, w, h]]));
    }

    /// 默认底板不描边；没有背景时底板全透明，文字四周有描边（#331），关掉后没有。
    #[test]
    fn transparent_background_outlines_the_text() {
        let mask = crate::text::Mask { generation: 0, width: 9, height: 9, alpha: (0..81).map(|i| if i == 40 { 255 } else { 0 }).collect() };
        let at = |background: &str, outline: bool, x: usize| {
            let label = Label::new(&mask, parse_color("#FFFFFFFF"), parse_color(background), outline.then_some(24), 1.0);
            label.pixels[9 * label.width + x]
        };
        let base = premultiplied(0xC8, [0, 20, 24, 28]);
        assert_eq!([12, 15, 16].map(|x| at("#14181CC8", true, x)), [base, base, 0xFFFF_FFFF]);
        assert_eq!([12, 15, 16].map(|x| at("#14181C00", true, x)), [0, premultiplied(0xFF, [0, 20, 24, 28]), 0xFFFF_FFFF]);
        assert_eq!([12, 15, 16].map(|x| at("#14181C00", false, x)), [0, 0, 0xFFFF_FFFF]);
    }

    #[test]
    fn colors_follow_the_config_format() {
        assert_eq!(parse_color("#00C2FFE0"), [0xE0, 0, 0xC2, 0xFF]);
        assert_eq!(parse_color("#102030"), [0xFF, 0x10, 0x20, 0x30]);
    }
}
