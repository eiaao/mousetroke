//! 弹出菜单的布局与交互：位置、命中测试、子菜单、滚动和键盘。与 Wayland 无关，坐标为 KWin 的全局逻辑坐标。
use std::time::{Duration, Instant};

use mousetroke_core::schema::{Action, MenuItem};

/// 行高、卡片上下留白、文字左右留白、子菜单箭头一列的宽度。
pub const ROW_H: f64 = 30.0;
pub const PAD: f64 = 5.0;
pub const TEXT_X: f64 = 14.0;
pub const ARROW_W: f64 = 18.0;
const MIN_WIDTH: f64 = 140.0;
const MAX_WIDTH: f64 = 380.0;
/// 子菜单与上一级重叠的宽度。
const OVERLAP: f64 = 3.0;
/// 指针停在一行上多久才展开或收起子菜单：斜着移向子菜单时会路过别的行。
const HOVER_DELAY: Duration = Duration::from_millis(180);

pub enum Entry {
    Action(Action),
    Sub(Node),
}

/// 一级菜单。
pub struct Node {
    pub items: Vec<(String, Entry)>,
    pub width: f64,
}

impl Node {
    pub fn new(items: Vec<MenuItem>) -> Self {
        let items = items.into_iter().map(|item| {
            let entry = match item.action {
                Action::Menu { items, .. } => Entry::Sub(Node::new(items)),
                action => Entry::Action(action),
            };
            (item.label, entry)
        });
        Self { items: items.collect(), width: MIN_WIDTH }
    }

    /// 按文字宽度定卡片宽度，子菜单一并处理。
    pub fn measure(&mut self, text_width: &mut impl FnMut(&str) -> f64) {
        let mut widest: f64 = 0.0;
        for (label, entry) in &mut self.items {
            let arrow = if let Entry::Sub(node) = entry {
                node.measure(text_width);
                ARROW_W
            } else {
                0.0
            };
            widest = widest.max(text_width(label) + arrow);
        }
        self.width = (widest + TEXT_X * 2.0).ceil().clamp(MIN_WIDTH, MAX_WIDTH);
    }
}

/// 打开着的一级。
struct Level {
    x: f64,
    y: f64,
    /// 一屏显示的行数。
    shown: usize,
    scroll: usize,
    selected: Option<usize>,
    /// 展开了哪一行的子菜单，它就是下一级。
    opened: Option<usize>,
}

/// 画一级菜单需要的内容。
pub struct Card {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub rows: Vec<Row>,
    /// 滚过的行数、总行数。
    pub scroll: (usize, usize),
}

pub struct Row {
    pub label: String,
    pub sub: bool,
    pub selected: bool,
}

pub enum Outcome {
    None,
    Redraw,
    Close,
    Pick(Action),
}

fn redraw(changed: bool) -> Outcome {
    if changed { Outcome::Redraw } else { Outcome::None }
}

pub struct Menu {
    root: Node,
    levels: Vec<Level>,
    /// 屏幕工作区 (x, y, w, h)。
    work: [f64; 4],
    /// 到时把某一级展开的子菜单换成这个。
    pending: Option<(Instant, usize, Option<usize>)>,
    pressed: bool,
}

impl Menu {
    /// 左上角放在 `at`；右边或下边放不下时翻到另一侧，再不行就贴边。
    pub fn new(root: Node, at: (f64, f64), work: [f64; 4]) -> Self {
        let shown = shown(&root, work);
        let place = |at: f64, size: f64, start: f64, length: f64| {
            let end = start + length;
            let at = if at + size <= end { at } else if at - size >= start { at - size } else { end - size };
            at.max(start)
        };
        let (x, y) = (place(at.0, root.width, work[0], work[2]), place(at.1, height(shown), work[1], work[3]));
        Self { root, levels: vec![Level { x, y, shown, scroll: 0, selected: None, opened: None }], work, pending: None, pressed: false }
    }

    fn node(&self, level: usize) -> &Node {
        self.levels[..level].iter().fold(&self.root, |node, l| match l.opened.map(|i| &node.items[i].1) {
            Some(Entry::Sub(sub)) => sub,
            _ => node,
        })
    }

    pub fn cards(&self) -> Vec<Card> {
        let card = |(k, l): (usize, &Level)| {
            let node = self.node(k);
            let rows = node.items.iter().enumerate().skip(l.scroll).take(l.shown);
            let rows = rows.map(|(i, (label, entry))| Row { label: label.clone(), sub: matches!(entry, Entry::Sub(_)), selected: l.selected == Some(i) });
            Card { x: l.x, y: l.y, width: node.width, height: height(l.shown), rows: rows.collect(), scroll: (l.scroll, node.items.len()) }
        };
        self.levels.iter().enumerate().map(card).collect()
    }

    /// 点中第几级的哪一行；在留白上时行为空。后展开的在上面。
    fn hit(&self, (x, y): (f64, f64)) -> Option<(usize, Option<usize>)> {
        (0..self.levels.len()).rev().find_map(|k| {
            let l = &self.levels[k];
            let inside = (l.x..l.x + self.node(k).width).contains(&x) && (l.y..l.y + height(l.shown)).contains(&y);
            let row = ((y - l.y - PAD) / ROW_H).floor();
            inside.then(|| (k, (row >= 0.0 && row < l.shown as f64).then_some(l.scroll + row as usize)))
        })
    }

    pub fn contains(&self, at: (f64, f64)) -> bool {
        self.hit(at).is_some()
    }

    pub fn moved(&mut self, at: (f64, f64), now: Instant) -> Outcome {
        let before: Vec<_> = self.levels.iter().map(|l| l.selected).collect();
        let hit = self.hit(at);
        if let Some((k, Some(row))) = hit {
            self.levels.iter_mut().for_each(|l| l.selected = l.opened);
            self.levels[k].selected = Some(row);
            let wanted = matches!(self.node(k).items[row].1, Entry::Sub(_)).then_some(row);
            if self.levels[k].opened == wanted {
                self.pending = None;
            } else if self.pending.is_none_or(|(_, level, row)| (level, row) != (k, wanted)) {
                self.pending = Some((now + HOVER_DELAY, k, wanted));
            }
        } else if hit.is_none() {
            // 移出菜单：只留下通向已展开子菜单的那几行
            self.levels.iter_mut().for_each(|l| l.selected = l.opened);
            self.pending = None;
        }
        redraw(before.into_iter().ne(self.levels.iter().map(|l| l.selected)))
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.pending.map(|p| p.0)
    }

    pub fn tick(&mut self, now: Instant) -> Outcome {
        let Some((_, level, row)) = self.pending.take_if(|p| now >= p.0) else { return Outcome::None };
        self.open(level, row);
        Outcome::Redraw
    }

    /// 把第 `k` 级展开的子菜单换成 `row` 的（空 = 收起）。
    fn open(&mut self, k: usize, row: Option<usize>) {
        self.pending = None;
        self.levels.truncate(k + 1);
        self.levels[k].opened = None;
        let Some(row) = row else { return };
        let Entry::Sub(sub) = &self.node(k).items[row].1 else { return };
        if sub.items.is_empty() {
            return;
        }
        let ([left, top, w, h], parent) = (self.work, &self.levels[k]);
        let (shown, right) = (shown(sub, self.work), parent.x + self.node(k).width - OVERLAP);
        let x = if right + sub.width <= left + w { right } else { parent.x - sub.width + OVERLAP };
        // 第一行与展开它的那一行对齐
        let y = parent.y + (row - parent.scroll) as f64 * ROW_H;
        let level = Level { x: x.min(left + w - sub.width).max(left), y: y.min(top + h - height(shown)).max(top), shown, scroll: 0, selected: None, opened: None };
        self.levels[k].opened = Some(row);
        self.levels.push(level);
    }

    pub fn button(&mut self, at: (f64, f64), down: bool) -> Outcome {
        let hit = self.hit(at).and_then(|(k, row)| Some((k, row?)));
        if down {
            self.pressed = hit.is_some();
            return Outcome::None;
        }
        match hit.filter(|_| std::mem::take(&mut self.pressed)) {
            Some((k, row)) => self.activate(k, row, false),
            None => Outcome::None,
        }
    }

    fn activate(&mut self, k: usize, row: usize, by_key: bool) -> Outcome {
        if let Entry::Action(action) = &self.node(k).items[row].1 {
            return Outcome::Pick(action.clone());
        }
        if self.levels[k].opened != Some(row) {
            self.open(k, Some(row));
        }
        if let Some(sub) = self.levels.get_mut(k + 1).filter(|_| by_key) {
            sub.selected = Some(0);
        }
        Outcome::Redraw
    }

    /// 滚动指针下的那一级，正 = 向下。
    pub fn wheel(&mut self, at: (f64, f64), rows: i32, now: Instant) -> Outcome {
        let Some((k, _)) = self.hit(at) else { return Outcome::None };
        let last = self.node(k).items.len() - self.levels[k].shown;
        let to = (self.levels[k].scroll as i64 + rows as i64).clamp(0, last as i64) as usize;
        if to == self.levels[k].scroll {
            return Outcome::None;
        }
        self.open(k, None);
        let l = &mut self.levels[k];
        l.scroll = to;
        // 指针在留白处时不会选中新的行，滚出去的选中项不能留着给键盘用
        l.selected = l.selected.filter(|i| (to..to + l.shown).contains(i));
        self.moved(at, now);
        Outcome::Redraw
    }

    /// `vk` 为虚拟键码。
    pub fn key(&mut self, vk: u16) -> Outcome {
        let k = self.levels.iter().rposition(|l| l.selected.is_some()).unwrap_or(0);
        let selected = self.levels[k].selected;
        match vk {
            0x26 | 0x28 => {
                let len = self.node(k).items.len();
                let to = match (selected, vk) {
                    (None, 0x28) => 0,
                    (None, _) => len - 1,
                    (Some(i), 0x28) => (i + 1) % len,
                    (Some(i), _) => (i + len - 1) % len,
                };
                self.open(k, None);
                let l = &mut self.levels[k];
                l.selected = Some(to);
                l.scroll = l.scroll.min(to).max((to + 1).saturating_sub(l.shown));
                Outcome::Redraw
            }
            0x27 => match selected.filter(|i| matches!(self.node(k).items[*i].1, Entry::Sub(_))) {
                Some(row) => self.activate(k, row, true),
                None => Outcome::None,
            },
            0x0D | 0x20 => selected.map_or(Outcome::None, |row| self.activate(k, row, true)),
            0x25 | 0x1B if k > 0 => {
                self.open(k - 1, None);
                Outcome::Redraw
            }
            0x1B => Outcome::Close,
            _ => Outcome::None,
        }
    }
}

fn shown(node: &Node, work: [f64; 4]) -> usize {
    node.items.len().min((((work[3] - PAD * 2.0) / ROW_H) as usize).max(1))
}

fn height(shown: usize) -> f64 {
    shown as f64 * ROW_H + PAD * 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(label: &str) -> MenuItem {
        MenuItem { label: label.into(), action: Action::Shell { script: label.into() } }
    }

    fn menu(count: usize, at: (f64, f64)) -> Menu {
        let mut items: Vec<_> = (0..count).map(|i| item(&i.to_string())).collect();
        items[1] = MenuItem { label: "sub".into(), action: Action::Menu { columns: 1, items: vec![item("a"), item("b")] } };
        let mut root = Node::new(items);
        root.measure(&mut |_| 100.0);
        Menu::new(root, at, [0.0, 0.0, 1000.0, 600.0])
    }

    /// 第 `level` 级第 `row` 行（从可见的第一行数）的中间。
    fn at(m: &Menu, level: usize, row: usize) -> (f64, f64) {
        let c = &m.cards()[level];
        (c.x + c.width / 2.0, c.y + PAD + ROW_H * (row as f64 + 0.5))
    }

    fn picked(outcome: Outcome) -> String {
        match outcome {
            Outcome::Pick(Action::Shell { script }) => script,
            _ => "-".into(),
        }
    }

    #[test]
    fn cards_stay_inside_the_work_area() {
        for corner in [(0.0, 0.0), (999.0, 0.0), (0.0, 599.0), (999.0, 599.0), (500.0, 300.0)] {
            for count in [3, 50] {
                let mut m = menu(count, corner);
                m.open(0, Some(1));
                for c in m.cards() {
                    assert!(c.x >= 0.0 && c.y >= 0.0 && c.x + c.width <= 1000.0 && c.y + c.height <= 600.0, "{corner:?} {count}");
                }
            }
        }
        let root = &menu(3, (999.0, 599.0)).cards()[0];
        assert_eq!((root.x + root.width, root.y + root.height), (999.0, 599.0));
    }

    #[test]
    fn hovering_opens_a_submenu_after_a_delay_and_passing_by_keeps_it() {
        let (mut m, t) = (menu(4, (10.0, 10.0)), Instant::now());
        assert!(matches!(m.moved(at(&m, 0, 1), t), Outcome::Redraw));
        assert_eq!(m.cards().len(), 1);
        m.tick(t + HOVER_DELAY);
        assert_eq!(m.cards().len(), 2);
        // 斜着经过下一行再进入子菜单
        m.moved(at(&m, 0, 2), t);
        m.moved(at(&m, 1, 1), t);
        assert!(m.deadline().is_none());
        assert!(m.cards()[0].rows[1].selected && m.cards()[1].rows[1].selected);
        let b = at(&m, 1, 1);
        assert_eq!(picked(m.button(b, false)), "-"); // 没有在菜单里按下过
        m.button(b, true);
        assert_eq!(picked(m.button(b, false)), "b");
        // 停在别的行上才收起
        m.moved(at(&m, 0, 2), t);
        m.tick(t + HOVER_DELAY);
        assert_eq!(m.cards().len(), 1);
    }

    #[test]
    fn keyboard_walks_submenus_and_long_lists() {
        let mut m = menu(50, (10.0, 10.0));
        m.key(0x26);
        let c = &m.cards()[0];
        assert!(c.rows.last().unwrap().selected && c.scroll == (50 - c.rows.len(), 50));
        m.key(0x28);
        m.key(0x28);
        m.key(0x27);
        assert!(m.cards()[1].rows[0].selected);
        assert_eq!(picked(m.key(0x0D)), "a");
        assert!(matches!(m.key(0x1B), Outcome::Redraw));
        assert!(m.cards().len() == 1 && matches!(m.key(0x1B), Outcome::Close));
    }

    #[test]
    fn wheel_scrolls_and_selects_the_row_under_the_pointer() {
        let (mut m, t) = (menu(50, (10.0, 0.0)), Instant::now());
        let first = at(&m, 0, 0);
        m.wheel(first, 3, t);
        assert!(m.cards()[0].scroll.0 == 3 && m.cards()[0].rows[0].selected);
        m.button(first, true);
        assert_eq!(picked(m.button(first, false)), "3");
        m.wheel(first, 100, t);
        assert_eq!(m.cards()[0].rows.last().unwrap().label, "49");
        assert!(matches!(m.wheel(first, 1, t), Outcome::None));
        // 指针在留白处：滚出可见范围的选中项不再响应回车
        m.key(0x26);
        m.wheel((first.0, 1.0), -100, t);
        assert_eq!(picked(m.key(0x0D)), "-");
    }
}
