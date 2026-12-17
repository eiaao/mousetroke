//! 「显示手势列表」面板的布局与交互状态（#210）：分组与名额、行的排布、命中测试、展开收起、
//! 滚动、定位，以及搜索与选中（键盘由引擎的钩子转来，面板不抢焦点）。
//! 与平台无关：引擎据此处理钩子转发来的输入，平台按 [`Panel::rows`] 绘制并把窗口放到 [`Panel::origin`]。

use crate::cheatsheet::{rank, Entry, GroupKind, Sheet};
use crate::edge::ScreenRect;

/// 默认最多展示的手势行数（组标题、“还有 N 个”不算），按组的顺序依次分配。
pub const QUOTA: usize = 15;

/// 搜索框接受的按键（虚拟键码，macOS 键码已换成同样的值）→ 字符。按 US 布局：字母、数字（含小键盘）、空格和 -。
/// 其他布局（AZERTY 等）的字母位置不同，打出来的会是 US 布局的字母。
pub fn typed_char(vk: u16) -> Option<char> {
    match vk {
        0x41..=0x5A => Some((vk as u8 + 32) as char),
        0x30..=0x39 => Some(vk as u8 as char),
        0x60..=0x69 => Some((b'0' + (vk - 0x60) as u8) as char),
        0x20 => Some(' '),
        0xBD | 0x6D => Some('-'),
        _ => None,
    }
}

// 以下尺寸都是逻辑像素（乘 [`Area::unit`] 得屏幕坐标，乘 [`Area::scale`] 得图像像素）。
/// 卡片宽度。
pub const WIDTH: f32 = 320.;
/// 卡片四周给阴影留的边；这一圈算面板外。
pub const MARGIN: f32 = 16.;
/// 标题行（程序图标和名称、专属数量）高度。
pub const TITLE_H: f32 = 40.;
/// 标题下的搜索框一行。
pub const SEARCH_H: f32 = 36.;
/// 列表行高；组标题、“还有 N 个”也各占一行，滚动按整行进行。
pub const ROW_H: f32 = 32.;
/// 列表上下留白。
pub const PAD: f32 = 6.;
/// 卡片最高占工作区高度的比例。
const MAX_SHARE: f32 = 0.7;

/// 光标所在显示器。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    /// 工作区 (x, y, w, h)，与鼠标事件同一坐标系。
    pub work: ScreenRect,
    /// 每逻辑像素对应的屏幕坐标（Windows 为显示器缩放，macOS 坐标本身就是点，为 1）。
    pub unit: f32,
    /// 每逻辑像素对应的图像像素（绘制清晰度）。
    pub scale: f32,
}

/// 列表里的一行。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    /// 第几个手势：按组的顺序连续编号（见 [`Panel::entry`]）。
    Entry(usize),
    /// 第几组的标题（专属组没有标题，它的名字就是面板标题），点击展开或收起整组。
    Header(usize),
    /// 第几组只展示了一部分：“还有 N 个”，点击展开整组。
    More(usize),
    /// 搜索没有结果时的提示行。
    Empty,
}

#[derive(Debug, Clone)]
pub struct Panel {
    /// 标题行的名称：程序作用域的名称（[`Self::named`]），否则为文件名或通用标题；
    /// 平台取到系统显示名时用它代替后两者。
    pub title: String,
    /// 标题是用户给这个程序的作用域起的名字。
    pub named: bool,
    /// 目标程序（exe 路径或 bundle id），平台据此取图标和系统显示名；桌面或认不出程序时为空。
    pub app: Option<String>,
    pub sheet: Sheet,
    /// 每组手动展开（true）或收起（false）；None 按名额。
    pub open: Vec<Option<bool>>,
    /// 选中行：默认第一个手势，鼠标悬停和 ↑↓ 改变它，Enter 执行它。
    pub selected: Option<Row>,
    /// 搜索框里的文字；非空时只列出匹配的手势，各组平铺在一起，不受名额和收起限制。
    pub query: String,
    /// 滚过的行数。
    pub scroll: usize,
    pub area: Area,
    /// 图像（含阴影留边）左上角的屏幕坐标。
    pub origin: (i32, i32),
    /// 打开时的光标：卡片左上角尽量放在这里。
    anchor: (i32, i32),
}

impl Panel {
    pub fn new(title: String, sheet: Sheet, anchor: (i32, i32), area: Area) -> Self {
        let open = vec![None; sheet.groups.len()];
        let mut panel = Self { title, named: false, app: None, sheet, open, selected: None, query: String::new(), scroll: 0, area, origin: anchor, anchor };
        panel.refilter();
        panel
    }

    /// 第 g 组第一个手势的编号。
    fn start(&self, g: usize) -> usize {
        self.sheet.groups[..g].iter().map(|g| g.entries.len()).sum()
    }

    /// 第 i 个手势。
    pub fn entry(&self, i: usize) -> &Entry {
        self.sheet.groups.iter().flat_map(|g| &g.entries).nth(i).expect("row index comes from this panel")
    }

    /// 第 g 组展示几个手势：手动展开全部、手动收起为 0，否则按顺序分到的名额。
    pub fn visible(&self, g: usize) -> usize {
        let len = self.sheet.groups[g].entries.len();
        match self.open[g] {
            Some(true) => len,
            Some(false) => 0,
            None => len.min(QUOTA.saturating_sub(self.sheet.groups[..g].iter().map(|g| g.entries.len()).sum())),
        }
    }

    /// 全部行：有搜索词时是按命中位置排序的结果（没有结果时是提示行），否则是各组的标题、手势和“还有 N 个”。
    fn body(&self) -> Vec<Row> {
        let total = self.sheet.groups.iter().map(|g| g.entries.len()).sum();
        if !self.query.is_empty() {
            let mut hits: Vec<_> = (0..total).filter_map(|i| Some((rank(&self.entry(i).label(), &self.query)?, i))).collect();
            hits.sort_by_key(|(rank, _)| *rank);
            return match hits.is_empty() {
                true => vec![Row::Empty],
                false => hits.into_iter().map(|(_, i)| Row::Entry(i)).collect(),
            };
        }
        let mut rows = Vec::new();
        for (g, group) in self.sheet.groups.iter().enumerate() {
            if group.kind != GroupKind::Own {
                rows.push(Row::Header(g));
            }
            let (start, shown) = (self.start(g), self.visible(g));
            rows.extend((start..start + shown).map(Row::Entry));
            if shown > 0 && shown < group.entries.len() {
                rows.push(Row::More(g));
            }
        }
        rows
    }

    /// 一屏显示的行数：不超过工作区高度的 70%，至少一行。
    fn shown(&self, total: usize) -> usize {
        let max = self.area.work.3 as f32 / self.area.unit * MAX_SHARE;
        total.min((((max - TITLE_H - SEARCH_H - PAD * 2.) / ROW_H).floor() as usize).max(1))
    }

    /// 可见的行和它们的顶边（图像内逻辑坐标）。
    pub fn rows(&self) -> Vec<(Row, f32)> {
        let body = self.body();
        let top = MARGIN + TITLE_H + SEARCH_H + PAD;
        body.iter().skip(self.scroll).take(self.shown(body.len())).enumerate().map(|(k, r)| (*r, top + k as f32 * ROW_H)).collect()
    }

    /// 能否滚动、滚到了哪里：(滚过的行数, 一屏行数, 总行数)，画滚动条用。
    pub fn scroll_state(&self) -> (usize, usize, usize) {
        let total = self.body().len();
        (self.scroll, self.shown(total), total)
    }

    /// 图像大小（逻辑像素，含阴影留边）。
    pub fn size(&self) -> (f32, f32) {
        let rows = self.shown(self.body().len()) as f32;
        (WIDTH + MARGIN * 2., TITLE_H + SEARCH_H + rows * ROW_H + PAD * 2. + MARGIN * 2.)
    }

    /// 屏幕坐标 → 图像内逻辑坐标。
    fn local(&self, x: i32, y: i32) -> (f32, f32) {
        ((x - self.origin.0) as f32 / self.area.unit, (y - self.origin.1) as f32 / self.area.unit)
    }

    /// 点在卡片上（不含阴影）。
    pub fn contains(&self, x: i32, y: i32) -> bool {
        let (lx, ly) = self.local(x, y);
        let (_, h) = self.size();
        (MARGIN..MARGIN + WIDTH).contains(&lx) && (MARGIN..h - MARGIN).contains(&ly)
    }

    /// 点中的可点击行（提示行不可点）。
    pub fn hit(&self, x: i32, y: i32) -> Option<Row> {
        if !self.contains(x, y) {
            return None;
        }
        let (_, ly) = self.local(x, y);
        let rows = self.rows();
        let (row, _) = rows.iter().find(|(_, top)| (*top..top + ROW_H).contains(&ly))?;
        (*row != Row::Empty).then_some(*row)
    }

    /// 鼠标移到可点击行上时选中它（移出列表不取消选中）；变了返回 `true`（需要重画）。
    pub fn hover(&mut self, x: i32, y: i32) -> bool {
        match self.hit(x, y) {
            Some(row) => self.selected.replace(row) != Some(row),
            None => false,
        }
    }

    /// 在可选中的行里上下移动选中（不循环），并把它滚进可见范围。
    pub fn move_selection(&mut self, delta: i32) {
        let body = self.body();
        let rows: Vec<(usize, Row)> = body.iter().copied().enumerate().filter(|(_, r)| *r != Row::Empty).collect();
        if rows.is_empty() {
            return;
        }
        // 选中行收起来看不到了（或还没有选中）：从第一行算起
        let at = self.selected.and_then(|s| rows.iter().position(|(_, r)| *r == s)).unwrap_or(0);
        let (pos, row) = rows[(at as i64 + delta as i64).clamp(0, rows.len() as i64 - 1) as usize];
        self.selected = Some(row);
        self.reveal(pos, body.len());
    }

    /// 把第 pos 行滚进可见范围。
    fn reveal(&mut self, pos: usize, total: usize) {
        let shown = self.shown(total);
        self.scroll = self.scroll.min(pos).max((pos + 1).saturating_sub(shown));
    }

    /// 搜索框追加一个字符。
    pub fn push_char(&mut self, c: char) {
        self.query.push(c);
        self.refilter();
    }

    /// 搜索框删掉最后一个字符。
    pub fn backspace(&mut self) {
        if self.query.pop().is_some() {
            self.refilter();
        }
    }

    /// 清空搜索框；本来就是空的返回 `false`。
    pub fn clear_query(&mut self) -> bool {
        if self.query.is_empty() {
            return false;
        }
        self.query.clear();
        self.refilter();
        true
    }

    /// 列表内容变了：回到顶部，选中第一个手势，按新高度重新定位。
    fn refilter(&mut self) {
        self.scroll = 0;
        self.selected = self.body().into_iter().find(|r| matches!(r, Row::Entry(_)));
        self.place();
    }

    /// 点组标题：展示着手势就收起整组，否则展开整组。
    pub fn toggle_group(&mut self, g: usize) {
        self.open[g] = Some(self.visible(g) == 0);
        self.relayout();
    }

    /// 点“还有 N 个”：展开整组，选中新露出的第一个手势。
    pub fn expand_group(&mut self, g: usize) {
        let first = self.start(g) + self.visible(g);
        self.open[g] = Some(true);
        self.selected = Some(Row::Entry(first));
        self.relayout();
    }

    /// 行数变了：滚动不超过新的末尾，选中行留在可见范围，按新高度重新定位。
    fn relayout(&mut self) {
        let body = self.body();
        self.scroll = self.scroll.min(body.len() - self.shown(body.len()));
        if let Some(pos) = body.iter().position(|r| Some(*r) == self.selected) {
            self.reveal(pos, body.len());
        }
        self.place();
    }

    /// 滚动若干行（正 = 向下）；滚动了返回 `true`。选中行滚出可见范围时改选最近的可见行，
    /// 免得 Enter 执行一个看不见的手势。
    pub fn scroll_by(&mut self, rows: i32) -> bool {
        let body = self.body();
        let shown = self.shown(body.len());
        let next = (self.scroll as i64 + rows as i64).clamp(0, (body.len() - shown) as i64) as usize;
        if std::mem::replace(&mut self.scroll, next) == next {
            return false;
        }
        let visible = next..next + shown;
        if !self.selected.and_then(|s| body.iter().position(|r| *r == s)).is_some_and(|pos| visible.contains(&pos)) {
            let selectable = |pos: &usize| body[*pos] != Row::Empty;
            let pos = if rows > 0 { visible.clone().find(selectable) } else { visible.clone().rev().find(selectable) };
            self.selected = pos.map(|pos| body[pos]);
        }
        true
    }

    /// 卡片左上角对准打开时的光标，超出工作区就往回挪。
    fn place(&mut self) {
        let Area { work: (wx, wy, ww, wh), unit, .. } = self.area;
        let (w, h) = self.size();
        let m = (MARGIN * unit).round() as i32;
        let (w, h) = ((w * unit).round() as i32, (h * unit).round() as i32);
        let fit = |v: i32, lo: i32, len: i32, size: i32| v.min(lo + len - size + m).max(lo - m);
        self.origin = (fit(self.anchor.0 - m, wx, ww, w), fit(self.anchor.1 - m, wy, wh, h));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cheatsheet::{Entry, Group, GroupKind};
    use crate::schema::Action;

    fn entries(prefix: &str, n: usize) -> Vec<Entry> {
        (0..n).map(|i| Entry { name: format!("{prefix}{i}"), pattern: Vec::new(), action: Action::Shell { script: format!("{prefix}{i}") } }).collect()
    }

    /// 专属、一个分组、通用各几个手势；0 个的组不列（同 `cheatsheet::sheet`）。
    fn sheet(own: usize, group: usize, global: usize) -> Sheet {
        let groups = [(GroupKind::Own, "own", own), (GroupKind::Group("Browsers".into()), "group", group), (GroupKind::Global, "global", global)];
        Sheet { groups: groups.into_iter().filter(|g| g.2 > 0).map(|(kind, prefix, n)| Group { kind, entries: entries(prefix, n) }).collect() }
    }

    /// 1920×1000 的工作区，不缩放：一屏最多 19 行。
    const AREA: Area = Area { work: (0, 0, 1920, 1000), unit: 1., scale: 1. };

    fn panel(sheet: Sheet) -> Panel {
        Panel::new("Chrome".into(), sheet, (100, 100), AREA)
    }

    fn rows(p: &Panel) -> Vec<Row> {
        p.rows().into_iter().map(|r| r.0).collect()
    }

    /// 第 k 个可见行中点的屏幕坐标。
    fn row_point(p: &Panel, k: usize) -> (i32, i32) {
        let (_, y) = p.rows()[k];
        let to_screen = |v: f32, o: i32| o + (v * p.area.unit) as i32;
        (to_screen(MARGIN + 100., p.origin.0), to_screen(y + ROW_H / 2., p.origin.1))
    }

    fn entries_rows(range: std::ops::Range<usize>) -> Vec<Row> {
        range.map(Row::Entry).collect()
    }

    #[test]
    fn only_global_gestures_fill_the_quota_then_offer_the_rest() {
        let p = panel(sheet(0, 0, 20));
        let expected: Vec<Row> = [vec![Row::Header(0)], entries_rows(0..15), vec![Row::More(0)]].concat();
        assert_eq!(rows(&p), expected);
        assert_eq!(p.selected, Some(Row::Entry(0)), "默认选中第一个手势");
        assert_eq!(p.entry(14).name, "global14");
    }

    #[test]
    fn quota_goes_to_own_then_group_then_global() {
        let p = panel(sheet(3, 5, 30));
        let expected: Vec<Row> = [entries_rows(0..3), vec![Row::Header(1)], entries_rows(3..8), vec![Row::Header(2)], entries_rows(8..15), vec![Row::More(2)]].concat();
        assert_eq!(rows(&p), expected);
        assert_eq!((p.visible(0), p.visible(1), p.visible(2)), (3, 5, 7));
        assert_eq!(p.entry(3).name, "group0");
        assert_eq!(p.entry(8).name, "global0");
        assert_eq!(p.size(), (WIDTH + MARGIN * 2., TITLE_H + SEARCH_H + ROW_H * expected.len() as f32 + PAD * 2. + MARGIN * 2.));
        assert_eq!(p.rows()[0].1, MARGIN + TITLE_H + SEARCH_H + PAD);
    }

    #[test]
    fn many_own_gestures_leave_later_groups_as_titles_only() {
        let p = panel(sheet(20, 2, 2));
        let expected: Vec<Row> = [entries_rows(0..15), vec![Row::More(0), Row::Header(1), Row::Header(2)]].concat();
        assert_eq!(rows(&p), expected);
        assert_eq!((p.visible(1), p.visible(2)), (0, 0));
    }

    #[test]
    fn exactly_the_quota_shows_everything() {
        let p = panel(sheet(5, 0, 10));
        let expected: Vec<Row> = [entries_rows(0..5), vec![Row::Header(1)], entries_rows(5..15)].concat();
        assert_eq!(rows(&p), expected);
    }

    #[test]
    fn manual_expand_and_collapse_override_the_quota() {
        let mut p = panel(sheet(3, 5, 30));
        // 点“还有 23 个”：通用全部展开，超出一屏就滚动；选中新露出的第一个
        let more = rows(&p).iter().position(|r| *r == Row::More(2)).unwrap();
        let (x, y) = row_point(&p, more);
        assert_eq!(p.hit(x, y), Some(Row::More(2)));
        p.expand_group(2);
        assert_eq!(p.selected, Some(Row::Entry(15)));
        assert_eq!(p.scroll_state(), (p.scroll, 19, 3 + 1 + 5 + 1 + 30));
        assert!(rows(&p).contains(&Row::Entry(15)), "选中行在可见范围内");
        // 收起分组：只剩标题；后面各组不受影响
        p.toggle_group(1);
        assert_eq!(p.visible(1), 0);
        assert_eq!(p.visible(2), 30);
        // 再点通用标题收起，再点又全部展开
        p.toggle_group(2);
        p.scroll = 0;
        assert_eq!(rows(&p), [entries_rows(0..3), vec![Row::Header(1), Row::Header(2)]].concat());
        p.toggle_group(2);
        assert_eq!(p.visible(2), 30);
        // 手动展开一个只有标题的组
        let mut p = panel(sheet(20, 2, 2));
        p.toggle_group(2);
        assert_eq!(p.visible(2), 2);
        assert_eq!(p.visible(1), 0);
    }

    #[test]
    fn hit_testing_maps_points_to_rows_and_ignores_the_title_and_shadow() {
        let mut p = panel(sheet(3, 0, 1));
        // 卡片左上角对齐光标
        assert_eq!(p.origin, (100 - MARGIN as i32, 100 - MARGIN as i32));
        for k in 0..3 {
            let (x, y) = row_point(&p, k);
            assert_eq!(p.hit(x, y), Some(Row::Entry(k)));
        }
        let (x, y) = row_point(&p, 3);
        assert_eq!(p.hit(x, y), Some(Row::Header(1)));
        // 标题行、搜索框在卡片里但不可点；阴影留边算面板外
        assert!(p.contains(110, 110) && p.hit(110, 110).is_none());
        assert!(p.hit(110, 100 + TITLE_H as i32 + 10).is_none());
        assert!(!p.contains(p.origin.0 + 2, p.origin.1 + 2));
        assert!(!p.contains(100 + WIDTH as i32 + 1, 120));
        // 悬停选中，只在换行时报告变化；移到标题上不取消选中
        let (x, y) = row_point(&p, 1);
        assert!(p.hover(x, y));
        assert_eq!(p.selected, Some(Row::Entry(1)));
        assert!(!p.hover(x + 5, y));
        assert!(!p.hover(110, 110));
        assert_eq!(p.selected, Some(Row::Entry(1)));
    }

    #[test]
    fn long_lists_are_capped_at_most_of_the_screen_and_scroll_by_rows() {
        let mut p = panel(sheet(0, 0, 40));
        p.expand_group(0);
        p.scroll = 0;
        // 工作区高 1000 → 最高 700，标题、搜索框和上下留白之外放得下 19 行
        let shown = ((700. - TITLE_H - SEARCH_H - PAD * 2.) / ROW_H).floor() as usize;
        assert_eq!(p.rows().len(), shown);
        assert!(p.size().1 - MARGIN * 2. <= 700.);
        assert!(p.scroll_by(3));
        assert_eq!(p.rows()[0].0, Row::Entry(2), "第一行是组标题，滚 3 行后从第 3 个手势开始");
        let (x, y) = row_point(&p, 0);
        assert_eq!(p.hit(x, y), Some(Row::Entry(2)));
        assert!(p.scroll_by(100));
        assert_eq!(p.rows().last().unwrap().0, Row::Entry(39));
        assert!(!p.scroll_by(1), "到底后不再滚动");
        assert!(p.scroll_by(-100));
        assert_eq!(p.scroll, 0);
        // 收起后滚动不超过新的末尾
        p.scroll_by(100);
        p.toggle_group(0);
        assert_eq!((p.scroll, rows(&p)), (0, vec![Row::Header(0)]));
        // 放得下时不滚动
        assert!(!panel(sheet(3, 0, 1)).scroll_by(1));
    }

    #[test]
    fn scrolling_the_selection_out_of_view_selects_the_nearest_visible_row() {
        let mut p = panel(sheet(40, 0, 0));
        p.expand_group(0);
        p.selected = Some(Row::Entry(0));
        p.scroll = 0;
        // 光标在标题或搜索框上滚动：选中的第 1 个滚出顶部，改选最上面的可见行
        assert!(p.scroll_by(3));
        assert_eq!(p.selected, Some(rows(&p)[0]));
        // 还在可见范围内就不动
        p.selected = Some(rows(&p)[2]);
        assert!(p.scroll_by(1));
        assert_eq!(p.selected, Some(rows(&p)[1]));
        // 往上滚把选中行滚出底部：改选最下面的可见行
        p.selected = Some(*rows(&p).last().unwrap());
        assert!(p.scroll_by(-3));
        assert_eq!(p.selected, Some(*rows(&p).last().unwrap()));
    }

    #[test]
    fn panel_stays_inside_the_work_area_of_the_cursor_screen() {
        // 第二块屏在右侧，2 倍缩放；光标贴近它的右下角
        let area = Area { work: (1920, 0, 2560, 1400), unit: 2., scale: 2. };
        let mut p = Panel::new("Chrome".into(), sheet(3, 0, 30), (1920 + 2550, 1390), area);
        let card = |p: &Panel| {
            let m = (MARGIN * p.area.unit) as i32;
            let (w, h) = p.size();
            (p.origin.0 + m, p.origin.1 + m, p.origin.0 + (w * p.area.unit) as i32 - m, p.origin.1 + (h * p.area.unit) as i32 - m)
        };
        let inside = |(l, t, r, b): (i32, i32, i32, i32)| l >= 1920 && t >= 0 && r <= 1920 + 2560 && b <= 1400;
        assert!(inside(card(&p)), "{:?}", card(&p));
        // 展开变高后重新定位，仍在屏幕内；逻辑高度按缩放折算（1400/2 × 70%）
        p.expand_group(1);
        assert!(inside(card(&p)), "{:?}", card(&p));
        assert!(p.size().1 - MARGIN * 2. <= 700. * 0.7 + 1.);
        // 高分屏命中测试按缩放换算
        let (x, y) = row_point(&p, 1);
        assert_eq!(p.hit(x, y), Some(p.rows()[1].0));
        // 光标在左上角：卡片左上角就在光标处
        let p = Panel::new("Chrome".into(), sheet(1, 0, 0), (1930, 10), area);
        assert_eq!((card(&p).0, card(&p).1), (1930, 10));
    }

    fn named(names: &[&str]) -> Vec<Entry> {
        names.iter().map(|n| Entry { name: n.to_string(), pattern: Vec::new(), action: Action::Shell { script: n.to_string() } }).collect()
    }

    #[test]
    fn typing_filters_all_groups_into_one_flat_list() {
        let sheet = Sheet {
            groups: vec![
                Group { kind: GroupKind::Own, entries: named(&["刷新", "重新打开关闭的标签"]) },
                Group { kind: GroupKind::Global, entries: named(&["关闭标签页", "Close window", "最小化"]) },
            ],
        };
        let mut p = panel(sheet);
        let height = p.size().1;
        for c in "gb".chars() {
            p.push_char(c);
        }
        // 前缀命中（关闭标签页）排在子串命中（重新打开关闭的标签）前面；不分组、没有组标题
        assert_eq!(rows(&p), [Row::Entry(2), Row::Entry(1)]);
        assert_eq!(p.selected, Some(Row::Entry(2)));
        assert!(p.size().1 < height, "结果少了，面板变矮");
        p.push_char('x');
        assert_eq!(rows(&p), [Row::Empty]);
        assert_eq!(p.selected, None);
        let (x, y) = row_point(&p, 0);
        assert_eq!(p.hit(x, y), None, "“没有匹配”这一行不可点");
        p.backspace();
        assert_eq!(rows(&p).len(), 2);
        assert!(p.clear_query());
        assert!(!p.clear_query(), "已经清空");
        assert_eq!(rows(&p), [Row::Entry(0), Row::Entry(1), Row::Header(1), Row::Entry(2), Row::Entry(3), Row::Entry(4)]);
        assert_eq!(p.selected, Some(Row::Entry(0)));
    }

    #[test]
    fn searching_ignores_quota_and_collapsed_groups() {
        let mut p = panel(sheet(20, 0, 5));
        p.toggle_group(1);
        for c in "global4".chars() {
            p.push_char(c);
        }
        assert_eq!(rows(&p), [Row::Entry(24)]);
        p.clear_query();
        p.push_char('o');
        p.push_char('w');
        assert_eq!(p.scroll_state().2, 20, "专属里没展示的也能搜到");
    }

    #[test]
    fn arrows_walk_titles_more_rows_and_gestures_and_scroll_them_into_view() {
        let mut p = panel(sheet(2, 0, 20));
        for expected in [Row::Entry(1), Row::Header(1), Row::Entry(2)] {
            p.move_selection(1);
            assert_eq!(p.selected, Some(expected));
        }
        p.move_selection(-1);
        assert_eq!(p.selected, Some(Row::Header(1)));
        p.move_selection(-10);
        assert_eq!(p.selected, Some(Row::Entry(0)), "到顶不循环");
        p.move_selection(100);
        assert_eq!(p.selected, Some(Row::More(1)));
        p.expand_group(1);
        for _ in 0..10 {
            p.move_selection(1);
        }
        assert_eq!(p.selected, Some(Row::Entry(21)));
        assert!(rows(&p).contains(&Row::Entry(21)), "选中行滚进可见范围");
        p.move_selection(-30);
        assert_eq!(p.rows()[0].0, Row::Entry(0));
    }

    #[test]
    fn us_layout_keys_type_letters_digits_and_space() {
        assert_eq!(typed_char(0x41), Some('a'));
        assert_eq!(typed_char(0x5A), Some('z'));
        assert_eq!(typed_char(0x35), Some('5'));
        assert_eq!(typed_char(0x63), Some('3'), "小键盘数字");
        assert_eq!(typed_char(0x20), Some(' '));
        assert_eq!(typed_char(0xBD), Some('-'));
        assert_eq!(typed_char(0x70), None, "F1 不是输入");
        assert_eq!(typed_char(0x11), None, "修饰键不是输入");
    }
}
