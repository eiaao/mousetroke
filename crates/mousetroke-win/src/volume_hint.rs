//! 副屏上的音量提示（#315）：喇叭图标 + 细条 + 数字，仿 Windows 自带的音量条，底色和主题色跟随系统。
//! 只负责画出一块图，由覆盖层（`overlay`）贴到屏幕上。

use crate::labs::window::Dib;
use crate::overlay::over;
use crate::snip::draw::{hex, rounded, svg};
use mousetroke_labs::panel::{Align, Image, Text};
use resvg::tiny_skia as sk;
use windows::core::w;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateFontW, DeleteDC, DeleteObject, GetTextFaceW, SelectObject, FONT_CHARSET, FONT_CLIP_PRECISION, FONT_OUTPUT_PRECISION, FONT_QUALITY,
};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_BINARY};

/// 提示的大小和四周给阴影留的空，逻辑像素。留空也是提示到工作区下沿的距离。
const SIZE: (f64, f64) = (220.0, 44.0);
const MARGIN: f64 = 16.0;

/// 系统当前的亮暗与主题色。
#[derive(Clone, Copy)]
pub(crate) struct Theme {
    pub dark: bool,
    /// 0xRRGGBB。
    pub accent: u32,
}

impl Theme {
    /// 每次画的时候现读，改了主题下次就是新样式。Windows 自带的音量条跟的是系统（任务栏）的亮暗，不是应用的。
    pub fn system() -> Self {
        let dark = crate::panel::dark_mode(w!("SystemUsesLightTheme"));
        // 主题色的 8 档深浅，由浅到深，每档 R、G、B、0；和系统控件一样，亮色下用深一档，暗色下用浅两档
        let (mut palette, mut size) = ([0u8; 32], 32u32);
        let read = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent"),
                w!("AccentPalette"),
                RRF_RT_REG_BINARY,
                None,
                Some(palette.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        let accent = if read.is_ok() && size == 32 {
            let i = if dark { 4 } else { 16 };
            u32::from_be_bytes([0, palette[i], palette[i + 1], palette[i + 2]])
        } else if dark {
            0x4CC2FF
        } else {
            0x0067C0
        };
        Self { dark, accent }
    }
}

/// 喇叭图标在系统图标字体里的字符：0 带叉，其余平分三档声波。
fn icon(level: i32) -> char {
    match level {
        0 => '\u{E74F}',
        1..=32 => '\u{E993}',
        33..=65 => '\u{E994}',
        _ => '\u{E995}',
    }
}

/// 系统图标字体：Windows 11 是 Segoe Fluent Icons，Windows 10 没有它，用码位相同的 Segoe MDL2 Assets。
/// 字体不存在时 GDI 会悄悄换成别的字体、画出方框，所以选进 DC 看实际用的是哪个。
fn icon_font() -> &'static str {
    static FONT: std::sync::OnceLock<&str> = std::sync::OnceLock::new();
    FONT.get_or_init(|| {
        let mut name = [0u16; 32];
        let len = unsafe {
            let dc = CreateCompatibleDC(None);
            let font = CreateFontW(-16, 0, 0, 0, 400, 0, 0, 0, FONT_CHARSET(1), FONT_OUTPUT_PRECISION(0), FONT_CLIP_PRECISION(0), FONT_QUALITY(4), 0, w!("Segoe Fluent Icons"));
            let old = SelectObject(dc, font.into());
            let len = GetTextFaceW(dc, Some(&mut name));
            SelectObject(dc, old);
            let _ = DeleteObject(font.into());
            let _ = DeleteDC(dc);
            len
        };
        let found = String::from_utf16_lossy(&name[..len.max(0) as usize]);
        if found.trim_end_matches('\0') == "Segoe Fluent Icons" { "Segoe Fluent Icons" } else { "Segoe MDL2 Assets" }
    })
}

/// 画出提示（含四周的阴影）：(宽, 高, 预乘 ARGB 像素)。`scale` 是所在屏幕的缩放。
/// `value` 一般是 0..=100 的音量；彩蛋里超过 100 的部分用红色盖住细条，低于 0 的部分让底条从右往左消失。
pub(crate) fn render(value: i32, scale: f64, theme: Theme) -> Option<(i32, i32, Vec<u32>)> {
    let level = value.clamp(0, 100);
    let px = |v: f64| (v * scale).round(); // 边缘落在整像素上，各种缩放下都清晰
    let (margin, bw, bh) = (px(MARGIN), px(SIZE.0), px(SIZE.1));
    let (w, h) = ((bw + margin * 2.0) as u32, (bh + margin * 2.0) as u32);
    let (bg, ink, track, red, edge, edge_alpha, shadow) = if theme.dark {
        (0x2C2C2C, 0xFFFFFF, 0x6B6B6B, 0xFF4D4F, 0xFFFFFF, 0.1, 0.4)
    } else {
        (0xF7F7F7, 0x1B1B1B, 0xC6C6C6, 0xE81123, 0x000000, 0.1, 0.14)
    };

    let line = scale.floor().max(1.0);
    let radius = 9.0 * scale;
    let body = rounded(margin, margin, bw, bh, radius, &format!(r#"fill="{}""#, hex(bg)));
    let border = rounded(
        margin + line / 2.0,
        margin + line / 2.0,
        bw - line,
        bh - line,
        radius - line / 2.0,
        &format!(r#"fill="none" stroke="{}" stroke-opacity="{edge_alpha}" stroke-width="{line}""#, hex(edge)),
    );
    let (bar_x, bar_w, bar_h) = (margin + px(47.0), px(120.0), px(4.0));
    let bar_y = margin + ((bh - bar_h) / 2.0).round();
    let bar = |percent: i32, color: u32| {
        if percent <= 0 {
            return String::new();
        }
        rounded(bar_x, bar_y, bar_w * f64::from(percent) / 100.0, bar_h, bar_h / 2.0, &format!(r#"fill="{}""#, hex(color)))
    };
    let doc = format!(
        r##"<filter id="s" filterUnits="userSpaceOnUse" x="0" y="0" width="{w}" height="{h}" color-interpolation-filters="sRGB"><feDropShadow dx="0" dy="{}" stdDeviation="{}" flood-color="#000" flood-opacity="{shadow}"/></filter><g filter="url(#s)">{body}</g>{border}{}{}{}"##,
        4.0 * scale,
        6.0 * scale,
        bar(100 + value.min(0), track),
        bar(level, theme.accent),
        bar(value - 100, red),
    );
    let mut pm = sk::Pixmap::new(w, h)?;
    svg(&mut pm.as_mut(), (0, 0), &doc);
    let mut layer: Vec<u32> = pm.data().chunks_exact(4).map(|p| u32::from_le_bytes([p[0], p[1], p[2], p[3]])).collect();
    // 图标和数字按 4 倍大小写好再缩回来：直接写小字，GDI 会把笔画凑成整像素，100% 缩放时粗得像加粗
    const K: usize = 4;
    // (内容, 字体, 左边, 宽, 垂直中心, 字号, 对齐)，逻辑像素；数字没有下伸的部分，上移一点才居中
    let texts = [
        (icon(level).to_string(), icon_font(), 17.0, 20.0, SIZE.1 / 2.0, 16.0, Align::Left),
        (value.to_string(), "Segoe UI", 171.0, 34.0, SIZE.1 / 2.0 - 1.0, 14.0, Align::Right),
    ];
    for (text, face, left, width, middle, size, align) in texts {
        let (tw, th) = (px(width) as usize, bh as usize);
        let (big_w, big_h) = ((tw * K) as u32, (th * K) as u32);
        let k = scale * K as f64;
        let text = Text { text, x: 0.0, y: (middle * k) as f32, w: big_w as f32, size: (size * k) as f32, color: ink, align, bold: false };
        let mut big = unsafe { Dib::new(big_w, big_h) }?;
        unsafe { crate::panel::draw_texts(&mut big, &Image { w: big_w, h: big_h, px: Vec::new(), texts: vec![text] }, face) };
        let big = big.px();
        let (left, top) = ((margin + px(left)) as usize, margin as usize);
        for y in 0..th {
            for x in 0..tw {
                let block = |shift: u32| {
                    let sum: u32 = (0..K * K).map(|i| big[(y * K + i / K) * tw * K + x * K + i % K] >> shift & 255).sum();
                    sum / (K * K) as u32
                };
                let to = &mut layer[(top + y) * w as usize + left + x];
                *to = over(block(24) << 24 | block(16) << 16 | block(8) << 8 | block(0), *to);
            }
        }
    }
    Some((w as i32, h as i32, layer))
}
