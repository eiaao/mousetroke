//! 选区内的标注。拖动期间只改草稿，松手才记为一次操作。
use super::{Grip, Mark, Marks, Rect, Size, Tool, COLORS};

type Point = (i32, i32);

pub struct Edit {
    pub tool: Option<Tool>,
    pub color: u32,
    pub size: Size,
    pub marks: Marks,
    pub selected: Option<usize>,
    pub editing: Option<usize>,
    pub draft: Option<Mark>,
    pub drag: Option<(Point, Option<Grip>)>,
    pub dirty: bool,
}

impl Default for Edit {
    fn default() -> Self {
        Self {
            tool: None,
            color: COLORS[0],
            size: Size::MEDIUM,
            marks: Marks::default(),
            selected: None,
            editing: None,
            draft: None,
            drag: None,
            dirty: true,
        }
    }
}

impl Edit {
    pub fn adjustable(&self) -> bool {
        self.tool.is_none() && self.marks.items.is_empty()
    }

    pub fn current_tool(&self) -> Option<Tool> {
        self.tool.or_else(|| self.selected.map(|i| self.marks.items[i].tool))
    }

    pub fn hit(&self, p: Point, area: Rect, text_rect: impl Fn(&Mark, Rect) -> Rect) -> Option<(usize, Option<Grip>)> {
        if let Some(i) = self.selected {
            if let Some(grip) = self.marks.items[i].grip_at(p, 5) {
                return Some((i, Some(grip)));
            }
        }
        self.marks
            .items
            .iter()
            .enumerate()
            .rev()
            .find(|(_, m)| {
                if self.tool == Some(Tool::Text) {
                    m.tool == Tool::Text && text_rect(m, area).inflate(2).contains(p)
                } else {
                    self.tool.is_none_or(Tool::editable) && m.hit(p, m.size.width(m.tool) / 2.0 + 4.0)
                }
            })
            .map(|(i, _)| (i, None))
    }

    pub fn down(&mut self, p: Point, area: Rect, text_rect: impl Fn(&Mark, Rect) -> Rect) {
        let hit = self.hit(p, area, text_rect);
        self.selected = None;
        if let Some((i, grip)) = hit {
            let m = &self.marks.items[i];
            (self.size, self.color) = (m.size, m.color);
            self.selected = m.tool.editable().then_some(i);
            self.editing = Some(i);
            self.drag = Some((p, grip));
        } else if let Some(tool) = self.tool {
            self.draft = Some(Mark::new(tool, p, self.color, self.size));
            self.dirty = true;
        }
    }

    pub fn update(&mut self, p: Point, shift: bool, sel: Rect) {
        if let (Some((start, grip)), Some(i)) = (self.drag, self.editing) {
            if self.draft.is_none() && (start.0 - p.0).abs().max((start.1 - p.1).abs()) < 3 {
                return;
            }
            self.draft = Some(self.marks.items[i].edited(grip, start, p, shift, &sel));
        } else if let Some(m) = &mut self.draft {
            m.update(sel.clamp_point(p), shift);
        }
        self.dirty = true;
    }

    pub fn up(&mut self) {
        if let Some(i) = self.editing.filter(|_| self.draft.is_none()) {
            self.drag = None;
            if self.marks.items[i].tool == Tool::Text {
                self.draft = Some(self.marks.items[i].clone());
                self.dirty = true;
            } else {
                self.editing = None;
            }
            return;
        }
        self.commit();
    }

    pub fn commit(&mut self) {
        self.drag = None;
        let draft = self.draft.take().filter(Mark::is_visible);
        match (self.editing.take(), draft) {
            (Some(i), Some(mark)) => self.marks.replace(i, mark),
            (Some(i), None) if self.marks.items[i].tool == Tool::Text => self.marks.remove(i),
            (None, Some(mark)) => {
                self.selected = mark.tool.editable().then_some(self.marks.items.len());
                self.marks.push(mark);
            }
            _ => {}
        }
        self.dirty = true;
    }

    pub fn cancel(&mut self) {
        self.drag = None;
        self.editing = None;
        self.draft = None;
        self.dirty = true;
    }

    pub fn undo(&mut self, redo: bool) {
        self.selected = None;
        self.dirty |= if redo { self.marks.redo() } else { self.marks.undo() };
    }

    pub fn restyle(&mut self) {
        if let Some(mark) = &mut self.draft {
            (mark.size, mark.color) = (self.size, self.color);
            self.dirty = true;
        } else if let Some(i) = self.selected {
            self.marks.replace(i, Mark { size: self.size, color: self.color, ..self.marks.items[i].clone() });
            self.dirty = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawing_and_moving_each_take_one_undo() {
        let area = Rect::new(0, 0, 300, 200);
        let mut edit = Edit { tool: Some(Tool::Rect), ..Edit::default() };
        edit.down((20, 20), area, |_, _| unreachable!());
        edit.update((120, 80), false, area);
        edit.up();
        edit.tool = None;
        edit.down((50, 20), area, |_, _| unreachable!());
        edit.update((60, 30), false, area);
        edit.update((80, 40), false, area);
        edit.up();
        assert_eq!(edit.marks.items[0].pts[0], (50, 40));
        edit.undo(false);
        assert_eq!(edit.marks.items[0].pts[0], (20, 20));
        edit.undo(false);
        assert!(edit.marks.items.is_empty());
    }
}
