//! 弹出菜单的样式与尺寸（#328）。样式只是一份颜色数据：加一种样式，在 [`STYLES`] 里加一项，
//! 再给 `name_key` 补上各语言的名称即可，绘制代码和设置界面都不用改。

use serde::{Deserialize, Serialize};

/// 颜色为 0xRRGGBB。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Colors {
    pub background: u32,
    pub border: u32,
    pub text: u32,
    /// 子菜单箭头、滚动箭头。
    pub dim: u32,
    /// 不能点的项：文字和图标。
    pub disabled: u32,
    pub divider: u32,
    /// 内置图标的线条。
    pub icon: u32,
    /// 悬停、选中、已展开的行：底色、文字、箭头。
    pub hover: u32,
    pub hover_text: u32,
    pub hover_dim: u32,
}

#[derive(Debug, Serialize)]
pub struct Style {
    /// 写进配置的标识，定了就不能改。
    pub id: &'static str,
    pub name_key: &'static str,
    pub light: Colors,
    pub dark: Colors,
    /// Linux 上改用桌面自己的配色（Plasma 可以自选配色方案），上面的颜色只用于预览和取不到时。
    pub follows_desktop: bool,
}

/// 第一项是默认样式。
pub const STYLES: &[Style] = &[
    Style {
        id: "system",
        name_key: "menu_style.system",
        light: Colors { background: 0xfcfcfc, border: 0xd4d4d4, text: 0x1b1b1b, dim: 0x5d5d5d, disabled: 0x8a8a8a, divider: 0xe3e3e3, icon: 0x3d3d3d, hover: 0xe9e9e9, hover_text: 0x1b1b1b, hover_dim: 0x5d5d5d },
        dark: Colors { background: 0x2b2b2b, border: 0x454545, text: 0xf3f3f3, dim: 0xb8b8b8, disabled: 0x858585, divider: 0x434343, icon: 0xd8d8d8, hover: 0x404040, hover_text: 0xffffff, hover_dim: 0xc8c8c8 },
        follows_desktop: true,
    },
    Style {
        id: "light_blue",
        name_key: "menu_style.light_blue",
        light: Colors { background: 0xf2f6fc, border: 0xc9d5e3, text: 0x15263b, dim: 0x5b6b80, disabled: 0x738397, divider: 0xd8e1ec, icon: 0x0a6c9f, hover: 0xcce3f2, hover_text: 0x15263b, hover_dim: 0x4a5a6e },
        dark: Colors { background: 0x172439, border: 0x33445e, text: 0xffffff, dim: 0x9fb3cc, disabled: 0x75889f, divider: 0x2c3c55, icon: 0x7ad8ff, hover: 0x174b69, hover_text: 0xffffff, hover_dim: 0xc4d3e4 },
        follows_desktop: false,
    },
];

/// 不认识的标识（新版本加的样式）按默认样式显示。
pub fn style(id: &str) -> &'static Style {
    STYLES.iter().find(|s| s.id == id).unwrap_or(&STYLES[0])
}

impl Style {
    pub fn colors(&self, dark: bool) -> &Colors {
        if dark { &self.dark } else { &self.light }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MenuSize {
    Compact,
    #[default]
    Standard,
    Large,
}

/// 一档尺寸，单位为逻辑像素。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metrics {
    pub row: f64,
    pub font: f32,
    /// 文字与行的左右边缘的距离。
    pub pad_x: f64,
    /// 图标边长、与文字的间距。
    pub icon: f64,
    pub icon_gap: f64,
    /// 分隔线上下各留多少。
    pub divider: f64,
    pub min_width: f64,
    pub max_width: f64,
}

impl MenuSize {
    pub fn metrics(self) -> Metrics {
        match self {
            Self::Compact => Metrics { row: 28.0, font: 13.0, pad_x: 10.0, icon: 16.0, icon_gap: 10.0, divider: 3.0, min_width: 180.0, max_width: 360.0 },
            Self::Standard => Metrics { row: 34.0, font: 14.0, pad_x: 12.0, icon: 16.0, icon_gap: 12.0, divider: 4.0, min_width: 180.0, max_width: 360.0 },
            Self::Large => Metrics { row: 44.0, font: 16.0, pad_x: 14.0, icon: 20.0, icon_gap: 14.0, divider: 5.0, min_width: 220.0, max_width: 420.0 },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contrast(a: u32, b: u32) -> f64 {
        let luminance = |c: u32| {
            let part = |shift: u32| {
                let v = (c >> shift & 255) as f64 / 255.0;
                if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * part(16) + 0.7152 * part(8) + 0.0722 * part(0) + 0.05
        };
        let (a, b) = (luminance(a), luminance(b));
        a.max(b) / a.min(b)
    }

    #[test]
    fn every_style_is_readable_and_unknown_ids_use_the_default() {
        for s in STYLES {
            for c in [s.light, s.dark] {
                assert!(contrast(c.text, c.background) >= 7.0 && contrast(c.hover_text, c.hover) >= 7.0, "{}", s.id);
                assert!(contrast(c.dim, c.background) >= 4.5 && contrast(c.hover_dim, c.hover) >= 4.5, "{}", s.id);
                assert!(contrast(c.icon, c.background) >= 4.5 && contrast(c.icon, c.hover) >= 3.0 && contrast(c.disabled, c.background) >= 3.0, "{}", s.id);
            }
        }
        assert_eq!(style("light_blue").id, "light_blue");
        assert_eq!(style("from_the_future").id, "system");
    }
}
