//! 轨迹渐变的颜色（#276）：按已画的距离循环取色，画过的部分颜色不再变。

use serde::{Deserialize, Serialize};

use crate::schema::Trail;

/// 走完一圈颜色的距离（轨迹坐标，与粗细同单位）。设置界面的预览用同一个值，见 Feedback.tsx。
pub const CYCLE: f64 = 600.0;

/// 一圈颜色 [r, g, b]，首尾相接。
pub type Palette = [[u8; 3]; 256];

/// 轨迹的颜色样式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", from = "serde_json::Value")]
pub enum Gradient {
    #[default]
    Solid,
    Rainbow,
    /// `color_normal` → `color_end` → `color_normal` 来回循环。
    Duo,
}

/// 不认识的值（以后版本新增的样式）按纯色处理，不能让整份配置打不开。
impl From<serde_json::Value> for Gradient {
    fn from(value: serde_json::Value) -> Self {
        match value.as_str() {
            Some("rainbow") => Self::Rainbow,
            Some("duo") => Self::Duo,
            _ => Self::Solid,
        }
    }
}

impl Gradient {
    pub fn is_solid(&self) -> bool {
        *self == Self::Solid
    }
}

/// 已画 `distance` 时在颜色表里的位置。
pub fn position(distance: f64) -> u8 {
    (distance / CYCLE * 256.0) as u64 as u8
}

/// 按轨迹设置生成颜色表；纯色时没有。
pub fn palette(trail: &Trail) -> Option<Box<Palette>> {
    // 各色等距排列，中间线性过渡；与 Feedback.tsx 的 gradientStops 一致
    let stops = match trail.gradient {
        Gradient::Solid => return None,
        Gradient::Rainbow => vec![[255, 0, 0], [255, 255, 0], [0, 255, 0], [0, 255, 255], [0, 0, 255], [255, 0, 255], [255, 0, 0]],
        Gradient::Duo => {
            let (a, b) = (rgb(&trail.color_normal), rgb(&trail.color_end));
            vec![a, b, a]
        }
    };
    Some(Box::new(std::array::from_fn(|i| {
        let at = i as f64 / 256.0 * (stops.len() - 1) as f64;
        let (from, to) = (stops[at as usize], stops[at as usize + 1]);
        std::array::from_fn(|c| (from[c] as f64 + (to[c] as f64 - from[c] as f64) * at.fract()).round() as u8)
    })))
}

/// "#RRGGBB" 或 "#RRGGBBAA" 的颜色部分。
fn rgb(s: &str) -> [u8; 3] {
    let v = s.trim_start_matches('#').get(..6).and_then(|hex| u32::from_str_radix(hex, 16).ok()).unwrap_or(0);
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_cycle_with_distance() {
        let mut trail = Trail { color_normal: "#0000FF80".into(), color_end: "FF8000".into(), ..Trail::default() };
        assert!(palette(&trail).is_none(), "默认纯色");
        let at = |trail: &Trail, distance: f64| palette(trail).unwrap()[position(distance) as usize];
        trail.gradient = Gradient::Duo;
        assert_eq!(at(&trail, 0.0), [0, 0, 255]);
        assert_eq!(at(&trail, 150.0), [128, 64, 128]);
        assert_eq!(at(&trail, 300.0), [255, 128, 0]);
        assert_eq!(at(&trail, 450.0), at(&trail, 150.0), "原路返回");
        assert_eq!(at(&trail, 600.0), [0, 0, 255]);
        trail.gradient = Gradient::Rainbow;
        assert_eq!([0.0, 200.0, 400.0, 1200.0].map(|d| at(&trail, d)), [[255, 0, 0], [2, 255, 0], [0, 4, 255], [255, 0, 0]]);
    }
}
