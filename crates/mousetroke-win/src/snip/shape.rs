//! 编辑已画好的矩形、椭圆、箭头：点线选中，拖图形移动，拖手柄改大小，改颜色粗细，Delete 删掉。
//! 判定和几何在 [`mousetroke_core::snip`]（`hit_shape`、`edit_shape`），这里管交互。

use super::*;
use mousetroke_core::snip::{edit_shape, hit_shape, hit_shape_handle, is_editable, shape_handles, ShapeHandle};

impl Session {
    /// 不选工具或选着矩形、椭圆、箭头时，才能点选已有图形；画笔、马赛克等照常画。
    fn can_pick_shapes(&self) -> bool {
        matches!(self.tool, None | Some(Tool::Rect | Tool::Ellipse | Tool::Arrow))
    }

    /// 点中线的容差：半个线宽再放宽几像素，好点中。
    fn shape_tol(&self, m: &Mark) -> f64 {
        let scale = self.sel_scale();
        draw::mark_width(m, scale) as f64 / 2.0 + 4.0 * scale
    }

    fn grip(&self) -> i32 {
        (5.0 * self.sel_scale()).round() as i32
    }

    /// 点中的图形（从上往下找）。
    fn shape_hit(&self, p: (i32, i32)) -> Option<usize> {
        self.marks.items.iter().enumerate().rev().find_map(|(i, m)| (is_editable(&m.shape) && hit_shape(&m.shape, p, self.shape_tol(m))).then_some(i))
    }

    /// 选中的图形当前的样子（拖动中是拖到的位置）。
    fn selected_shape(&self) -> Option<&Mark> {
        let i = self.selected?;
        match self.editing {
            Some(e) if e == i => self.drawing.as_ref(),
            _ => self.marks.items.get(i),
        }
    }

    /// 选中第 `index` 个图形，面板显示它的颜色和粗细。
    pub(super) fn select_shape(&mut self, index: Option<usize>) {
        self.selected = index.filter(|i| self.marks.items.get(*i).is_some_and(|m| is_editable(&m.shape)));
        if let Some(m) = self.selected.and_then(|i| self.marks.items.get(i)) {
            self.color = m.color;
            self.size = m.size;
        }
        self.refresh(None);
    }

    /// 按下：点在选中图形的手柄上是改大小，点在某个图形的线上是选中并准备移动。
    /// 返回是否处理了；没点中时取消选中，返回 `false` 让调用方照常画新的。
    pub(super) fn press_shape(&mut self, p: (i32, i32)) -> bool {
        if !self.can_pick_shapes() {
            return false;
        }
        if let Some(i) = self.selected {
            if let Some(h) = self.marks.items.get(i).and_then(|m| hit_shape_handle(&m.shape, p, self.grip())) {
                self.mode = Mode::EditShape { index: i, handle: Some(h), start: p, moved: false };
                return true;
            }
        }
        if let Some(i) = self.shape_hit(p) {
            self.select_shape(Some(i));
            self.mode = Mode::EditShape { index: i, handle: None, start: p, moved: false };
            return true;
        }
        if self.selected.is_some() {
            self.select_shape(None);
        }
        false
    }

    /// 拖动：超过一点距离才算拖，免得单击选中时手抖挪了位置。
    pub(super) fn drag_shape(&mut self, p: (i32, i32), shift: bool) {
        let Mode::EditShape { index, handle, start, moved } = self.mode else { return };
        let (Some(sel), Some(from)) = (self.sel, self.marks.items.get(index).cloned()) else { return };
        if !moved {
            if (p.0 - start.0).abs().max((p.1 - start.1).abs()) < self.px_at(p.0, p.1, 3.0) {
                return;
            }
            self.mode = Mode::EditShape { index, handle, start, moved: true };
            // 拿出来拖，原来那笔先藏起来
            self.drawing = Some(from.clone());
            self.editing = Some(index);
            self.rerender();
        }
        if let Some(m) = self.drawing.as_mut() {
            m.shape = edit_shape(&from.shape, handle, start, p, shift, &sel);
        }
        self.redraw_stroke();
    }

    /// 松开：拖过就记一次修改（能撤销），图形保持选中。
    pub(super) fn release_shape(&mut self) {
        let Mode::EditShape { index, moved, .. } = self.mode else { return };
        self.mode = Mode::Selected;
        if moved {
            if let Some(m) = self.drawing.take() {
                self.marks.replace(index, m);
            }
            self.editing = None;
            self.rerender();
        } else {
            self.refresh(None);
        }
    }

    /// 拖动中右键：放弃这次拖动。
    pub(super) fn cancel_shape_drag(&mut self) {
        self.mode = Mode::Selected;
        self.drawing = None;
        self.editing = None;
        self.rerender();
    }

    /// 面板或滚轮改了颜色、粗细：套到选中的图形上。
    pub(super) fn restyle_shape(&mut self) {
        let Some(i) = self.selected else { return };
        let Some(mut m) = self.marks.items.get(i).cloned() else { return };
        m.color = self.color;
        m.size = self.size;
        self.marks.replace(i, m);
        self.rerender();
    }

    pub(super) fn delete_shape(&mut self) {
        let Some(i) = self.selected.take() else { return };
        self.marks.remove(i);
        self.rerender();
    }

    /// 选中图形的手柄（屏幕坐标的小方块）。
    pub(super) fn shape_handle_rects(&self) -> Vec<Rect> {
        if !matches!(self.mode, Mode::Selected | Mode::EditShape { .. }) {
            return Vec::new();
        }
        let Some(m) = self.selected_shape() else { return Vec::new() };
        let k = self.grip().max(3) - 1;
        shape_handles(&m.shape).into_iter().map(|(_, (x, y))| Rect::new(x - k, y - k, 2 * k + 1, 2 * k + 1)).collect()
    }

    /// 鼠标形状：手柄上按方向，线上是移动。
    pub(super) fn shape_cursor(&self, p: (i32, i32)) -> Option<PCWSTR> {
        if !self.can_pick_shapes() || !matches!(self.mode, Mode::Selected) {
            return None;
        }
        if let Some(h) = self.selected.and_then(|i| self.marks.items.get(i)).and_then(|m| hit_shape_handle(&m.shape, p, self.grip())) {
            return Some(match h {
                ShapeHandle::Box(Handle::N | Handle::S) => IDC_SIZENS,
                ShapeHandle::Box(Handle::E | Handle::W) => IDC_SIZEWE,
                ShapeHandle::Box(Handle::NW | Handle::SE) => IDC_SIZENWSE,
                ShapeHandle::Box(Handle::NE | Handle::SW) => IDC_SIZENESW,
                _ => IDC_SIZEALL,
            });
        }
        self.shape_hit(p).map(|_| IDC_SIZEALL)
    }
}
