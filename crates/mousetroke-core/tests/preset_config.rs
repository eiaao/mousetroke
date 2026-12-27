use mousetroke_core::caps::Platform;
use mousetroke_core::presets;
use mousetroke_core::schema::{Action, Config, Scope, ScopeKind, Settings};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!("mousetroke-preset-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn config(&self) -> PathBuf { self.0.join("config.json") }
}
impl Drop for Temp {
    fn drop(&mut self) {
        for file in std::fs::read_dir(&self.0).unwrap() { let path = file.unwrap().path(); if path.is_dir() { std::fs::remove_dir(path).unwrap(); } else { std::fs::remove_file(path).unwrap(); } }
        std::fs::remove_dir(&self.0).unwrap();
    }
}

fn config_with(action: Value) -> Config {
    Config::from_json(&json!({"version":1,"scopes":[{"id":"g","name":"G","kind":"global","bindings":[{"name":"B","pattern":[],"action":action}]}]}).to_string()).unwrap()
}

#[test]
fn presets_and_future_actions_round_trip_including_nested_menus() {
    let entries = json!([
        {"label":"known","action":{"type":"preset","id":"text.search","params":{"engine":"google","future_option":[1,true,{"x":"y"}]}}},
        {"label":"future","action":{"type":"future_action","payload":{"type":"anything","data":[null,123,"^%+#"]},"enabled":false}},
        {"label":"future preset","action":{"type":"preset","id":"future.preset","params":{"complex":{"a":[1,2]}},"future_field":{"revision":3}}},
        {"label":"future empty params","action":{"type":"preset","id":"future.empty","params":{}}},
        {"label":"empty params","action":{"type":"preset","id":"edit.copy"}}
    ]);
    let cfg = config_with(json!({"type":"menu","columns":1,"items":entries}));
    let dir = Temp::new();
    cfg.save(&dir.config()).unwrap();
    let loaded = Config::load(&dir.config()).unwrap();
    let raw: Value = serde_json::from_str(&loaded.to_json()).unwrap();
    assert_eq!(raw["scopes"][0]["bindings"][0]["action"]["items"], entries);
    assert_eq!(raw["version"], 2);
    let Action::Menu { items, .. } = &loaded.scopes[0].bindings[0].action else { panic!() };
    assert!(matches!(&items[1].action, Action::Unknown(_)));
    assert!(matches!(&items[2].action, Action::Unknown(raw) if raw["id"] == "future.preset"));
    assert_eq!(Config::from_json(&loaded.to_json()).unwrap(), loaded);
}

#[test]
fn an_unknown_preset_alone_also_requires_version_two() {
    let cfg = config_with(json!({"type":"preset","id":"future.preset","params":{},"future_field":[1,2]}));
    assert_eq!(cfg.saved_version(), 2);
    assert_eq!(serde_json::to_value(&cfg).unwrap()["scopes"][0]["bindings"][0]["action"], json!({"type":"preset","id":"future.preset","params":{},"future_field":[1,2]}));
}

#[test]
fn malformed_known_actions_and_invalid_tags_still_fail() {
    for action in [json!({"type":"key_sequence","keys":42}), json!({"type":"preset","id":"edit.copy","params":[]}), json!({"type":"preset"}), json!({"type":9}), json!({})] {
        assert!(serde_json::from_value::<Action>(action.clone()).is_err(), "{action}");
    }
}

#[test]
fn known_action_json_shapes_remain_compatible() {
    let canonical = json!([
        {"type":"key_sequence","keys":"^c","mode":"down_up","secured":false},
        {"type":"shell","script":"echo hello"}, {"type":"lua","code":"function ms_action() end"},
        {"type":"open_url","url_template":"https://example.com/","browser":null},
        {"type":"menu","columns":1,"items":[{"label":"Copy","action":{"type":"key_sequence","keys":"#c","mode":"down_up","secured":false}}]},
        {"type":"launch_app","exe":"editor.exe","args":null,"elevate":false,"win_class":null,"win_title":null,"regex":false,"if_running":"activate"},
        {"type":"window_op","op":"close","allow_child":false}, {"type":"system_key","key":"PLAY_PAUSE"}
    ]);
    for raw in canonical.as_array().unwrap() {
        let action: Action = serde_json::from_value(raw.clone()).unwrap();
        assert_eq!(serde_json::to_value(action).unwrap(), *raw);
    }
    // 0.4.0 及更早的配置里有 activate_target 与 target_mode：读到后忽略，不报错（#159 起总是先激活目标窗口）。
    let old: Action = serde_json::from_value(json!({"type":"key_sequence","keys":"^w","activate_target":true})).unwrap();
    assert!(matches!(old, Action::KeySequence { keys, .. } if keys == "^w"));
    let settings: Settings = serde_json::from_value(json!({"target_mode":"focused"})).unwrap();
    assert_eq!(settings, Settings::default());
}

#[test]
fn existing_non_file_config_is_a_fatal_read_error() {
    let dir = Temp::new();
    let path = dir.config();
    std::fs::create_dir(&path).unwrap();
    assert!(Config::load_or_init(&path, |_| true).is_err());
    assert!(path.is_dir());
    assert_eq!(std::fs::read_dir(&path).unwrap().count(), 0);
}

#[test]
fn broken_configs_are_never_overwritten_or_renamed() {
    for bytes in [b"invalid JSON".as_slice(), br#"{"scopes":[{"kind":"broken"}]}"#, &[0xff, 0xfe]] {
        let dir = Temp::new();
        let path = dir.config();
        std::fs::write(&path, bytes).unwrap();
        assert!(Config::load(&path).is_err());
        let (fallback, warning) = Config::load_or_init(&path, |_| true).unwrap();
        assert!(warning.is_some());
        assert!(fallback.all_bindings().count() >= if cfg!(target_os = "linux") { 30 } else { 40 });
        assert!(fallback.save_live(&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert_eq!(std::fs::read_dir(&dir.0).unwrap().count(), 1);
    }
}

#[test]
fn v1_is_preserved_until_a_preset_save_and_backup_is_created_once() {
    let dir = Temp::new();
    let path = dir.config();
    let backup = dir.0.join("config.v1.bak.json");
    let original = "\u{feff}{ \"version\": 1, \"scopes\": [] }\n";
    std::fs::write(&path, original).unwrap();
    let (cfg, warning) = Config::load_or_init(&path, |_| true).unwrap();
    assert!(warning.is_none());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
    cfg.save_live(&path).unwrap();
    assert_eq!(Config::load(&path).unwrap().version, 1);
    assert!(!backup.exists());
    std::fs::write(&path, original).unwrap();
    let mut upgraded = config_with(json!({"type":"preset","id":"edit.copy"}));
    upgraded.save_live(&path).unwrap();
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), original);
    assert_eq!(Config::load(&path).unwrap().version, 2);
    upgraded.settings.language = "en-US".into();
    upgraded.save_live(&path).unwrap();
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), original);
    // 已有备份在第二次 v1→v2 保存时同样保留。
    std::fs::write(&path, "{\"version\":1}").unwrap();
    upgraded.save_live(&path).unwrap();
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), original);
}

#[test]
fn first_group_save_backs_up_the_v2_file_once() {
    let dir = Temp::new();
    let path = dir.config();
    let original = "{ \"version\": 2, \"scopes\": [] }\n";
    std::fs::write(&path, original).unwrap();
    let mut cfg = Config::load(&path).unwrap();
    cfg.scopes.push(Scope::from_template(&mousetroke_core::presets::GROUP_TEMPLATES[0]));
    cfg.save_live(&path).unwrap();
    let backup = dir.0.join("config.v2.bak.json");
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), original);
    assert_eq!(Config::load(&path).unwrap().version, 3);
    // 之后的保存不再改备份
    cfg.settings.language = "en-US".into();
    cfg.save_live(&path).unwrap();
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), original);
    assert!(!dir.0.join("config.v1.bak.json").exists());
}

#[test]
fn explicit_v2_upgrade_and_failed_backup_are_safe() {
    let dir = Temp::new();
    let path = dir.config();
    std::fs::write(&path, "{}").unwrap();
    let cfg = Config { version: 2, ..Config::default() };
    let backup = dir.0.join("config.v1.bak.json");
    std::fs::create_dir(&backup).unwrap();
    assert!(cfg.save_live(&path).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{}");
    std::fs::remove_dir(&backup).unwrap();
    cfg.save_live(&path).unwrap();
    assert_eq!(std::fs::read_to_string(dir.0.join("config.v1.bak.json")).unwrap(), "{}");
    let newer = Config { version: 7, ..Config::default() };
    assert_eq!(serde_json::to_value(newer).unwrap()["version"], 7);
}

#[test]
fn unified_defaults_initialize_both_platforms() {
    for platform in [Platform::Windows, Platform::Macos] {
        let dir = Temp::new();
        let cfg = Config::builtin_for(platform);
        cfg.save(&dir.config()).unwrap();
        assert_eq!(Config::load(&dir.config()).unwrap(), cfg);
        assert!(!dir.0.join("config.v1.bak.json").exists());
    }
    let dir = Temp::new();
    let (cfg, warning) = Config::load_or_init(&dir.config(), |_| true).unwrap();
    assert!(warning.is_none());
    assert_eq!(cfg, Config::load(&dir.config()).unwrap());
}

#[test]
fn export_and_import_output_can_replace_invalid_files_without_backups() {
    let dir = Temp::new();
    let output = dir.0.join("export.json");
    let cfg = Config::builtin();
    for original in ["not json", "{\"version\":1}"] {
        std::fs::write(&output, original).unwrap();
        cfg.save(&output).unwrap();
        assert_eq!(Config::load(&output).unwrap(), cfg);
        assert_eq!(std::fs::read_dir(&dir.0).unwrap().count(), 1);
    }
}

#[test]
fn corrupt_config_reports_location_and_explicit_recovery_preserves_exact_bytes() {
    use std::time::{Duration, UNIX_EPOCH};
    let dir = Temp::new();
    let path = dir.config();
    let original = b"{\n  \"scopes\": [!\n}";
    std::fs::write(&path, original).unwrap();
    let (fallback, error) = Config::load_or_init(&path, |_| true).unwrap();
    assert!(error.unwrap().contains("line 2 column 14"));
    assert_eq!(fallback, Config::builtin());
    assert_eq!(std::fs::read(&path).unwrap(), original);
    let now = UNIX_EPOCH + Duration::from_secs(1792886707);
    let restored = Config::recover_defaults(&path, |_| true, now).unwrap();
    let backup = dir.0.join("config.broken-20261025-000507.json");
    assert_eq!(std::fs::read(&backup).unwrap(), original);
    assert_eq!(Config::load(&path).unwrap(), restored);
    assert!(Config::recover_defaults(&path, |_| true, now).is_err(), "可读文件不能被恢复入口覆盖");
    std::fs::write(&path, b"another broken file").unwrap();
    assert!(Config::recover_defaults(&path, |_| true, now).is_err(), "同一秒的备份不能被覆盖");
    assert_eq!(std::fs::read(&path).unwrap(), b"another broken file");
    assert_eq!(std::fs::read(&backup).unwrap(), original);
}

#[test]
fn failed_recovery_keeps_original_when_defaults_cannot_be_written() {
    let dir = Temp::new();
    let path = dir.config();
    std::fs::write(&path, b"bad").unwrap();
    let tmp = path.with_extension("json.tmp");
    std::fs::create_dir(&tmp).unwrap();
    assert!(Config::recover_defaults(&path, |_| true, std::time::UNIX_EPOCH).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"bad");
    assert!(!dir.0.join("config.broken-19700101-000000.json").exists());
    std::fs::remove_dir(tmp).unwrap();
}

#[test]
fn imported_recovery_writes_config_and_preserves_or_rolls_back_bad_bytes() {
    for fail_write in [false, true] {
        let dir = Temp::new();
        let path = dir.config();
        let original = [0xff, 0xfe, 0x00, 0x01];
        std::fs::write(&path, original).unwrap();
        let imported = config_with(json!({"type":"key_sequence","keys":"^v"}));
        if fail_write {
            std::fs::create_dir(path.with_extension("json.tmp")).unwrap();
        }
        let result = Config::recover_to(&path, imported.clone(), std::time::UNIX_EPOCH);
        let backup = dir.0.join("config.broken-19700101-000000.json");
        if fail_write {
            assert!(result.is_err());
            assert_eq!(std::fs::read(&path).unwrap(), original);
            assert!(!backup.exists());
        } else {
            assert_eq!(result.unwrap(), imported);
            assert_eq!(Config::load(&path).unwrap(), imported);
            assert_eq!(std::fs::read(backup).unwrap(), original);
            assert!(Config::recover_to(&path, Config::builtin(), std::time::UNIX_EPOCH).is_err());
        }
    }
}

fn is_group(s: &Scope) -> bool { s.kind == ScopeKind::Group }
fn is_disabled_app(s: &Scope) -> bool { s.kind == ScopeKind::App && s.disabled }

#[test]
fn defaults_only_include_groups_and_disabled_apps_found_on_this_computer() {
    let full = Config::builtin();
    let none = Config::builtin_installed(|_| false);
    assert!(!none.scopes.iter().any(|s| is_group(s) || is_disabled_app(s)));
    // 其他作用域、手势和手势库不受影响
    let rest = |c: &Config| c.scopes.iter().filter(|s| !is_group(s) && !is_disabled_app(s)).cloned().collect::<Vec<_>>();
    assert_eq!(rest(&none), rest(&full));
    assert_eq!(none.gestures, full.gestures);
    // 只装了一个浏览器：只建浏览器分组，成员保留完整清单，以后装上的同类程序自动归入
    let browsers = &presets::group_templates_for(Platform::CURRENT)[0];
    let one = Config::builtin_installed(|id| id == browsers.members[0]);
    let groups: Vec<&Scope> = one.scopes.iter().filter(|s| is_group(s)).collect();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].id, format!("group-{}", browsers.id));
    assert_eq!(groups[0].members.len(), browsers.members.len());
    // 建议禁用的程序（Mac 默认配置带）：只建装了的
    if let Some(app) = full.scopes.iter().find(|s| is_disabled_app(s)) {
        let exe = app.app.as_ref().unwrap().exe.clone();
        let only = Config::builtin_installed(|id| id == exe);
        assert_eq!(only.scopes.iter().filter(|s| is_disabled_app(s)).map(|s| s.id.as_str()).collect::<Vec<_>>(), [app.id.as_str()]);
    }
    // 全都装了：与原默认配置相同
    assert_eq!(Config::builtin_installed(|_| true), full);
}

#[test]
fn first_run_and_recovery_write_defaults_for_this_computer() {
    let dir = Temp::new();
    let (cfg, warning) = Config::load_or_init(&dir.config(), |_| false).unwrap();
    assert!(warning.is_none());
    assert_eq!(cfg, Config::builtin_installed(|_| false));
    assert_eq!(Config::load(&dir.config()).unwrap(), cfg);
    std::fs::write(dir.config(), "broken").unwrap();
    let restored = Config::recover_defaults(&dir.config(), |_| false, std::time::SystemTime::now()).unwrap();
    assert_eq!(restored, cfg);
    assert_eq!(Config::load(&dir.config()).unwrap(), cfg);
}
