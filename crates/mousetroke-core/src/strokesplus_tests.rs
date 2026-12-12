use super::*;
use serde_json::json;

const RIGHT: i64 = 0x20_0000;

fn step(method: &str, params: Value) -> Value {
    let params: Vec<Value> = params
        .as_object()
        .map(|m| m.iter().map(|(k, v)| json!({ "Name": k, "Value": v, "FromStack": false, "LeaveOnStack": false, "ObjectMethodParams": [], "BuiltIn": false })).collect())
        .unwrap_or_default();
    json!({ "Sequence": 0, "Active": true, "Assembly": "", "Method": method, "MethodParameters": params })
}

fn steps(list: Vec<Value>) -> Vec<Value> {
    list.into_iter().enumerate().map(|(i, mut s)| {
        s["Sequence"] = json!(i);
        s
    }).collect()
}

fn hotkey(ctrl: bool, key: i64) -> Value {
    step("SendHotKey", json!({ "hotkey": { "LControl": ctrl, "RControl": false, "LAlt": false, "RAlt": false, "LShift": false, "RShift": false, "LWin": false, "RWin": false, "Key": key } }))
}

fn window_step(method: &str) -> Value {
    json!({ "Sequence": 0, "Active": true, "Assembly": "", "Method": method,
        "MethodParameters": [{ "Name": "window", "Value": "_actionVar.Window", "FromStack": false, "LeaveOnStack": false, "ObjectMethodParams": [], "BuiltIn": true }] })
}

fn action(name: &str, gesture: &str, extra: Value, steps: Vec<Value>) -> Value {
    let mut a = json!({ "Description": name, "Category": "General", "Active": true, "MatchCount": 3, "GestureName": gesture, "Type": 0, "Steps": steps, "Script": "// stale" });
    for (k, v) in extra.as_object().unwrap() {
        a[k] = v.clone();
    }
    a
}

fn script(name: &str, gesture: &str, code: &str) -> Value {
    json!({ "Description": name, "Active": true, "MatchCount": 1, "GestureName": gesture, "Type": 1, "Steps": [], "Script": code })
}

fn app(name: &str, file: Value, actions: Vec<Value>) -> Value {
    json!({ "Description": name, "Active": true, "FileName": file, "Actions": actions })
}

/// 曲线样本：半圆。
fn arc() -> Value {
    let pts: Vec<Value> = (0..=40).map(|i| {
        let t = std::f64::consts::PI * i as f64 / 40.0;
        json!({ "X": (500.0 + 200.0 * t.cos()).round(), "Y": (500.0 - 200.0 * t.sin()).round() })
    }).collect();
    json!({ "Points": pts, "Order": 0 })
}

fn config(global: Vec<Value>, apps: Vec<Value>, extra: Value) -> String {
    let mut cfg = json!({
        "Version": "0.5.7.9",
        "StrokeButton": RIGHT,
        "SecondaryStrokeButton": 0,
        "Gestures": [
            { "Name": "Up", "Active": true, "PointPatterns": [{ "Points": [{ "X": 0, "Y": 500 }, { "X": 0, "Y": 100 }], "Order": 0 }], "MultiPointPatterns": null },
            { "Name": "Down", "Active": true, "PointPatterns": [{ "Points": [{ "X": 0, "Y": 100 }, { "X": 0, "Y": 500 }], "Order": 0 }], "MultiPointPatterns": null },
            { "Name": "C", "Active": true, "PointPatterns": [arc()], "MultiPointPatterns": null },
            { "Name": "Unused", "Active": true, "PointPatterns": [{ "Points": [{ "X": 0, "Y": 0 }, { "X": 400, "Y": 0 }], "Order": 0 }], "MultiPointPatterns": null }
        ],
        "GlobalApplication": { "Description": "Global", "Active": true, "Actions": global },
        "Applications": apps,
        "IgnoredApplications": [],
        "Hotkeys": []
    });
    for (k, v) in extra.as_object().unwrap() {
        cfg[k] = v.clone();
    }
    cfg.to_string()
}

fn only(plan: &Plan) -> &BindingItem {
    &plan.scopes[0].bindings[0]
}

fn global_one(a: Value) -> Plan {
    analyze(&config(vec![a], vec![], json!({}))).unwrap()
}

fn keys_of(item: &BindingItem) -> &str {
    match &item.binding.as_ref().unwrap().action {
        Action::KeySequence { keys, .. } => keys,
        other => panic!("{other:?}"),
    }
}

fn reason(item: &BindingItem) -> &str {
    &item.notes[0].key
}

#[test]
fn rejects_files_that_are_not_strokesplus() {
    assert!(analyze("{\"version\": 1, \"scopes\": []}").is_err());
    assert!(analyze("not json").is_err());
}

#[test]
fn shapes_become_library_polylines_or_curves() {
    let plan = global_one(action("Close", "Up", json!({}), vec![hotkey(true, 0x57)]));
    let up = plan.library.iter().find(|g| g.name == "Up").unwrap();
    assert_eq!(up.pattern[0], press(PatternKey::Mouse(MouseButton::Right)));
    assert_eq!(up.pattern[1], Step::Trace { points: vec![0, 50, 0, 0] });
    assert!(up.used);
    let c = plan.library.iter().find(|g| g.name == "C").unwrap();
    assert!(matches!(&c.pattern[1], Step::Shape { templates } if templates.len() == 1));
    assert!(!plan.library.iter().find(|g| g.name == "Unused").unwrap().used);
    let item = only(&plan);
    assert_eq!(item.status, Status::Ready);
    assert_eq!(item.library.as_deref(), Some(up.id.as_str()));
    assert_eq!(item.binding.as_ref().unwrap().pattern, up.pattern);
    assert_eq!(keys_of(item), "^w");
}

#[test]
fn triggers_cover_wheel_rocker_and_modifiers() {
    let plan = analyze(&config(
        vec![
            action("Next", "", json!({ "WheelDown": true }), vec![hotkey(true, 0x09)]),
            action("Vol", "", json!({ "Left": true, "WheelUp": true }), vec![step("SendVKey", json!({ "virtualKey": 0xAF }))]),
            action("Switch", "", json!({ "Left": true }), vec![step("SendWinDown", json!({})), step("SendVKey", json!({ "virtualKey": 9 })), step("SendWinUp", json!({}))]),
            action("Top", "Up", json!({ "Control": true }), vec![hotkey(true, 0x24)]),
            action("Nothing", "", json!({}), vec![hotkey(true, 0x24)]),
            action("Second", "Up", json!({ "UseSecondaryStrokeButton": true }), vec![hotkey(true, 0x24)]),
            action("Region", "Up", json!({ "RegionColRows": [1] }), vec![hotkey(true, 0x24)]),
            action("Missing", "Nope", json!({}), vec![hotkey(true, 0x24)]),
            action("Shift click", "", json!({ "Shift": true }), vec![step("MouseClick", json!({ "button": "Right" }))]),
        ],
        vec![],
        json!({ "AllowGestureRegions": true }),
    ))
    .unwrap();
    let b = &plan.scopes[0].bindings;
    let right = press(PatternKey::Mouse(MouseButton::Right));
    let left = press(PatternKey::Mouse(MouseButton::Left));
    assert_eq!(b[0].binding.as_ref().unwrap().pattern, vec![right.clone(), press(PatternKey::Wheel(1))]);
    assert_eq!(b[1].binding.as_ref().unwrap().pattern, vec![right.clone(), left.clone(), press(PatternKey::Wheel(-1))]);
    assert_eq!(keys_of(&b[1]), "{VOLUME_UP}");
    assert_eq!(b[2].binding.as_ref().unwrap().pattern, vec![right.clone(), left]);
    assert_eq!(keys_of(&b[2]), "#{TAB}");
    assert_eq!(b[3].binding.as_ref().unwrap().pattern[1], press(PatternKey::Keyboard(0x11)));
    assert_eq!(b[3].library, None, "带修饰键的画法和库里的不同");
    assert_eq!((b[4].status, reason(&b[4])), (Status::Unsupported, "sp.reason.no_trigger"));
    assert_eq!(reason(&b[5]), "sp.reason.secondary_missing");
    assert_eq!(reason(&b[6]), "sp.reason.region");
    assert_eq!(reason(&b[7]), "sp.reason.gesture_missing");
    assert_eq!(b[8].binding.as_ref().unwrap().pattern, vec![right, press(PatternKey::Keyboard(0x10))]);
}

#[test]
fn app_rules_map_to_apps_groups_and_desktop() {
    let a = |name, file| app(name, file, vec![action("x", "Up", json!({}), vec![hotkey(true, 0x57)])]);
    let mut desktop = a("Windows Desktop", json!({ "Value": "Explorer.EXE", "IsRegex": false }));
    desktop["OwnerClassName"] = json!({ "Value": "Progman|WorkerW", "IsRegex": true });
    desktop["ParentClassName"] = json!({ "Value": "SHELLDLL_DefView", "IsRegex": false });
    desktop["ControlClassName"] = json!({ "Value": "SysListView32", "IsRegex": false });
    let mut path = a("Path", json!({ "Value": "happ.exe", "IsRegex": false }));
    path["FilePath"] = json!({ "Value": "C:\\THS\\bin", "IsRegex": false });
    let mut class = a("Class", json!({ "Value": "", "IsRegex": false }));
    class["OwnerClassName"] = json!({ "Value": "VMPlayerFrame", "IsRegex": false });
    let plan = analyze(&config(
        vec![],
        vec![
            a("Excel", json!({ "Value": "EXCEL.EXE", "IsRegex": false })),
            a("IDE", json!({ "Value": "idea64.exe|pycharm64\\.exe|TdxW\\(MPV 6\\.3\\.5 7\\.66\\)\\.exe", "IsRegex": true })),
            a("WoW", json!({ "Value": "Wow.*", "IsRegex": true })),
            desktop,
            path,
            class,
            // 正则里没转义的括号是分组：SP 实际匹配不到带括号的文件名，不能当字面文件名
            a("Group", json!({ "Value": "TdxW(MPV 6.3.5 7.66).exe|TdxW.exe", "IsRegex": true })),
        ],
        json!({}),
    ))
    .unwrap();
    let s = &plan.scopes;
    assert_eq!(s[1].target, Some(Target::App { exe: "EXCEL.EXE".into() }));
    assert_eq!(s[2].target, Some(Target::Group { members: vec!["idea64.exe".into(), "pycharm64.exe".into(), "TdxW(MPV 6.3.5 7.66).exe".into()] }));
    assert_eq!(s[3].target, None);
    assert_eq!(s[3].bindings[0].status, Status::Unsupported);
    assert_eq!(s[4].target, Some(Target::Desktop));
    assert_eq!(s[5].target, Some(Target::App { exe: "happ.exe".into() }));
    assert_eq!(s[5].notes[0].key, "sp.note.path_dropped");
    assert_eq!(s[6].target, None);
    assert_eq!(s[7].target, None);
    assert_eq!(s[7].bindings[0].status, Status::Unsupported);
}

#[test]
fn steps_convert_only_as_a_whole() {
    let one = |steps: Vec<Value>| global_one(action("a", "Up", json!({}), steps)).scopes[0].bindings[0].clone();
    assert_eq!(keys_of(&one(vec![step("SendVKey", json!({ "virtualKey": 166 }))])), "{BROWSER_BACK}");
    // 按 Sequence 排序，而不是数组顺序
    let mut ordered = steps(vec![hotkey(false, 0x42), hotkey(false, 0x41)]);
    ordered.reverse();
    assert_eq!(keys_of(&one(ordered)), "ba");
    assert_eq!(keys_of(&one(vec![hotkey(true, 0x57), step("Delay", json!({ "milliseconds": 200 })), hotkey(false, 0xBE)])), "^w{SLEEP 200}{.}");
    let text = one(vec![step("SendString", json!({ "characters": "BK+351" })), hotkey(false, 0x0D)]);
    assert_eq!(text.binding.unwrap().action, Action::Lua { code: "function ms_action()\n  ms.keys(\"BK{+}351\", true)\n  ms.keys(\"{ENTER}\")\nend\n".into() });
    let typed = one(vec![step("SendString", json!({ "characters": "你好" }))]);
    assert!(matches!(typed.binding.unwrap().action, Action::Preset { id, .. } if id == "text.type"));
    let win = one(vec![window_step("MinimizeWindow")]);
    assert_eq!(win.binding.unwrap().action, Action::WindowOp { op: WindowOpKind::Minimize, allow_child: false });
    assert!(matches!(one(vec![window_step("MaximizeWindow")]).binding.unwrap().action, Action::Preset { id, .. } if id == "window.maximize"));
    // 窗口操作和按键混在一起、未知方法、值栈参数、按下没松开：整个动作不支持
    assert_eq!(reason(&one(vec![window_step("MinimizeWindow"), hotkey(true, 0x57)])), "sp.reason.mixed");
    assert_eq!(reason(&one(vec![step("FindImageWithinImage", json!({}))])), "sp.reason.method");
    let mut stack = hotkey(true, 0x57);
    stack["MethodParameters"][0]["FromStack"] = json!(true);
    assert_eq!(reason(&one(vec![stack])), "sp.reason.stack");
    assert_eq!(reason(&one(vec![step("SendControlDown", json!({})), hotkey(false, 0x43)])), "sp.reason.held_key");
    // 停用的步骤忽略；鼠标点击要确认位置
    let mut off = step("FindImageWithinImage", json!({}));
    off["Active"] = json!(false);
    assert_eq!(keys_of(&one(vec![off, hotkey(true, 0x57)])), "^w");
    let click = one(vec![step("MouseClick", json!({ "button": "Right", "down": true, "up": true }))]);
    assert_eq!((click.status, keys_of(&click)), (Status::Review, "{MOUSE_RIGHT}"));
}

#[test]
fn scripts_convert_only_when_identical_to_official_ones() {
    let plan = analyze(&config(
        vec![
            script("Clear", "Up", "// Clear the Windows clipboard\r\nclip.Clear();"),
            script("Changed", "Up", "clip.Clear();\nsp.Sleep(10);"),
            script("Empty", "Down", "//Do nothing here"),
        ],
        vec![],
        json!({}),
    ))
    .unwrap();
    let b = &plan.scopes[0].bindings;
    assert!(matches!(&b[0].binding.as_ref().unwrap().action, Action::Lua { code } if code.contains("ms.set_clipboard_text(\"\")")));
    assert_eq!(reason(&b[1]), "sp.reason.script");
    assert!(b[1].source.contains("sp.Sleep"));
    assert!(matches!(&b[2].binding.as_ref().unwrap().action, Action::Lua { code } if code.contains("function ms_action() end")));
    assert_eq!(normalize_script("var s = \"// not a comment\"; /* x */ go();"), "var s = \"// not a comment\"; go();");
}

#[test]
fn empty_desktop_overrides_are_skipped() {
    let mut desktop = app("Windows Desktop", json!({ "Value": "Explorer.EXE", "IsRegex": false }), vec![script("Ignore Close", "Up", "//Do nothing here")]);
    desktop["OwnerClassName"] = json!({ "Value": "Progman|WorkerW", "IsRegex": true });
    desktop["ParentClassName"] = json!({ "Value": "SHELLDLL_DefView", "IsRegex": false });
    desktop["ControlClassName"] = json!({ "Value": "SysListView32", "IsRegex": false });
    let plan = analyze(&config(vec![], vec![desktop], json!({}))).unwrap();
    assert_eq!(reason(&plan.scopes[1].bindings[0]), "sp.reason.desktop_builtin");
}

#[test]
fn unsupported_features_are_listed() {
    let plan = analyze(&config(
        vec![],
        vec![],
        json!({
            "Hotkeys": [{ "Description": "Play", "Active": true, "Control": true, "Key": 98, "Type": 0, "Steps": [hotkey(true, 0x20)] }],
            "OnLoadAction": { "Active": true, "Script": "sp.MessageBox('hi')" },
            "OnCloseAction": { "Active": false, "Script": "" },
            "SavedMacros": [{}]
        }),
    ))
    .unwrap();
    let names: Vec<&str> = plan.unsupported.iter().map(|u| u.note.key.as_str()).collect();
    assert_eq!(names, ["sp.reason.hotkey", "sp.reason.macro", "sp.reason.event"]);
    assert_eq!(plan.unsupported[0].name, "Play (Ctrl+N2)");
}

#[test]
fn apply_merges_into_scopes_and_marks_review_items() {
    let mut ignored = app("WoW", json!({ "Value": "Wow.exe", "IsRegex": false }), vec![]);
    ignored["Active"] = json!(true);
    let mut unused = action("Unused", "Down", json!({}), vec![hotkey(true, 0x44)]);
    unused["MatchCount"] = json!(0);
    let plan = analyze(&config(
        vec![
            action("Close", "Up", json!({}), vec![hotkey(true, 0x57)]),
            action("Click", "C", json!({}), vec![step("MouseClick", json!({ "button": "Left", "down": true, "up": true }))]),
            unused,
        ],
        vec![app("IDE", json!({ "Value": "idea64.exe|pycharm64.exe", "IsRegex": true }), vec![action("Run", "Down", json!({}), vec![hotkey(false, 0x74)])])],
        json!({ "IgnoredApplications": [ignored] }),
    ))
    .unwrap();
    let selection = plan.default_selection();
    // 需确认的和没用过的默认不勾选；用到的手势库条目勾选
    assert!(selection.contains(&plan.scopes[0].bindings[0].id));
    assert!(!selection.contains(&plan.scopes[0].bindings[1].id));
    assert!(!selection.contains(&plan.scopes[0].bindings[2].id));
    assert!(selection.contains(&"sp-i1".to_string()));

    let mut base = Config { scopes: vec![Scope { kind: ScopeKind::Global, app: None, ..app_scope("global".into(), "", false) }], ..Default::default() };
    // 已有一个同画法的手势：导入的那条停用并标“需确认”
    base.scopes[0].bindings.push(Binding { pattern: plan.scopes[1].bindings[0].binding.as_ref().unwrap().pattern.clone(), ..plan.scopes[0].bindings[0].binding.clone().unwrap() });
    base.scopes[0].bindings[0].pattern = plan.scopes[0].bindings[0].binding.as_ref().unwrap().pattern.clone();
    let mut picked = selection.clone();
    picked.push(plan.scopes[0].bindings[1].id.clone());
    let cfg = apply(&base, &plan, &picked, Mode::Merge, " (review)");
    let global = &cfg.scopes[0].bindings;
    assert_eq!(global.len(), 3);
    assert!(global[1].disabled && global[1].name.ends_with(" (review)"), "同画法冲突");
    assert!(global[2].disabled && global[2].name == "Click (review)", "需确认");
    assert!(global[1].gesture.is_some(), "引用手势库");
    let group = cfg.scopes.iter().find(|s| s.kind == ScopeKind::Group).unwrap();
    assert_eq!((group.name.as_str(), group.members.len(), group.bindings.len()), ("IDE", 2, 1));
    assert!(cfg.scopes.iter().any(|s| s.kind == ScopeKind::App && s.disabled && s.app.as_ref().unwrap().exe == "Wow.exe"));
    assert!(cfg.all_bindings().all(|b| !b.id.is_empty()));
    crate::library::validate(&cfg).unwrap();

    let replaced = apply(&base, &plan, &selection, Mode::Replace, "");
    assert_eq!(replaced.scopes[0].bindings.len(), 1);
}

/// 官方默认配置整份走一遍（文件不入库）：
/// `SP_CONFIG=<Default_StrokesPlus.net.json> cargo test -p mousetroke-core strokesplus -- --ignored --nocapture`。
#[test]
#[ignore]
fn official_default_config() {
    let path = std::env::var("SP_CONFIG").expect("SP_CONFIG");
    let plan = analyze(&std::fs::read_to_string(path).unwrap()).unwrap();
    if let Ok(dump) = std::env::var("SP_DUMP") {
        std::fs::write(dump, serde_json::to_string_pretty(&plan).unwrap()).unwrap();
    }
    for scope in &plan.scopes {
        for b in &scope.bindings {
            println!("{:8} {:?} {:30} {:?}", scope.name, b.status, b.name, b.notes.iter().map(|n| &n.key).collect::<Vec<_>>());
        }
    }
    for u in &plan.unsupported {
        println!("unsupported {} {}", u.name, u.note.key);
    }
    let count = |s: Status| plan.scopes.iter().flat_map(|x| &x.bindings).filter(|b| b.status == s).count();
    assert!(count(Status::Ready) >= 25, "{}", count(Status::Ready));
    assert_eq!(plan.library.len(), 27);
}

#[test]
fn left_stroke_button_is_skipped() {
    let plan = analyze(&config(vec![action("Close", "Up", json!({}), vec![hotkey(true, 0x57)])], vec![], json!({ "StrokeButton": 0x10_0000 }))).unwrap();
    assert_eq!(reason(only(&plan)), "sp.reason.left_button");
}

#[test]
fn import_review_fixes_from_pr_176() {
    // 停用的程序规则里的动作不默认勾选
    let mut off = app("Off", json!({ "Value": "off.exe", "IsRegex": false }), vec![action("Run", "Down", json!({}), vec![hotkey(false, 0x74)])]);
    off["Active"] = json!(false);
    let plan = analyze(&config(
        vec![action("Close", "Up", json!({}), vec![hotkey(true, 0x57)])],
        vec![off, app("Editor", json!({ "Value": "editor.exe", "IsRegex": false }), vec![action("Save", "Down", json!({}), vec![hotkey(true, 0x53)])])],
        json!({}),
    ))
    .unwrap();
    let selection = plan.default_selection();
    assert!(selection.contains(&plan.scopes[0].bindings[0].id));
    assert!(!selection.contains(&plan.scopes[1].bindings[0].id));

    // 已有按完整路径匹配的程序：导入到它里面，不另建
    let mut base = Config { scopes: vec![Scope { kind: ScopeKind::Global, app: None, ..app_scope("global".into(), "", false) }, app_scope("ed".into(), "C:\\Tools\\Editor.EXE", false)], ..Default::default() };
    // 已有“右键 + 左 Ctrl”：和导入的“右键 + Ctrl”算同一画法
    let close = plan.scopes[0].bindings[0].binding.clone().unwrap();
    let mut left_ctrl = close.clone();
    left_ctrl.pattern = vec![close.pattern[0].clone(), Step::Press { key: PatternKey::Keyboard(0xA2) }, close.pattern[1].clone()];
    let mut ctrl = plan.clone();
    ctrl.scopes[0].bindings[0].binding.as_mut().unwrap().pattern = vec![close.pattern[0].clone(), Step::Press { key: PatternKey::Keyboard(0x11) }, close.pattern[1].clone()];
    base.scopes[0].bindings.push(left_ctrl);
    let picked = vec![plan.scopes[0].bindings[0].id.clone(), plan.scopes[2].bindings[0].id.clone()];
    let cfg = apply(&base, &ctrl, &picked, Mode::Merge, " (review)");
    assert_eq!(cfg.scopes.len(), 2, "导入到已有的完整路径程序");
    assert_eq!(cfg.scopes[1].bindings.len(), 1);
    assert!(cfg.scopes[0].bindings[1].disabled, "左右 Ctrl 视为同一画法，导入的停用");
}
