//! 导入 Mousetroke 配置文件：先分析出导入计划，预览勾选后合并进现有配置。
//!
//! 只依赖原生 [`Config`]，与 StrokesPlus 导入（[`crate::strokesplus`]）互不影响。
//! 恢复自己的备份走整份替换，不经过这里。

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::matcher::{file_name, modifier_class};
use crate::schema::{Action, AppMatch, Binding, Config, Gesture, PatternKey, Scope, ScopeKind, Step};

/// 导入文件里的一个作用域。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScopePlan {
    /// 在导入文件 `scopes` 里的位置。
    pub index: usize,
    /// 本机已有的同一作用域（合并进去）；`None` = 新建。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<usize>,
    /// 新建分组时，成员要从本机哪些分组移出（一个程序只能在一个分组里）。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moves: Vec<GroupMove>,
    /// 导入文件里这个程序禁用了手势：勾选 id 即在本机也禁用。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disable_id: Option<String>,
    pub bindings: Vec<BindingPlan>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupMove {
    /// 本机分组在 `scopes` 里的位置。
    pub from: usize,
    pub apps: Vec<String>,
}

/// 导入文件里的一条手势。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BindingPlan {
    /// 勾选用的 id（导入文件里绑定的 id，加载时已保证唯一）。
    pub id: String,
    /// 在导入作用域 `bindings` 里的位置。
    pub index: usize,
    /// 需要检查的动作种类（`shell`、`lua`、`launch_app`（含指定浏览器的打开网址）、`open`（含不是网页地址的网址）、`unknown`）；
    /// 非空则导入后停用。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub review: Vec<String>,
    /// 目标作用域里画法相同、启用中的本机手势（在目标作用域 `bindings` 里的位置）。勾选即取代它们。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conflicts: Vec<usize>,
    /// 引用的手势库条目在本机没有相同画法，导入时会新建。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub new_gesture: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub scopes: Vec<ScopePlan>,
    /// 默认勾选：没有冲突、没有停用、所在程序没有禁用手势的手势。禁用程序不默认勾选。
    pub default_selected: Vec<String>,
}

/// 分析导入文件，不修改任何配置。
pub fn analyze(base: &Config, incoming: &Config) -> Plan {
    let mut default_selected = Vec::new();
    let scopes = incoming
        .scopes
        .iter()
        .enumerate()
        .map(|(index, scope)| {
            let target = base.scopes.iter().position(|s| same_scope(s, scope));
            let moves = if target.is_none() && scope.kind == ScopeKind::Group { group_moves(base, &scope.members) } else { Vec::new() };
            let bindings = scope
                .bindings
                .iter()
                .enumerate()
                .filter(|(_, b)| !b.draft)
                .map(|(bi, b)| {
                    let conflicts = target
                        .map(|t| base.scopes[t].bindings.iter().enumerate().filter(|(_, x)| !x.disabled && same_pattern(&x.pattern, &b.pattern)).map(|(i, _)| i).collect())
                        .unwrap_or_default();
                    let plan = BindingPlan {
                        id: b.id.clone(),
                        index: bi,
                        review: review_kinds(&b.action),
                        conflicts,
                        new_gesture: b.gesture.is_some() && !base.gestures.iter().any(|g| g.pattern == b.pattern),
                    };
                    // 所在程序禁用了手势的，原来不会运行，也不默认勾选
                    if plan.conflicts.is_empty() && !b.disabled && !scope.disabled {
                        default_selected.push(plan.id.clone());
                    }
                    plan
                })
                .collect();
            let disable_id = scope.disabled.then(|| format!("disable:{index}"));
            ScopePlan { index, target, moves, disable_id, bindings }
        })
        .collect();
    Plan { scopes, default_selected }
}

/// 按勾选合并进现有配置，返回新配置（由界面保存，可撤销）。
/// `review_suffix` 是当前语言的“（需确认）”；`now` 记为导入手势的添加时间（Unix 秒）。
pub fn apply(base: &Config, incoming: &Config, selected: &[String], include_settings: bool, review_suffix: &str, now: u64) -> Config {
    let plan = analyze(base, incoming);
    let picked = |id: &str| selected.iter().any(|s| s == id);
    let mut cfg = base.clone();
    // 导入文件的手势库 id → 本机 id：相同画法的直接复用
    let mut library: HashMap<String, String> = HashMap::new();
    for sp in &plan.scopes {
        let scope = &incoming.scopes[sp.index];
        let items: Vec<&BindingPlan> = sp.bindings.iter().filter(|b| picked(&b.id)).collect();
        let disable = sp.disable_id.as_deref().is_some_and(picked);
        if items.is_empty() && !disable {
            continue;
        }
        let si = match sp.target {
            Some(t) => t,
            None => add_scope(&mut cfg, scope, &sp.moves),
        };
        // 取代：先删掉目标作用域里画法相同、启用中的本机手势
        let replaced: Vec<&[Step]> = items.iter().filter(|b| !b.conflicts.is_empty()).map(|b| scope.bindings[b.index].pattern.as_slice()).collect();
        cfg.scopes[si].bindings.retain(|x| x.disabled || !replaced.iter().any(|p| same_pattern(&x.pattern, p)));
        for item in items {
            let mut b: Binding = scope.bindings[item.index].clone();
            b.id = String::new();
            b.added_at = Some(now);
            b.gesture = b.gesture.take().and_then(|g| link_gesture(&mut cfg, incoming, &mut library, &g));
            if !item.review.is_empty() {
                b.disabled = true;
                b.name_key = None;
                b.name.push_str(review_suffix);
            }
            cfg.scopes[si].bindings.push(b);
        }
        if disable {
            cfg.scopes[si].disabled = true;
        }
    }
    if include_settings {
        let mut settings = incoming.settings.clone();
        // 同步账号和界面语言是这台电脑自己的
        settings.webdav = cfg.settings.webdav.clone();
        settings.language = cfg.settings.language.clone();
        cfg.settings = settings;
    }
    cfg.assign_binding_ids();
    cfg
}

/// 动作里需要导入的人检查的部分（含菜单里嵌套的）。
fn review_kinds(action: &Action) -> Vec<String> {
    let mut kinds: Vec<String> = Vec::new();
    action.visit(&mut |a| {
        let kind = match a {
            Action::Shell { .. } => "shell",
            Action::Lua { .. } => "lua",
            Action::LaunchApp { .. } => "launch_app",
            // 指定了浏览器的打开网址：浏览器当程序运行、网址当参数，和打开程序一样
            Action::OpenUrl { browser: Some(b), .. } if !b.trim().is_empty() => "launch_app",
            // 网址交给系统“打开”：不是网页地址时（如本机程序路径）和打开文件一样
            Action::OpenUrl { url_template, .. } if !is_web(url_template) => "open",
            Action::Preset { id, .. } if matches!(id.as_str(), "open.app" | "open.file" | "open.folder") => "open",
            Action::Preset { params, .. } if params.get("url").and_then(|u| u.as_str()).is_some_and(|u| !is_web(u)) => "open",
            // 会把截图发给这台电脑上设置的大模型，用掉自己的额度
            Action::Preset { id, params } if id == "capture.llm" || id == "capture.ocr" && params.get("engine").and_then(|e| e.as_str()) == Some("ocr_llm") => "llm",
            Action::Unknown(_) => "unknown",
            _ => return,
        };
        if !kinds.iter().any(|k| k == kind) {
            kinds.push(kind.into());
        }
    });
    kinds
}

/// 网页地址：交给系统打开时只会打开浏览器。
fn is_web(url: &str) -> bool {
    let url = url.trim().to_ascii_lowercase();
    url.starts_with("http://") || url.starts_with("https://")
}

/// 本机作用域和导入的是不是同一个：程序按同一条匹配规则，分组按成员相同，特殊区域按类型。
fn same_scope(a: &Scope, b: &Scope) -> bool {
    a.kind == b.kind
        && match a.kind {
            ScopeKind::Global => true,
            ScopeKind::Special => a.special == b.special,
            ScopeKind::App => matches!((&a.app, &b.app), (Some(x), Some(y)) if same_rule(x, y)),
            // 双向都要找得到：两条完整路径同名的成员不能都配上对方的同一个文件名
            ScopeKind::Group => {
                let covers = |x: &[AppMatch], y: &[AppMatch]| x.iter().all(|m| y.iter().any(|n| same_rule(m, n)));
                a.members.len() == b.members.len() && covers(&a.members, &b.members) && covers(&b.members, &a.members)
            }
        }
}

/// 同一条程序匹配规则：正则按原文比；两边都写了完整路径按完整路径比（运行时也这样匹配），
/// 否则按文件名比；窗口条件要相同。
fn same_rule(a: &AppMatch, b: &AppMatch) -> bool {
    let path = |m: &AppMatch| m.exe.contains(['\\', '/']);
    a.regex == b.regex
        && a.win_class == b.win_class
        && a.win_title == b.win_title
        && if a.regex {
            a.exe == b.exe
        } else if path(a) && path(b) {
            a.exe.eq_ignore_ascii_case(&b.exe)
        } else {
            file_name(&a.exe).eq_ignore_ascii_case(file_name(&b.exe))
        }
}

/// 冲突检查：左右修饰键按同一个键算，与引擎匹配一致。
fn same_pattern(a: &[Step], b: &[Step]) -> bool {
    let canon = |s: &Step| match s {
        Step::Press { key: PatternKey::Keyboard(vk) } => Step::Press { key: PatternKey::Keyboard(modifier_class(*vk).unwrap_or(*vk)) },
        s => s.clone(),
    };
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| canon(x) == canon(y))
}

fn group_moves(base: &Config, members: &[AppMatch]) -> Vec<GroupMove> {
    base.scopes
        .iter()
        .enumerate()
        .filter(|(_, s)| s.kind == ScopeKind::Group)
        .filter_map(|(from, s)| {
            let apps: Vec<String> = s.members.iter().filter(|m| members.iter().any(|n| same_rule(m, n))).map(|m| m.exe.clone()).collect();
            (!apps.is_empty()).then_some(GroupMove { from, apps })
        })
        .collect()
}

/// 新建作用域：带上导入文件里的图标、全屏策略、匹配规则等，手势稍后逐条加入。
fn add_scope(cfg: &mut Config, scope: &Scope, moves: &[GroupMove]) -> usize {
    for m in moves {
        cfg.scopes[m.from].members.retain(|x| !m.apps.contains(&x.exe));
    }
    let mut id = scope.id.clone();
    let mut n = 2;
    while cfg.scopes.iter().any(|s| s.id == id) {
        id = format!("{}-{n}", scope.id);
        n += 1;
    }
    cfg.scopes.push(Scope { id, disabled: false, order: None, bindings: Vec::new(), ..scope.clone() });
    cfg.scopes.len() - 1
}

/// 导入手势引用的库条目对应到本机：相同画法的复用，否则新建。
fn link_gesture(cfg: &mut Config, incoming: &Config, library: &mut HashMap<String, String>, id: &str) -> Option<String> {
    if let Some(local) = library.get(id) {
        return Some(local.clone());
    }
    let g = incoming.gestures.iter().find(|g| g.id == id)?;
    let local = match cfg.gestures.iter().find(|x| x.pattern == g.pattern) {
        Some(x) => x.id.clone(),
        None => {
            let local = crate::library::next_gesture_id(cfg);
            cfg.gestures.push(Gesture { id: local.clone(), name: g.name.clone(), pattern: g.pattern.clone() });
            local
        }
    };
    library.insert(id.into(), local.clone());
    Some(local)
}

#[cfg(test)]
#[path = "config_import_tests.rs"]
mod tests;
