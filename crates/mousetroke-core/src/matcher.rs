//! 手势匹配：捕获会话 → 步骤序列 → 在作用域内找最优绑定。
//!
//! 纯逻辑（不依赖平台），由引擎在识别中/识别结束时调用。

use crate::recognizer::{acceptable, best_score, match_polyline, Segment, EXACT_EPS};
use crate::schema::{Action, Binding, Config, FullscreenPolicy, MouseButton, PatternKey, Scope, ScopeKind, Step};
use crate::shape;

/// 捕获会话的触发源。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    Button(MouseButton),
    /// 屏幕边/角（位标志编码，见 [`crate::edge`]）。
    Edge(u8),
}

/// 把捕获会话构建为模式步骤序列。
///
/// `trace_at`：轨迹开始时已记录的附加键数（轨迹占位插在这些键之后）；`None` = 无轨迹。
/// Trace 用空 points 占位，匹配时单独评分。
pub fn build_steps(trigger: Trigger, presses: &[PatternKey], trace_at: Option<usize>) -> Vec<Step> {
    let mut steps = Vec::with_capacity(presses.len() + 2);
    steps.push(match trigger {
        Trigger::Button(b) => Step::Press { key: PatternKey::Mouse(b) },
        Trigger::Edge(e) => Step::Edge { edge: e },
    });
    for (i, k) in presses.iter().enumerate() {
        if trace_at == Some(i) {
            steps.push(Step::Trace { points: vec![] });
        }
        steps.push(Step::Press { key: *k });
    }
    if trace_at.is_some_and(|t| t >= presses.len()) {
        steps.push(Step::Trace { points: vec![] });
    }
    steps
}

/// 模式与构建序列逐步比较（长度需相等）。返回模式中的轨迹点（若有）。
/// 模式含多于一个轨迹时视为不支持。
fn compare<'a>(pattern: &'a [Step], built: &[Step]) -> Option<Option<&'a [i32]>> {
    if pattern.len() != built.len() {
        return None;
    }
    let mut trace = None;
    for (p, b) in pattern.iter().zip(built) {
        match (p, b) {
            (Step::Trace { points }, Step::Trace { .. }) => {
                if trace.replace(points.as_slice()).is_some() {
                    return None;
                }
            }
            _ if step_equal(p, b) => {}
            _ => return None,
        }
    }
    Some(trace)
}

/// 在作用域内匹配手势。
///
/// - 无轨迹模式：完全相等即命中；同名重复时取最后一个（旧格式语义）。
/// - 带轨迹模式：其余步骤相等、轨迹位置一致且段数一致的候选中，取识别评分唯一最优者。
pub fn match_binding<'a>(scope: &'a Scope, built: &[Step], segs: &[Segment]) -> Option<&'a Binding> {
    match_binding_with_exact(scope, built, segs).map(|(binding, _)| binding)
}

/// 保留旧匹配的候选和消歧规则，并标记精确命中（含无轨迹模式）。
fn match_binding_with_exact<'a>(scope: &'a Scope, built: &[Step], segs: &[Segment]) -> Option<(&'a Binding, bool)> {
    let has_trace = built.iter().any(|s| matches!(s, Step::Trace { .. }));
    let mut cands: Vec<(&[i32], &[Segment])> = Vec::new();
    let mut feasible: Vec<&Binding> = Vec::new();
    let mut pure_hit: Option<&Binding> = None;

    for b in scope.bindings.iter().filter(|b| !b.disabled) {
        match compare(&b.pattern, built) {
            Some(None) if !has_trace => pure_hit = Some(b),
            Some(Some(points)) if !segs.is_empty() && points.len() / 2 == segs.len() + 1 => {
                cands.push((points, segs));
                feasible.push(b);
            }
            _ => {}
        }
    }
    if pure_hit.is_some() {
        return pure_hit.map(|binding| (binding, true));
    }
    best_score(&cands).map(|(idx, score)| (feasible[idx], score < EXACT_EPS))
}

/// 在单个作用域内依次选择：精确折线、达标 Shape、模糊折线。
/// `None` 不启用形状识别；量化段为空时仍可识别有效原始路径。
pub fn match_binding_path<'a>(scope: &'a Scope, built: &[Step], segs: &[Segment], path: Option<&[(f64, f64)]>) -> Option<&'a Binding> {
    match_chain_path(&[scope], built, segs, path).map(|(binding, _)| binding)
}

/// 非笔画步骤沿用折线的精确比较规则；只允许一个 Shape 对应一个 Trace 占位。
fn shape_templates<'a>(pattern: &'a [Step], built: &[Step]) -> Option<&'a [Vec<i32>]> {
    if pattern.len() != built.len() {
        return None;
    }
    let mut samples = None;
    for (p, b) in pattern.iter().zip(built) {
        match (p, b) {
            (Step::Shape { templates }, Step::Trace { .. }) => {
                if samples.replace(templates.as_slice()).is_some() {
                    return None;
                }
            }
            _ if step_equal(p, b) => {}
            _ => return None,
        }
    }
    samples
}

fn match_shape_binding<'a>(scope: &'a Scope, built: &[Step], normalized: &[(f64, f64)]) -> Option<&'a Binding> {
    let candidates: Vec<_> = scope.bindings.iter().enumerate().filter(|(_, b)| !b.disabled)
        .filter_map(|(id, b)| shape_templates(&b.pattern, built).map(|samples| (id, samples))).collect();
    shape::best_match(normalized, &candidates).map(|(id, _)| &scope.bindings[id])
}

/// 是否存在以 `built` 为前缀（且更长或等长）的绑定——用于判断某个输入是否值得继续捕获。
/// 前缀中的 Trace 占位与模式中同位置的 Trace/Shape 相容（不比较点）。
pub fn is_feasible_prefix(scope: &Scope, built: &[Step]) -> bool {
    scope.bindings.iter().filter(|b| !b.disabled).any(|b| {
        b.pattern.len() >= built.len()
            && b.pattern.iter().zip(built).all(|(p, q)| match (p, q) {
                (Step::Trace { .. } | Step::Shape { .. }, Step::Trace { .. }) => true,
                _ => step_equal(p, q),
            })
    })
}

fn step_equal(pattern: &Step, built: &Step) -> bool {
    match (pattern, built) {
        (Step::Press { key: a }, Step::Press { key: b }) => a == b || same_modifier(*a, *b),
        // 旧格式 Scroll 元素（垂直）视为任意方向的滚轮 press
        (Step::Wheel { horizontal: false }, Step::Press { key: PatternKey::Wheel(_) }) => true,
        (Step::Edge { edge: a }, Step::Edge { edge: b }) => a == b,
        (Step::LongPress, Step::LongPress) => true,
        _ => false,
    }
}

/// 命中目标程序的程序作用域（按配置顺序第一个）。
fn find_app<'a>(cfg: &'a Config, exe: &str) -> Option<&'a Scope> {
    cfg.scopes.iter().find(|s| s.kind == ScopeKind::App && s.app.as_ref().is_some_and(|m| exe_matches(&m.exe, exe)))
}

/// 成员里有目标程序的分组（按配置顺序第一个；界面保证一个程序只在一个分组里）。
fn find_group<'a>(cfg: &'a Config, exe: &str) -> Option<&'a Scope> {
    cfg.scopes.iter().find(|s| s.kind == ScopeKind::Group && s.members.iter().any(|m| exe_matches(&m.exe, exe)))
}

/// 已确认前台全屏时，按前台程序例外、所在分组或全局设置决定是否暂停（程序的设置优先）。
pub fn pause_in_fullscreen(cfg: &Config, foreground_exe: Option<&str>) -> bool {
    let policy = foreground_exe.and_then(|exe| {
        [find_app(cfg, exe), find_group(cfg, exe)]
            .into_iter()
            .flatten()
            .map(|s| s.fullscreen_policy)
            .find(|p| *p != FullscreenPolicy::Inherit)
    }).unwrap_or_default();
    match policy {
        FullscreenPolicy::Inherit => cfg.settings.pause_on_fullscreen,
        FullscreenPolicy::Allow => false,
        FullscreenPolicy::Pause => true,
    }
}

/// 根据目标窗口选择作用域链（按优先级）：桌面 → special；否则 程序 → 分组 → global。
/// - 程序禁用 → 空；程序不沿用 → 只有程序。
/// - 分组禁用：没有程序作用域时为空；有程序作用域时以程序为准，跳过分组的手势。
/// - 分组不沿用 → 链在分组处结束。
pub fn resolve_scopes<'a>(cfg: &'a Config, is_desktop: bool, exe: Option<&str>) -> Vec<&'a Scope> {
    let global = cfg.scopes.iter().find(|s| s.kind == ScopeKind::Global);
    if is_desktop {
        if let Some(desk) = cfg.scopes.iter().find(|s| s.kind == ScopeKind::Special && s.special == Some(crate::schema::SpecialArea::Desktop)) {
            return match desk {
                s if s.disabled => vec![],
                s if !s.inherit_global => vec![s],
                s => std::iter::once(s).chain(global).collect(),
            };
        }
    }
    let app = exe.and_then(|e| find_app(cfg, e));
    let group = exe.and_then(|e| find_group(cfg, e));
    let mut chain = Vec::new();
    if let Some(a) = app {
        if a.disabled {
            return chain;
        }
        chain.push(a);
        if !a.inherit_global {
            return chain;
        }
    }
    match group {
        // 分组禁用：没有程序设置的成员全禁用；有程序设置的以程序为准，只跳过分组
        Some(g) if g.disabled && app.is_none() => return chain,
        Some(g) if g.disabled => {}
        Some(g) => {
            chain.push(g);
            if !g.inherit_global {
                return chain;
            }
        }
        None => {}
    }
    chain.extend(global);
    chain
}

/// 目标程序（或桌面）是否被设为"禁用所有手势"（程序或其所在分组）。
pub fn gestures_off(cfg: &Config, is_desktop: bool, exe: Option<&str>) -> bool {
    resolve_scopes(cfg, is_desktop, exe).is_empty() && cfg.scopes.iter().any(|s| s.disabled)
}

/// 作用域链上有没有禁用这个鼠标键（#290）：程序与分组取并集，禁用的键直接交给程序。
pub fn button_disabled(scopes: &[&Scope], btn: MouseButton) -> bool {
    scopes.iter().any(|s| s.disabled_buttons.contains(&btn))
}

/// 目标程序（或桌面）的作用域链里有没有以 `btn` 开头的启用手势；程序被设为“禁用所有手势”或禁用了这个键时也没有。
pub fn has_button_gesture(cfg: &Config, is_desktop: bool, exe: Option<&str>, btn: MouseButton) -> bool {
    let scopes = resolve_scopes(cfg, is_desktop, exe);
    !button_disabled(&scopes, btn) && scopes.iter().flat_map(|s| &s.bindings)
        .any(|b| !b.disabled && matches!(b.pattern.first(), Some(Step::Press { key: PatternKey::Mouse(k) }) if *k == btn))
}

/// 在作用域链上依次匹配，返回 (命中绑定, 所在作用域)。
pub fn match_chain<'a>(scopes: &[&'a Scope], built: &[Step], segs: &[Segment]) -> Option<(&'a Binding, &'a Scope)> {
    scopes.iter().find_map(|s| match_binding(s, built, segs).map(|b| (b, *s)))
}

/// 按作用域链顺序匹配，首个命中的作用域获胜。
/// 每个作用域内依次选择：精确折线、达标 Shape、模糊折线；原始路径按需归一化一次。
pub fn match_chain_path<'a>(scopes: &[&'a Scope], built: &[Step], segs: &[Segment], path: Option<&[(f64, f64)]>) -> Option<(&'a Binding, &'a Scope)> {
    let mut normalized = None;
    scopes.iter().find_map(|s| {
        let polyline = match_binding_with_exact(s, built, segs);
        if let Some((binding, true)) = polyline {
            return Some((binding, *s));
        }
        normalized.get_or_insert_with(|| path.and_then(shape::normalize)).as_deref()
            .and_then(|points| match_shape_binding(s, built, points))
            .or_else(|| polyline.map(|(binding, _)| binding))
            .map(|binding| (binding, *s))
    })
}

/// 常规匹配全部失败后，用按拐点重新分出的段再匹配一次（#173，见 [`segment_by_corners`]）。
///
/// `candidates` 按优先级排列（如带修饰键、不带修饰键），一起判断：
/// 原分段在任一候选下方向对得上某些绑定（只是比例超限）时，只能在这些绑定里选，不改判成别的手势；
/// 任一候选在同一作用域对上不同绑定时整体放弃，不再降级到后面的候选。
/// 沿用作用域优先级和接受条件（[`acceptable`]）。
///
/// [`segment_by_corners`]: crate::recognizer::segment_by_corners
pub fn match_chain_corners<'a>(scopes: &[&'a Scope], candidates: &[Vec<Step>], segs: &[Segment], corners: &[Segment]) -> Option<&'a Binding> {
    let traces = |scope: &'a Scope, built: &[Step]| -> Vec<(&'a Binding, &'a [i32])> {
        scope.bindings.iter().filter(|b| !b.disabled)
            .filter_map(|b| match compare(&b.pattern, built) {
                Some(Some(points)) => Some((b, points)),
                _ => None,
            })
            .collect()
    };
    let bound: Vec<&Binding> = candidates.iter()
        .flat_map(|built| scopes.iter().flat_map(|s| traces(s, built)))
        .filter(|(_, points)| match_polyline(points, segs).is_some())
        .map(|(b, _)| b)
        .collect();
    if corners.is_empty() {
        return None;
    }
    for built in candidates {
        for scope in scopes {
            let mut hit: Option<&Binding> = None;
            for (binding, points) in traces(scope, built) {
                if !match_polyline(points, corners).is_some_and(|score| acceptable(points, corners, score)) {
                    continue;
                }
                if hit.is_some_and(|h| !std::ptr::eq(h, binding)) {
                    return None;
                }
                hit = Some(binding);
            }
            if let Some(h) = hit {
                let allowed = bound.is_empty() || bound.iter().any(|b| std::ptr::eq(*b, h));
                return allowed.then_some(h);
            }
        }
    }
    None
}

/// 画的是一圈就认作录过的那个圈（扁圈、起笔点和方向都不限）；`found` 是其他办法的匹配结果。
///
/// 圈一行字画出来很扁，按折线会分成 →←（默认的“删除”），所以 `found` 是开口折线时也改认作圈；
/// 是形状手势或方框这类闭合折线时保持原结果。按候选、作用域的优先级找第一个有圈形手势的地方，
/// 那里有不止一个圈形手势时分不清，也保持原结果。录过的方框不算圈。
pub fn prefer_loop<'a>(scopes: &[&'a Scope], candidates: &[Vec<Step>], path: &[(f64, f64)], found: Option<&'a Binding>) -> Option<&'a Binding> {
    let open_trace = |b: &Binding| b.pattern.iter().any(|s| matches!(s, Step::Trace { points } if points.len() < 8 || points[..2] != points[points.len() - 2..]));
    // 随手画的 →← 往返之间也会有些空隙：已有结果时圈要高一些才改判
    let min = if found.is_some() { 40.0 } else { 24.0 };
    if found.is_some_and(|b| !open_trace(b)) || shape::loop_size(path).is_none_or(|size| size < min) {
        return found;
    }
    let is_loop = |samples: &[Vec<i32>]| samples.iter().any(|t| shape::decode(t).is_some_and(|p| shape::loop_size(&p).is_some() && !shape::is_box(&p)));
    candidates.iter().find_map(|built| scopes.iter().find_map(|scope| {
        let mut loops = scope.bindings.iter().filter(|b| !b.disabled && shape_templates(&b.pattern, built).is_some_and(is_loop));
        loops.next().map(|hit| loops.next().is_none().then_some(hit))
    })).flatten().or(found)
}

/// exe 匹配：规则含路径分隔符时比较完整路径，否则只比较文件名（均大小写不敏感）。
pub fn exe_matches(rule: &str, exe: &str) -> bool {
    if rule.contains(['\\', '/']) {
        rule.eq_ignore_ascii_case(exe)
    } else {
        file_name(exe).eq_ignore_ascii_case(rule)
    }
}

/// 路径的文件名部分。
pub fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// 从配置推导按键触发：任意启用绑定首个 press 步骤中的鼠标键。
/// 左键不允许单独画线（会破坏拖选），故排除。
pub fn trigger_buttons(cfg: &Config) -> Vec<MouseButton> {
    let mut buttons = Vec::new();
    for b in cfg.all_bindings().filter(|b| !b.disabled) {
        if let Some(Step::Press { key: PatternKey::Mouse(btn) }) = b.pattern.first() {
            if *btn != MouseButton::Left && !buttons.contains(btn) {
                buttons.push(*btn);
            }
        }
    }
    buttons
}

/// 修饰键不分左右：Shift 0x10、Ctrl 0x11、Alt 0x12、Win 0x5B；其他键返回 None。
pub fn modifier_class(vk: u16) -> Option<u16> {
    match vk {
        0x10 | 0xA0 | 0xA1 => Some(0x10),
        0x11 | 0xA2 | 0xA3 => Some(0x11),
        0x12 | 0xA4 | 0xA5 => Some(0x12),
        0x5B | 0x5C => Some(0x5B),
        _ => None,
    }
}

/// 当前生效的忽略键（#249）：某个启用的手势要先按住它再按鼠标键时，手势优先，这个忽略键不生效。
/// Windows 的手势不认先按住的 Win（见 `Host::held_modifiers`），所以 Win 在那里不会冲突。
/// 设置界面的 `ignoreKeyConflicts` 用同一规则提示。
pub fn active_ignore_keys(cfg: &Config) -> Vec<u16> {
    let used = |key: u16| {
        (key != 0x5B || cfg!(target_os = "macos"))
            && cfg.scopes.iter().filter(|s| !s.disabled).flat_map(|s| &s.bindings).any(|b| {
                !b.disabled
                    && matches!(b.pattern.first(), Some(Step::Press { key: PatternKey::Mouse(btn) }) if *btn != MouseButton::Left)
                    && b.pattern[1..]
                        .iter()
                        .map_while(|s| match s {
                            Step::Press { key: PatternKey::Keyboard(vk) } => modifier_class(*vk),
                            _ => None,
                        })
                        .any(|c| c == key)
            })
    };
    cfg.settings.ignore_keys.iter().copied().filter(|k| !used(*k)).collect()
}

fn same_modifier(a: PatternKey, b: PatternKey) -> bool {
    match (a, b) {
        (PatternKey::Keyboard(a), PatternKey::Keyboard(b)) => modifier_class(a).is_some() && modifier_class(a) == modifier_class(b),
        _ => false,
    }
}

/// 修饰键（Shift/Ctrl/Alt/Win 及左右区分）：按住左键时永不拦截，也不能作为左键手势的步骤。
pub fn is_modifier_vk(vk: u16) -> bool {
    matches!(vk, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5)
}

/// “按住左键 + 键”手势：左键开头，后面至少一步，每步是非修饰键的键盘键（#163）或左键以外的鼠标键（#190）。
/// 左键不拦截，所以只有这种形状能触发；其他以左键开头的模式不生效。
pub fn is_left_keys_pattern(pattern: &[Step]) -> bool {
    if let [Step::Press { key: PatternKey::Mouse(MouseButton::Left) }, Step::Press { key: PatternKey::Wheel(_) }] = pattern {
        // 按住左键滚滚轮（#217）：只能单独一步，不和别的键连用
        return true;
    }
    matches!(pattern.first(), Some(Step::Press { key: PatternKey::Mouse(MouseButton::Left) }))
        && pattern.len() >= 2
        && pattern[1..].iter().all(|s| match s {
            Step::Press { key: PatternKey::Keyboard(vk) } => !is_modifier_vk(*vk),
            // 按住左键时点别的鼠标键（#190）
            Step::Press { key: PatternKey::Mouse(b) } => *b != MouseButton::Left,
            _ => false,
        })
}

/// 配置中是否有启用的“按住左键 + 键盘键”手势；没有时引擎完全不跟踪左键。
pub fn left_key_bindings(cfg: &Config) -> bool {
    cfg.all_bindings().any(|b| !b.disabled && is_left_keys_pattern(&b.pattern))
}

/// 从配置推导启用的边缘/角落值。
pub fn edge_triggers(cfg: &Config) -> Vec<u8> {
    let mut edges = Vec::new();
    for b in cfg.all_bindings().filter(|b| !b.disabled) {
        if let Some(Step::Edge { edge }) = b.pattern.first() {
            if !edges.contains(edge) {
                edges.push(*edge);
            }
        }
    }
    edges
}

/// 动作类别名（日志/UI 用）。
pub fn action_kind(a: &Action) -> &'static str {
    match a {
        Action::KeySequence { .. } => "key_sequence",
        Action::Shell { .. } => "shell",
        Action::Lua { .. } => "lua",
        Action::OpenUrl { .. } => "open_url",
        Action::Menu { .. } => "menu",
        Action::LaunchApp { .. } => "launch_app",
        Action::WindowOp { .. } => "window_op",
        Action::SystemKey { .. } => "system_key",
        Action::Preset { .. } => "preset",
        Action::Unknown(_) => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edge;
    use crate::recognizer::PathTracker;
    use crate::schema::{AppMatch, WindowOpKind};

    fn binding(name: &str, pattern: Vec<Step>) -> Binding {
        Binding {
            id: String::new(),
            name: name.into(),
            name_key: None,
            gesture: None,
            pattern,
            action: Action::WindowOp { op: WindowOpKind::Close, allow_child: false },
            execute_on_match: false,
            hide_label: false,
            secured: false,
            draft: false,
            added_at: None,
            disabled: false,
        }
    }

    fn scope(kind: ScopeKind, bindings: Vec<Binding>) -> Scope {
        Scope { id: "s".into(), name: "s".into(), name_key: None, kind, app: None, special: None, members: Vec::new(), icon: None, inherit_global: true, fullscreen_policy: Default::default(), disabled: false, disabled_buttons: Vec::new(), order: None, bindings }
    }

    const RIGHT: Step = Step::Press { key: PatternKey::Mouse(MouseButton::Right) };

    fn down_trace() -> Vec<Segment> {
        let mut t = PathTracker::new(30.0);
        t.start(0.0, 0.0);
        for i in 1..=10 {
            t.add_point(0.0, i as f64 * 20.0);
        }
        t.segments().to_vec()
    }

    const LEFT_KEY: PatternKey = PatternKey::Mouse(MouseButton::Left);
    const RIGHT_KEY: PatternKey = PatternKey::Mouse(MouseButton::Right);

    #[test]
    fn build_places_trace_between_presses() {
        let b = build_steps(Trigger::Edge(edge::TOP), &[RIGHT_KEY, LEFT_KEY], Some(1));
        assert_eq!(
            b,
            vec![
                Step::Edge { edge: edge::TOP },
                Step::Press { key: RIGHT_KEY },
                Step::Trace { points: vec![] },
                Step::Press { key: LEFT_KEY },
            ]
        );
        assert_eq!(build_steps(Trigger::Edge(edge::TOP), &[RIGHT_KEY], Some(1)).len(), 3);
    }

    #[test]
    fn trace_in_middle_matches() {
        // 旧格式「系统设置」：上边 + 按右键 + 下划 + 点左键
        let s = scope(
            ScopeKind::Global,
            vec![
                binding(
                    "settings",
                    vec![
                        Step::Edge { edge: edge::TOP },
                        Step::Press { key: RIGHT_KEY },
                        Step::Trace { points: vec![0, 0, 0, 50] },
                        Step::Press { key: LEFT_KEY },
                    ],
                ),
                binding("play", vec![Step::Edge { edge: edge::TOP }, Step::Press { key: RIGHT_KEY }]),
            ],
        );
        let segs = down_trace();
        let b = build_steps(Trigger::Edge(edge::TOP), &[RIGHT_KEY, LEFT_KEY], Some(1));
        assert_eq!(match_binding(&s, &b, &segs).unwrap().name, "settings");
        let b = build_steps(Trigger::Edge(edge::TOP), &[RIGHT_KEY], None);
        assert_eq!(match_binding(&s, &b, &[]).unwrap().name, "play");
    }

    #[test]
    fn feasibility() {
        let s = scope(
            ScopeKind::Global,
            vec![
                binding("vol", vec![Step::Edge { edge: edge::TOP }, Step::Press { key: PatternKey::Wheel(-1) }]),
                binding("tm", vec![Step::Edge { edge: edge::RIGHT }, Step::Trace { points: vec![50, 50, 50, 0] }]),
            ],
        );
        let top = |p: &[PatternKey], t| is_feasible_prefix(&s, &build_steps(Trigger::Edge(edge::TOP), p, t));
        assert!(top(&[PatternKey::Wheel(-1)], None));
        assert!(!top(&[LEFT_KEY], None), "上边缘点左键不应被捕获");
        assert!(!top(&[], Some(0)), "上边缘没有纯轨迹绑定");
        assert!(is_feasible_prefix(&s, &build_steps(Trigger::Edge(edge::RIGHT), &[], Some(0))));
    }

    #[test]
    fn trace_match_picks_direction() {
        let s = scope(
            ScopeKind::Global,
            vec![
                binding("right", vec![RIGHT, Step::Trace { points: vec![0, 0, 50, 0] }]),
                binding("down", vec![RIGHT, Step::Trace { points: vec![0, 0, 0, 50] }]),
            ],
        );
        let built = build_steps(Trigger::Button(MouseButton::Right), &[], Some(0));
        assert_eq!(match_binding(&s, &built, &down_trace()).unwrap().name, "down");
    }

    #[test]
    fn disabled_axis_gestures_do_not_fall_back_to_diagonals() {
        let mut cfg = Config::builtin_for(crate::caps::Platform::Windows);
        let built = build_steps(Trigger::Button(MouseButton::Right), &[], Some(0));
        for disabled in [false, true] {
            for b in cfg.scopes.iter_mut().flat_map(|s| &mut s.bindings) {
                if matches!(b.name_key.as_deref(), Some("builtin.gesture.copy" | "builtin.gesture.paste")) {
                    b.disabled = disabled;
                }
            }
            for (x, y, key) in [(0.0, -200.0, "builtin.gesture.copy"), (0.0, 200.0, "builtin.gesture.paste"),
                (-160.0, 160.0, "builtin.gesture.minimize"), (160.0, -160.0, "builtin.gesture.maximize")] {
                let raw: Vec<_> = (0..=40).map(|i| (x * i as f64 / 40.0, y * i as f64 / 40.0)).collect();
                let mut tracker = PathTracker::new(30.0);
                tracker.start(0.0, 0.0);
                for &(px, py) in &raw { tracker.add_point(px, py); }
                let scopes = resolve_scopes(&cfg, false, Some("explorer.exe"));
                let hit = match_chain_path(&scopes, &built, &tracker.strokes(), Some(&raw));
                let expected = if disabled && x == 0.0 { None } else { Some(key) };
                assert_eq!(hit.and_then(|(b, _)| b.name_key.as_deref()), expected, "disabled={disabled}, stroke=({x}, {y})");
            }
        }
    }

    #[test]
    fn pure_edge_and_wheel() {
        let s = scope(
            ScopeKind::Global,
            vec![
                binding("start", vec![Step::Edge { edge: edge::LEFT_BOTTOM }]),
                binding("vol", vec![Step::Edge { edge: edge::LEFT }, Step::Wheel { horizontal: false }]),
            ],
        );
        let b = build_steps(Trigger::Edge(edge::LEFT_BOTTOM), &[], None);
        assert_eq!(match_binding(&s, &b, &[]).unwrap().name, "start");
        let b = build_steps(Trigger::Edge(edge::LEFT), &[PatternKey::Wheel(-1)], None);
        assert_eq!(match_binding(&s, &b, &[]).unwrap().name, "vol");
        let b = build_steps(Trigger::Edge(edge::TOP), &[], None);
        assert!(match_binding(&s, &b, &[]).is_none());
    }

    #[test]
    fn duplicate_pure_takes_last() {
        let s = scope(
            ScopeKind::Global,
            vec![
                binding("a", vec![RIGHT, Step::Press { key: PatternKey::Mouse(MouseButton::Left) }]),
                binding("b", vec![RIGHT, Step::Press { key: PatternKey::Mouse(MouseButton::Left) }]),
            ],
        );
        let b = build_steps(Trigger::Button(MouseButton::Right), &[LEFT_KEY], None);
        assert_eq!(match_binding(&s, &b, &[]).unwrap().name, "b");
    }

    #[test]
    fn group_resolution_follows_app_then_group_then_global() {
        let named = |kind, name: &str| { let mut s = scope(kind, vec![]); s.name = name.into(); s.id = name.into(); s };
        let mut glob = named(ScopeKind::Global, "global");
        glob.fullscreen_policy = FullscreenPolicy::Inherit;
        let mut chrome = named(ScopeKind::App, "chrome");
        chrome.app = Some(AppMatch::new(r"C:\Apps\chrome.exe"));
        let mut browsers = named(ScopeKind::Group, "browsers");
        browsers.members = vec![AppMatch::new("chrome.exe"), AppMatch::new("firefox.exe")];
        let mut other = named(ScopeKind::Group, "other");
        other.members = vec![AppMatch::new("firefox.exe")];
        let base = Config { scopes: vec![glob, chrome, browsers, other], ..Default::default() };
        let chain = |cfg: &Config, exe: &str| resolve_scopes(cfg, false, Some(exe)).iter().map(|s| s.name.clone()).collect::<Vec<_>>();
        let edit = |f: &dyn Fn(&mut Config)| { let mut c = base.clone(); f(&mut c); c };

        // 程序 → 分组 → 所有程序；成员按文件名匹配完整路径；多个分组按配置顺序取第一个
        assert_eq!(chain(&base, r"C:\Apps\chrome.exe"), ["chrome", "browsers", "global"]);
        assert_eq!(chain(&base, r"D:\x\Firefox.EXE"), ["browsers", "global"]);
        assert_eq!(chain(&base, "notepad.exe"), ["global"]);
        // 程序不沿用：分组和所有程序都不用
        assert_eq!(chain(&edit(&|c| c.scopes[1].inherit_global = false), r"C:\Apps\chrome.exe"), ["chrome"]);
        // 程序禁用
        assert!(chain(&edit(&|c| c.scopes[1].disabled = true), r"C:\Apps\chrome.exe").is_empty());
        // 分组不沿用：链在分组处结束
        assert_eq!(chain(&edit(&|c| c.scopes[2].inherit_global = false), r"C:\Apps\chrome.exe"), ["chrome", "browsers"]);
        assert_eq!(chain(&edit(&|c| c.scopes[2].inherit_global = false), "firefox.exe"), ["browsers"]);
        // 分组禁用：没有程序设置的成员全禁用；有程序设置的以程序为准（跳过分组）
        let off = edit(&|c| c.scopes[2].disabled = true);
        assert!(chain(&off, "firefox.exe").is_empty());
        assert!(gestures_off(&off, false, Some("firefox.exe")));
        assert_eq!(chain(&off, r"C:\Apps\chrome.exe"), ["chrome", "global"]);
        assert!(!gestures_off(&off, false, Some(r"C:\Apps\chrome.exe")));
        // 禁用的鼠标键：程序与分组取并集，只看还在链上的作用域（#290）
        let blocked = |cfg: &Config, exe: &str, b| button_disabled(&resolve_scopes(cfg, false, Some(exe)), b);
        let keys = edit(&|c| { c.scopes[1].disabled_buttons = vec![MouseButton::Middle]; c.scopes[2].disabled_buttons = vec![MouseButton::X1]; });
        assert!(blocked(&keys, r"C:\Apps\chrome.exe", MouseButton::Middle) && blocked(&keys, r"C:\Apps\chrome.exe", MouseButton::X1));
        assert!(!blocked(&keys, "firefox.exe", MouseButton::Middle) && blocked(&keys, "firefox.exe", MouseButton::X1));
        assert!(!blocked(&keys, "notepad.exe", MouseButton::X1));
        let mut own = keys.clone();
        own.scopes[1].inherit_global = false;
        assert!(!blocked(&own, r"C:\Apps\chrome.exe", MouseButton::X1), "程序不沿用分组");
        // 空的不写盘，设了的往返保留
        assert!(!base.to_json().contains("disabled_buttons"));
        assert_eq!(Config::from_json(&keys.to_json()).unwrap().scopes[1].disabled_buttons, [MouseButton::Middle]);
        // 桌面不受分组影响
        assert_eq!(resolve_scopes(&base, true, None).iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["global"]);
    }

    #[test]
    fn fullscreen_policy_prefers_app_then_group() {
        let mut app = scope(ScopeKind::App, vec![]);
        app.app = Some(AppMatch::new("chrome.exe"));
        let mut group = scope(ScopeKind::Group, vec![]);
        group.members = vec![AppMatch::new("chrome.exe"), AppMatch::new("firefox.exe")];
        group.fullscreen_policy = FullscreenPolicy::Allow;
        let mut cfg = Config { scopes: vec![app, group], ..Default::default() };
        cfg.settings.pause_on_fullscreen = true;
        assert!(!pause_in_fullscreen(&cfg, Some("firefox.exe")), "分组允许");
        assert!(!pause_in_fullscreen(&cfg, Some("chrome.exe")), "程序跟随 → 用分组的");
        cfg.scopes[0].fullscreen_policy = FullscreenPolicy::Pause;
        assert!(pause_in_fullscreen(&cfg, Some("chrome.exe")), "程序的设置优先");
        assert!(pause_in_fullscreen(&cfg, Some("notepad.exe")), "不在分组 → 全局");
    }

    #[test]
    fn scope_resolution() {
        let mut app = scope(ScopeKind::App, vec![]);
        app.name = "chrome".into();
        app.app = Some(AppMatch::new(r"C:\Apps\Chrome\chrome.exe"));
        let mut bare = scope(ScopeKind::App, vec![]);
        bare.name = "code".into();
        bare.app = Some(AppMatch::new("Code.exe"));
        let mut bar = scope(ScopeKind::Special, vec![]);
        bar.name = "taskbar".into();
        bar.special = Some(crate::schema::SpecialArea::Taskbar);
        let mut desk = scope(ScopeKind::Special, vec![]);
        desk.name = "desk".into();
        desk.special = Some(crate::schema::SpecialArea::Desktop);
        let mut glob = scope(ScopeKind::Global, vec![]);
        glob.name = "global".into();
        let cfg = Config { scopes: vec![app, bare, bar, desk, glob], ..Default::default() };

        let chain = |d, e| resolve_scopes(&cfg, d, e).iter().map(|s| s.name.clone()).collect::<Vec<_>>();
        assert_eq!(chain(false, Some(r"c:\apps\chrome\CHROME.EXE")), ["chrome", "global"]);
        assert_eq!(chain(false, Some(r"D:\x\code.exe")), ["code", "global"]);
        assert_eq!(chain(true, None), ["desk", "global"]);
        assert_eq!(chain(false, Some(r"C:\other.exe")), ["global"]);
        assert_eq!(chain(false, None), ["global"]);
        let mut cfg2 = cfg.clone();
        cfg2.scopes[1].inherit_global = false;
        assert_eq!(resolve_scopes(&cfg2, false, Some("code.exe")).len(), 1);
    }

    #[test]
    fn loaded_drafts_are_disabled_and_excluded_from_triggers_and_matching() {
        let mut draft = binding("draft", vec![RIGHT]);
        draft.draft = true;
        let mut edge_draft = binding("edge draft", vec![Step::Edge { edge: edge::RIGHT_TOP }]);
        edge_draft.draft = true;
        let cfg = Config { scopes: vec![scope(ScopeKind::Global, vec![draft, edge_draft])], ..Default::default() };
        let json = cfg.to_json();
        let loaded = Config::from_json(&json).unwrap();
        assert!(loaded.all_bindings().all(|b| b.draft && b.disabled));
        assert!(trigger_buttons(&loaded).is_empty());
        assert!(edge_triggers(&loaded).is_empty());
        assert!(match_binding(&loaded.scopes[0], &[RIGHT], &[]).is_none());
        assert!(match_binding(&loaded.scopes[0], &[Step::Edge { edge: edge::RIGHT_TOP }], &[]).is_none());
        let path = std::env::temp_dir().join(format!("mousetroke-draft-{}.json", std::process::id()));
        std::fs::write(&path, json).unwrap();
        assert_eq!(Config::load(&path).unwrap(), loaded);
        std::fs::remove_file(path).unwrap();

        let enabled = Config { scopes: vec![scope(ScopeKind::Global, vec![binding("single", vec![RIGHT])])], ..Default::default() };
        let loaded = Config::from_json(&enabled.to_json()).unwrap();
        assert!(!loaded.scopes[0].bindings[0].disabled);
        assert!(!loaded.to_json().contains("\"draft\""));
        assert_eq!(trigger_buttons(&loaded), vec![MouseButton::Right]);
        assert_eq!(match_binding(&loaded.scopes[0], &[RIGHT], &[]).unwrap().name, "single");
    }

    #[test]
    fn triggers_exclude_left() {
        let cfg = Config {
            scopes: vec![scope(
                ScopeKind::Global,
                vec![
                    binding("l", vec![Step::Press { key: PatternKey::Mouse(MouseButton::Left) }]),
                    binding("r", vec![RIGHT]),
                    binding("r2", vec![RIGHT]),
                    binding("e", vec![Step::Edge { edge: edge::RIGHT_TOP }]),
                ],
            )],
            ..Default::default()
        };
        assert_eq!(trigger_buttons(&cfg), vec![MouseButton::Right]);
        assert_eq!(edge_triggers(&cfg), vec![edge::RIGHT_TOP]);
    }

    #[test]
    fn left_keys_patterns() {
        let left = Step::Press { key: PatternKey::Mouse(MouseButton::Left) };
        let kb = |vk| Step::Press { key: PatternKey::Keyboard(vk) };
        assert!(is_left_keys_pattern(&[left.clone(), kb(0x42)]));
        assert!(is_left_keys_pattern(&[left.clone(), kb(0x45), kb(0x57)]));
        assert!(!is_left_keys_pattern(std::slice::from_ref(&left)), "只有左键");
        assert!(!is_left_keys_pattern(&[left.clone(), kb(0x11)]), "修饰键不算");
        assert!(!is_left_keys_pattern(&[left.clone(), Step::Trace { points: vec![0, 0, 0, 50] }]), "左键画轨迹不生效");
        assert!(!is_left_keys_pattern(&[left.clone(), kb(0x42), Step::Press { key: PatternKey::Wheel(1) }]));
        assert!(!is_left_keys_pattern(&[RIGHT, kb(0x42)]));
        assert!(is_left_keys_pattern(&[left.clone(), RIGHT]), "按住左键点右键");
        assert!(is_left_keys_pattern(&[left.clone(), RIGHT, kb(0x42)]));
        assert!(!is_left_keys_pattern(&[left.clone(), left.clone()]), "左键不能接左键");
        let wheel = Step::Press { key: PatternKey::Wheel(-1) };
        assert!(is_left_keys_pattern(&[left.clone(), wheel.clone()]), "按住左键滚滚轮（#217）");
        assert!(!is_left_keys_pattern(&[left.clone(), wheel.clone(), kb(0x42)]), "滚轮只能单独一步");
        assert!(!is_left_keys_pattern(&[left.clone(), wheel.clone(), wheel]));

        let mut off = binding("off", vec![left.clone(), kb(0x42)]);
        off.disabled = true;
        let cfg = |b: Vec<Binding>| Config { scopes: vec![scope(ScopeKind::Global, b)], ..Default::default() };
        assert!(!left_key_bindings(&cfg(vec![off, binding("r", vec![RIGHT])])));
        assert!(left_key_bindings(&cfg(vec![binding("b", vec![left, kb(0x42)])])));
    }
}
