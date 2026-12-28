//! 钉图的显示范围与缩放：窗口多大、放哪、露出原图的哪一块。

use super::{Handle, Rect};

/// 边缘热区宽度（逻辑像素），在图内侧。
const GRIP: f64 = 6.0;
/// 某个方向短于这么多（逻辑像素）时，这个方向没有热区，只能移动。
const MIN_GRIP_SIDE: f64 = 24.0;
/// 收缩后每边至少留这么多（逻辑像素）。
const MIN_VIEW: f64 = 32.0;

/// 钉图露出的范围和缩放比例。改动它的方法都接收窗口现在的位置，返回改后的样子和窗口位置。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PinView {
    /// 原图大小。
    pub image: (i32, i32),
    /// 露出的范围（原图像素）。
    pub view: Rect,
    pub zoom: f64,
}

impl PinView {
    pub fn new(w: i32, h: i32) -> Self {
        Self { image: (w, h), view: Rect::new(0, 0, w, h), zoom: 1.0 }
    }

    fn full(&self) -> Rect {
        Rect::new(0, 0, self.image.0, self.image.1)
    }

    pub fn cropped(&self) -> bool {
        self.view != self.full()
    }

    /// 露出的范围缩放后的位置，相对整张图的左上角。两端分别取整，收缩时不动的边不会跟着抖。
    pub fn shown(&self) -> Rect {
        self.scaled(&self.view)
    }

    /// 整张图缩放后的大小。
    pub fn full_size(&self) -> (i32, i32) {
        let r = self.scaled(&self.full());
        (r.w, r.h)
    }

    fn scaled(&self, r: &Rect) -> Rect {
        let at = |v: i32| (v as f64 * self.zoom).round() as i32;
        let (x, y) = (at(r.x), at(r.y));
        Rect::new(x, y, (at(r.right()) - x).max(1), (at(r.bottom()) - y).max(1))
    }

    /// 换露出的范围，图的内容在屏幕上不动。
    fn with_view(self, win: &Rect, view: Rect) -> (Self, Rect) {
        let new = Self { view, ..self };
        let (a, b) = (self.shown(), new.shown());
        (new, Rect::new(win.x + b.x - a.x, win.y + b.y - a.y, b.w, b.h))
    }

    /// 显示完整图片。
    pub fn uncrop(self, win: &Rect) -> (Self, Rect) {
        self.with_view(win, self.full())
    }

    /// 拖边或角收缩、拉回：`delta` 是鼠标移动的距离，`scale` 是显示器缩放。不超过原图，也不小于最小尺寸。
    pub fn crop(self, win: &Rect, handle: Handle, delta: (i32, i32), scale: f64) -> (Self, Rect) {
        let min = (MIN_VIEW * scale / self.zoom).ceil() as i32;
        let side = |h: i8, d: i32, lo: i32, len: i32, max: i32| {
            let (d, min, hi) = ((d as f64 / self.zoom).round() as i32, min.min(len), lo + len);
            match h {
                -1 => ((lo + d).clamp(0, hi - min), hi),
                1 => (lo, (hi + d).clamp(lo + min, max)),
                _ => (lo, hi),
            }
        };
        let v = self.view;
        let (x0, x1) = side(handle.0, delta.0, v.x, v.w, self.image.0);
        let (y0, y1) = side(handle.1, delta.1, v.y, v.h, self.image.1);
        self.with_view(win, Rect::new(x0, y0, x1 - x0, y1 - y0))
    }

    /// 拖边或角等比缩放，对边（对角）不动；拖一条边时，另一个方向上边（左边）不动。
    pub fn scale(self, win: &Rect, handle: Handle, delta: (i32, i32)) -> (Self, Rect) {
        // 鼠标移动的距离投影到拖动的方向上：拖角时是对角线
        let (x, y) = (handle.0 as f64 * win.w as f64, handle.1 as f64 * win.h as f64);
        let k = 1.0 + (delta.0 as f64 * x + delta.1 as f64 * y) / (x * x + y * y);
        let new = self.zoomed(self.zoom * k);
        let r = new.shown();
        let x = if handle.0 < 0 { win.right() - r.w } else { win.x };
        let y = if handle.1 < 0 { win.bottom() - r.h } else { win.y };
        (new, Rect::new(x, y, r.w, r.h))
    }

    /// 缩放到 `zoom`，`at`（屏幕坐标）所指的地方不动。
    pub fn zoom_at(self, win: &Rect, zoom: f64, at: (i32, i32)) -> (Self, Rect) {
        let new = self.zoomed(zoom);
        let (r, k) = (new.shown(), new.zoom / self.zoom);
        let keep = |at: i32, lo: i32| at - ((at - lo) as f64 * k).round() as i32;
        (new, Rect::new(keep(at.0, win.x), keep(at.1, win.y), r.w, r.h))
    }

    fn zoomed(self, zoom: f64) -> Self {
        Self { zoom: zoom.clamp(0.1, 5.0), ..self }
    }
}

/// 热区宽度：小图最多占四分之一，中间留着移动；太短的方向没有热区（0）。
pub fn pin_grip(len: i32, scale: f64) -> i32 {
    if (len as f64) < MIN_GRIP_SIDE * scale { 0 } else { ((GRIP * scale).round() as i32).min(len / 4) }
}

/// 鼠标在 `w`×`h` 的钉图的哪个部位（`p` 相对左上角）。角比边宽一倍，好对准。
pub fn pin_handle((w, h): (i32, i32), p: (i32, i32), scale: f64) -> Handle {
    let (gx, gy) = (pin_grip(w, scale), pin_grip(h, scale));
    let side = |v: i32, len: i32, g: i32| if v < g { -1 } else if v >= len - g { 1 } else { 0 };
    match (side(p.0, w, gx), side(p.1, h, gy)) {
        (0, 0) => Handle::MOVE,
        (0, y) => Handle(side(p.0, w, gx * 2), y),
        (x, 0) => Handle(x, side(p.1, h, gy * 2)),
        (x, y) => Handle(x, y),
    }
}
