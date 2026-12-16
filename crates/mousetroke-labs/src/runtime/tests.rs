use super::*;
use crate::{input::Key, pet::Mood};

fn runtime(character: &str, mode: KeyvizMode, mac: bool) -> Runtime {
    let mut cfg = LabsSettings::default();
    cfg.pet.enabled = true;
    cfg.pet.character = character.into();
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
        assert_eq!(rt.pet.bubble.as_ref().unwrap().0, "Ctrl+C");
        send(&mut rt, "KeyC", 650, false);
        send(&mut rt, "ControlLeft", 660, false);
        if !all {
            send(&mut rt, "KeyC", 700, true);
            send(&mut rt, "KeyC", 740, false);
            assert_eq!(rt.pet.bubble.as_ref().unwrap().1, 650 + 715);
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
