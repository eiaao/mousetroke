use mousetroke_core::{caps::{self, Platform}, i18n::Lang, keyseq, presets::actions::*, schema::Action};
use serde_json::{json, Value};
use mousetroke_core::presets::native::{LevelChange, NativeAction, PreparedAction, TextMethod};
use std::collections::{BTreeMap, BTreeSet};

const LANGS: &[(&str, Lang)] = &[
    ("zh-CN", Lang::ZhCn), ("zh-TW", Lang::ZhTw), ("en-US", Lang::EnUs), ("es-ES", Lang::EsEs), ("fr-FR", Lang::FrFr),
    ("de-DE", Lang::DeDe), ("ja-JP", Lang::JaJp), ("pt-BR", Lang::PtBr), ("ru-RU", Lang::RuRu),
    ("it-IT", Lang::ItIt), ("ko-KR", Lang::KoKr),
];

// 目前没有待实现的占位项。
const PENDING: &[&str] = &[];

#[test]
fn registry_is_complete_localized_and_has_valid_defaults() {
    assert_eq!(REGISTRY.len(), 118);
    assert_eq!(REGISTRY.iter().map(|p| p.id).collect::<BTreeSet<_>>().len(), REGISTRY.len());
    let mut categories = BTreeMap::new();
    for preset in REGISTRY {
        *categories.entry(serde_json::to_value(preset.category).unwrap().as_str().unwrap().to_owned()).or_insert(0) += 1;
    }
    assert_eq!(categories, BTreeMap::from([
        ("browser".into(), 17), ("edit".into(), 18), ("text".into(), 6), ("window".into(), 14),
        ("desktop".into(), 17), ("capture".into(), 7), ("media".into(), 19), ("open".into(), 4), ("fun".into(), 9), ("mousetroke".into(), 7),
    ]));
    for (tag, lang) in LANGS {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../i18n").join(format!("{tag}.json"));
        let catalog: BTreeMap<String, String> = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let translated = |key: &str| assert!(catalog.get(key).is_some_and(|v| !v.trim().is_empty()), "{tag}: {key}");
        for preset in REGISTRY {
            for key in [preset.name_key, preset.description_key, preset.aliases_key] { translated(key); }
            for key in [preset.platform_notes.windows, preset.platform_notes.macos].into_iter().flatten() { translated(key); }
            let defaults = preset.default_params(*lang);
            validate_params(preset, &defaults).unwrap();
            assert_eq!(defaults.len(), preset.params.len());
            let mut names = BTreeSet::new();
            for param in preset.params {
                assert!(names.insert(param.name));
                translated(param.label_key);
                assert!(defaults[param.name].is_string());
                if let ParamKind::Choice { choices } = param.kind {
                    assert!(!choices.is_empty());
                    assert_eq!(choices.iter().map(|c| c.value).collect::<BTreeSet<_>>().len(), choices.len());
                    for choice in choices { translated(choice.label_key); }
                }
            }
            for platform in [Platform::Windows, Platform::Macos] {
                match preset.implementation(platform) {
                    Implementation::Implemented(_) => {},
                    Implementation::Unsupported { reason_key } => translated(reason_key),
                    Implementation::Pending { reason_key } => { assert!(PENDING.contains(&preset.id), "{}", preset.id); translated(reason_key); }
                }
            }
        }
    }
    assert_eq!(find("text.type").unwrap().default_params(Lang::EnUs)["method"], "paste");
    let ParamKind::Choice { choices } = find("text.type").unwrap().params[1].kind else { panic!() };
    assert_eq!(choices.iter().map(|c| c.value).collect::<Vec<_>>(), ["paste", "type"]);
}

#[test]
fn app_identity_activation_is_explicit_and_never_skips_launch_arguments() {
    for platform in [Platform::Windows, Platform::Macos] {
        let params = serde_json::from_value(json!({"app":"editor"})).unwrap();
        let mut preset = expand("open.app", platform, &params, Lang::EnUs).unwrap();
        assert!(preset.activates_app_identity());
        if let Action::LaunchApp { args, .. } = &mut preset { *args = Some("document.txt".into()); }
        assert!(!preset.activates_app_identity());
        if let Action::LaunchApp { args, .. } = &mut preset { *args = Some(String::new()); }
        assert!(!preset.activates_app_identity());
    }
    // 管理员启动在 Windows 上生效并放弃按身份切换；mac 不支持提权，忽略该参数。
    let params = serde_json::from_value(json!({"app":"editor","elevate":"true"})).unwrap();
    let win = expand("open.app", Platform::Windows, &params, Lang::EnUs).unwrap();
    assert!(matches!(win, Action::LaunchApp { elevate: true, activate_by_identity: false, .. }));
    let mac = expand("open.app", Platform::Macos, &params, Lang::EnUs).unwrap();
    assert!(matches!(mac, Action::LaunchApp { elevate: false, activate_by_identity: true, .. }));
    for exe in ["explorer.exe", "notepad.exe", "code.exe", "com.apple.TextEdit"] {
        for args in [Value::Null, json!("document.txt")] {
            let legacy: Action = serde_json::from_value(json!({"type":"launch_app","exe":exe,"args":args})).unwrap();
            assert!(!legacy.activates_app_identity());
            assert!(serde_json::to_value(legacy).unwrap().get("activate_by_identity").is_none());
        }
    }
}

#[test]
fn conditional_params_only_validate_for_their_visible_option() {
    let search = find("text.search").unwrap();
    let hidden: Params = serde_json::from_value(json!({"engine":"baidu","url":false})).unwrap();
    assert!(validate_params(search, &hidden).is_ok());
    assert!(expand(search.id, Platform::Windows, &hidden, Lang::EnUs).is_ok());
    let visible: Params = serde_json::from_value(json!({"engine":"custom","url":false})).unwrap();
    assert!(validate_params(search, &visible).is_err());
    let date = find("text.datetime").unwrap();
    assert!(!date.params[1].visible(&date.default_params(Lang::EnUs)));
    assert_eq!(find("text.translate").unwrap().params.iter().filter(|p| p.visible_when.is_some()).count(), 0);
    assert_eq!(find("text.type").unwrap().params.iter().filter(|p| p.visible_when.is_some()).count(), 1);
}

#[test]
fn layout_excludes_both_shells_without_blocking_normal_app_windows() {
    use mousetroke_core::action_geometry::layout_target_allowed as allowed;
    for class in ["Progman", "WorkerW", "SHELLDLL_DefView", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"] {
        assert!(!allowed(Platform::Windows, false, class, 0));
    }
    assert!(!allowed(Platform::Windows, true, "", 0));
    assert!(allowed(Platform::Windows, false, "CabinetWClass", 0));
    assert!(!allowed(Platform::Macos, false, "com.apple.dock", 0));
    assert!(!allowed(Platform::Macos, false, "com.apple.finder", -2147483623));
    assert!(!allowed(Platform::Macos, true, "com.apple.finder", 0));
    assert!(allowed(Platform::Macos, false, "com.apple.finder", 0));
    assert!(allowed(Platform::Macos, false, "com.apple.TextEdit", 0));
}

#[test]
fn each_platform_has_only_explicit_unsupported_or_pending_actions() {
    for (platform, implemented, unsupported) in [
        (Platform::Windows, 116, vec!["app.hide", "system.force_quit_dialog"]),
        (Platform::Macos, 106, vec![
            "window.toggle_topmost", "desktop.clipboard_history", "desktop.notifications",
            // 悬浮按钮暂只支持 Windows（#215）
            "mousetroke.floater_toggle", "mousetroke.floater_show", "mousetroke.floater_hide",
            // 程序音量、显示器对比度没有公开接口
            "display.contrast_up", "display.contrast_down",
            "media.app_volume_up", "media.app_volume_down", "media.app_set_volume", "media.app_mute",
        ]),
    ] {
        let mut count = 0;
        for preset in REGISTRY {
            let mut params = preset.default_params(Lang::EnUs);
            if matches!(preset.id, "open.folder" | "open.file") { params.insert("path".into(), json!("folder with spaces")); }
            if preset.id == "open.app" { params.insert("app".into(), json!(if platform == Platform::Windows { "editor.exe" } else { "com.apple.TextEdit" })); }
            if preset.id == "text.type" { params.insert("text".into(), json!("sample")); }
            match preset.implementation(platform) {
                Implementation::Implemented(_) => {
                    count += 1;
                    let prepared = resolve(preset.id, platform, &params, Lang::EnUs).unwrap();
                    let can_expand = match platform { Platform::Windows => preset.advanced_expansion.windows, Platform::Macos => preset.advanced_expansion.macos, Platform::Linux => preset.linux.can_expand() };
                    assert_eq!(can_expand, matches!(prepared, PreparedAction::Advanced(_)));
                    let action = match prepared {
                        PreparedAction::Advanced(action) => action,
                        PreparedAction::Native(action) => {
                            assert_eq!(action.id(), preset.id);
                            assert_eq!(expand(preset.id, platform, &params, Lang::EnUs), Err(PresetError::NativeOnly));
                            continue;
                        }
                    };
                    assert!(!matches!(action, Action::Preset { .. } | Action::Unknown(_) | Action::Lua { .. }));
                    if let Action::KeySequence { keys, .. } = &action {
                        let seq = keyseq::parse(keys, false).unwrap();
                        assert!(caps::keys_supported(&seq, platform), "{}: {keys}", preset.id);
                    }
                    if matches!(preset.id, "text.search" | "text.translate" | "text.open_selected_url") {
                        assert!(matches!(action, Action::OpenUrl { url_template, .. } if url_template.contains("%MS_SELECTED_TEXT%")));
                    }
                }
                Implementation::Unsupported { reason_key } => {
                    assert!(unsupported.contains(&preset.id), "{}", preset.id);
                    assert_eq!(expand(preset.id, platform, &params, Lang::EnUs), Err(PresetError::Unsupported(reason_key)));
                }
                Implementation::Pending { reason_key } => {
                    assert!(PENDING.contains(&preset.id), "{}", preset.id);
                    assert_eq!(expand(preset.id, platform, &params, Lang::EnUs), Err(PresetError::Pending(reason_key)));
                }
            }
        }
        assert_eq!(count, implemented);
        for id in PENDING { assert!(matches!(find(id).unwrap().implementation(platform), Implementation::Pending { .. })); }
    }
}

#[test]
fn locale_defaults_and_translation_targets_follow_ui_language() {
    for (tag, lang) in LANGS {
        let search = expand("text.search", Platform::Windows, &Params::new(), *lang).unwrap();
        let Action::OpenUrl { url_template, search: true, .. } = search else { panic!() };
        assert!(url_template.contains(if *lang == Lang::ZhCn { "www.baidu.com/s?wd=" } else { "www.google.com/search?q=" }));
        for service in ["google", "deepl", "bing"] {
            let params = serde_json::from_value(json!({"service":service})).unwrap();
            let translated = expand("text.translate", Platform::Macos, &params, *lang).unwrap();
            let Action::OpenUrl { url_template, search: false, .. } = translated else { panic!() };
            let target = match (service, lang) {
                ("google", Lang::ZhCn) => "zh-CN",
                ("google", Lang::ZhTw) => "zh-TW",
                ("bing", Lang::ZhCn) => "zh-Hans",
                ("bing" | "deepl", Lang::ZhTw) => "zh-Hant",
                _ => tag.split('-').next().unwrap(),
            };
            assert!(url_template.contains(&format!("/{target}/")) || url_template.contains(&format!("={target}&")), "{url_template}");
        }
    }
    let params = serde_json::from_value(json!({"service":"bing", "target_language":"ja-JP"})).unwrap();
    assert!(matches!(expand("text.translate", Platform::Windows, &params, Lang::EnUs).unwrap(), Action::OpenUrl { url_template, .. } if url_template.contains("to=ja&")));
}

#[test]
fn invalid_parameters_are_rejected_without_losing_future_fields() {
    for (id, params) in [
        ("text.search", json!({"engine":"invalid"})), ("text.search", json!({"engine":true})),
        ("text.search", json!({"engine":"custom", "url":"https://example.com/"})),
        ("text.search", json!({"engine":"custom", "url":"file:///%MS_SELECTED_TEXT%"})),
        ("text.translate", json!({"target_language":"unknown"})),
        ("open.folder", json!({"path":""})), ("open.file", json!({"path":"bad\u{0000}path"})),
        ("open.app", json!({"app":""})), ("open.app", json!({"app":"editor.exe", "elevate":"yes"})),
        ("text.type", json!({"text":""})), ("text.type", json!({"text":"bad\u{0000}text"})),
        ("text.type", json!({"text":"ok", "method":"invalid"})),
        ("text.datetime", json!({"format":"invalid"})),
        ("text.datetime", json!({"format":"custom", "custom_format":"'YYYY"})),
    ] {
        let params = serde_json::from_value(params).unwrap();
        assert!(matches!(resolve(id, Platform::Windows, &params, Lang::EnUs), Err(PresetError::InvalidParam { .. })), "{id}");
    }
    let params = serde_json::from_value(json!({"future":[1,2,3]})).unwrap();
    assert!(expand("edit.copy", Platform::Macos, &params, Lang::EnUs).is_ok());
    assert_eq!(expand("future.preset", Platform::Windows, &params, Lang::EnUs), Err(PresetError::UnknownId));
}

#[test]
fn representative_expansions_match_snapshots() {
    let cases: Vec<Value> = serde_json::from_str(include_str!("fixtures/preset-expansions.json")).unwrap();
    for case in cases {
        let id = case["id"].as_str().unwrap();
        let platform = if case["platform"] == "macos" { Platform::Macos } else { Platform::Windows };
        let params = serde_json::from_value(case["params"].clone()).unwrap();
        let lang = Lang::from_tag(case["lang"].as_str().unwrap()).unwrap();
        let expanded = match expand(id, platform, &params, lang) {
            Ok(action) => serde_json::to_value(action).unwrap(),
            Err(error) => json!({"error":error.reason_key()}),
        };
        assert_eq!(expanded, case["result"], "{id} {platform:?} {params:?}");
    }
}

#[test]
fn native_text_methods_dates_and_custom_patterns_are_resolved_without_lua() {
    let now = mousetroke_core::action_datetime::LocalDateTime { year: 2026, month: 10, day: 24, hour: 14, minute: 30, second: 7 };
    for platform in [Platform::Windows, Platform::Macos] {
        for method in ["paste", "type"] {
            let params = serde_json::from_value(json!({"text":"  中文 😀 ^+#{ENTER}\n ","method":method})).unwrap();
            let PreparedAction::Native(action) = resolve("text.type", platform, &params, Lang::EnUs).unwrap() else { panic!() };
            assert_eq!(action.formatted_text(now).unwrap(), "  中文 😀 ^+#{ENTER}\n ");
            assert!(matches!(action, NativeAction::TypeText { method: actual, .. } if actual == if method == "paste" { TextMethod::Paste } else { TextMethod::Type }));
            for (format, custom, expected) in [
                ("date_iso", "", "2026-10-24"), ("date_local", "", "2026年10月24日"),
                ("date_us", "", "10/24/2026"), ("time", "", "14:30"), ("datetime", "", "2026-10-24 14:30"),
                ("custom", "YYYY-MM-DD HH:mm:ss", "2026-10-24 14:30:07"),
                ("custom", "'YYYY' YYYY ''", "YYYY 2026 '"), ("custom", "date", "date"),
            ] {
                let params = serde_json::from_value(json!({"format":format,"custom_format":custom,"method":method})).unwrap();
                let PreparedAction::Native(action) = resolve("text.datetime", platform, &params, Lang::EnUs).unwrap() else { panic!() };
                assert_eq!(action.formatted_text(now).unwrap(), expected);
                assert!(matches!(action, NativeAction::DateTime { method: actual, .. } if actual == if method == "paste" { TextMethod::Paste } else { TextMethod::Type }));
            }
        }
        assert!(matches!(resolve("text.datetime", platform, &Params::new(), Lang::EnUs).unwrap(), PreparedAction::Native(NativeAction::DateTime { method: TextMethod::Paste, .. })));
    }
}

#[test]
fn paste_delay_defaults_ranges_and_hidden_values_resolve_for_both_text_actions() {
    for platform in [Platform::Windows, Platform::Macos] {
        for id in ["text.type", "text.datetime"] {
            let preset = find(id).unwrap();
            let delay_schema = preset.params.iter().find(|p| p.name == "paste_delay_ms").unwrap();
            assert_eq!(serde_json::to_value(delay_schema.kind).unwrap(), json!({"type":"number","min":50,"max":5000,"step":50}));
            let mut params: Params = serde_json::from_value(json!({"text":"hello"})).unwrap();
            for (value, expected) in [(None, 150), (Some("50"), 50), (Some("500"), 500), (Some("5000"), 5000)] {
                if let Some(value) = value { params.insert("paste_delay_ms".into(), json!(value)); }
                let PreparedAction::Native(action) = resolve(id, platform, &params, Lang::EnUs).unwrap() else { panic!() };
                assert!(matches!(action, NativeAction::TypeText { method: TextMethod::Paste, paste_delay_ms, .. } | NativeAction::DateTime { method: TextMethod::Paste, paste_delay_ms, .. } if paste_delay_ms == expected));
            }
            for value in [json!("49"), json!("5001"), json!("150.5"), json!("oops"), json!(""), json!(500), json!(false)] {
                params.insert("method".into(), json!("paste"));
                params.insert("paste_delay_ms".into(), value.clone());
                assert!(matches!(resolve(id, platform, &params, Lang::EnUs), Err(PresetError::InvalidParam { name: "paste_delay_ms", .. })), "{id} {value}");
                params.insert("method".into(), json!("type"));
                let PreparedAction::Native(action) = resolve(id, platform, &params, Lang::EnUs).unwrap() else { panic!() };
                assert!(matches!(action, NativeAction::TypeText { method: TextMethod::Type, paste_delay_ms: 150, .. } | NativeAction::DateTime { method: TextMethod::Type, paste_delay_ms: 150, .. }));
            }
            params.insert("paste_delay_ms".into(), json!("500"));
            let PreparedAction::Native(action) = resolve(id, platform, &params, Lang::EnUs).unwrap() else { panic!() };
            assert!(matches!(action, NativeAction::TypeText { method: TextMethod::Type, paste_delay_ms: 150, .. } | NativeAction::DateTime { method: TextMethod::Type, paste_delay_ms: 150, .. }));
        }
    }
}

#[test]
fn windows_system_program_presets_use_explicit_system_root_paths() {
    for (id, expected) in [
        ("capture.tool", r"%SystemRoot%\System32\SnippingTool.exe"),
        ("system.calculator", r"%SystemRoot%\System32\calc.exe"),
        ("open.folder", r"%SystemRoot%\explorer.exe"),
    ] {
        let mut params = find(id).unwrap().default_params(Lang::EnUs);
        if id == "open.folder" { params.insert("path".into(), json!("folder")); }
        let Action::LaunchApp { exe, .. } = expand(id, Platform::Windows, &params, Lang::EnUs).unwrap() else { panic!("{id}: expected launch") };
        assert_eq!(exe, expected);
        assert!(exe.contains("%SystemRoot%"));
    }
}

/// 音量、亮度的步进参数（#166）：默认即原来的固定步进，可自定义 1–50%，超范围拒绝。
#[test]
fn volume_and_brightness_presets_carry_step() {
    let step = |id: &str, value: Option<&str>| {
        let mut params = Params::new();
        if let Some(v) = value { params.insert("step".into(), serde_json::Value::String(v.into())); }
        expand(id, Platform::Windows, &params, Lang::EnUs)
    };
    assert_eq!(step("media.volume_up", None), Ok(Action::SystemKey { key: "VOLUME_UP".into(), step: Some(2) }));
    assert_eq!(step("display.brightness_down", None), Ok(Action::SystemKey { key: "BRIGHTNESS_DOWN".into(), step: Some(10) }));
    assert_eq!(step("display.brightness_up", Some("5")), Ok(Action::SystemKey { key: "BRIGHTNESS_UP".into(), step: Some(5) }));
    assert!(step("media.volume_down", Some("0")).is_err());
    assert!(step("media.volume_down", Some("51")).is_err());
    assert_eq!(step("media.mute", None), Ok(Action::SystemKey { key: "MUTE".into(), step: None }));
}

#[test]
fn set_volume_takes_a_level_from_0_to_100() {
    let level = |value: &str| {
        let mut params = Params::new();
        params.insert("level".into(), serde_json::Value::String(value.into()));
        resolve("media.set_volume", Platform::Windows, &params, Lang::EnUs)
    };
    assert_eq!(level("37"), Ok(PreparedAction::Native(NativeAction::SetVolume(37))));
    assert_eq!(level("0"), Ok(PreparedAction::Native(NativeAction::SetVolume(0))));
    assert!(level("101").is_err());
    assert!(level("-1").is_err());
}

#[test]
fn audio_and_contrast_actions_resolve_their_params() {
    let native = |id: &str, pairs: &[(&str, &str)]| {
        let mut params = find(id).unwrap().default_params(Lang::EnUs);
        for (k, v) in pairs {
            params.insert((*k).into(), json!(v));
        }
        resolve(id, Platform::Windows, &params, Lang::EnUs)
    };
    let ok = |action| Ok(PreparedAction::Native(action));
    assert_eq!(native("display.contrast_down", &[]), ok(NativeAction::Contrast(-10)));
    assert_eq!(native("media.app_volume_up", &[]), ok(NativeAction::AppVolume { app: None, change: LevelChange::By(10) }));
    assert_eq!(
        native("media.app_set_volume", &[("target", "chosen_app"), ("app", r"C:\Music\player.exe"), ("level", "30")]),
        ok(NativeAction::AppVolume { app: Some(r"C:\Music\player.exe".into()), change: LevelChange::To(30) })
    );
    // 选了“指定的程序”就必须选程序
    assert!(native("media.app_mute", &[("target", "chosen_app")]).is_err());
    assert_eq!(native("media.mic_volume_down", &[("step", "5")]), ok(NativeAction::MicVolume(LevelChange::By(-5))));
    assert_eq!(native("media.mic_mute", &[("restore", "70")]), ok(NativeAction::MicVolume(LevelChange::ToggleMute { restore: 70 })));
    assert!(native("media.mic_mute", &[("restore", "0")]).is_err());
    for id in ["display.contrast_up", "media.app_volume_down", "media.app_mute", "media.mic_set_volume"] {
        let Ok(PreparedAction::Native(action)) = native(id, &[]) else { panic!("{id}") };
        assert_eq!(action.id(), id);
    }
}

#[test]
fn level_changes_clamp_and_mute_by_level_restores_the_remembered_volume() {
    assert_eq!(LevelChange::By(10).level_from(95), 100);
    assert_eq!(LevelChange::By(-10).level_from(4), 0);
    assert_eq!(LevelChange::To(30).level_from(80), 30);
    let mut remembered = None;
    assert_eq!(LevelChange::toggle_by_level(70, &mut remembered, 50), 0);
    assert_eq!(LevelChange::toggle_by_level(0, &mut remembered, 50), 70);
    // 没记住（比如重启过）就用设置的恢复值
    assert_eq!(LevelChange::toggle_by_level(0, &mut remembered, 50), 50);
    // 静音期间手动调高了：再按一次是静音并记下新值
    assert_eq!(LevelChange::toggle_by_level(40, &mut remembered, 50), 0);
    assert_eq!(remembered, Some(40));
}

fn capture(id: &str, params: serde_json::Value) -> mousetroke_core::presets::native::NativeAction {
    // 按配置里保存的样子读进来，旧写法在这里换成新的
    let Action::Preset { id, params } = serde_json::from_value(json!({"type": "preset", "id": id, "params": params})).unwrap() else { panic!() };
    match resolve(&id, Platform::Windows, &params, Lang::ZhCn).unwrap() {
        PreparedAction::Native(action) => action,
        other => panic!("{other:?}"),
    }
}

/// 已发布的“识别文字”“自定义截图”行为不变；试用版的“圈出文字”并进“识别文字”，设置都留着。
#[test]
fn saved_capture_actions_keep_working_after_the_merge() {
    use mousetroke_core::ocr::OcrEngine;
    use mousetroke_core::presets::native::{NativeAction, ReadPanel, SnipSelection::*};
    for (params, engine, selection) in [
        (json!({}), OcrEngine::Auto, GestureCopy),
        (json!({"selection":"ocr_gesture","engine":"ocr_wechat"}), OcrEngine::WeChat, GestureCopy),
        (json!({"selection":"snip_gesture","engine":"ocr_system"}), OcrEngine::System, Gesture),
        (json!({"selection":"snip_manual"}), OcrEngine::Auto, Manual),
    ] {
        assert_eq!(capture("capture.ocr", params), NativeAction::Ocr { engine, selection, panel: None });
    }
    for (params, folder, selection) in [
        (json!({}), None, Manual),
        (json!({"selection":"snip_manual","folder":"D:\\shots"}), Some("D:\\shots".to_string()), Manual),
        (json!({"selection":"snip_gesture"}), None, Gesture),
        (json!({"selection":"snip_gesture_copy"}), None, GestureCopy),
    ] {
        assert_eq!(capture("capture.snip", params), NativeAction::Snip { folder, selection });
    }
    let url = |id: &str, params: serde_json::Value| match expand(id, Platform::Windows, params.as_object().unwrap(), Lang::ZhCn).unwrap() {
        Action::OpenUrl { url_template, .. } => url_template,
        other => panic!("{other:?}"),
    };
    assert_eq!(capture("capture.read", json!({})), NativeAction::Ocr {
        engine: OcrEngine::Auto,
        selection: GestureCopy,
        panel: Some(ReadPanel { translate_url: url("text.translate", json!({})), search_url: url("text.search", json!({})), language: Lang::ZhCn }),
    });
    assert_eq!(capture("capture.read", json!({"engine":"ocr_llm","service":"deepl","target_language":"ja-JP","search_engine":"bing"})), NativeAction::Ocr {
        engine: OcrEngine::Llm,
        selection: GestureCopy,
        panel: Some(ReadPanel { translate_url: url("text.translate", json!({"service":"deepl","target_language":"ja-JP"})), search_url: url("text.search", json!({"engine":"bing"})), language: Lang::JaJp }),
    });
}

/// 截取哪里、截取后做什么可以任意组合。
#[test]
fn screenshot_area_and_result_combine_freely() {
    use mousetroke_core::presets::native::{NativeAction, SnipSelection::*};
    for (selection, result, expected) in [("snip_manual", "snip_edit", Manual), ("snip_manual", "snip_copy", ManualCopy), ("snip_gesture", "snip_edit", Gesture), ("snip_gesture", "snip_copy", GestureCopy)] {
        let params = json!({"selection": selection, "result": result});
        for platform in [Platform::Windows, Platform::Macos, Platform::Linux] {
            assert_eq!(resolve("capture.snip", platform, params.as_object().unwrap(), Lang::ZhCn).unwrap(), PreparedAction::Native(NativeAction::Snip { folder: None, selection: expected }));
        }
    }
}

/// 没改过的常用要求跟随界面语言；改过的用保存的文字，并显示为“自定义”。
#[test]
fn ask_uses_the_default_request_until_the_user_writes_one() {
    use mousetroke_core::presets::native::NativeAction;
    let ask = |params: serde_json::Value, lang| match resolve("capture.llm", Platform::Windows, params.as_object().unwrap(), lang).unwrap() {
        PreparedAction::Native(NativeAction::Ask { ask, panel, .. }) => (ask.name, ask.prompt, panel),
        other => panic!("{other:?}"),
    };
    let (name, prompt, panel) = ask(json!({"task":"llm_table"}), Lang::ZhCn);
    assert!(name == "提取表格" && prompt.contains("制表符") && panel);
    let (name, prompt, _) = ask(json!({"task":"llm_table"}), Lang::EnUs);
    assert!(name == "Extract table" && prompt.contains("tab-separated"));
    assert_eq!(ask(json!({"task":"llm_table","prompt":" 只列金额 ","result":"ocr_copy"}), Lang::ZhCn), ("自定义".into(), "只列金额".into(), false));
}

/// 不带参数的 `capture.pin` 按手势范围直接钉。
#[test]
fn pin_defaults_to_the_gesture_area() {
    use mousetroke_core::presets::native::{NativeAction, SnipSelection};
    for (params, selection) in [(json!({}), SnipSelection::GestureCopy), (json!({"selection": "pin_gesture"}), SnipSelection::GestureCopy), (json!({"selection": "snip_manual"}), SnipSelection::Manual)] {
        for platform in [Platform::Windows, Platform::Macos] {
            let action = resolve("capture.pin", platform, params.as_object().unwrap(), Lang::ZhCn).unwrap();
            assert_eq!(action, PreparedAction::Native(NativeAction::SnipPin { selection }));
        }
    }
}

#[test]
fn linux_app_levels_use_the_windows_parameters_but_do_not_enable_mute() {
    for id in ["media.app_volume_up", "media.app_volume_down", "media.app_set_volume"] {
        let mut params = find(id).unwrap().default_params(Lang::EnUs);
        for target in ["current_app", "chosen_app"] {
            params.insert("target".into(), json!(target));
            params.insert("app".into(), json!("org.kde.elisa"));
            let action = |platform| resolve(id, platform, &params, Lang::EnUs);
            assert!(matches!(action(Platform::Linux), Ok(PreparedAction::Native(NativeAction::AppVolume { .. }))));
            assert_eq!(action(Platform::Linux), action(Platform::Windows));
            assert!(action(Platform::Macos).is_err());
        }
    }
    let id = "media.app_mute";
    assert!(resolve(id, Platform::Linux, &find(id).unwrap().default_params(Lang::EnUs), Lang::EnUs).is_err());
}
