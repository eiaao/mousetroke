//! 「显示手势列表」：列出当前目标可用的手势，按作用域链分成专属、分组、通用几组，
//! 由引擎用面板（见 [`crate::panel`]）显示，点一行即执行该手势的动作。

use crate::caps::{usable_on, Platform};
use crate::i18n::{display_name, t, tf, try_t};
use crate::schema::{Action, Binding, MouseButton, PatternKey, Scope, ScopeKind, Step};

pub const PRESET_ID: &str = "mousetroke.cheatsheet";

/// 动作本身就是「显示手势列表」（嵌在菜单里的由平台选中后再交给引擎）。
pub fn is_cheatsheet(action: &Action) -> bool {
    matches!(action, Action::Preset { id, .. } if id == PRESET_ID)
}

/// 列表里的一个手势。
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// 按当前语言显示的名称，可能为空。
    pub name: String,
    pub pattern: Vec<Step>,
    pub action: Action,
}

impl Entry {
    /// 行上的文字：名称；没起名时用模式文字，含形状时用「画形状」。
    pub fn label(&self) -> String {
        if !self.name.is_empty() {
            return self.name.clone();
        }
        pattern_text(&self.pattern).unwrap_or_else(|| t("ui.pattern.draw_shape").to_string())
    }
}

/// 手势来自哪一层作用域。
#[derive(Debug, Clone, PartialEq)]
pub enum GroupKind {
    /// 当前程序（或桌面）专属。
    Own,
    /// 程序分组，带分组名。
    Group(String),
    /// 所有程序（全局）。
    Global,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub kind: GroupKind,
    pub entries: Vec<Entry>,
}

/// 可列出的手势，按作用域链的顺序分组：专属 > 分组 > 通用；没有手势的组不列。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sheet {
    pub groups: Vec<Group>,
}

impl Sheet {
    pub fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }

    /// 专属手势（没有时为空）。
    pub fn own(&self) -> &[Entry] {
        match self.groups.first() {
            Some(g) if g.kind == GroupKind::Own => &g.entries,
            _ => &[],
        }
    }
}

/// 按作用域链（见 `matcher::resolve_scopes`）列出可用手势：跳过停用、草稿和用禁用的鼠标键起手的（含“边 + 键”），
/// 后面的作用域里与前面同模式的绑定已被覆盖，不再列出；本身含手势列表的绑定也不列出。
/// 程序和桌面的作用域只会在链首，算专属。`platform` 上用不了的绑定不列出，但仍会覆盖后面的同模式绑定，与触发时一致。
pub fn sheet(scopes: &[&Scope], platform: Platform) -> Sheet {
    let mut out = Sheet::default();
    let mut covered: Vec<&[Step]> = Vec::new();
    let blocked = |b: &Binding| {
        let first = b.pattern.iter().find_map(|s| if let Step::Press { key: PatternKey::Mouse(k) } = s { Some(*k) } else { None });
        first.is_some_and(|k| crate::matcher::button_disabled(scopes, k))
    };
    for scope in scopes {
        let enabled: Vec<_> = scope.bindings.iter().filter(|b| !b.disabled && !b.draft && !blocked(b)).collect();
        let mut entries = Vec::new();
        for b in &enabled {
            let mut nested = false;
            b.action.visit(&mut |a| nested |= is_cheatsheet(a));
            if nested || !usable_on(b, platform) || covered.contains(&b.pattern.as_slice()) {
                continue;
            }
            entries.push(Entry { name: display_name(&b.name, &b.name_key).to_string(), pattern: b.pattern.clone(), action: b.action.clone() });
        }
        covered.extend(enabled.iter().map(|b| b.pattern.as_slice()));
        if entries.is_empty() {
            continue;
        }
        let kind = match scope.kind {
            ScopeKind::App | ScopeKind::Special => GroupKind::Own,
            ScopeKind::Group => GroupKind::Group(display_name(&scope.name, &scope.name_key).to_string()),
            ScopeKind::Global => GroupKind::Global,
        };
        out.groups.push(Group { kind, entries });
    }
    out
}

/// 搜索命中的位置：从名称开头命中的排在中间命中的前面。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rank {
    Prefix,
    Substring,
}

/// 名称是否匹配搜索词：不区分大小写的子串；汉字还可以用拼音（多音字任一读音），
/// 每个字打全拼或声母首字母（zh/ch/sh 可打两个字母），最后一个字可以只打一半；搜索词里的空格可省略。
pub fn rank(label: &str, query: &str) -> Option<Rank> {
    let label: Vec<char> = label.chars().flat_map(char::to_lowercase).collect();
    let query: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    // failed[li * (q + 1) + qi]：从名称第 li 个字、搜索词第 qi 个字符起已确认匹配不上
    let mut failed = vec![false; (label.len() + 1) * (query.len() + 1)];
    (0..label.len().max(1)).find(|&start| consume(&label, &query, start, 0, &mut failed)).map(|start| if start == 0 { Rank::Prefix } else { Rank::Substring })
}

fn consume(label: &[char], query: &[char], li: usize, qi: usize, failed: &mut [bool]) -> bool {
    if qi == query.len() {
        return true;
    }
    let key = li * (query.len() + 1) + qi;
    if li == label.len() || failed[key] {
        return false;
    }
    let c = label[li];
    let hit = (query[qi] == c && consume(label, query, li + 1, qi + 1, failed))
        || (query[qi] == ' ' && consume(label, query, li, qi + 1, failed))
        || pinyin::ToPinyinMulti::to_pinyin_multi(&c).into_iter().flatten().any(|p| {
            let reading: Vec<char> = p.plain().chars().collect();
            let rest = &query[qi..];
            let initial = if matches!(reading.get(1), Some('h')) && matches!(reading[0], 'z' | 'c' | 's') { 2 } else { 1 };
            (1..=reading.len().min(rest.len())).filter(|&k| rest[..k] == reading[..k]).any(|k| {
                // 打到搜索词末尾时允许半个音节；中间只能是全拼或声母
                qi + k == query.len() || ((k == reading.len() || k <= initial) && consume(label, query, li + 1, qi + k, failed))
            })
        });
    if !hit {
        failed[key] = true;
    }
    hit
}

/// 汉字的不带声调读音（多音字列出全部读音），给设置界面的搜索框按 [`rank`] 同样的规则匹配拼音。
/// 只取基本区、扩展 A 和兼容区：界面文字、程序名用不到更生僻的字。
pub fn pinyin_table() -> Vec<(char, Vec<&'static str>)> {
    ['\u{3400}'..='\u{4DBF}', '\u{4E00}'..='\u{9FFF}', '\u{F900}'..='\u{FAFF}']
        .into_iter()
        .flatten()
        .filter_map(|c| pinyin::ToPinyinMulti::to_pinyin_multi(&c).map(|m| (c, m.into_iter().map(|p| p.plain()).collect())))
        .collect()
}

/// 行首的手势缩略图。
#[derive(Debug, Clone, PartialEq)]
pub enum Glyph {
    /// 折线点，已缩放进 size×size 的方框。
    Path(Vec<(f32, f32)>),
    /// 没有轨迹的按键、滚轮、边角手势：模式文字。
    Text(String),
}

/// 形状画第一个画得出线的模板，轨迹画折线，其余显示模式文字；与设置界面的 `PatternGlyph` 一致。
pub fn glyph(pattern: &[Step], size: f32, pad: f32) -> Glyph {
    for step in pattern {
        match step {
            // 手改或导入的配置里，第一个样本可能是空的：取第一个画得出线的样本
            Step::Shape { templates } => {
                if let Some(t) = templates.iter().find(|t| t.len() >= 4) {
                    return Glyph::Path(trace_path(t, size, pad, true));
                }
            }
            Step::Trace { points } if points.len() >= 4 => return Glyph::Path(trace_path(points, size, pad, false)),
            _ => {}
        }
    }
    Glyph::Text(pattern_text(pattern).unwrap_or_default().trim().to_string())
}

/// 轨迹点（x/y 交替）按长边等比缩放进 size×size 并居中，与设置界面的 `tracePath` 一致。
/// 折返（↑↓、→← 等）会与上一段重叠成一条线：在拐点处错开一点。
fn trace_path(points: &[i32], size: f32, pad: f32, shape: bool) -> Vec<(f32, f32)> {
    let pts: Vec<(f32, f32)> = points.chunks_exact(2).map(|p| (p[0] as f32, p[1] as f32)).collect();
    let (min_x, max_x) = pts.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.0), hi.max(p.0)));
    let (min_y, max_y) = pts.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.1), hi.max(p.1)));
    let inner = size - pad * 2.;
    let k = inner / (max_x - min_x).max(max_y - min_y).max(1.);
    let ox = pad + (inner - (max_x - min_x) * k) / 2.;
    let oy = pad + (inner - (max_y - min_y) * k) / 2.;
    let out: Vec<(f32, f32)> = pts.iter().map(|p| (ox + (p.0 - min_x) * k, oy + (p.1 - min_y) * k)).collect();
    if shape {
        return out;
    }
    let gap = (size * 0.09).max(2.5);
    let mut res = vec![out[0]];
    let (mut sx, mut sy) = (0., 0.);
    for i in 1..out.len() {
        let p = (out[i].0 + sx, out[i].1 + sy);
        if let Some(next) = out.get(i + 1) {
            let (ax, ay) = (out[i].0 - out[i - 1].0, out[i].1 - out[i - 1].1);
            let (bx, by) = (next.0 - out[i].0, next.1 - out[i].1);
            let (la, lb) = (ax.hypot(ay), bx.hypot(by));
            if la > 0. && lb > 0. && (ax * bx + ay * by) / (la * lb) < -0.99 {
                res.push(p);
                sx += -ay / la * gap;
                sy += ax / la * gap;
                res.push((out[i].0 + sx, out[i].1 + sy));
                continue;
            }
        }
        res.push(p);
    }
    res
}

/// 紧凑的模式文字，如「右键 ↓→」「⌃ 侧键 1」，键名规则与设置界面一致：紧跟鼠标键的修饰键写在最前面。
/// 含形状时返回 `None`（只显示名称）。
pub fn pattern_text(pattern: &[Step]) -> Option<String> {
    let leading = match pattern {
        [Step::Press { key: PatternKey::Mouse(_) }, rest @ ..] => rest
            .iter()
            .take_while(|s| matches!(s, Step::Press { key: PatternKey::Keyboard(vk) } if crate::matcher::is_modifier_vk(*vk)))
            .count(),
        _ => 0,
    };
    let order = pattern.iter().skip(1).take(leading).chain(pattern.iter().take(1)).chain(pattern.iter().skip(1 + leading));
    let mut parts = Vec::new();
    for step in order {
        parts.push(match step {
            Step::Press { key: PatternKey::Mouse(b) } => t(match b {
                MouseButton::Left => "button.left",
                MouseButton::Right => "button.right",
                MouseButton::Middle => "button.middle",
                MouseButton::X1 => "button.x1",
                MouseButton::X2 => "button.x2",
            }).to_string(),
            Step::Edge { edge } => try_t(&format!("edge.{edge}"))?.to_string(),
            Step::Press { key: PatternKey::Keyboard(vk) } => key_name(*vk),
            Step::Press { key: PatternKey::Wheel(n) } if *n < 0 => t("key.wheel_up").to_string(),
            Step::Press { key: PatternKey::Wheel(_) } | Step::Wheel { .. } => t("key.wheel_down").to_string(),
            Step::Trace { points } => arrows(points),
            Step::Shape { .. } => return None,
            Step::LongPress => t("key.long_press").to_string(),
        });
    }
    Some(parts.join(" "))
}

/// 键盘键名，与设置界面的 `vkName` 一致；macOS 的修饰键用 ⌃⇧⌥⌘（同 `modName`）。
fn key_name(vk: u16) -> String {
    if cfg!(target_os = "macos") {
        let symbol = match vk {
            0x10 | 0xa0 | 0xa1 => "⇧",
            0x11 | 0xa2 | 0xa3 => "⌃",
            0x12 | 0xa4 | 0xa5 => "⌥",
            0x5b | 0x5c => "⌘",
            0x08 => "⌫",
            0x0d => "↩",
            0x1b => "⎋",
            0x25 => "←",
            0x26 => "↑",
            0x27 => "→",
            0x28 => "↓",
            0x2e => "⌦",
            0x09 => "⇥",
            _ => "",
        };
        if !symbol.is_empty() {
            return symbol.into();
        }
    }
    let named = match vk {
        0x10 => "key.shift",
        0x11 => "key.ctrl",
        0x12 => "key.alt",
        0x5b => "key.win",
        0x20 => "key.space",
        0x5c => "key.win_right",
        0xa0 => "key.shift_left",
        0xa1 => "key.shift_right",
        0xa2 => "key.ctrl_left",
        0xa3 => "key.ctrl_right",
        0xa4 => "key.alt_left",
        0xa5 => "key.alt_right",
        _ => "",
    };
    match vk {
        _ if !named.is_empty() => t(named).to_string(),
        0x30..=0x39 | 0x41..=0x5a => char::from(vk as u8).to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x6f),
        0x60..=0x69 => tf("key.numpad", &[("n", &(vk - 0x60).to_string())]),
        _ => tf("key.vk", &[("vk", &vk.to_string())]),
    }
}

/// 轨迹点（x/y 交替）→ 方向箭头串，与设置界面的 `arrows` 一致。
fn arrows(points: &[i32]) -> String {
    points.chunks_exact(2).collect::<Vec<_>>().windows(2).filter_map(|w| {
        match ((w[1][0] - w[0][0]).signum(), (w[1][1] - w[0][1]).signum()) {
            (0, -1) => Some('↑'),
            (1, -1) => Some('↗'),
            (1, 0) => Some('→'),
            (1, 1) => Some('↘'),
            (0, 1) => Some('↓'),
            (-1, 1) => Some('↙'),
            (-1, 0) => Some('←'),
            (-1, -1) => Some('↖'),
            _ => None,
        }
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::{Binding, MenuItem, WindowOpKind};

    const RIGHT: Step = Step::Press { key: PatternKey::Mouse(MouseButton::Right) };

    fn trace(points: &[i32]) -> Step {
        Step::Trace { points: points.to_vec() }
    }

    fn binding(name: &str, pattern: Vec<Step>, action: Action) -> Binding {
        Binding { id: String::new(), name: name.into(), name_key: None, gesture: None, pattern, action, execute_on_match: false, hide_label: false, secured: false, disabled: false, draft: false, added_at: None }
    }

    fn close(name: &str, pattern: Vec<Step>) -> Binding {
        binding(name, pattern, Action::WindowOp { op: WindowOpKind::Close, allow_child: false })
    }

    fn scope(kind: ScopeKind, bindings: Vec<Binding>) -> Scope {
        Scope { id: "s".into(), name: "s".into(), name_key: None, kind, app: None, special: None, members: Vec::new(), icon: None, inherit_global: true, fullscreen_policy: Default::default(), disabled: false, disabled_buttons: Vec::new(), order: None, bindings }
    }

    fn cheatsheet() -> Action {
        Action::Preset { id: PRESET_ID.into(), params: Default::default() }
    }

    fn labels(entries: &[Entry]) -> Vec<String> {
        entries.iter().map(Entry::label).collect()
    }

    fn names(sheet: &Sheet) -> Vec<(GroupKind, Vec<String>)> {
        sheet.groups.iter().map(|g| (g.kind.clone(), labels(&g.entries))).collect()
    }

    #[test]
    fn groups_follow_the_scope_chain_and_skip_covered_bindings() {
        let down = vec![RIGHT, trace(&[50, 0, 50, 50])];
        let left = vec![RIGHT, trace(&[50, 0, 0, 0])];
        let up = vec![RIGHT, trace(&[0, 50, 0, 0])];
        let mut disabled = close("Disabled", vec![RIGHT, trace(&[0, 0, 50, 0])]);
        disabled.disabled = true;
        let mut draft = close("Draft", vec![RIGHT, trace(&[0, 0, 0, 50, 50, 50])]);
        draft.draft = true;
        let app = scope(ScopeKind::App, vec![close("App down", down.clone()), disabled, draft]);
        let mut group = scope(ScopeKind::Group, vec![close("Group up", up.clone()), close("Group down", down.clone())]);
        group.name = "Browsers".into();
        let global = scope(ScopeKind::Global, vec![
            close("Global down", down),
            close("Global up", up),
            close("Global left", left),
            binding("List", vec![RIGHT, trace(&[0, 0, 0, 50])], cheatsheet()),
            binding("Menu", vec![RIGHT, trace(&[0, 0, 50, 0])], Action::Menu { columns: 1, items: vec![MenuItem { label: "x".into(), action: cheatsheet() }] }),
        ]);
        let sheet = sheet(&[&app, &group, &global], Platform::Windows);
        // 被前面作用域同模式覆盖的、本身含手势列表的（含嵌在菜单里的）不列出
        assert_eq!(names(&sheet), [
            (GroupKind::Own, vec!["App down".to_string()]),
            (GroupKind::Group("Browsers".into()), vec!["Group up".to_string()]),
            (GroupKind::Global, vec!["Global left".to_string()]),
        ]);
        assert!(matches!(sheet.own()[0].action, Action::WindowOp { .. }));
        assert_eq!(sheet.own()[0].pattern, vec![RIGHT, trace(&[50, 0, 50, 50])]);
        // 链首不是程序（没有程序设置）：没有专属组
        let no_app = super::sheet(&[&group, &global], Platform::Windows);
        assert!(no_app.own().is_empty());
        assert_eq!(no_app.groups[0].kind, GroupKind::Group("Browsers".into()));
        // 不继承通用手势：作用域链只有该程序；全被覆盖的组不列
        assert_eq!(names(&super::sheet(&[&app], Platform::Windows)).len(), 1);
        assert!(super::sheet(&[], Platform::Windows).is_empty());
        let empty_app = scope(ScopeKind::App, Vec::new());
        assert_eq!(super::sheet(&[&empty_app, &global], Platform::Windows).groups[0].kind, GroupKind::Global);
        // 禁用的鼠标键：以它起手的（含“边 + 键”）不列出，由别的键开头的照列（#290）
        let middle = Step::Press { key: PatternKey::Mouse(MouseButton::Middle) };
        let cad = Scope { disabled_buttons: vec![MouseButton::Middle], ..scope(ScopeKind::App, vec![close("Own middle", vec![middle.clone()])]) };
        let keys = scope(ScopeKind::Global, vec![close("Edge middle", vec![Step::Edge { edge: 2 }, middle.clone()]), close("Right middle", vec![RIGHT, middle])]);
        assert_eq!(names(&super::sheet(&[&cad, &keys], Platform::Windows)), [(GroupKind::Global, vec!["Right middle".to_string()])]);
        // 桌面（特殊区域）也算专属
        assert_eq!(labels(super::sheet(&[&scope(ScopeKind::Special, vec![close("Desk", vec![RIGHT])]), &global], Platform::Windows).own()), ["Desk"]);
    }

    #[test]
    fn linux_skips_bindings_it_cannot_trigger_or_run() {
        let left = vec![RIGHT, trace(&[50, 0, 0, 0])];
        let lua = || Action::Lua { code: String::new() };
        let app = scope(ScopeKind::App, vec![binding("App Lua", left.clone(), lua())]);
        let global = scope(ScopeKind::Global, vec![
            close("Usable", vec![RIGHT, trace(&[0, 50, 0, 0])]),
            // 触发时命中的是上面的 Lua，这个也轮不到
            close("Covered", left),
            close("Corner", vec![Step::Edge { edge: crate::edge::RIGHT_TOP }]),
            close("Ctrl", vec![Step::Press { key: PatternKey::Keyboard(0x11) }, RIGHT]),
            binding("Columns", vec![RIGHT, trace(&[0, 0, 0, 50])], Action::Menu { columns: 2, items: Vec::new() }),
        ]);
        let listed = |platform| names(&sheet(&[&app, &global], platform));
        assert_eq!(listed(Platform::Linux).iter().flat_map(|g| g.1.clone()).collect::<Vec<_>>(), ["App Lua", "Usable", "Corner"]);
        for platform in [Platform::Windows, Platform::Macos] {
            assert_eq!(listed(platform).iter().map(|g| g.1.len()).sum::<usize>(), 5);
        }
    }

    #[test]
    fn labels_fall_back_to_pattern_text() {
        // 标签取当前语言；其他测试会临时切换全局语言
        let _g = crate::i18n::tests::LANG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let shape = Step::Shape { templates: vec![vec![0, 0, 10, 10]] };
        let global = scope(ScopeKind::Global, vec![
            close("", vec![RIGHT, trace(&[0, 0, 0, 50, 50, 50])]),
            close("Circle", vec![RIGHT, shape.clone()]),
            close("", vec![RIGHT, shape]),
            close("Corner", vec![Step::Edge { edge: crate::edge::RIGHT_TOP }]),
        ]);
        let entries = sheet(&[&global], Platform::Windows).groups.remove(0).entries;
        // 名称不再拼上模式文字：模式由缩略图显示
        assert!(entries[0].label().ends_with(" ↓→"));
        assert_eq!(entries[1].label(), "Circle");
        assert_eq!(entries[2].label(), t("ui.pattern.draw_shape"));
        assert_eq!(entries[3].label(), "Corner");
    }

    #[test]
    fn detects_only_a_top_level_cheatsheet() {
        assert!(is_cheatsheet(&cheatsheet()));
        assert!(!is_cheatsheet(&Action::Menu { columns: 1, items: vec![MenuItem { label: "x".into(), action: cheatsheet() }] }));
        assert!(!is_cheatsheet(&Action::Shell { script: "x".into() }));
    }

    #[test]
    fn modifiers_lead_the_pattern_text() {
        let _g = crate::i18n::tests::LANG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let x1 = Step::Press { key: PatternKey::Mouse(MouseButton::X1) };
        let ctrl = Step::Press { key: PatternKey::Keyboard(0x11) };
        let shift = Step::Press { key: PatternKey::Keyboard(0x10) };
        let (c, s) = if cfg!(target_os = "macos") { ("⌃", "⇧") } else { (t("key.ctrl"), t("key.shift")) };
        let x1_name = t("button.x1");
        assert_eq!(pattern_text(&[x1.clone(), ctrl.clone()]).unwrap(), format!("{c} {x1_name}"));
        assert_eq!(pattern_text(&[x1.clone(), ctrl, shift, trace(&[0, 0, 0, 50])]).unwrap(), format!("{c} {s} {x1_name} ↓"));
        // 不跟在鼠标键后面的修饰键留在原位；空格、小键盘与设置界面同名
        let space = Step::Press { key: PatternKey::Keyboard(0x20) };
        let num = Step::Press { key: PatternKey::Keyboard(0x61) };
        assert_eq!(pattern_text(&[x1, space, num]).unwrap(), format!("{x1_name} {} {}", t("key.space"), crate::i18n::tf("key.numpad", &[("n", "1")])));
        assert_eq!(pattern_text(&[]).as_deref(), Some(""));
    }

    #[test]
    fn glyph_draws_traces_and_shapes_and_falls_back_to_text() {
        let _g = crate::i18n::tests::LANG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // 轨迹按长边等比缩放进 size×size，留 pad 边距并居中
        let Glyph::Path(points) = glyph(&[RIGHT, trace(&[0, 0, 0, 50, 50, 50])], 24., 4.) else { panic!() };
        assert_eq!(points, vec![(4., 4.), (4., 20.), (20., 20.)]);
        // 竖直一笔：短边居中
        let Glyph::Path(points) = glyph(&[RIGHT, trace(&[0, 0, 0, 50])], 24., 4.) else { panic!() };
        assert_eq!(points, vec![(12., 4.), (12., 20.)]);
        // 折返（↑↓）在拐点错开，不重叠成一条线
        let Glyph::Path(points) = glyph(&[RIGHT, trace(&[0, 50, 0, 0, 0, 50])], 24., 4.) else { panic!() };
        assert_eq!(points.len(), 4);
        assert_eq!(points[1], (12., 4.));
        assert!(points[2].0 != points[1].0 && points[3].0 == points[2].0);
        // 形状画第一个模板，不做折返错位
        let shape = Step::Shape { templates: vec![vec![0, 0, 1000, 0, 0, 0], vec![5, 5]] };
        let Glyph::Path(points) = glyph(&[RIGHT, shape], 24., 4.) else { panic!() };
        assert_eq!(points, vec![(4., 12.), (20., 12.), (4., 12.)]);
        // 第一个模板是空的或只有一个点：跳过它画下一个；都画不出线时显示模式文字
        let shape = Step::Shape { templates: vec![vec![], vec![5, 5], vec![0, 0, 1000, 0, 0, 0]] };
        let Glyph::Path(points) = glyph(&[RIGHT, shape], 24., 4.) else { panic!() };
        assert_eq!(points, vec![(4., 12.), (20., 12.), (4., 12.)]);
        assert!(matches!(glyph(&[RIGHT, Step::Shape { templates: vec![vec![]] }], 24., 4.), Glyph::Text(_)));
        // 按键、边角没有轨迹：显示模式文字
        assert_eq!(glyph(&[Step::Edge { edge: crate::edge::RIGHT_TOP }], 24., 4.), Glyph::Text(t("edge.3").into()));
        assert_eq!(glyph(&[RIGHT, Step::Press { key: PatternKey::Wheel(-1) }], 24., 4.), Glyph::Text(format!("{} {}", t("button.right"), t("key.wheel_up"))));
    }

    #[test]
    fn search_matches_names_by_text_and_pinyin() {
        // 全拼、首字母、两者混用，以及打到一半的拼音
        for q in ["gbbqy", "guanbi", "GBB", "gua", "guanbbqy", "guan bi", "关闭"] {
            assert_eq!(rank("关闭标签页", q), Some(Rank::Prefix), "{q}");
        }
        // 子串：从中间某个字开始
        for q in ["biaoqian", "bqy", "标签"] {
            assert_eq!(rank("关闭标签页", q), Some(Rank::Substring), "{q}");
        }
        for q in ["xyz", "gbx", "bg"] {
            assert_eq!(rank("关闭标签页", q), None, "{q}");
        }
        // 多音字：任一读音命中即可（重 = zhong / chong）
        assert_eq!(rank("重新打开", "cxdk"), Some(Rank::Prefix));
        assert_eq!(rank("重新打开", "zhongxin"), Some(Rank::Prefix));
        // 西文不区分大小写
        assert_eq!(rank("Close tab", "CLO"), Some(Rank::Prefix));
        assert_eq!(rank("Close tab", "tab"), Some(Rank::Substring));
        assert_eq!(rank("Close tab", "close tab"), Some(Rank::Prefix));
        assert_eq!(rank("Close tab", ""), Some(Rank::Prefix));
    }

    #[test]
    fn pinyin_table_lists_every_reading() {
        let table: std::collections::HashMap<_, _> = pinyin_table().into_iter().collect();
        assert!(["zhong", "chong"].iter().all(|r| table[&'重'].contains(r)));
        assert_eq!(table[&'关'], ["guan"]);
        assert!(!table.contains_key(&'a'));
        // 读音表要整张发给界面：记下规模，防止范围被无意放大
        assert!((20_000..40_000).contains(&table.len()), "{}", table.len());
    }
}
