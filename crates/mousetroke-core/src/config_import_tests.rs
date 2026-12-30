use super::*;
use crate::schema::{FullscreenPolicy, MenuItem, MouseButton, SpecialArea, WindowOpKind};

const RIGHT: Step = Step::Press { key: PatternKey::Mouse(MouseButton::Right) };

fn wheel(n: i32) -> Vec<Step> {
    vec![RIGHT, Step::Press { key: PatternKey::Wheel(n) }]
}

fn close() -> Action {
    Action::WindowOp { op: WindowOpKind::Close, allow_child: false }
}

fn binding(id: &str, pattern: Vec<Step>, action: Action) -> Binding {
    Binding {
        id: id.into(),
        name: id.into(),
        name_key: None,
        gesture: None,
        pattern,
        action,
        execute_on_match: false,
        hide_label: false,
        secured: false,
        draft: false,
        added_at: None,
        disabled: false,
    }
}

fn scope(id: &str, kind: ScopeKind, bindings: Vec<Binding>) -> Scope {
    Scope { id: id.into(), name: id.into(), name_key: None, kind, app: None, special: None, members: Vec::new(), icon: None, inherit_global: true, fullscreen_policy: FullscreenPolicy::Inherit, disabled: false, disabled_buttons: Vec::new(), order: None, bindings }
}

fn app(id: &str, exe: &str, bindings: Vec<Binding>) -> Scope {
    Scope { app: Some(AppMatch::new(exe)), ..scope(id, ScopeKind::App, bindings) }
}

fn group(id: &str, members: &[&str]) -> Scope {
    Scope { members: members.iter().map(|m| AppMatch::new(*m)).collect(), icon: Some("browser".into()), ..scope(id, ScopeKind::Group, Vec::new()) }
}

fn config(scopes: Vec<Scope>) -> Config {
    Config { scopes, ..Config::default() }
}

fn ids(cfg: &Config, si: usize) -> Vec<&str> {
    cfg.scopes[si].bindings.iter().map(|b| b.name.as_str()).collect()
}

#[test]
fn scopes_match_by_rule_kind_and_members() {
    let mut regex = AppMatch::new("^code.*\\.exe$");
    regex.regex = true;
    let base = config(vec![
        scope("global", ScopeKind::Global, Vec::new()),
        app("chrome", "C:\\Program Files\\Google\\chrome.exe", Vec::new()),
        Scope { app: Some(regex.clone()), ..scope("code", ScopeKind::App, Vec::new()) },
        Scope { special: Some(SpecialArea::Taskbar), ..scope("taskbar", ScopeKind::Special, Vec::new()) },
        group("browsers", &["firefox.exe", "msedge.exe"]),
        group("two-paths", &["C:\\A\\firefox.exe", "D:\\B\\firefox.exe"]),
    ]);
    let mut other_regex = AppMatch::new("^code-insiders\\.exe$");
    other_regex.regex = true;
    let incoming = config(vec![
        scope("all", ScopeKind::Global, Vec::new()),
        app("c", "CHROME.EXE", Vec::new()),
        Scope { app: Some(regex), ..scope("r", ScopeKind::App, Vec::new()) },
        Scope { app: Some(other_regex), ..scope("r2", ScopeKind::App, Vec::new()) },
        Scope { special: Some(SpecialArea::Taskbar), ..scope("t", ScopeKind::Special, Vec::new()) },
        Scope { special: Some(SpecialArea::Desktop), ..scope("d", ScopeKind::Special, Vec::new()) },
        group("g", &["MSEDGE.exe", "firefox.exe"]),
        group("g2", &["firefox.exe"]),
        group("g3", &["firefox.exe", "other.exe"]),
        app("other-chrome", "D:\\Portable\\chrome.exe", Vec::new()),
    ]);
    let targets: Vec<Option<usize>> = analyze(&base, &incoming).scopes.iter().map(|s| s.target).collect();
    // 两边都是完整路径时按完整路径比，和运行时匹配一致
    // 分组成员要双向配得上：本机两条同名完整路径不能都配上导入的 firefox.exe 而漏掉 other.exe
    assert_eq!(targets, [Some(0), Some(1), Some(2), None, Some(3), None, Some(4), None, None, None]);
}

#[test]
fn risky_actions_need_review_even_inside_menus() {
    let menu = Action::Menu { columns: 1, items: vec![MenuItem { label: "x".into(), action: Action::Lua { code: "os.execute('x')".into() } }] };
    let incoming = config(vec![scope("g", ScopeKind::Global, vec![
        binding("plain", wheel(1), close()),
        binding("shell", wheel(2), Action::Shell { script: "del x".into() }),
        binding("menu", wheel(3), menu),
        binding("open", wheel(4), Action::Preset { id: "open.app".into(), params: Default::default() }),
        binding("site", wheel(5), Action::Preset { id: "open.website".into(), params: Default::default() }),
        binding("browser", wheel(6), Action::OpenUrl { url_template: "/c calc.exe".into(), browser: Some("C:\\Windows\\System32\\cmd.exe".into()), search: false }),
        binding("url", wheel(7), Action::OpenUrl { url_template: "https://example.com".into(), browser: Some(" ".into()), search: false }),
        binding("local", wheel(8), Action::OpenUrl { url_template: "C:\\Windows\\System32\\calc.exe".into(), browser: None, search: false }),
        binding("folder", wheel(9), Action::Preset { id: "open.folder".into(), params: Default::default() }),
        binding("site-exe", wheel(10), Action::Preset { id: "open.website".into(), params: serde_json::json!({ "url": "calc.exe" }).as_object().unwrap().clone() }),
        binding("ask", wheel(11), Action::Preset { id: "capture.llm".into(), params: Default::default() }),
        binding("ocr-llm", wheel(12), Action::Preset { id: "capture.ocr".into(), params: serde_json::json!({ "engine": "ocr_llm" }).as_object().unwrap().clone() }),
        binding("ocr", wheel(13), Action::Preset { id: "capture.ocr".into(), params: Default::default() }),
    ])]);
    let plan = analyze(&Config::default(), &incoming);
    let review: Vec<Vec<String>> = plan.scopes[0].bindings.iter().map(|b| b.review.clone()).collect();
    let open = || vec!["open".to_string()];
    let llm = || vec!["llm".to_string()];
    assert_eq!(review, [vec![], vec!["shell".to_string()], vec!["lua".to_string()], open(), vec![], vec!["launch_app".to_string()], vec![], open(), open(), open(), llm(), llm(), vec![]]);
    // 需确认的也默认勾选，导入后停用并加后缀
    assert_eq!(plan.default_selected.len(), 13);
    let out = apply(&config(vec![scope("global", ScopeKind::Global, Vec::new())]), &incoming, &plan.default_selected, false, " (review)", 7);
    let shell = &out.scopes[0].bindings[1];
    assert!(shell.disabled);
    assert_eq!(shell.name, "shell (review)");
    assert!(!out.scopes[0].bindings[0].disabled);
    assert!(out.all_bindings().all(|b| b.added_at == Some(7) && !b.id.is_empty()));
}

#[test]
fn conflicts_are_unchecked_and_replace_when_picked() {
    // 左右 Ctrl 算同一个键
    let ctrl = |vk| vec![RIGHT, Step::Press { key: PatternKey::Keyboard(vk) }];
    let mut off = binding("old-off", wheel(2), close());
    off.disabled = true;
    let base = config(vec![scope("global", ScopeKind::Global, vec![binding("old", ctrl(0xA2), close()), off, binding("keep", wheel(3), close())])]);
    let incoming = config(vec![scope("all", ScopeKind::Global, vec![binding("new", ctrl(0x11), close()), binding("new2", wheel(2), close())])]);
    let plan = analyze(&base, &incoming);
    assert_eq!(plan.scopes[0].bindings[0].conflicts, [0]);
    assert!(plan.scopes[0].bindings[1].conflicts.is_empty(), "停用的本机手势不算冲突");
    assert_eq!(plan.default_selected, ["new2"]);

    let skipped = apply(&base, &incoming, &plan.default_selected, false, "", 0);
    assert_eq!(ids(&skipped, 0), ["old", "old-off", "keep", "new2"]);
    let replaced = apply(&base, &incoming, &["new".into()], false, "", 0);
    assert_eq!(ids(&replaced, 0), ["old-off", "keep", "new"]);
}

#[test]
fn new_scopes_keep_their_settings_and_groups_take_members() {
    let base = config(vec![scope("global", ScopeKind::Global, Vec::new()), group("browsers", &["chrome.exe", "firefox.exe"])]);
    let mut g = group("browsers", &["chrome.exe", "msedge.exe"]);
    g.fullscreen_policy = FullscreenPolicy::Allow;
    g.inherit_global = false;
    g.order = Some(3);
    g.bindings = vec![binding("b", wheel(1), close())];
    let incoming = config(vec![g]);
    let plan = analyze(&base, &incoming);
    assert_eq!(plan.scopes[0].moves, [GroupMove { from: 1, apps: vec!["chrome.exe".into()] }]);

    let out = apply(&base, &incoming, &plan.default_selected, false, "", 0);
    assert_eq!(out.scopes[1].members.len(), 1, "chrome 从本机分组移走");
    let added = &out.scopes[2];
    assert_eq!(added.id, "browsers-2");
    assert_eq!((added.fullscreen_policy, added.inherit_global, added.icon.as_deref(), added.order), (FullscreenPolicy::Allow, false, Some("browser"), None));
    assert_eq!(ids(&out, 2), ["b"]);
}

#[test]
fn unpicked_scopes_are_not_created_and_disabled_apps_are_opt_in() {
    let base = config(vec![scope("global", ScopeKind::Global, Vec::new())]);
    let mut game = app("game", "game.exe", vec![binding("in-game", wheel(2), close())]);
    game.disabled = true;
    let incoming = config(vec![app("x", "x.exe", vec![binding("b", wheel(1), close())]), game]);
    let plan = analyze(&base, &incoming);
    assert_eq!(plan.scopes[1].disable_id.as_deref(), Some("disable:1"));
    // 禁用了手势的程序里的手势原来不会运行，不默认勾选
    assert_eq!(plan.default_selected, ["b"]);
    assert_eq!(apply(&base, &incoming, &[], false, "", 0).scopes.len(), 1);
    let out = apply(&base, &incoming, &["disable:1".into()], false, "", 0);
    assert_eq!(out.scopes.len(), 2);
    assert!(out.scopes[1].disabled && out.scopes[1].bindings.is_empty());
}

#[test]
fn library_gestures_are_reused_or_added() {
    let mut base = config(vec![scope("global", ScopeKind::Global, Vec::new())]);
    base.gestures = vec![Gesture { id: "g1".into(), name: "mine".into(), pattern: wheel(1) }];
    let mut incoming = config(vec![scope("all", ScopeKind::Global, vec![
        Binding { gesture: Some("g1".into()), ..binding("same", wheel(1), close()) },
        Binding { gesture: Some("g2".into()), ..binding("new", wheel(2), close()) },
        Binding { gesture: Some("g2".into()), ..binding("new-again", wheel(2), close()) },
    ])]);
    incoming.gestures = vec![Gesture { id: "g1".into(), name: "a".into(), pattern: wheel(1) }, Gesture { id: "g2".into(), name: "b".into(), pattern: wheel(2) }];
    let plan = analyze(&base, &incoming);
    let flags: Vec<bool> = plan.scopes[0].bindings.iter().map(|b| b.new_gesture).collect();
    assert_eq!(flags, [false, true, true]);
    // 只勾前两条
    let out = apply(&base, &incoming, &["same".into(), "new".into()], false, "", 0);
    assert_eq!(out.gestures.len(), 2);
    let refs: Vec<Option<&str>> = out.scopes[0].bindings.iter().map(|b| b.gesture.as_deref()).collect();
    assert_eq!(refs, [Some("g1"), Some("g2")]);
    assert_eq!(out.gestures[1].name, "b");
}

#[test]
fn settings_are_optional_and_keep_local_sync_and_language() {
    let mut base = config(vec![scope("global", ScopeKind::Global, Vec::new())]);
    base.settings.webdav.username = "me".into();
    base.settings.language = "zh-CN".into();
    let mut incoming = config(Vec::new());
    incoming.settings.long_press_ms = 999;
    incoming.settings.language = "en-US".into();
    assert_eq!(apply(&base, &incoming, &[], false, "", 0).settings, base.settings);
    let out = apply(&base, &incoming, &[], true, "", 0);
    assert_eq!(out.settings.long_press_ms, 999);
    assert_eq!((out.settings.webdav.username.as_str(), out.settings.language.as_str()), ("me", "zh-CN"));
}

#[test]
fn drafts_are_skipped_and_disabled_bindings_are_not_default() {
    let mut draft = binding("draft", wheel(1), close());
    draft.draft = true;
    let mut off = binding("off", wheel(2), close());
    off.disabled = true;
    let incoming = config(vec![scope("all", ScopeKind::Global, vec![draft, off])]);
    let plan = analyze(&Config::default(), &incoming);
    assert_eq!(plan.scopes[0].bindings.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(), ["off"]);
    assert!(plan.default_selected.is_empty());
}
