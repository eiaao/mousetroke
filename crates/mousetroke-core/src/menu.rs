//! 弹出菜单的布局与交互：位置、命中测试、子菜单、滚动和键盘。Windows 与 Linux 共用（Mac 用系统菜单）；
//! 坐标为逻辑像素，由平台换算。绘制见 `mousetroke_labs::menu`，只用 [`Card`] 里算好的位置。
use std::time::{Duration, Instant};

use crate::menu_icon::{self, MenuIcon};
use crate::menu_style::Metrics;
use crate::schema::{Action, MenuItem};

/// 卡片四边的留白、子菜单箭头一列的宽度（含与文字的间距）。
pub const PAD: f64 = 4.0;
pub const ARROW_W: f64 = 32.0;
/// 放不下时上下滚动箭头条的高度。
pub const STRIP_H: f64 = 20.0;
/// 子菜单与上一级重叠的宽度。
const OVERLAP: f64 = 3.0;
/// 指针停在一行上多久才展开或收起子菜单：斜着移向子菜单时会路过别的行。
const HOVER_DELAY: Duration = Duration::from_millis(180);
/// 指针停在滚动箭头条上时，每隔多久滚一行。
const SCROLL_EVERY: Duration = Duration::from_millis(70);

pub enum Entry {
    Action(Action),
    Sub(Node),
}

pub struct Item {
    pub label: String,
    pub icon: MenuIcon,
    /// 上方有分隔线。
    pub divider: bool,
    /// 还没设动作或在本系统不能执行：变灰，不能选中。
    pub disabled: bool,
    pub entry: Entry,
}

/// 一级菜单。
pub struct Node {
    pub items: Vec<Item>,
    pub width: f64,
}

impl Node {
    pub fn new(items: Vec<MenuItem>) -> Self {
        let items = items.into_iter().enumerate().map(|(i, item)| Item {
            icon: menu_icon::resolve(&item),
            divider: item.divider && i > 0,
            disabled: !menu_icon::usable(&item.action),
            label: item.label,
            entry: match item.action {
                Action::Menu { items, .. } => Entry::Sub(Node::new(items)),
                action => Entry::Action(action),
            },
        });
        Self { items: items.collect(), width: 0.0 }
    }

    /// 整棵菜单用到的图标，可能重复。
    pub fn icons(&self) -> Vec<&MenuIcon> {
        self.items.iter().flat_map(|item| {
            let sub = if let Entry::Sub(node) = &item.entry { node.icons() } else { Vec::new() };
            std::iter::once(&item.icon).chain(sub)
        }).collect()
    }

    /// 有一项带图标，这一级就都留出图标的位置，文字才对得齐。
    fn has_icons(&self) -> bool {
        self.items.iter().any(|item| item.icon != MenuIcon::None)
    }

    /// 第 `i` 行连同上方分隔线的高度；滚动后排在最上面的一行不画分隔线。
    fn extent(&self, i: usize, first: usize, m: &Metrics) -> f64 {
        m.row + if self.items[i].divider && i != first { m.divider * 2.0 + 1.0 } else { 0.0 }
    }

    /// 按文字宽度定卡片宽度，子菜单一并处理。
    pub fn measure(&mut self, m: &Metrics, text_width: &mut impl FnMut(&str) -> f64) {
        let mut widest: f64 = 0.0;
        for item in &mut self.items {
            let arrow = if let Entry::Sub(node) = &mut item.entry {
                node.measure(m, text_width);
                ARROW_W
            } else {
                0.0
            };
            widest = widest.max(text_width(&item.label) + arrow);
        }
        if self.has_icons() {
            widest += m.icon + m.icon_gap;
        }
        self.width = (widest + (PAD + m.pad_x) * 2.0).ceil().clamp(m.min_width, m.max_width);
    }
}

/// 打开着的一级。
struct Level {
    x: f64,
    y: f64,
    /// 放行的高度，不含留白和箭头条。
    room: f64,
    /// 放不下，上下有滚动箭头条。
    scrolls: bool,
    scroll: usize,
    selected: Option<usize>,
    /// 展开了哪一行的子菜单，它就是下一级。
    opened: Option<usize>,
}

impl Level {
    fn new(x: f64, y: f64, (room, scrolls): (f64, bool)) -> Self {
        Self { x, y, room, scrolls, scroll: 0, selected: None, opened: None }
    }

    fn height(&self) -> f64 {
        height((self.room, self.scrolls))
    }
}

/// 画一级菜单需要的内容。
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub rows: Vec<Row>,
    /// 留出图标一列。
    pub icons: bool,
    /// 有滚动箭头条时，向上、向下是否还能滚。
    pub scroll: Option<(bool, bool)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// 相对卡片上边的位置与高度。
    pub y: f64,
    pub height: f64,
    pub label: String,
    pub icon: MenuIcon,
    /// 上方分隔线的位置，相对卡片上边。
    pub divider: Option<f64>,
    pub disabled: bool,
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
    metrics: Metrics,
    root: Node,
    levels: Vec<Level>,
    /// 屏幕工作区 (x, y, w, h)。
    work: [f64; 4],
    /// 到时把某一级展开的子菜单换成这个。
    pending: Option<(Instant, usize, Option<usize>)>,
    /// 指针停在滚动箭头条上：下次滚动的时间、哪一级、方向（正 = 向下）。
    scrolling: Option<(Instant, usize, i32)>,
    pressed: bool,
}

impl Menu {
    /// 左上角放在 `at`；右边或下边放不下时翻到另一侧，再不行就贴边。
    pub fn new(root: Node, metrics: Metrics, at: (f64, f64), work: [f64; 4]) -> Self {
        let fit = fit(&root, &metrics, work);
        let place = |at: f64, size: f64, start: f64, length: f64| {
            let end = start + length;
            let at = if at + size <= end { at } else if at.min(end) - size >= start { at.min(end) - size } else { end - size };
            at.max(start)
        };
        let (x, y) = (place(at.0, root.width, work[0], work[2]), place(at.1, height(fit), work[1], work[3]));
        Self { metrics, root, levels: vec![Level::new(x, y, fit)], work, pending: None, scrolling: None, pressed: false }
    }

    /// 要另外去取的图片图标（程序图标、上传的图片、网站图标）。
    pub fn images(&self) -> Vec<MenuIcon> {
        self.root.icons().into_iter().filter(|i| !matches!(i, MenuIcon::None | MenuIcon::Builtin(_))).cloned().collect()
    }

    fn node(&self, level: usize) -> &Node {
        self.levels[..level].iter().fold(&self.root, |node, l| match l.opened.map(|i| &node.items[i].entry) {
            Some(Entry::Sub(sub)) => sub,
            _ => node,
        })
    }

    /// 第 `k` 级当前显示的各行：编号和上边（相对卡片，不含分隔线）。行的位置只在这里算。
    fn rows(&self, k: usize) -> Vec<(usize, f64)> {
        let (node, l) = (self.node(k), &self.levels[k]);
        let start = PAD + if l.scrolls { STRIP_H } else { 0.0 };
        let mut used = 0.0;
        let fits = |i: usize| {
            used += node.extent(i, l.scroll, &self.metrics);
            (used <= l.room + 0.01).then_some((i, start + used - self.metrics.row))
        };
        (l.scroll..node.items.len()).map_while(fits).collect()
    }

    pub fn cards(&self) -> Vec<Card> {
        let card = |(k, l): (usize, &Level)| {
            let node = self.node(k);
            let rows: Vec<_> = self.rows(k).into_iter().map(|(i, y)| {
                let item = &node.items[i];
                Row {
                    y,
                    height: self.metrics.row,
                    label: item.label.clone(),
                    icon: item.icon.clone(),
                    divider: (item.divider && i != l.scroll).then_some(y - self.metrics.divider - 0.5),
                    disabled: item.disabled,
                    sub: matches!(item.entry, Entry::Sub(_)),
                    selected: l.selected == Some(i),
                }
            }).collect();
            let scroll = l.scrolls.then_some((l.scroll > 0, l.scroll + rows.len() < node.items.len()));
            Card { x: l.x, y: l.y, width: node.width, height: l.height(), rows, icons: node.has_icons(), scroll }
        };
        self.levels.iter().enumerate().map(card).collect()
    }

    /// 点中第几级的哪一行；在留白上时行为空。后展开的在上面。
    fn hit(&self, (x, y): (f64, f64)) -> Option<(usize, Option<usize>)> {
        (0..self.levels.len()).rev().find_map(|k| {
            let l = &self.levels[k];
            let inside = (l.x..l.x + self.node(k).width).contains(&x) && (l.y..l.y + l.height()).contains(&y);
            let on = |top: f64| (top..top + self.metrics.row).contains(&(y - l.y));
            inside.then(|| (k, self.rows(k).into_iter().find(|(_, top)| on(*top)).map(|(i, _)| i)))
        })
    }

    /// 指针在哪一级的滚动箭头条上，以及方向。
    fn strip(&self, at: (f64, f64)) -> Option<(usize, i32)> {
        let (k, None) = self.hit(at)? else { return None };
        let (l, y) = (&self.levels[k], at.1 - self.levels[k].y);
        let edge = PAD + STRIP_H;
        // 分隔线上也不算点中行，只认箭头条的范围
        (l.scrolls && !(edge..l.height() - edge).contains(&y)).then_some((k, if y < edge { -1 } else { 1 }))
    }

    pub fn contains(&self, at: (f64, f64)) -> bool {
        self.hit(at).is_some()
    }

    pub fn moved(&mut self, at: (f64, f64), now: Instant) -> Outcome {
        let before: Vec<_> = self.levels.iter().map(|l| l.selected).collect();
        let hit = self.hit(at);
        if let Some((k, Some(row))) = hit {
            self.levels.iter_mut().for_each(|l| l.selected = l.opened);
            let item = &self.node(k).items[row];
            let (enabled, wanted) = (!item.disabled, matches!(item.entry, Entry::Sub(_)).then_some(row));
            self.levels[k].selected = enabled.then_some(row);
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
        let strip = self.strip(at);
        if self.scrolling.map(|(_, k, dir)| (k, dir)) != strip {
            self.scrolling = strip.map(|(k, dir)| (now + SCROLL_EVERY, k, dir));
        }
        redraw(before.into_iter().ne(self.levels.iter().map(|l| l.selected)))
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.pending.map(|p| p.0).into_iter().chain(self.scrolling.map(|s| s.0)).min()
    }

    pub fn tick(&mut self, now: Instant) -> Outcome {
        if let Some((_, k, dir)) = self.scrolling.take_if(|s| now >= s.0) {
            if self.scroll(k, dir) {
                self.scrolling = Some((now + SCROLL_EVERY, k, dir));
                return Outcome::Redraw;
            }
        }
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
        let Entry::Sub(sub) = &self.node(k).items[row].entry else { return };
        if sub.items.is_empty() {
            return;
        }
        let ([left, top, w, h], parent) = (self.work, &self.levels[k]);
        let (fit, right) = (fit(sub, &self.metrics, self.work), parent.x + self.node(k).width - OVERLAP);
        let x = if right + sub.width <= left + w { right } else { parent.x - sub.width + OVERLAP };
        // 第一行与展开它的那一行对齐
        let row_top = self.rows(k).into_iter().find(|(i, _)| *i == row).map_or(PAD, |(_, top)| top);
        let y = parent.y + row_top - PAD;
        let level = Level::new(x.min(left + w - sub.width).max(left), y.min(top + h - height(fit)).max(top), fit);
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
        let item = &self.node(k).items[row];
        if item.disabled {
            return Outcome::None;
        }
        if let Entry::Action(action) = &item.entry {
            return Outcome::Pick(action.clone());
        }
        if self.levels[k].opened != Some(row) {
            self.open(k, Some(row));
        }
        if by_key && self.levels.len() > k + 1 {
            self.levels[k + 1].selected = self.node(k + 1).items.iter().position(|item| !item.disabled);
        }
        Outcome::Redraw
    }

    /// 滚动第 `k` 级，返回是否滚动了。
    fn scroll(&mut self, k: usize, rows: i32) -> bool {
        let Some(l) = self.levels.get(k) else { return false };
        // 最多滚到最后一行刚好完整显示
        let (node, mut last, mut used) = (self.node(k), self.node(k).items.len() - 1, self.metrics.row);
        while last > 0 && used + node.extent(last, 0, &self.metrics) <= l.room + 0.01 {
            used += node.extent(last, 0, &self.metrics);
            last -= 1;
        }
        let to = (l.scroll as i64 + rows as i64).clamp(0, last as i64) as usize;
        if to == l.scroll {
            return false;
        }
        self.open(k, None);
        self.levels[k].scroll = to;
        let shown = self.rows(k).len();
        let l = &mut self.levels[k];
        // 指针不在行上时不会选中新的行，滚出去的选中项不能留着给键盘用
        l.selected = l.selected.filter(|i| (to..to + shown).contains(i));
        true
    }

    /// 滚动指针下的那一级，正 = 向下。
    pub fn wheel(&mut self, at: (f64, f64), rows: i32, now: Instant) -> Outcome {
        let Some((k, _)) = self.hit(at) else { return Outcome::None };
        if !self.scroll(k, rows) {
            return Outcome::None;
        }
        self.moved(at, now);
        Outcome::Redraw
    }

    fn select(&mut self, k: usize, to: usize) -> Outcome {
        self.open(k, None);
        let l = &mut self.levels[k];
        l.selected = Some(to);
        l.scroll = l.scroll.min(to);
        while self.levels[k].scroll + self.rows(k).len() <= to {
            self.levels[k].scroll += 1;
        }
        Outcome::Redraw
    }

    /// `vk` 为虚拟键码。
    pub fn key(&mut self, vk: u16) -> Outcome {
        let k = self.levels.iter().rposition(|l| l.selected.is_some()).unwrap_or(0);
        let selected = self.levels[k].selected;
        match vk {
            0x26 | 0x28 => {
                let items = &self.node(k).items;
                let (len, down) = (items.len(), vk == 0x28);
                let from = selected.unwrap_or(if down { len - 1 } else { 0 });
                let mut order = (1..=len).map(|n| if down { (from + n) % len } else { (from + len - n) % len });
                match order.find(|i| !items[*i].disabled) {
                    Some(to) => self.select(k, to),
                    None => Outcome::None,
                }
            }
            // 英文首字母和数字：跳到下一个以它开头的菜单项，只选中，不执行
            0x30..=0x39 | 0x41..=0x5A => {
                let items = &self.node(k).items;
                let starts = |i: &usize| !items[*i].disabled && items[*i].label.trim_start().chars().next().is_some_and(|c| c.to_ascii_uppercase() as u32 == vk as u32);
                let after = selected.map_or(0, |i| i + 1);
                match (after..items.len()).chain(0..after).find(starts) {
                    Some(to) => self.select(k, to),
                    None => Outcome::None,
                }
            }
            0x27 => match selected.filter(|i| matches!(self.node(k).items[*i].entry, Entry::Sub(_))) {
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

/// 放行的高度，是否要滚动。
fn fit(node: &Node, m: &Metrics, work: [f64; 4]) -> (f64, bool) {
    let all: f64 = (0..node.items.len()).map(|i| node.extent(i, 0, m)).sum();
    let room = work[3] - PAD * 2.0;
    if all <= room { (all, false) } else { (((room - STRIP_H * 2.0) / m.row).floor().max(1.0) * m.row, true) }
}

fn height((room, scrolls): (f64, bool)) -> f64 {
    room + PAD * 2.0 + if scrolls { STRIP_H * 2.0 } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu_style::MenuSize;

    fn item(label: &str) -> MenuItem {
        MenuItem::new(label, Action::Shell { script: label.into() })
    }

    fn menu(count: usize, at: (f64, f64)) -> Menu {
        let mut items: Vec<_> = (0..count).map(|i| item(&i.to_string())).collect();
        items[1] = MenuItem::new("sub", Action::Menu { columns: 1, items: vec![item("a"), item("b")] });
        let mut root = Node::new(items);
        let metrics = MenuSize::Standard.metrics();
        root.measure(&metrics, &mut |_| 100.0);
        Menu::new(root, metrics, at, [0.0, 0.0, 1000.0, 600.0])
    }

    /// 第 `level` 级第 `row` 行（从可见的第一行数）的中间。
    fn at(m: &Menu, level: usize, row: usize) -> (f64, f64) {
        let c = &m.cards()[level];
        (c.x + c.width / 2.0, c.y + c.rows[row].y + c.rows[row].height / 2.0)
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
        // 落点在任务栏上（工作区外）：贴着工作区边缘
        let root = &menu(3, (500.0, 630.0)).cards()[0];
        assert_eq!((root.x, root.y + root.height), (500.0, 600.0));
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
        assert!(c.rows.last().unwrap().selected && c.rows.last().unwrap().label == "49" && c.scroll == Some((true, false)));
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
        assert!(m.cards()[0].rows[0].label == "3" && m.cards()[0].rows[0].selected);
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

    #[test]
    fn letters_jump_between_items_without_running_them() {
        let mut root = Node::new(["Bing", "豆瓣", "bilibili", "Google"].map(item).into());
        let metrics = MenuSize::Large.metrics();
        root.measure(&metrics, &mut |_| 100.0);
        let mut m = Menu::new(root, metrics, (0.0, 0.0), [0.0, 0.0, 1000.0, 600.0]);
        let mut press = |vk: u8| {
            assert!(!matches!(m.key(vk as u16), Outcome::Pick(_)));
            m.cards()[0].rows.iter().position(|r| r.selected)
        };
        assert_eq!((*b"BBBGX").map(&mut press), [Some(0), Some(2), Some(0), Some(3), Some(3)]);
    }

    #[test]
    fn resting_on_the_arrow_strip_keeps_scrolling() {
        let (mut m, mut t) = (menu(50, (10.0, 0.0)), Instant::now());
        let c = &m.cards()[0];
        let below = (c.x + 20.0, c.y + c.height - PAD - 1.0);
        m.moved(below, t);
        for _ in 0..3 {
            t = m.deadline().unwrap();
            assert!(matches!(m.tick(t), Outcome::Redraw));
        }
        assert_eq!(m.cards()[0].rows[0].label, "3");
        m.moved(at(&m, 0, 0), t);
        assert!(m.scrolling.is_none());
    }

    #[test]
    fn dividers_take_space_and_disabled_items_are_skipped() {
        let mut items: Vec<_> = ["a", "b", "c", "d"].map(item).into();
        items[0].divider = true;
        items[2].divider = true;
        items[1].action = Action::Shell { script: String::new() };
        let mut root = Node::new(items);
        let metrics = MenuSize::Standard.metrics();
        root.measure(&metrics, &mut |_| 100.0);
        let mut m = Menu::new(root, metrics, (0.0, 0.0), [0.0, 0.0, 1000.0, 600.0]);
        let c = m.cards().remove(0);
        // 第一项上方不画；分隔线占的高度计入卡片
        assert!(c.icons && c.rows[0].divider.is_none() && c.rows[1].disabled);
        assert_eq!((c.height, c.rows[2].y), (PAD * 2.0 + metrics.row * 4.0 + 9.0, PAD + metrics.row * 2.0 + 9.0));
        // 指针停在分隔线或变灰的项上都不选中，点了也没反应
        let selected = |m: &Menu| m.cards()[0].rows.iter().position(|r| r.selected);
        m.moved((50.0, c.rows[2].divider.unwrap()), Instant::now());
        assert_eq!(selected(&m), None);
        let gray = at(&m, 0, 1);
        m.moved(gray, Instant::now());
        assert_eq!(selected(&m), None);
        m.button(gray, true);
        assert!(matches!(m.button(gray, false), Outcome::None));
        m.key(0x28);
        m.key(0x28);
        assert_eq!(selected(&m), Some(2));
        m.key(0x26);
        assert_eq!(selected(&m), Some(0));
    }

    #[test]
    fn a_long_list_with_dividers_scrolls_to_its_last_row() {
        let mut items: Vec<_> = (0..40).map(|i| item(&i.to_string())).collect();
        items.iter_mut().step_by(3).for_each(|i| i.divider = true);
        let mut root = Node::new(items);
        let metrics = MenuSize::Standard.metrics();
        root.measure(&metrics, &mut |_| 100.0);
        let mut m = Menu::new(root, metrics, (0.0, 0.0), [0.0, 0.0, 1000.0, 600.0]);
        for _ in 0..40 {
            m.key(0x28);
            let c = m.cards().remove(0);
            let row = c.rows.iter().find(|r| r.selected).unwrap();
            assert!(row.y + row.height <= c.height - PAD - STRIP_H + 0.01);
        }
        assert_eq!(m.cards()[0].scroll, Some((true, false)));
        let bottom = m.cards()[0].rows[0].label.clone();
        m.wheel((50.0, 100.0), -100, Instant::now());
        m.wheel((50.0, 100.0), 100, Instant::now());
        assert_eq!((m.cards()[0].rows[0].label.clone(), m.cards()[0].scroll), (bottom, Some((true, false))));
    }
}
