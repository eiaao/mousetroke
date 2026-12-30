use super::*;
use crate::{input::Key, pet::Mood};

fn runtime(character: &str, mode: KeyvizMode, mac: bool) -> Runtime {
    let mut cfg = LabsSettings::default();
    cfg.pet.enabled = true;
    cfg.pet.character = character.into();
    cfg.keyviz.enabled = true;
    cfg.keyviz.mode = mode;
    Runtime::new(cfg, mac)
}

fn send(rt: &mut Runtime, name: &str, at: u64, down: bool) -> bool {
    let cap = pet::legend(name, "us", rt.mac);
    rt.key(
        at,
        name,
        &cap,
        Key {
            down,
            ..Default::default()
        },
        true,
    )
}

#[test]
fn actual_pet_keys_work_without_text_or_bubbles() {
    let mut rt = runtime("claude", KeyvizMode::Shortcuts, false);
    rt.cfg.keyviz.enabled = false;
    rt.cfg.pet.key_mode = Some(KeyvizMode::All);
    rt.cfg.pet.show_keys = false;
    assert!(!send(&mut rt, "KeyA", 100, true));
    assert!(rt.pet.is_pressed("KeyA"));
    assert!(rt.model.rows.is_empty() && rt.pet.bubble.is_none());
    rt.draw_pet(245, 1., true);
    let frame = &rt.skin.as_ref().unwrap().frame;
    assert!(frame.px.contains(&0xff18c8ff));
    assert_eq!(frame.labels.len(), frame.legends);
}

#[test]
fn pet_and_text_filter_the_same_input_independently() {
    use KeyvizMode::*;
    for text in [Shortcuts, Controls, All] {
        for pet in [Shortcuts, Controls, All] {
            for code in ["KeyA", "Escape", "KeyC"] {
                let mut rt = runtime("niangao-cat", text, false);
                rt.cfg.pet.key_mode = Some(pet);
                if code == "KeyC" {
                    send(&mut rt, "ControlLeft", 80, true);
                }
                let allows = |mode| match code {
                    "KeyA" => mode == All,
                    "Escape" => mode != Shortcuts,
                    _ => true,
                };
                assert_eq!(send(&mut rt, code, 100, true), allows(text));
                assert_eq!(!rt.model.rows.is_empty(), allows(text));
                assert_eq!(rt.pet.is_pressed(code), allows(pet));
                assert_eq!(rt.pet.bubble.is_some(), allows(pet));
                if !allows(pet) {
                    assert!(rt.pet.held.iter().all(|p| p.code.is_empty()));
                }
            }
        }
    }
}

#[test]
fn one_enter_keeps_one_bubble_in_place_through_reach_and_return() {
    let mut rt = runtime("claude", KeyvizMode::Controls, false);
    assert!(send(&mut rt, "Enter", 100, true));
    let mut positions = Vec::new();
    for now in (100..849).step_by(34) {
        if now == 134 {
            assert!(!send(&mut rt, "Enter", now, false));
        }
        rt.draw_pet(now, 1., now <= 134);
        let frame = &rt.skin.as_ref().unwrap().frame;
        let labels = &frame.labels[frame.legends..];
        assert_eq!(labels.len(), 1);
        assert_eq!(labels[0].text, "Enter");
        positions.push((labels[0].x, labels[0].y));
    }
    positions.dedup();
    assert_eq!(positions.len(), 1, "bubble moved: {positions:?}");
    assert!(positions[0].0 < pet_width(&rt.cfg.pet) / 2);
    assert_eq!(rt.model.rows.len(), 1);
    assert_eq!(rt.model.rows[0].count, 1);
    assert!(rt.pet.held.is_empty());
    rt.draw_pet(849, 1., false);
    let frame = &rt.skin.as_ref().unwrap().frame;
    assert_eq!(frame.labels.len(), frame.legends);
}

#[test]
fn bubble_side_follows_the_announced_key_and_respects_stationary_pets() {
    for (character, reduced, reaches) in [
        ("claude", false, true),
        ("claude", true, false),
        ("niangao-cat", false, false),
    ] {
        let mut rt = runtime(character, KeyvizMode::Controls, false);
        rt.reduced = reduced;
        send(&mut rt, "ControlLeft", 10, true);
        send(&mut rt, "NumpadEnter", 20, true);
        send(&mut rt, "NumpadEnter", 40, false);
        send(&mut rt, "ControlLeft", 50, false);
        for now in [50, 210, 525] {
            rt.draw_pet(now, 1., true);
            let frame = &rt.skin.as_ref().unwrap().frame;
            let label = &frame.labels[frame.legends];
            assert_eq!(label.text, "Ctrl+Num Enter");
            assert_eq!(label.x < frame.w as i32 / 2, reaches);
        }
        // A new cue is allowed to choose the opposite side before the old timeout.
        send(&mut rt, "Escape", 550, true);
        rt.draw_pet(550, 1., true);
        let frame = &rt.skin.as_ref().unwrap().frame;
        assert_eq!(frame.labels.len(), frame.legends + 1);
        assert_eq!(frame.labels[frame.legends].text, "Esc");
        assert!(frame.labels[frame.legends].x > frame.w as i32 / 2);
    }
}

#[test]
fn same_rhythm_produces_identical_anonymous_frames_for_different_keys() {
    for character in ["niangao-cat", "claude"] {
        let mut a = runtime(character, KeyvizMode::Shortcuts, false);
        let mut b = runtime(character, KeyvizMode::Controls, true);
        for (i, (left, right)) in [
            ("KeyA", "KeyP"),
            ("Digit7", "Numpad5"),
            ("KeyT", "Slash"),
            ("IntlBackslash", "KeyK"),
            ("KeyO", "KeyB"),
            ("Space", "Digit5"),
            ("KeyC", "KeyX"),
            ("KeyN", "KeyY"),
            ("KeyQ", "KeyZ"),
        ]
        .into_iter()
        .enumerate()
        {
            let t = 1000 + i as u64 * 100;
            assert!(!send(&mut a, left, t, true));
            assert!(!send(&mut b, right, t, true));
            send(&mut a, left, t + 5, false);
            send(&mut b, right, t + 71, false);
            for rt in [&mut a, &mut b] {
                assert!(rt.pet.held.iter().all(|p| p.code.is_empty()));
                let center = rt
                    .pet
                    .held
                    .last()
                    .unwrap()
                    .center(rt.pet.layout(&rt.cfg.pet))
                    .unwrap();
                assert_eq!(pet::hand(center[0]), i % 2);
                assert!(!rt.pet.num && !rt.pet.iso);
                assert!(rt.pet.bubble.is_none() && rt.model.rows.is_empty());
                rt.draw_pet(t + 98, 1., true);
            }
            let f = &a.skin.as_ref().unwrap().frame;
            let g = &b.skin.as_ref().unwrap().frame;
            assert!(f.px == g.px);
            assert_eq!(f.labels.len(), f.legends);
            assert_eq!(g.labels.len(), g.legends);
            assert!(!f.px.contains(&0xff18c8ff));
        }
        assert_eq!(a.pet.typing.mood(1820), Mood::Bonus);
        assert_eq!(b.pet.typing.mood(1820), Mood::Bonus);
    }
}

#[test]
fn only_allowed_keys_and_chords_reach_the_physical_keyboard() {
    for mode in [KeyvizMode::Shortcuts, KeyvizMode::Controls, KeyvizMode::All] {
        let mut rt = runtime("niangao-cat", mode, false);
        let all = mode == KeyvizMode::All;
        assert_eq!(send(&mut rt, "KeyA", 100, true), all);
        assert_eq!(rt.pet.is_pressed("KeyA"), all);
        assert_eq!(rt.pet.bubble.is_some(), all);
        send(&mut rt, "KeyA", 115, false);
        let controls = mode != KeyvizMode::Shortcuts;
        assert_eq!(send(&mut rt, "Escape", 500, true), controls);
        assert_eq!(rt.pet.is_pressed("Escape"), controls);
        send(&mut rt, "Escape", 520, false);
        send(&mut rt, "ControlLeft", 600, true);
        assert_eq!(rt.pet.is_pressed("ControlLeft"), all);
        assert!(send(&mut rt, "KeyC", 620, true));
        assert!(rt.pet.is_pressed("ControlLeft") && rt.pet.is_pressed("KeyC"));
        assert_eq!(rt.pet.bubble.as_ref().unwrap().text, "Ctrl+C");
        send(&mut rt, "KeyC", 650, false);
        send(&mut rt, "ControlLeft", 660, false);
        if !all {
            send(&mut rt, "KeyC", 700, true);
            send(&mut rt, "KeyC", 740, false);
            assert_eq!(rt.pet.bubble.as_ref().unwrap().until, 650 + 715);
            assert_eq!(
                rt.pet.held.iter().find(|p| p.code == "KeyC").unwrap().up,
                650 + 215
            );
        }
    }
}

#[test]
fn composition_modifiers_do_not_reveal_ordinary_characters() {
    for mac in [true, false] {
        let mut rt = runtime("niangao-cat", KeyvizMode::Shortcuts, mac);
        if !mac {
            send(&mut rt, "ControlLeft", 20, true);
        }
        send(&mut rt, "AltRight", 30, true);
        assert!(!send(&mut rt, "KeyQ", 40, true));
        assert!(rt.pet.bubble.is_none());
        assert_eq!(rt.pet.held.len(), 1);
        assert!(rt.pet.held[0].code.is_empty());
    }
}

#[test]
fn unchecked_pages_never_show_a_chord_which_types_a_character() {
    use KeyvizMode::*;
    let shown = |mode, unchecked, keys: &[&str]| {
        let mut rt = runtime("claude", mode, false);
        rt.model.unchecked = unchecked;
        for (i, key) in keys.iter().enumerate() {
            send(&mut rt, key, 100 + i as u64, true);
        }
        let code = keys.last().unwrap();
        let row = rt.model.rows.last().map(|r| r.text.clone());
        assert_eq!(row.is_some(), rt.pet.is_pressed(code));
        assert_eq!(row.is_some(), rt.pet.bubble.is_some());
        row
    };
    for mode in [Shortcuts, Controls] {
        for keys in [
            &["KeyQ"][..],
            &["Digit2"],
            &["Slash"],
            &["Space"],
            &["Numpad1"],
            &["ShiftLeft", "KeyQ"],
            // Windows sends AltGr as an unusable Ctrl plus the right Alt.
            &["AltRight", "KeyQ"],
            &["ControlLeft", "AltRight", "KeyQ"],
            &["ControlLeft", "AltLeft", "KeyQ"],
            &["AltLeft", "Numpad1"],
        ] {
            assert_eq!(shown(mode, true, keys), None, "{mode:?} {keys:?}");
        }
        for keys in [
            &["ControlLeft", "KeyV"][..],
            &["AltLeft", "KeyF"],
            &["MetaLeft", "KeyE"],
            &["ControlLeft", "AltLeft", "Delete"],
        ] {
            assert!(shown(mode, true, keys).is_some(), "{mode:?} {keys:?}");
        }
        // Other windows keep showing these chords.
        assert!(shown(mode, false, &["ControlLeft", "AltLeft", "KeyQ"]).is_some());
    }
    assert!(shown(Shortcuts, true, &["Backspace"]).is_none());
    assert!(shown(Controls, true, &["Backspace"]).is_some());
}
