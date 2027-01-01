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

impl Tool {
    /// 画完还能选中再编辑（移动、改大小）。
    pub fn editable(self) -> bool {
        matches!(self, Tool::Rect | Tool::Ellipse | Tool::Arrow)
    }
}

/// 工具条上的按钮，从左到右；`None` 是分隔线。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Tool(Tool),
    Undo,
    Redo,
    Close,
    /// 把截图钉在屏幕上。
    Pin,
    /// 识别选区里的文字并复制。
    Ocr,
    Save,
    Copy,
}

pub const TOOLBAR: [Option<Button>; 17] = [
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
    Some(Button::Pin),
    Some(Button::Ocr),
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
    layout_buttons(sel, screen, scale, &TOOLBAR)
}

/// 按平台实际提供的按钮计算宽度和位置。
pub fn layout_buttons(sel: &Rect, screen: &Rect, scale: f64, items: &[Option<Button>]) -> Toolbar {
    let px = |v: f64| (v * scale).round() as i32;
    let (button, sep, pad, gap) = (px(BUTTON), px(SEPARATOR), px(PADDING), px(GAP));
    let width = items.iter().map(|b| if b.is_some() { button } else { sep }).sum::<i32>() + 2 * pad;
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
    for &b in items {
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

/// 标注的粗细档位：0 细、1 中、2 粗。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size(pub usize);

impl Size {
    pub const ALL: [Size; 3] = [Size(0), Size(1), Size(2)];
    pub const MEDIUM: Size = Size(1);

    /// 鼠标滚轮调粗细：向上（`up`）变粗。
    pub fn step(self, up: bool) -> Size {
        Size(if up { (self.0 + 1).min(2) } else { self.0.saturating_sub(1) })
    }

    /// 线宽（逻辑像素）。记号笔、马赛克是粗笔，另有一套。
    pub fn width(self, tool: Tool) -> f64 {
        let widths = match tool {
            Tool::Marker => [12.0, 18.0, 26.0],
            Tool::Mosaic => [16.0, 26.0, 40.0],
            Tool::Blur => [6.0, 10.0, 16.0],
            _ => [2.0, 4.0, 7.0],
        };
        widths[self.0]
    }

    /// 文字字号（逻辑像素）。
    pub fn font(self) -> f64 {
        [14.0, 20.0, 28.0][self.0]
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
    let cells = |from: i32, n: usize| (0..n as i32).map(move |i| Rect::new(from + i * cell, y + pad, cell, cell));
    let sizes = Size::ALL.into_iter().zip(cells(x + pad, 3)).collect();
    let colors = COLORS.into_iter().zip(cells(x + pad + 3 * cell + px(SEPARATOR), COLORS.len())).filter(|_| with_colors).collect();
    StylePanel { rect: Rect::new(x, y, width, height), sizes, colors }
}
