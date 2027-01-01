//! 自定义截图：选区、像素级控制、工具条布局和标注的数据模型。
//!
//! 只有纯逻辑；抓屏、绘制、输入和输出由平台层负责。
//! 选区坐标由平台统一，Windows 用物理像素，macOS 用逻辑点。

mod edit;
mod geometry;
mod marks;
mod pin;
mod text;
mod toolbar;

pub use edit::Edit;
pub use geometry::*;
pub use marks::*;
pub use pin::*;
pub use text::*;
pub use toolbar::*;

// ---------------------------------------------------------------- 取色与文件名

/// 放大镜里显示和复制的颜色值：`#RRGGBB` 或 `RGB(r, g, b)`。
pub fn color_text(rgb: u32, hex: bool) -> String {
    let (r, g, b) = ((rgb >> 16) & 0xFF, (rgb >> 8) & 0xFF, rgb & 0xFF);
    if hex {
        format!("#{r:02X}{g:02X}{b:02X}")
    } else {
        format!("RGB({r}, {g}, {b})")
    }
}

/// 保存时的默认文件名，如 `Mousetroke_2026-12-19_15-30-12.png`。
pub fn file_name(now: crate::action_datetime::LocalDateTime) -> String {
    format!(
        "Mousetroke_{:04}-{:02}-{:02}_{:02}-{:02}-{:02}.png",
        now.year, now.month, now.day, now.hour, now.minute, now.second
    )
}

#[cfg(test)]
#[path = "snip_tests.rs"]
mod tests;
