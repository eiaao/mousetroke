//! StrokesPlus.net 配置导入（#72）：`StrokesPlus.net.json` → 导入计划 → 按用户勾选写入配置。
//!
//! 设计文档：`docs/internal/strokesplus-net/导入设计.md`（不入库）。要点：
//! - 按功能转换，不针对某一份配置；以动作为单位，要么整个转换，要么整个不支持，不做部分替换。
//! - 步骤动作按兼容表逐步转换；JavaScript 脚本只认官方默认配置里的原文（去掉注释和空白后整段相同）。
//! - [`analyze`] 只读不改配置；设置界面展示预览，用户勾选后由 [`apply`] 生成新配置。
//!
//! 原始结构只为需要的字段定义（PascalCase 照抄，仅用于解析），其余字段一律忽略。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::schema::{
    Action, AppMatch, Binding, Config, FullscreenPolicy, Gesture, IfRunning, MouseButton, PatternKey, Scope, ScopeKind, SpecialArea, Step,
    WindowOpKind,
};

// ---------------------------------------------------------------- 原始结构

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct Raw {
    version: String,
    stroke_button: i64,
    secondary_stroke_button: i64,
    allow_gesture_regions: bool,
    gestures: Vec<RawGesture>,
    global_application: Option<RawApp>,
    applications: Vec<RawApp>,
    ignored_applications: Vec<RawApp>,
    hotkeys: Vec<RawAction>,
    saved_macros: Vec<Value>,
    custom_floaters: Vec<Value>,
    mouse_hook_exclusion_zones: Option<Vec<Value>>,
    #[serde(flatten)]
    rest: BTreeMap<String, Value>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct RawGesture {
    name: String,
    point_patterns: Option<Vec<RawPattern>>,
    multi_point_patterns: Option<Value>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct RawPattern {
    points: Vec<RawPoint>,
}

#[derive(Deserialize, Default)]
struct RawPoint {
    #[serde(alias = "x", rename = "X", default)]
    x: f64,
    #[serde(alias = "y", rename = "Y", default)]
    y: f64,
}

#[derive(Deserialize, Default, Clone)]
#[serde(rename_all = "PascalCase", default)]
struct RawMatch {
    value: String,
    is_regex: bool,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct RawApp {
    description: String,
    active: bool,
    file_name: Option<RawMatch>,
    file_path: Option<RawMatch>,
    owner_class_name: Option<RawMatch>,
    root_class_name: Option<RawMatch>,
    parent_class_name: Option<RawMatch>,
    control_class_name: Option<RawMatch>,
    owner_window_text: Option<RawMatch>,
    root_window_text: Option<RawMatch>,
    parent_window_text: Option<RawMatch>,
    control_window_text: Option<RawMatch>,
    no_global_actions: bool,
    ignore_full_screen: bool,
    actions: Vec<RawAction>,
    text_expansions: Vec<Value>,
    use_before_action: i64,
    use_after_action: i64,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct RawAction {
    description: Option<String>,
    category: Option<String>,
    active: bool,
    match_count: i64,
    gesture_name: Option<String>,
    control: bool,
    alt: bool,
    shift: bool,
    left: bool,
    middle: bool,
    right: bool,
    #[serde(rename = "X1")]
    x1: bool,
    #[serde(rename = "X2")]
    x2: bool,
    wheel_up: bool,
    wheel_down: bool,
    use_secondary_stroke_button: bool,
    region_col_rows: Option<Vec<Value>>,
    synaptic_fingers: i64,
    #[serde(rename = "Type")]
    kind: i64,
    steps: Option<Vec<RawStep>>,
    script: Option<String>,
    /// 独立热键的按键。
    key: i64,
    win: bool,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct RawStep {
    sequence: i64,
    active: bool,
    assembly: Option<String>,
    method: String,
    method_parameters: Option<Vec<RawParam>>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct RawParam {
    name: String,
    value: Value,
    from_stack: bool,
    leave_on_stack: bool,
    object_method_params: Option<Vec<Value>>,
    built_in: bool,
}

// ---------------------------------------------------------------- 导入计划

/// 说明文字：`key` 是 `sp.*` 词条键，`arg` 填入词条里的 `{arg}`。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arg: Option<String>,
}

fn note(key: &str, arg: Option<String>) -> Note {
    Note { key: key.into(), arg }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// 能完整转换。
    Ready,
    /// 能转换，但要用户检查；导入后停用，名称加“（需确认）”。
    Review,
    /// 不能导入，只列出原因。
    Unsupported,
}

/// 转换后的作用域。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Target {
    Global,
    App { exe: String },
    Group { members: Vec<String> },
    Desktop,
}

/// 候选手势库条目：一个 SP 手势形状加上全局手势键。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LibraryItem {
    pub id: String,
    pub name: String,
    pub pattern: Vec<Step>,
    /// 有绑定引用它。
    pub used: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BindingItem {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// SP 里的使用次数，只做显示和“隐藏未使用过的”过滤。
    pub match_count: u64,
    /// SP 里是否启用。
    pub sp_active: bool,
    pub status: Status,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<Note>,
    /// 转换结果；不支持时为空。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binding: Option<Binding>,
    /// 画法与这个手势库条目相同。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<String>,
    /// 原始内容（步骤或脚本），供预览展开查看。
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScopeItem {
    pub id: String,
    /// SP 里的规则名称。
    pub name: String,
    /// 转换不了时为空，其下的绑定都是不支持。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<Target>,
    /// 原规则的文字描述（如 `FileName = a.exe|b.exe（正则）`）。
    pub rule: String,
    pub inherit_global: bool,
    pub fullscreen_pause: bool,
    pub disabled: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<Note>,
    pub bindings: Vec<BindingItem>,
}

/// 忽略的程序 → 禁用手势的程序。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DisabledApp {
    pub id: String,
    pub name: String,
    pub rule: String,
    pub status: Status,
    /// 转换后的文件名；不支持时为空。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exes: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<Note>,
    pub sp_active: bool,
}

/// 整体不能导入的功能（热键、文本扩展、事件动作等）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Unsupported {
    pub name: String,
    pub note: Note,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub version: String,
    pub library: Vec<LibraryItem>,
    pub scopes: Vec<ScopeItem>,
    pub disabled_apps: Vec<DisabledApp>,
    pub unsupported: Vec<Unsupported>,
    /// 预览里默认勾选的条目 id（见 [`Plan::default_selection`]）。
    #[serde(default)]
    pub default_selected: Vec<String>,
}

impl Plan {
    /// 默认勾选：SP 里启用、能完整转换、用过的条目（未用过的默认被“隐藏未使用过的”过滤掉）。
    pub fn default_selection(&self) -> Vec<String> {
        // 所在程序规则在 SP 里停用的不默认勾选（仍可手动勾）
        let suggested = || self.scopes.iter().filter(|s| !s.disabled).flat_map(|s| &s.bindings).filter(|b| b.sp_active && b.status == Status::Ready && b.match_count > 0);
        let bindings = suggested().map(|b| b.id.clone());
        let apps = self.disabled_apps.iter().filter(|a| a.sp_active && a.status == Status::Ready).map(|a| a.id.clone());
        let used: Vec<&str> = suggested().filter_map(|b| b.library.as_deref()).collect();
        let library = self.library.iter().filter(|g| used.contains(&g.id.as_str())).map(|g| g.id.clone());
        bindings.chain(apps).chain(library).collect()
    }
}

// ---------------------------------------------------------------- 分析

/// 解析 SP 配置，生成导入计划；不修改任何配置。
pub fn analyze(json: &str) -> Result<Plan, String> {
    let json = json.trim_start_matches('\u{feff}');
    let value: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let looks_like_sp = value.get("GlobalApplication").is_some() && value.get("Gestures").is_some();
    if !looks_like_sp {
        return Err("not a StrokesPlus.net configuration".into());
    }
    let raw: Raw = serde_json::from_value(value).map_err(|e| e.to_string())?;
    let mut ctx = Ctx::new(&raw);
    let mut scopes = Vec::new();
    if let Some(global) = &raw.global_application {
        scopes.push(ctx.scope(global, true));
    }
    for app in &raw.applications {
        scopes.push(ctx.scope(app, false));
    }
    let disabled_apps = raw.ignored_applications.iter().enumerate().map(|(i, app)| disabled_app(i, app)).collect();
    let library = ctx.library();
    let mut plan = Plan { version: raw.version.clone(), library, scopes, disabled_apps, unsupported: unsupported_features(&raw), default_selected: Vec::new() };
    plan.default_selected = plan.default_selection();
    Ok(plan)
}

struct Ctx<'a> {
    raw: &'a Raw,
    primary: Option<MouseButton>,
    secondary: Option<MouseButton>,
    /// SP 手势名 → (库条目 id, 笔画)；笔画转换失败时为 None。
    strokes: BTreeMap<String, (String, Option<Step>)>,
    used: Vec<String>,
    next_scope: usize,
    next_binding: usize,
}

impl<'a> Ctx<'a> {
    fn new(raw: &'a Raw) -> Self {
        let strokes = raw
            .gestures
            .iter()
            .enumerate()
            .filter(|(_, g)| !g.name.is_empty())
            .map(|(i, g)| (g.name.clone(), (format!("sp-g{}", i + 1), stroke_of(g))))
            .collect();
        Self { raw, primary: button(raw.stroke_button), secondary: button(raw.secondary_stroke_button), strokes, used: Vec::new(), next_scope: 0, next_binding: 0 }
    }

    fn library(&self) -> Vec<LibraryItem> {
        let Some(btn) = self.primary else { return Vec::new() };
        self.raw
            .gestures
            .iter()
            .filter_map(|g| {
                let (id, stroke) = self.strokes.get(&g.name)?;
                Some(LibraryItem { id: id.clone(), name: g.name.clone(), pattern: vec![press(PatternKey::Mouse(btn)), stroke.clone()?], used: self.used.contains(id) })
            })
            .collect()
    }

    fn scope(&mut self, app: &RawApp, global: bool) -> ScopeItem {
        self.next_scope += 1;
        let (target, rule, mut notes) = if global { (Some(Target::Global), String::new(), Vec::new()) } else { app_target(app) };
        if app.use_before_action != 0 || app.use_after_action != 0 {
            notes.push(note("sp.reason.before_after", None));
        }
        if !app.text_expansions.is_empty() {
            notes.push(note("sp.reason.text_expansion", Some(app.text_expansions.len().to_string())));
        }
        let desktop = target == Some(Target::Desktop);
        let bindings = app.actions.iter().map(|a| self.binding(a, target.is_some(), desktop)).collect();
        ScopeItem {
            id: format!("sp-s{}", self.next_scope),
            name: if global { "Global".into() } else { app.description.clone() },
            target,
            rule,
            inherit_global: !app.no_global_actions,
            fullscreen_pause: app.ignore_full_screen,
            disabled: !global && !app.active,
            notes,
            bindings,
        }
    }

    fn binding(&mut self, a: &RawAction, scope_ok: bool, desktop: bool) -> BindingItem {
        self.next_binding += 1;
        let name = a.description.clone().unwrap_or_default();
        let source = if a.kind == 1 { a.script.clone().unwrap_or_default() } else { steps_source(a) };
        let mut item = BindingItem {
            id: format!("sp-b{}", self.next_binding),
            name: name.clone(),
            category: a.category.clone().filter(|c| !c.is_empty()),
            match_count: a.match_count.max(0) as u64,
            sp_active: a.active,
            status: Status::Unsupported,
            notes: Vec::new(),
            binding: None,
            library: None,
            source,
        };
        if !scope_ok {
            item.notes.push(note("sp.reason.rule", None));
            return item;
        }
        let trigger = match self.pattern(a) {
            Ok(t) => t,
            Err(n) => {
                item.notes.push(n);
                return item;
            }
        };
        let converted = if a.kind == 1 { script_action(a.script.as_deref().unwrap_or_default()) } else { steps_action(a.steps.as_deref().unwrap_or_default()) };
        let (action, review) = match converted {
            Converted::Action(action, review) => (action, review),
            Converted::Nothing if desktop => {
                item.notes.push(note("sp.reason.desktop_builtin", None));
                return item;
            }
            Converted::Nothing => (Action::Lua { code: "-- StrokesPlus: do nothing here (overrides the global gesture)\nfunction ms_action() end\n".into() }, Vec::new()),
            Converted::Unsupported(n) => {
                item.notes.push(n);
                return item;
            }
        };
        item.notes.extend(trigger.notes);
        item.notes.extend(review);
        item.status = if item.notes.is_empty() { Status::Ready } else { Status::Review };
        if let Some(lib) = &trigger.library {
            self.used.push(lib.clone());
        }
        item.library = trigger.library;
        item.binding = Some(Binding {
            id: String::new(),
            name,
            name_key: None,
            gesture: None,
            pattern: trigger.pattern,
            action,
            execute_on_match: false,
            hide_label: false,
            secured: false,
            disabled: false,
            draft: false,
            added_at: None,
        });
        item
    }

    /// 动作的触发条件 → 画法。
    fn pattern(&self, a: &RawAction) -> Result<Trigger, Note> {
        if self.raw.allow_gesture_regions && a.region_col_rows.as_ref().is_some_and(|r| !r.is_empty()) {
            return Err(note("sp.reason.region", None));
        }
        if a.synaptic_fingers > 0 {
            return Err(note("sp.reason.touch", None));
        }
        let btn = if a.use_secondary_stroke_button { self.secondary.ok_or_else(|| note("sp.reason.secondary_missing", None))? } else { self.primary.ok_or_else(|| note("sp.reason.no_stroke_button", None))? };
        // Mousetroke 的左键手势只接键盘键（#163），不能按住左键画轨迹
        if btn == MouseButton::Left {
            return Err(note("sp.reason.left_button", None));
        }
        let gesture = a.gesture_name.as_deref().filter(|g| !g.is_empty());
        let wheel = match (a.wheel_up, a.wheel_down) {
            (true, false) => Some(-1),
            (false, true) => Some(1),
            (false, false) => None,
            (true, true) => return Err(note("sp.reason.no_trigger", None)),
        };
        let rockers: Vec<MouseButton> = [(a.left, MouseButton::Left), (a.middle, MouseButton::Middle), (a.right, MouseButton::Right), (a.x1, MouseButton::X1), (a.x2, MouseButton::X2)]
            .into_iter()
            .filter(|(on, b)| *on && *b != btn)
            .map(|(_, b)| b)
            .collect();
        if gesture.is_none() && wheel.is_none() && rockers.is_empty() && !(a.control || a.shift || a.alt) {
            return Err(note("sp.reason.no_trigger", None));
        }
        let mut pattern = vec![press(PatternKey::Mouse(btn))];
        for (on, vk) in [(a.control, 0x11), (a.shift, 0x10), (a.alt, 0x12)] {
            if on {
                pattern.push(press(PatternKey::Keyboard(vk)));
            }
        }
        pattern.extend(rockers.iter().map(|b| press(PatternKey::Mouse(*b))));
        let mut notes = Vec::new();
        let mut library = None;
        if let Some(name) = gesture {
            let Some((id, stroke)) = self.strokes.get(name) else { return Err(note("sp.reason.gesture_missing", Some(name.into()))) };
            let Some(stroke) = stroke else { return Err(note("sp.reason.shape_invalid", Some(name.into()))) };
            pattern.push(stroke.clone());
            if pattern.len() == 2 && wheel.is_none() && !a.use_secondary_stroke_button {
                library = Some(id.clone());
            }
            if wheel.is_some() {
                notes.push(note("sp.reason.wheel_after_stroke", None));
            }
        }
        if let Some(w) = wheel {
            pattern.push(press(PatternKey::Wheel(w)));
        }
        Ok(Trigger { pattern, library, notes })
    }
}

struct Trigger {
    pattern: Vec<Step>,
    library: Option<String>,
    notes: Vec<Note>,
}

fn press(key: PatternKey) -> Step {
    Step::Press { key }
}

/// .NET MouseButtons 枚举值 → 鼠标键。
fn button(code: i64) -> Option<MouseButton> {
    match code {
        0x10_0000 => Some(MouseButton::Left),
        0x20_0000 => Some(MouseButton::Right),
        0x40_0000 => Some(MouseButton::Middle),
        0x80_0000 => Some(MouseButton::X1),
        0x100_0000 => Some(MouseButton::X2),
        _ => None,
    }
}

/// 录制器在画布上用的一格（px），与设置界面一致。
const GRID: f64 = 30.0;

/// SP 手势形状 → 笔画：所有样本都是同一条八方向折线时用折线，否则用曲线模板（全部有效样本）。
fn stroke_of(g: &RawGesture) -> Option<Step> {
    let samples: Vec<Vec<(f64, f64)>> = g.point_patterns.iter().flatten().map(|p| p.points.iter().map(|q| (q.x, q.y)).collect::<Vec<_>>()).filter(|p| p.len() >= 2).collect();
    if samples.is_empty() {
        return None;
    }
    let polylines: Vec<Vec<i32>> = samples
        .iter()
        .filter(|s| crate::shape::classify_stroke(s) == crate::shape::StrokeKind::Polyline)
        .map(|s| crate::recognizer::record_points(s, GRID))
        .collect();
    if polylines.len() == samples.len() && polylines[0].len() >= 4 && polylines.iter().all(|p| *p == polylines[0]) {
        return Some(Step::Trace { points: polylines[0].clone() });
    }
    let templates: Vec<Vec<i32>> = samples.iter().filter_map(|s| crate::shape::normalize(s)).map(|p| crate::shape::encode(&p)).take(crate::library::MAX_SAMPLES).collect();
    (!templates.is_empty()).then_some(Step::Shape { templates })
}

// ---------------------------------------------------------------- 程序规则

/// SP 默认的“Windows Desktop”规则（只认这一种写法）。
fn is_desktop_rule(app: &RawApp) -> bool {
    fn value(m: &Option<RawMatch>) -> &str {
        m.as_ref().map(|m| m.value.as_str()).unwrap_or("")
    }
    value(&app.owner_class_name) == "Progman|WorkerW"
        && value(&app.parent_class_name) == "SHELLDLL_DefView"
        && value(&app.control_class_name) == "SysListView32"
        && value(&app.file_name).eq_ignore_ascii_case("explorer.exe")
        && value(&app.root_class_name).is_empty()
        && [&app.owner_window_text, &app.root_window_text, &app.parent_window_text, &app.control_window_text].iter().all(|m| value(m).is_empty())
}

/// 正则里的一个文件名：`\.`、`\(` 这类转义还原成字面字符；没转义的括号是分组，不是文件名，返回空。
/// 没转义的 `.` 按字面处理（比 SP 的通配更窄，`chrome.exe` 本意就是字面）。
fn regex_literal(arm: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = arm.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.push(chars.next().filter(|n| ".()-_ ".contains(*n))?),
            '(' | ')' => return None,
            c => out.push(c),
        }
    }
    Some(out)
}

/// 文件名规则：普通文件名，或只是用 `|` 列出多个文件名的正则。返回文件名列表。
fn file_names(m: &RawMatch) -> Option<Vec<String>> {
    let names: Vec<String> = if m.is_regex { m.value.split('|').map(regex_literal).collect::<Option<_>>()? } else { vec![m.value.clone()] };
    let plain = |s: &str| {
        let lower = s.to_ascii_lowercase();
        lower.len() > 4 && lower.ends_with(".exe") && s.chars().all(|c| c.is_alphanumeric() || " .()-_".contains(c))
    };
    (!names.is_empty() && names.iter().all(|n| plain(n))).then_some(names)
}

fn rule_text(app: &RawApp) -> String {
    let fields = [
        ("FileName", &app.file_name),
        ("FilePath", &app.file_path),
        ("OwnerClassName", &app.owner_class_name),
        ("RootClassName", &app.root_class_name),
        ("ParentClassName", &app.parent_class_name),
        ("ControlClassName", &app.control_class_name),
        ("OwnerWindowText", &app.owner_window_text),
        ("RootWindowText", &app.root_window_text),
        ("ParentWindowText", &app.parent_window_text),
        ("ControlWindowText", &app.control_window_text),
    ];
    fields
        .iter()
        .filter_map(|(k, m)| m.as_ref().filter(|m| !m.value.is_empty()).map(|m| format!("{k} = {}{}", m.value, if m.is_regex { " (regex)" } else { "" })))
        .collect::<Vec<_>>()
        .join("; ")
}

fn app_target(app: &RawApp) -> (Option<Target>, String, Vec<Note>) {
    let rule = rule_text(app);
    if is_desktop_rule(app) {
        return (Some(Target::Desktop), rule, Vec::new());
    }
    let value = |m: &Option<RawMatch>| m.as_ref().map(|m| m.value.clone()).unwrap_or_default();
    let window_fields = [&app.owner_class_name, &app.root_class_name, &app.parent_class_name, &app.control_class_name, &app.owner_window_text, &app.root_window_text, &app.parent_window_text, &app.control_window_text];
    if window_fields.iter().any(|m| !value(m).is_empty()) {
        return (None, rule, vec![note("sp.reason.window_rule", None)]);
    }
    let Some(names) = app.file_name.as_ref().and_then(file_names) else { return (None, rule, vec![note("sp.reason.file_rule", None)]) };
    let mut notes = Vec::new();
    let path = value(&app.file_path);
    if !path.is_empty() {
        notes.push(note("sp.note.path_dropped", Some(path)));
    }
    let target = if names.len() == 1 { Target::App { exe: names[0].clone() } } else { Target::Group { members: names } };
    (Some(target), rule, notes)
}

fn disabled_app(i: usize, app: &RawApp) -> DisabledApp {
    let (target, rule, notes) = app_target(app);
    let exes = match &target {
        Some(Target::App { exe }) => vec![exe.clone()],
        Some(Target::Group { members }) => members.clone(),
        _ => Vec::new(),
    };
    let status = if exes.is_empty() { Status::Unsupported } else if notes.is_empty() { Status::Ready } else { Status::Review };
    DisabledApp { id: format!("sp-i{}", i + 1), name: app.description.clone(), rule, status, exes, notes, sp_active: app.active }
}

// ---------------------------------------------------------------- 动作

enum Converted {
    /// 转换结果和需要用户检查的原因。
    Action(Action, Vec<Note>),
    /// 什么也不做（SP 用来在某个程序里屏蔽全局手势）。
    Nothing,
    Unsupported(Note),
}

/// 一步转换后的结果。
enum Op {
    /// 按键序列片段（`^w`、`{TAB}`）。
    Keys(String),
    Delay(u32),
    Text(String),
    /// 只能单独成为一个动作的步骤。
    Whole(Action),
}

fn steps_source(a: &RawAction) -> String {
    let mut steps: Vec<&RawStep> = a.steps.iter().flatten().collect();
    steps.sort_by_key(|s| s.sequence);
    steps
        .iter()
        .map(|s| {
            let params = s.method_parameters.iter().flatten().map(|p| format!("{}={}", p.name, p.value)).collect::<Vec<_>>().join(", ");
            format!("{}{}({params})", if s.active { "" } else { "// " }, s.method)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn param<'a>(step: &'a RawStep, name: &str) -> Option<&'a Value> {
    step.method_parameters.iter().flatten().find(|p| p.name.eq_ignore_ascii_case(name)).map(|p| &p.value)
}

fn int(v: Option<&Value>) -> Option<i64> {
    match v? {
        Value::Number(n) => n.as_i64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

fn text(v: Option<&Value>) -> Option<String> {
    v?.as_str().map(str::to_string)
}

/// 窗口类步骤只接受“手势目标窗口”（SP 的内置变量 `_actionVar.Window`）。
fn targets_gesture_window(step: &RawStep) -> bool {
    step.method_parameters.iter().flatten().any(|p| p.name.eq_ignore_ascii_case("window") && p.built_in && p.value.as_str() == Some("_actionVar.Window"))
}

fn preset(id: &str, params: &[(&str, Value)]) -> Action {
    Action::Preset { id: id.into(), params: params.iter().map(|(k, v)| (k.to_string(), v.clone())).collect() }
}

/// Type=0：按 `Sequence` 排序后逐步转换，有一步转不了整个动作就不支持。
fn steps_action(steps: &[RawStep]) -> Converted {
    let mut steps: Vec<&RawStep> = steps.iter().filter(|s| s.active).collect();
    steps.sort_by_key(|s| s.sequence);
    let mut ops = Vec::new();
    let mut held: Vec<char> = Vec::new();
    let mut review = Vec::new();
    for step in steps {
        if step.assembly.as_deref().is_some_and(|a| !a.is_empty()) {
            return Converted::Unsupported(note("sp.reason.plugin", Some(step.method.clone())));
        }
        if step.method_parameters.iter().flatten().any(|p| p.from_stack || p.leave_on_stack || p.object_method_params.as_ref().is_some_and(|o| !o.is_empty())) {
            return Converted::Unsupported(note("sp.reason.stack", Some(step.method.clone())));
        }
        let unsupported = || Converted::Unsupported(note("sp.reason.method", Some(step.method.clone())));
        let mods = |held: &[char]| held.iter().collect::<String>();
        match step.method.as_str() {
            "SendHotKey" => {
                let Some(hk) = param(step, "hotkey") else { return unsupported() };
                let flag = |k: &str| hk.get(k).and_then(Value::as_bool).unwrap_or(false);
                let mut m = mods(&held);
                for (keys, c) in [(["LControl", "RControl"], '^'), (["LAlt", "RAlt"], '%'), (["LShift", "RShift"], '+'), (["LWin", "RWin"], '#')] {
                    if keys.iter().any(|k| flag(k)) && !m.contains(c) {
                        m.push(c);
                    }
                }
                let vk = int(hk.get("Key")).unwrap_or(0);
                let Some(token) = vk_token(vk) else { return Converted::Unsupported(note("sp.reason.key", Some(vk.to_string()))) };
                ops.push(Op::Keys(format!("{m}{token}")));
            }
            "SendVKey" | "SendAppCommand" => {
                let vk = int(param(step, "virtualKey")).unwrap_or(0);
                let Some(token) = vk_token(vk) else { return Converted::Unsupported(note("sp.reason.key", Some(vk.to_string()))) };
                ops.push(Op::Keys(format!("{}{token}", mods(&held))));
            }
            "SendControlDown" | "SendAltDown" | "SendShiftDown" | "SendWinDown" | "SendControlUp" | "SendAltUp" | "SendShiftUp" | "SendWinUp" => {
                let c = match &step.method[4..step.method.len() - if step.method.ends_with("Down") { 4 } else { 2 }] {
                    "Control" => '^',
                    "Alt" => '%',
                    "Shift" => '+',
                    _ => '#',
                };
                toggle(&mut held, c, step.method.ends_with("Down"));
            }
            "SendVKeyDown" | "SendVKeyUp" => {
                let vk = int(param(step, "virtualKey")).unwrap_or(0) as u16;
                let Some(c) = crate::matcher::modifier_class(vk).map(|m| match m {
                    0x11 => '^',
                    0x12 => '%',
                    0x10 => '+',
                    _ => '#',
                }) else {
                    return unsupported();
                };
                toggle(&mut held, c, step.method.ends_with("Down"));
            }
            "SendString" | "SendUnicodeString" | "SendCharacter" => {
                let Some(t) = ["characters", "str", "ch"].iter().find_map(|n| text(param(step, n))) else { return unsupported() };
                if !held.is_empty() {
                    return unsupported();
                }
                ops.push(Op::Text(t));
            }
            "Delay" | "Sleep" => {
                let ms = int(param(step, "milliseconds")).unwrap_or(0).clamp(0, 600_000) as u32;
                ops.push(Op::Delay(ms));
            }
            "SendKeys" => {
                let Some(keys) = text(param(step, "sendKeysString")) else { return unsupported() };
                if !held.is_empty() || crate::keyseq::parse(&keys, false).is_err() {
                    return unsupported();
                }
                review.push(note("sp.reason.send_keys", None));
                ops.push(Op::Keys(keys));
            }
            "MouseClick" => {
                let token = match text(param(step, "button")).as_deref() {
                    Some("Left") => "{MOUSE_LEFT}",
                    Some("Right") => "{MOUSE_RIGHT}",
                    Some("Middle") => "{MOUSE_MIDDLE}",
                    Some("XButton1") => "{MOUSE_X1}",
                    Some("XButton2") => "{MOUSE_X2}",
                    _ => return unsupported(),
                };
                let flag = |n: &str| param(step, n).and_then(Value::as_bool).unwrap_or(true);
                if !(flag("down") && flag("up")) {
                    return unsupported();
                }
                review.push(note("sp.reason.mouse_position", None));
                ops.push(Op::Keys(format!("{}{token}", mods(&held))));
            }
            "MouseWheel" => {
                let Some(delta) = int(param(step, "delta")) else { return unsupported() };
                let horizontal = param(step, "horizontal").and_then(Value::as_bool).unwrap_or(false);
                review.push(note("sp.reason.mouse_position", None));
                ops.push(Op::Keys(format!("{}{{{} {delta}}}", mods(&held), if horizontal { "MOUSE_HWHEEL" } else { "MOUSE_WHEEL" })));
            }
            "ConsumePhysicalInput" => {}
            "MinimizeWindow" | "MaximizeOrRestoreWindow" | "CloseWindow" | "ToggleWindowAlwaysOnTop" | "MaximizeWindow" | "RestoreWindow" | "MoveWindowToNextScreen" | "MoveWindowToPreviousScreen" => {
                if !targets_gesture_window(step) {
                    return unsupported();
                }
                let action = match step.method.as_str() {
                    "MinimizeWindow" => Action::WindowOp { op: WindowOpKind::Minimize, allow_child: false },
                    "MaximizeOrRestoreWindow" => Action::WindowOp { op: WindowOpKind::ToggleMaximize, allow_child: false },
                    "CloseWindow" => Action::WindowOp { op: WindowOpKind::Close, allow_child: false },
                    "ToggleWindowAlwaysOnTop" => Action::WindowOp { op: WindowOpKind::ToggleTopmost, allow_child: false },
                    "MaximizeWindow" => preset("window.maximize", &[]),
                    "RestoreWindow" => preset("window.restore", &[]),
                    "MoveWindowToNextScreen" => preset("window.next_monitor", &[]),
                    _ => preset("window.prev_monitor", &[]),
                };
                ops.push(Op::Whole(action));
            }
            "InvokeObjectMethodByName" => {
                let center = param(step, "sourceObject").and_then(Value::as_str) == Some("_actionVar.Window")
                    && param(step, "methodName").and_then(Value::as_str) == Some("Center")
                    && param(step, "objMethodParameters").is_none_or(Value::is_null);
                if !center {
                    return unsupported();
                }
                ops.push(Op::Whole(preset("window.center", &[])));
            }
            "Run" => {
                let Some(command) = text(param(step, "command")).filter(|c| !c.trim().is_empty()) else { return unsupported() };
                ops.push(Op::Whole(Action::Shell { script: format!("start \"\" {command}") }));
            }
            "RunProgram" | "RunOrActivate" => {
                let Some(exe) = text(param(step, if step.method == "RunProgram" { "fileName" } else { "exeName" })).filter(|e| !e.trim().is_empty()) else { return unsupported() };
                let args = text(param(step, "arguments")).filter(|a| !a.is_empty());
                let elevate = text(param(step, "verb")).is_some_and(|v| v.eq_ignore_ascii_case("runas"));
                let if_running = if step.method == "RunOrActivate" { IfRunning::Activate } else { IfRunning::RunAgain };
                ops.push(Op::Whole(Action::LaunchApp { exe, args, elevate, win_class: None, win_title: None, regex: false, if_running, activate_by_identity: false }));
            }
            "OpenURL" => {
                let Some(url) = text(param(step, "url")).filter(|u| !u.trim().is_empty()) else { return unsupported() };
                ops.push(Op::Whole(Action::OpenUrl { url_template: url, browser: None, search: false }));
            }
            "TogglePlaybackMute" => ops.push(Op::Whole(preset("media.mute", &[]))),
            "SetPlaybackVolume" => {
                let Some(level) = int(param(step, "newVolumeLevel")).filter(|l| (0..=100).contains(l)) else { return unsupported() };
                ops.push(Op::Whole(preset("media.set_volume", &[("level", Value::String(level.to_string()))])));
            }
            "LockWorkStation" => ops.push(Op::Whole(preset("system.lock", &[]))),
            "SetClipboardText" => {
                let Some(t) = text(param(step, "text")) else { return unsupported() };
                ops.push(Op::Whole(Action::Lua { code: format!("function ms_action()\n  ms.set_clipboard_text({})\nend\n", lua_str(&t)) }));
            }
            "OpenSettings" => ops.push(Op::Whole(preset("mousetroke.settings", &[]))),
            "Disable" | "Enable" => {
                review.push(note("sp.reason.pause_toggle", None));
                ops.push(Op::Whole(preset("mousetroke.toggle_pause", &[])));
            }
            _ => return unsupported(),
        }
    }
    if !held.is_empty() {
        return Converted::Unsupported(note("sp.reason.held_key", None));
    }
    combine(ops, review)
}

fn toggle(held: &mut Vec<char>, c: char, down: bool) {
    if down {
        if !held.contains(&c) {
            held.push(c);
        }
    } else {
        held.retain(|h| *h != c);
    }
}

/// 把逐步结果合成一个动作：只有一步时直接用；全是按键和延时合成按键序列；
/// 含文字时写成 Lua；含只能单独成为动作的步骤（窗口、程序等）又不止一步时不支持。
fn combine(ops: Vec<Op>, review: Vec<Note>) -> Converted {
    if ops.is_empty() {
        return Converted::Nothing;
    }
    if ops.len() == 1 {
        let action = match ops.into_iter().next().unwrap() {
            Op::Whole(action) => action,
            Op::Keys(keys) => Action::KeySequence { keys, mode: Default::default(), secured: false },
            Op::Delay(_) => return Converted::Nothing,
            Op::Text(t) => preset("text.type", &[("text", Value::String(t))]),
        };
        return Converted::Action(action, review);
    }
    if ops.iter().any(|o| matches!(o, Op::Whole(_))) {
        return Converted::Unsupported(note("sp.reason.mixed", None));
    }
    if ops.iter().all(|o| matches!(o, Op::Keys(_) | Op::Delay(_))) {
        let keys = ops
            .iter()
            .map(|o| match o {
                Op::Keys(k) => k.clone(),
                Op::Delay(ms) => format!("{{SLEEP {ms}}}"),
                _ => unreachable!(),
            })
            .collect::<String>();
        return Converted::Action(Action::KeySequence { keys, mode: Default::default(), secured: false }, review);
    }
    let mut code = String::from("function ms_action()\n");
    for op in &ops {
        match op {
            Op::Keys(k) => code.push_str(&format!("  ms.keys({})\n", lua_str(k))),
            Op::Delay(ms) => code.push_str(&format!("  ms.sleep({ms})\n")),
            Op::Text(t) => {
                // 文字模式下 ^ % + # ( ) { 仍是语法字符，用 {c} 原样输出；} 无法转义
                if t.contains('}') {
                    return Converted::Unsupported(note("sp.reason.text_chars", None));
                }
                let escaped: String = t.chars().map(|c| if "^%+#(){".contains(c) { format!("{{{c}}}") } else { c.to_string() }).collect();
                code.push_str(&format!("  ms.keys({}, true)\n", lua_str(&escaped)));
            }
            Op::Whole(_) => unreachable!(),
        }
    }
    code.push_str("end\n");
    Converted::Action(Action::Lua { code }, review)
}

fn lua_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// 虚拟键码 → 按键序列里的写法（不含修饰键）。
fn vk_token(vk: i64) -> Option<String> {
    let vk = u16::try_from(vk).ok()?;
    let name = match vk {
        0x30..=0x39 | 0x41..=0x5A => return Some((vk as u8 as char).to_ascii_lowercase().to_string()),
        0x60..=0x69 => return Some(format!("{{N{}}}", vk - 0x60)),
        0x70..=0x87 => return Some(format!("{{F{}}}", vk - 0x6F)),
        0x0D => "ENTER",
        0x1B => "ESC",
        0x09 => "TAB",
        0x08 => "BACKSPACE",
        0x20 => "SPACE",
        0x14 => "CAPSLOCK",
        0x2D => "INSERT",
        0x2E => "DELETE",
        0x24 => "HOME",
        0x23 => "END",
        0x21 => "PGUP",
        0x22 => "PGDN",
        0x26 => "UP",
        0x28 => "DOWN",
        0x25 => "LEFT",
        0x27 => "RIGHT",
        0x2C => "PRTSC",
        0x03 => "BREAK",
        0xB0 => "MEDIA_NEXT",
        0xB1 => "MEDIA_PREV",
        0xB2 => "MEDIA_STOP",
        0xB3 => "MEDIA_PLAY_PAUSE",
        0xAD => "VOLUME_MUTE",
        0xAE => "VOLUME_DOWN",
        0xAF => "VOLUME_UP",
        0xA6 => "BROWSER_BACK",
        0xA7 => "BROWSER_FORWARD",
        0xA8 => "BROWSER_REFRESH",
        0xA9 => "BROWSER_STOP",
        0xAA => "BROWSER_SEARCH",
        0xAB => "BROWSER_FAVORITES",
        0xAC => "BROWSER_HOME",
        _ => {
            const OEM: [(u16, char); 11] = [(0xC0, '`'), (0xBD, '-'), (0xBB, '='), (0xDB, '['), (0xDD, ']'), (0xDC, '\\'), (0xBA, ';'), (0xDE, '\''), (0xBC, ','), (0xBE, '.'), (0xBF, '/')];
            return OEM.iter().find(|(v, _)| *v == vk).map(|(_, c)| format!("{{{c}}}"));
        }
    };
    Some(format!("{{{name}}}"))
}

// ---------------------------------------------------------------- 脚本

/// 去掉注释、合并空白后的脚本文本，用于和官方原文整段比较。
fn normalize_script(script: &str) -> String {
    let mut out = String::new();
    let mut chars = script.chars().peekable();
    let mut quote: Option<char> = None;
    while let Some(c) = chars.next() {
        if let Some(q) = quote {
            out.push(c);
            if c == '\\' {
                out.extend(chars.next());
            } else if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' | '`' => {
                quote = Some(c);
                out.push(c);
            }
            '/' if chars.peek() == Some(&'/') => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut prev = ' ';
                for c in chars.by_ref() {
                    if prev == '*' && c == '/' {
                        break;
                    }
                    prev = c;
                }
                out.push(' ');
            }
            c => out.push(c),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 官方默认配置里能转换的脚本（规范化后的原文 → 转换结果）。
fn official_script(normalized: &str) -> Option<Action> {
    match normalized {
        "clip.Clear();" => Some(Action::Lua { code: "function ms_action()\n  ms.set_clipboard_text(\"\")\nend\n".into() }),
        "var mixer = sp.GetPlaybackMixer(); mixer.SetVolumeAsync(37);" => Some(preset("media.set_volume", &[("level", Value::String("37".into()))])),
        _ => None,
    }
}

/// Type=1：只有官方原文才转换；空脚本表示“什么也不做”。
fn script_action(script: &str) -> Converted {
    let normalized = normalize_script(script);
    if normalized.is_empty() {
        return Converted::Nothing;
    }
    match official_script(&normalized) {
        Some(action) => Converted::Action(action, Vec::new()),
        None => Converted::Unsupported(note("sp.reason.script", None)),
    }
}

// ---------------------------------------------------------------- 不支持的功能

/// 事件动作（SP 设置里的 *Action 字段）。
const EVENT_ACTIONS: [&str; 15] = [
    "OnLoadAction",
    "OnCloseAction",
    "LeftClickAction",
    "MiddleClickAction",
    "RightClickAction",
    "X1ClickAction",
    "X2ClickAction",
    "WindowFocusAction",
    "DeviceChangeAction",
    "WindowCreatedAction",
    "WindowDestroyedAction",
    "LanguageChangedAction",
    "VerticalWheelTickAction",
    "HorizontalWheelTickAction",
    "StrokeReleaseAction",
];

fn unsupported_features(raw: &Raw) -> Vec<Unsupported> {
    let mut out = Vec::new();
    for h in &raw.hotkeys {
        let mut keys = String::new();
        for (on, name) in [(h.control, "Ctrl+"), (h.alt, "Alt+"), (h.shift, "Shift+"), (h.win, "Win+")] {
            if on {
                keys.push_str(name);
            }
        }
        keys.push_str(&vk_token(h.key).unwrap_or_else(|| h.key.to_string()).trim_matches(['{', '}']).to_uppercase());
        let source = if h.kind == 1 { h.script.clone().unwrap_or_default() } else { steps_source(h) };
        out.push(Unsupported { name: format!("{} ({keys})", h.description.clone().unwrap_or_default()), note: note("sp.reason.hotkey", None), source });
    }
    let global_expansions = raw.global_application.as_ref().map_or(0, |g| g.text_expansions.len());
    if global_expansions > 0 {
        out.push(Unsupported { name: "Text Expansions".into(), note: note("sp.reason.text_expansion", Some(global_expansions.to_string())), source: String::new() });
    }
    if !raw.saved_macros.is_empty() {
        out.push(Unsupported { name: "Macros".into(), note: note("sp.reason.macro", Some(raw.saved_macros.len().to_string())), source: String::new() });
    }
    if !raw.custom_floaters.is_empty() {
        out.push(Unsupported { name: "Floaters".into(), note: note("sp.reason.floater", None), source: String::new() });
    }
    if raw.mouse_hook_exclusion_zones.as_ref().is_some_and(|z| !z.is_empty()) {
        out.push(Unsupported { name: "Mouse Hook Exclusion Zones".into(), note: note("sp.reason.exclusion_zone", None), source: String::new() });
    }
    for name in EVENT_ACTIONS.iter().copied().chain(["NoMatchAction"]) {
        let Some(action) = raw.rest.get(name) else { continue };
        if action.get("Active").and_then(Value::as_bool) == Some(true) {
            let source = action.get("Script").and_then(Value::as_str).unwrap_or_default().to_string();
            out.push(Unsupported { name: name.into(), note: note("sp.reason.event", None), source });
        }
    }
    if let Some(global) = &raw.global_application {
        if global.use_before_action != 0 || global.use_after_action != 0 {
            out.push(Unsupported { name: "Before / After Action".into(), note: note("sp.reason.before_after", None), source: String::new() });
        }
    }
    out
}

// ---------------------------------------------------------------- 应用

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// 清空现有手势和手势库，只保留导入的（偏好设置不变）。
    Replace,
    /// 加到现有配置里。
    Merge,
}

/// 需确认的绑定导入后的名称后缀。
pub const REVIEW_SUFFIX_KEY: &str = "sp.review_suffix";

/// 按勾选写入配置。`selected` 是计划里的条目 id（绑定、禁用程序、手势库条目）；
/// `review_suffix` 是当前语言的“（需确认）”。
pub fn apply(base: &Config, plan: &Plan, selected: &[String], mode: Mode, review_suffix: &str) -> Config {
    let mut cfg = base.clone();
    if mode == Mode::Replace {
        cfg.gestures.clear();
        cfg.scopes.retain(|s| s.kind == ScopeKind::Global);
        for s in &mut cfg.scopes {
            s.bindings.clear();
        }
    }
    let picked = |id: &str| selected.iter().any(|s| s == id);
    // 手势库：相同画法的已有条目直接复用
    let mut library_ids: BTreeMap<String, String> = BTreeMap::new();
    for item in plan.library.iter().filter(|g| picked(&g.id)) {
        let id = match cfg.gestures.iter().find(|g| g.pattern == item.pattern) {
            Some(g) => g.id.clone(),
            None => {
                let id = crate::library::next_gesture_id(&cfg);
                cfg.gestures.push(Gesture { id: id.clone(), name: item.name.clone(), pattern: item.pattern.clone() });
                id
            }
        };
        library_ids.insert(item.id.clone(), id);
    }
    for scope in &plan.scopes {
        let Some(target) = &scope.target else { continue };
        let items: Vec<&BindingItem> = scope.bindings.iter().filter(|b| b.status != Status::Unsupported && picked(&b.id) && b.binding.is_some()).collect();
        if items.is_empty() {
            continue;
        }
        let si = find_or_add_scope(&mut cfg, target, scope);
        for item in items {
            let mut b = item.binding.clone().unwrap();
            b.gesture = item.library.as_ref().and_then(|l| library_ids.get(l)).cloned();
            let conflict = cfg.scopes[si].bindings.iter().any(|x| !x.disabled && same_pattern(&x.pattern, &b.pattern));
            if item.status == Status::Review || conflict {
                b.disabled = true;
                b.name.push_str(review_suffix);
            }
            cfg.scopes[si].bindings.push(b);
        }
    }
    for app in plan.disabled_apps.iter().filter(|a| a.status != Status::Unsupported && picked(&a.id)) {
        for exe in &app.exes {
            match cfg.scopes.iter_mut().find(|s| s.kind == ScopeKind::App && s.app.as_ref().is_some_and(|m| same_program(m, exe))) {
                Some(s) => s.disabled = true,
                None => {
                    let id = fresh_scope_id(&cfg);
                    cfg.scopes.push(app_scope(id, exe, true));
                }
            }
        }
    }
    cfg.assign_binding_ids();
    cfg
}

/// 导入时判断已有程序是不是同一个：按文件名比，已有规则写了完整路径也算（#176 审查）。
fn same_program(m: &AppMatch, exe: &str) -> bool {
    !m.regex && crate::matcher::file_name(&m.exe).eq_ignore_ascii_case(crate::matcher::file_name(exe))
}

/// 冲突检查：左右修饰键按同一个键算，与引擎匹配一致。
fn same_pattern(a: &[Step], b: &[Step]) -> bool {
    let canon = |s: &Step| match s {
        Step::Press { key: PatternKey::Keyboard(vk) } => Step::Press { key: PatternKey::Keyboard(crate::matcher::modifier_class(*vk).unwrap_or(*vk)) },
        s => s.clone(),
    };
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| canon(x) == canon(y))
}

fn fresh_scope_id(cfg: &Config) -> String {
    (1..).map(|n| format!("sp-{n}")).find(|id| cfg.scopes.iter().all(|s| &s.id != id)).unwrap()
}

fn app_scope(id: String, exe: &str, disabled: bool) -> Scope {
    Scope {
        id,
        name: exe.trim_end_matches(".exe").trim_end_matches(".EXE").into(),
        name_key: None,
        kind: ScopeKind::App,
        app: Some(AppMatch::new(exe)),
        special: None,
        members: Vec::new(),
        icon: None,
        inherit_global: true,
        fullscreen_policy: FullscreenPolicy::Inherit,
        disabled,
        disabled_buttons: Vec::new(),
        order: None,
        bindings: Vec::new(),
    }
}

fn find_or_add_scope(cfg: &mut Config, target: &Target, item: &ScopeItem) -> usize {
    let found = cfg.scopes.iter().position(|s| match target {
        Target::Global => s.kind == ScopeKind::Global,
        Target::Desktop => s.kind == ScopeKind::Special && s.special == Some(SpecialArea::Desktop),
        Target::App { exe } => s.kind == ScopeKind::App && s.app.as_ref().is_some_and(|m| same_program(m, exe)),
        Target::Group { members } => {
            s.kind == ScopeKind::Group && s.members.len() == members.len() && members.iter().all(|e| s.members.iter().any(|m| same_program(m, e)))
        }
    });
    if let Some(i) = found {
        return i;
    }
    let id = fresh_scope_id(cfg);
    let mut scope = match target {
        Target::Global => Scope { kind: ScopeKind::Global, app: None, name: "All apps".into(), ..app_scope(id, "", false) },
        Target::Desktop => Scope { id: "desktop".into(), name: crate::i18n::t("scope.desktop").into(), name_key: Some("builtin.scope.desktop".into()), kind: ScopeKind::Special, app: None, special: Some(SpecialArea::Desktop), ..app_scope(id, "", false) },
        Target::App { exe } => app_scope(id, exe, false),
        Target::Group { members } => {
            // 一个程序只能在一个分组里：先从别的分组移出
            for s in cfg.scopes.iter_mut().filter(|s| s.kind == ScopeKind::Group) {
                s.members.retain(|m| !members.iter().any(|e| same_program(m, e)));
            }
            Scope { kind: ScopeKind::Group, app: None, name: item.name.clone(), members: members.iter().map(AppMatch::new).collect(), icon: Some("folder".into()), ..app_scope(id, "", false) }
        }
    };
    scope.inherit_global = item.inherit_global || matches!(target, Target::Global);
    if item.fullscreen_pause {
        scope.fullscreen_policy = FullscreenPolicy::Pause;
    }
    scope.disabled = item.disabled;
    cfg.scopes.push(scope);
    cfg.scopes.len() - 1
}

#[cfg(test)]
#[path = "strokesplus_tests.rs"]
mod tests;
