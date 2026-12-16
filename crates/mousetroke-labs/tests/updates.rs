use mousetroke_core::schema::{Config, KeyvizMode, LabsSettings};
use mousetroke_labs::{
    input::{self, Key, Kind, GATE},
    privacy::Signals,
    runtime::{classify, Change, Runtime, FRAME_INTERVAL, IDLE_INTERVAL},
};

#[test]
fn only_missing_exclusions_use_the_password_manager_defaults() {
    let mut data = serde_json::to_value(Config::default()).unwrap();
    data["settings"]["labs"] = serde_json::json!({"pet": {"enabled": true}});
    let cfg = Config::from_json(&data.to_string()).unwrap();
    assert_eq!(
        cfg.settings.labs.excluded_apps,
        [
            "1Password",
            "Bitwarden",
            "KeePass",
            "KeePassXC",
            "Dashlane",
            "Enpass"
        ]
    );

    for saved in [
        vec!["WindowsTerminal", "my-app", "iTerm2", "mintty"],
        vec![],
    ] {
        data["settings"]["labs"]["excluded_apps"] = serde_json::json!(saved);
        let mut cfg = Config::from_json(&data.to_string()).unwrap();
        cfg.settings.labs.keyviz.mode = KeyvizMode::All;
        let reloaded = Config::from_json(&cfg.to_json()).unwrap();
        assert_eq!(reloaded.settings.labs.excluded_apps, saved);
    }
}

#[test]
fn pet_mode_follows_legacy_settings_until_an_independent_choice_is_saved() {
    let mut labs: LabsSettings = serde_json::from_str(
        r#"{"pet":{"enabled":true},"keyviz":{"enabled":false,"mode":"controls"}}"#,
    )
    .unwrap();
    assert_eq!(labs.pet_key_mode(), KeyvizMode::Controls);
    labs.pet.key_mode = Some(KeyvizMode::All);
    labs.keyviz.mode = KeyvizMode::Shortcuts;
    let saved = serde_json::to_string(&labs).unwrap();
    let restored: LabsSettings = serde_json::from_str(&saved).unwrap();
    assert_eq!(restored.pet_key_mode(), KeyvizMode::All);
    assert_eq!(restored.keyviz.mode, KeyvizMode::Shortcuts);
    assert!(!restored.keyviz.enabled && restored.pet.enabled);
}

#[test]
fn only_feature_switches_and_new_art_restart_the_owner() {
    let mut a = LabsSettings::default();
    a.pet.enabled = true;
    assert_eq!(classify(&a, &a), Change::Unchanged);
    let check = |change: fn(&mut LabsSettings), expected| {
        let mut b = a.clone();
        change(&mut b);
        assert_eq!(classify(&a, &b), expected);
    };
    check(|c| c.pet.position = "top_left".into(), Change::Update);
    check(|c| c.pet.display = "secondary".into(), Change::Update);
    check(|c| c.pet.offset = [44, 55], Change::Update);
    check(|c| c.pet.show_keys = false, Change::Update);
    check(|c| c.pet.key_mode = Some(KeyvizMode::All), Change::Update);
    check(|c| c.pet.show_mouse = false, Change::Update);
    check(|c| c.pet.legends = "de".into(), Change::Update);
    check(|c| c.keyviz.opacity = 40, Change::Update);
    check(|c| c.keyviz.mode = KeyvizMode::Controls, Change::Update);
    check(|c| c.excluded_apps.clear(), Change::Update);
    check(|c| c.pet.enabled = false, Change::Restart);
    check(|c| c.keyviz.enabled = true, Change::Restart);
    check(|c| c.pet.character = "claude".into(), Change::Restart);
    check(|c| c.pet.mouse = "midnight".into(), Change::Restart);
    check(|c| c.pet.pad = "mint".into(), Change::Restart);
    check(|c| c.pet.board = "obsidian".into(), Change::Restart);
}

// This binary has one consumer of the process-wide input queue.
#[test]
fn live_updates_redraw_without_input_and_revoke_stale_content() {
    let mut cfg = Config::default();
    cfg.settings.labs.pet.enabled = true;
    cfg.settings.labs.keyviz.enabled = true;
    cfg.settings.labs.keyviz.mode = KeyvizMode::All;
    input::start(&cfg);
    let mut rt = Runtime::new(cfg.settings.labs.clone(), false);
    let ok = Signals {
        password: Some(false),
        ..Default::default()
    };
    assert!(GATE.decide(GATE.version(), ok));
    let v = GATE.ticket().unwrap();
    rt.reduced = true;
    rt.tick(v, 1., 1., 0);
    assert_eq!(rt.next_poll(), IDLE_INTERVAL);
    rt.drag = true;
    assert_eq!(rt.next_poll(), FRAME_INTERVAL);
    rt.drag = false;
    let press = Kind::Key(Key {
        down: true,
        scan: 30,
        vk: 65,
        ..Default::default()
    });
    input::send(press, false);
    rt.tick(v, 1., 1., input::queued());
    assert!(rt.pet.bubble.is_some() && rt.keyframe.is_some());
    assert_eq!(rt.next_poll(), FRAME_INTERVAL);
    let pixels = rt.keyframe.as_ref().unwrap().px.clone();
    // A replacement mapping uses the current name, never duplicate old entries.
    let mut gestures = Config::builtin();
    gestures.settings.labs.pet.enabled = true;
    let mut scope = gestures
        .scopes
        .into_iter()
        .find(|s| !s.bindings.is_empty())
        .unwrap();
    scope.bindings.truncate(1);
    gestures.scopes = vec![scope];
    let binding = &mut gestures.scopes[0].bindings[0];
    binding.name_key = None;
    binding.disabled = false;
    binding.draft = false;
    binding.hide_label = false;
    binding.pattern = vec![mousetroke_core::schema::Step::Trace {
        points: vec![0, 0, 50, 0],
    }];
    let action = binding.action.clone();
    for name in ["first", "renamed"] {
        gestures.scopes[0].bindings[0].name = name.into();
        input::refresh_actions(&gestures);
        input::gesture(&action);
        let Kind::Gesture(g) = input::pop().unwrap().kind else {
            panic!("gesture missing")
        };
        assert_eq!(
            g.name
                .into_iter()
                .take_while(|c| *c != '\0')
                .collect::<String>(),
            name
        );
    }
    gestures.scopes.clear();
    input::refresh_actions(&gestures);
    input::gesture(&action);
    assert_eq!(input::queued(), 0);
    assert_eq!(GATE.ticket(), Some(v));
    let mut next = rt.cfg.clone();
    next.keyviz.opacity = 35;
    next.pet.show_keys = false;
    assert!(!rt.apply_settings(next));
    rt.tick(v, 1., 1., 0);
    assert!(rt.key_dirty && rt.pet_dirty);
    assert!(pixels != rt.keyframe.as_ref().unwrap().px);
    assert!(rt.pet.bubble.is_none() && rt.pet.held.len() == 1);
    let mut next = rt.cfg.clone();
    next.pet.position = "custom".into();
    next.pet.offset = [55, 77];
    next.pet.display = "aux".into();
    // Echo of a position already applied by the drag owner.
    rt.cfg.pet.clone_from(&next.pet);
    assert!(!rt.apply_settings(next.clone()));
    rt.tick(v, 1., 1., 0);
    assert!(rt.valid());
    next.pet.position = "top_left".into();
    next.pet.offset = [0, 0];
    next.pet.display.clear();
    assert!(!rt.apply_settings(next.clone()));
    assert_eq!(rt.cfg.pet.position, "top_left");
    input::send(press, false);
    next.keyviz.mode = KeyvizMode::Shortcuts;
    assert!(rt.apply_settings(next.clone()));
    assert!(GATE.ticket().is_none() && rt.keyframe.is_none() && rt.pet.held.is_empty());
    assert!(GATE.decide(GATE.version(), ok));
    rt.tick(GATE.ticket().unwrap(), 1., 1., input::queued());
    assert!(rt.pet.held.is_empty() && rt.model.rows.is_empty());
    next.pet.key_mode = Some(KeyvizMode::All);
    assert!(rt.apply_settings(next.clone()));
    assert!(GATE.decide(GATE.version(), ok));
    input::send(press, false);
    rt.tick(GATE.ticket().unwrap(), 1., 1., input::queued());
    assert!(rt.pet.held.iter().any(|press| press.code == "KeyA"));
    assert!(rt.pet.bubble.is_none() && rt.keyframe.is_none());
    next.pet.key_mode = Some(KeyvizMode::Shortcuts);
    assert!(rt.apply_settings(next.clone()));
    assert!(rt.pet.held.is_empty());
    assert!(GATE.decide(GATE.version(), ok));
    next.excluded_apps.push("private".into());
    assert!(rt.apply_settings(next));
    assert!(GATE.ticket().is_none() && !rt.valid());
    input::stop();
}
