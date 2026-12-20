//! 工具条与粗细颜色面板：按钮、布局、粗细档位、调色板。

use super::Rect;

/// 标注工具。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Rect,
    Ellipse,
    Arrow,
    Pen,
    Marker,
    Mosaic,
    Blur,
    Text,
}

/// 工具条上的按钮，从左到右；`None` 是分隔线。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Tool(Tool),
    Undo,
    Redo,
    Close,
    Save,
    Copy,
}

pub const TOOLBAR: [Option<Button>; 15] = [
    Some(Button::Tool(Tool::Rect)),
    Some(Button::Tool(Tool::Ellipse)),
    Some(Button::Tool(Tool::Arrow)),
    Some(Button::Tool(Tool::Pen)),
    Some(Button::Tool(Tool::Marker)),
    Some(Button::Tool(Tool::Text)),
    Some(Button::Tool(Tool::Mosaic)),
    Some(Button::Tool(Tool::Blur)),
    None,
    Some(Button::Undo),
    Some(Button::Redo),
    None,
    Some(Button::Close),
    Some(Button::Save),
    Some(Button::Copy),
];

/// 按钮边长、分隔线宽、内边距、与选区的间距（逻辑像素，按显示器缩放）。
const BUTTON: f64 = 32.0;
const SEPARATOR: f64 = 9.0;
const PADDING: f64 = 4.0;
const GAP: f64 = 6.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Toolbar {
    pub rect: Rect,
    pub buttons: Vec<(Button, Rect)>,
    /// 分隔线的 x（竖线，与工具条同高）。
    pub separators: Vec<i32>,
    /// 工具条在选区上方（下方放不下时）。
    pub above: bool,
}

/// 工具条位置：选区下方右对齐；下方放不下就放上方，都放不下就放在选区里面的底部。左右不超出显示器。
pub fn toolbar_layout(sel: &Rect, screen: &Rect, scale: f64) -> Toolbar {
    let px = |v: f64| (v * scale).round() as i32;
    let (button, sep, pad, gap) = (px(BUTTON), px(SEPARATOR), px(PADDING), px(GAP));
    let width = TOOLBAR.iter().map(|b| if b.is_some() { button } else { sep }).sum::<i32>() + 2 * pad;
    let height = button + 2 * pad;
    let x = (sel.right() - width).min(screen.right() - width).max(screen.x);
    let (y, above) = if sel.bottom() + gap + height <= screen.bottom() {
        (sel.bottom() + gap, false)
    } else if sel.y - gap - height >= screen.y {
        (sel.y - gap - height, true)
    } else {
        ((sel.bottom() - gap - height).max(screen.y), false)
    };
    let mut buttons = Vec::new();
    let mut separators = Vec::new();
    let mut cx = x + pad;
    for b in TOOLBAR {
        match b {
            Some(b) => {
                buttons.push((b, Rect::new(cx, y + pad, button, button)));
                cx += button;
            }
            None => {
                separators.push(cx + sep / 2);
                cx += sep;
            }
        }
    }
    Toolbar { rect: Rect::new(x, y, width, height), buttons, separators, above }
}

/// 标注的粗细档位。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Size {
    Small,
    #[default]
    Medium,
    Large,
}

impl Size {
    pub const ALL: [Size; 3] = [Size::Small, Size::Medium, Size::Large];

    /// 鼠标滚轮调粗细：向上（`up`）变粗。
    pub fn step(self, up: bool) -> Size {
        match (self, up) {
            (Size::Small, true) | (Size::Large, false) => Size::Medium,
            (Size::Medium, true) | (Size::Large, true) => Size::Large,
            (Size::Medium, false) | (Size::Small, false) => Size::Small,
        }
    }

    /// 线宽（逻辑像素）。记号笔、马赛克是粗笔，另有一套。
    pub fn width(self, tool: Tool) -> f64 {
        let i = Size::ALL.iter().position(|s| *s == self).unwrap_or(1);
        match tool {
            Tool::Marker => [12.0, 18.0, 26.0][i],
            Tool::Mosaic => [16.0, 26.0, 40.0][i],
            Tool::Blur => [6.0, 10.0, 16.0][i],
            _ => [2.0, 4.0, 7.0][i],
        }
    }

    /// 文字字号（逻辑像素）。
    pub fn font(self) -> f64 {
        let i = Size::ALL.iter().position(|s| *s == self).unwrap_or(1);
        [14.0, 20.0, 28.0][i]
    }
}

/// 调色板（0xRRGGBB），第一个是默认色。
pub const COLORS: [u32; 8] = [0xE53935, 0xFB8C00, 0xFDD835, 0x43A047, 0x1E88E5, 0x8E24AA, 0x212121, 0xFFFFFF];

/// 选中工具时，工具条旁边的粗细和颜色面板：三个粗细档位加调色板，排在工具条外侧。
#[derive(Debug, Clone, PartialEq)]
pub struct StylePanel {
    pub rect: Rect,
    pub sizes: Vec<(Size, Rect)>,
    pub colors: Vec<(u32, Rect)>,
}

pub fn style_layout(toolbar: &Toolbar, screen: &Rect, scale: f64, with_colors: bool) -> StylePanel {
    let px = |v: f64| (v * scale).round() as i32;
    let (cell, pad, gap) = (px(28.0), px(PADDING), px(4.0));
    let n = 3 + if with_colors { COLORS.len() } else { 0 };
    let width = n as i32 * cell + 2 * pad + if with_colors { px(SEPARATOR) } else { 0 };
    let height = cell + 2 * pad;
    let x = toolbar.rect.x.min(screen.right() - width).max(screen.x);
    // 工具条在上方时面板放在它上面，否则放下面；放不下就换另一边
    let below = toolbar.rect.bottom() + gap;
    let above = toolbar.rect.y - gap - height;
    let y = if toolbar.above { if above >= screen.y { above } else { below } } else if below + height <= screen.bottom() { below } else { above };
    let mut cx = x + pad;
    let mut sizes = Vec::new();
    for s in Size::ALL {
        sizes.push((s, Rect::new(cx, y + pad, cell, cell)));
        cx += cell;
    }
    let mut colors = Vec::new();
    if with_colors {
        cx += px(SEPARATOR);
        for c in COLORS {
            colors.push((c, Rect::new(cx, y + pad, cell, cell)));
            cx += cell;
        }
    }
    StylePanel { rect: Rect::new(x, y, width, height), sizes, colors }
}
