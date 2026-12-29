use mousetroke_core::schema::{KeyvizMode::*, KeyvizSettings, PetSettings, Settings};
use mousetroke_labs::{
    input::Key,
    keyviz::Keyviz,
    pet::*,
    privacy::*,
    render::{Caps, Skin},
    runtime::place,
};
fn key(down: bool) -> Key {
    Key {
        down,
        ..Key::default()
    }
}
#[test]
fn filters_and_chords() {
    for mode in [Shortcuts, Controls, All] {
        let cfg = KeyvizSettings {
            mode,
            rows: 2,
            ..Default::default()
        };
        let mut m = Keyviz::default();
        assert_eq!(
            m.key(&cfg, 0, "KeyA", "A", key(true), false).is_some(),
            mode == All
        );
        assert_eq!(
            m.key(&cfg, 10, "CapsLock", "Caps Lock", key(true), false)
                .is_some(),
            mode != Shortcuts
        );
        assert_eq!(
            m.key(&cfg, 20, "ControlLeft", "Ctrl", key(true), false),
            None
        );
        assert_eq!(
            m.key(&cfg, 25, "KeyC", "C", key(true), false).as_deref(),
            Some("Ctrl+C")
        );
        m.key(&cfg, 30, "KeyC", "C", key(false), false);
        m.key(&cfg, 50, "KeyV", "V", key(true), false);
        assert_eq!(m.rows.last().unwrap().text, "Ctrl+V");
        assert_eq!(m.rows[m.rows.len() - 2].text, "Ctrl+C");
        m.key(&cfg, 60, "AltRight", "AltGr", key(true), false);
        assert_eq!(
            m.key(&cfg, 70, "KeyQ", "Q", key(true), false).is_some(),
            mode == All
        )
    }
    let mut m = Keyviz::default();
    let cfg = KeyvizSettings::default();
    for code in ["MetaLeft", "ShiftLeft", "AltLeft", "ControlLeft"] {
        m.key(&cfg, 0, code, "", key(true), true);
    }
    assert_eq!(
        m.key(&cfg, 2, "KeyT", "T", key(true), true).as_deref(),
        Some("⌃⌥⇧⌘T")
    );
}
#[test]
fn repeats_fade_and_wheel() {
    let c = KeyvizSettings {
        mode: All,
        rows: 2,
        wheel: true,
        ..Default::default()
    };
    let mut m = Keyviz::default();
    for at in [0, 150, 300] {
        m.key(&c, at, "KeyA", "A", key(true), false);
        m.key(
            &c,
            at + 10,
            "KeyA",
            "A",
            Key {
                repeat: true,
                ..key(true)
            },
            false,
        );
        m.key(&c, at + 20, "KeyA", "A", key(false), false);
    }
    assert_eq!(m.rows[0].label(), "A ×3");
    assert_eq!(m.rows[0].alpha(1500, &c), 255);
    assert_eq!(m.rows[0].alpha(1575, &c), 127);
    m.expire(1650, &c);
    assert!(m.rows.is_empty());
    for (at, d) in [(1700, true), (1850, true), (1880, false)] {
        m.mouse(&c, at, None, d, false)
    }
    assert_eq!(m.rows.len(), 2);
    assert_eq!(m.rows[0].count, 2);
    m.mouse(&c, 2100, None, false, false);
    assert_eq!(m.rows.len(), 2);
    assert_eq!(m.rows[0].count, 1);
}
#[test]
fn a_missed_focus_probe_drops_input_without_a_hidden_frame() {
    let g = Gate::new();
    let normal = Signals {
        password: Some(false),
        ..Signals::default()
    };
    for _ in 0..100 {
        let Presentation::Active(active) = g.resolve(g.version(), normal) else {
            panic!("normal focus must allow input");
        };
        let Presentation::Idle(idle) = g.resolve(active, Signals::default()) else {
            panic!("a missed probe must go straight to a clean idle frame");
        };
        assert_ne!(idle, active);
        assert_eq!(idle, g.version());
        assert_eq!(g.ticket(), None);
        assert_eq!(
            g.resolve(idle, Signals::default()),
            Presentation::Idle(idle)
        );
        assert_eq!(g.resolve(active, normal), Presentation::Hidden);
        assert_eq!(g.resolve(active, Signals::default()), Presentation::Hidden);
        assert_eq!(g.ticket(), None);
    }
}

#[test]
fn unknown_drops_and_stale_cannot_authorize() {
    let g = Gate::new();
    let ok = Signals {
        password: Some(false),
        ..Default::default()
    };
    for stop in [
        Signals {
            password: Some(true),
            ..ok
        },
        Signals { locked: true, ..ok },
        Signals {
            fullscreen: true,
            ..ok
        },
        Signals {
            excluded: true,
            ..ok
        },
        Signals {
            gestures_paused: true,
            ..ok
        },
        Signals {
            labs_paused: true,
            ..ok
        },
        Signals::default(),
    ] {
        assert!(g.decide(g.version(), ok));
        let old = g.ticket().unwrap();
        let presentation = g.resolve(old, stop);
        match stop.state() {
            State::Unknown => assert_eq!(presentation, Presentation::Idle(g.version())),
            State::Password => assert_eq!(presentation, Presentation::Covered(g.version())),
            _ => assert_eq!(presentation, Presentation::Hidden),
        }
        assert!(!g.accepts(old));
        assert!(g.ticket().is_none());
        let stale = g.version();
        g.invalidate();
        assert!(g.ticket().is_none());
        assert!(!g.decide(stale, ok));
        assert!(g.decide(g.version(), ok));
        assert!(!g.accepts(old));
    }
    assert!(excluded(&["Terminal".into()], "com.apple.Terminal"));
}
#[test]
fn centered_rows_use_the_work_area_and_keep_existing_preferences() {
    let mut cfg: KeyvizSettings =
        serde_json::from_str(r#"{"mode":"all","position":"bottom_center"}"#).unwrap();
    assert_eq!(cfg.rows, 1);
    let mut model = Keyviz::default();
    model.key(&cfg, 0, "KeyA", "A", key(true), false);
    model.key(&cfg, 10, "Escape", "Escape", key(true), false);
    assert_eq!(model.rows.len(), 1);
    assert_eq!(model.rows[0].text, "Escape");
    cfg.rows = 2;
    model.key(&cfg, 20, "KeyB", "B", key(true), false);
    let frame = mousetroke_labs::render::keys(&model, &cfg, 25, 1.5);
    assert_eq!(frame.labels.len(), 2);
    assert!(frame
        .labels
        .iter()
        .all(|l| (l.x * 2 - frame.w as i32).abs() <= 1));
    let area = [-1800, 20, -200, 920];
    assert_eq!(
        place(area, [400, 100], &cfg.position, [0; 2], [0; 2], 1.5),
        [-1200, 796]
    );
    let pet: PetSettings = serde_json::from_str(r#"{"enabled":true}"#).unwrap();
    assert!(pet.enabled && pet.show_keys && !pet.click_through);
    assert!(pet.show_mouse && pet.show_pad);
    let old: KeyvizSettings = serde_json::from_str(r#"{"rows":4}"#).unwrap();
    assert_eq!(old.rows, 4);
}

#[test]
fn pet_drag_click_cancel_and_scaled_drop() {
    use mousetroke_labs::controls::{Drag, Pointer};
    use std::time::Instant;
    let mut pet = PetSettings::default();
    let mut drag = Drag::default();
    let at = Instant::now();
    let pointer = |cursor, down, escape| Pointer {
        cursor,
        down,
        escape,
        display: "other",
        scale: 2.,
        area: [-1800, 20, -200, 920],
    };
    drag.press(&pet, [20, 30], [80, 60], 1.);
    assert!(!drag.update(&mut pet, pointer([101, 90], false, false), at));
    assert_eq!(pet, PetSettings::default());
    drag.press(&pet, [20, 30], [80, 60], 1.);
    assert!(!drag.update(&mut pet, pointer([-900, 420], true, false), at));
    assert_eq!(pet.offset, [370, 140]);
    // A settings reload during the grab survives the cancel; only placement reverts.
    pet.key_mode = Some(Shortcuts);
    assert!(!drag.update(&mut pet, pointer([-900, 420], true, true), at));
    assert_eq!(pet.key_mode, Some(Shortcuts));
    pet.key_mode = None;
    assert_eq!(pet, PetSettings::default());
    assert!(!drag.active());
    drag.press(&pet, [20, 30], [80, 60], 1.);
    assert!(drag.update(&mut pet, pointer([-900, 420], false, false), at));
    assert_eq!(pet.display, "other");
    assert_eq!(pet.position, "custom");
    assert_eq!(pet.offset, [370, 140]);
    pet.click_through = true;
    drag.press(&pet, [20, 30], [80, 60], 1.);
    assert!(!drag.active());
}

#[test]
fn placement_and_layouts() {
    assert_eq!(layouts().layouts.len(), 12);
    for layout in layouts().layouts.values() {
        let mut codes = std::collections::HashSet::new();
        let mut units = vec![];
        for k in &layout.keys {
            assert!(codes.insert(&k.0));
            assert!(k.1 + k.3 <= layout.units[0] + 0.001 && k.2 + k.4 <= layout.units[1] + 0.001);
            if k.5 == "iso" {
                units.push([k.1, k.2, 1.5, 1.]);
                units.push([k.1 + 0.25, k.2 + 1., 1.25, 1.])
            } else {
                units.push([k.1, k.2, k.3, k.4])
            }
        }
        for (i, [x, y, w, h]) in units.iter().copied().enumerate() {
            for [a, b, u, v] in units[..i].iter().copied() {
                assert!(
                    x + w <= a + 0.001
                        || a + u <= x + 0.001
                        || y + h <= b + 0.001
                        || b + v <= y + 0.001
                )
            }
        }
    }
    assert_eq!(legend("KeyY", "de", false), "Z");
    assert_eq!(legend("KeyZ", "de", false), "Y");
    assert_eq!(
        physical(
            Key {
                scan: 2,
                ..key(true)
            },
            false
        )
        .as_deref(),
        Some("Digit1")
    );
    assert_eq!(
        physical(
            Key {
                scan: 79,
                ..key(true)
            },
            false
        )
        .as_deref(),
        Some("Numpad1")
    );
    assert_eq!(hand(384.), 0);
    assert_eq!(hand(385.), 1);
    assert_eq!(
        place(
            [-1920, 0, 0, 900],
            [200, 100],
            "follow",
            [0; 2],
            [-4, 875],
            1.5
        ),
        [-200, 800]
    );
}
#[test]
fn pet_animates_both_sides() {
    let mut p = Pet::default();
    let c = PetSettings::default();
    assert_eq!(p.layout(&c).keys.len(), 87);
    for k in ["Numpad1", "IntlBackslash", "KeyA", "KeyY"] {
        p.key(0, &c, k, key(true))
    }
    let l = p.layout(&c);
    assert_eq!(l.keys.len(), 105);
    for (i, k) in ["KeyA", "KeyY"].iter().enumerate() {
        let x = p.paw(l, i, 95, [0., 0.], false)[0];
        assert!((x - l.center(k).unwrap()[0]).abs() < 0.01)
    }
    for (id, _, _) in mousetroke_labs::render::characters() {
        let mut skin = Skin::new(
            &PetSettings {
                character: id.into(),
                ..c.clone()
            },
            l,
            322,
            &Caps::default(),
            false,
        );
        skin.draw(&p, 95, false, false, false);
        assert!(skin.frame.px.iter().filter(|p| **p != 0).count() > 8000)
    }
    p.tick(8200);
    assert!(p.held.is_empty());
}
#[test]
fn typing_thresholds_sleep_repeat_and_cooldown() {
    let cfg = PetSettings {
        character: "claude".into(),
        ..Default::default()
    };
    let mut p = Pet::default();
    assert_eq!(p.typing.mood(0), Mood::Idle);
    for (i, mood) in [
        Mood::Tap,
        Mood::Tap,
        Mood::Focus,
        Mood::Focus,
        Mood::Focus,
        Mood::Combo,
        Mood::Combo,
        Mood::Combo,
        Mood::Bonus,
    ]
    .into_iter()
    .enumerate()
    {
        let now = i as u64 * 100;
        p.key(now, &cfg, "KeyA", key(true));
        p.key(now + 1, &cfg, "KeyA", key(false));
        assert_eq!(p.typing.mood(now + 1), mood);
    }
    assert_eq!(p.typing.mood(1999), Mood::Bonus);
    // A finished burst doesn't flash a tapping face for 300 ms.
    assert_eq!(p.typing.mood(2000), Mood::Idle);
    assert_eq!(p.typing.mood(2299), Mood::Idle);
    assert_eq!(p.typing.mood(2300), Mood::Idle);
    for t in 0..9 {
        p.key(2800 + t * 70, &cfg, "KeyA", key(true));
    }
    assert_eq!(p.typing.mood(3400), Mood::Combo);
    assert_eq!(p.typing.mood(4859), Mood::Combo);
    assert_eq!(p.typing.mood(4860), Mood::Idle);
    for t in 0..9 {
        p.key(8000 + t * 100, &cfg, "KeyA", key(true));
    }
    assert_eq!(p.typing.mood(8800), Mood::Bonus);
    assert_eq!(p.typing.mood(28799), Mood::Idle);
    assert_eq!(p.typing.mood(28800), Mood::Sleep);
    p.key(28900, &cfg, "KeyA", key(true));
    for t in 0..15 {
        p.key(
            29000 + t * 40,
            &cfg,
            "KeyA",
            Key {
                repeat: true,
                ..key(true)
            },
        );
    }
    assert_eq!(p.typing.mood(29600), Mood::Tap);
    p.key(29700, &cfg, "KeyS", key(true));
    p.key(29900, &cfg, "KeyD", key(true)); // 28900 is outside [29900 - 999, 29900].
    assert_eq!(p.typing.mood(29900), Mood::Tap);
}

#[test]
fn illustrated_contact_reaches_both_sides_and_clears() {
    for (character, _, series) in mousetroke_labs::render::characters() {
        if !matches!(series, "dolls" | "variants") {
            continue;
        }
        check_illustrated_contact(character);
    }
}

fn check_illustrated_contact(character: &str) {
    let cfg = PetSettings {
        character: character.into(),
        ..Default::default()
    };
    let mut p = Pet {
        num: true,
        ..Pet::default()
    };
    p.key(0, &cfg, "ControlLeft", key(true));
    p.key(0, &cfg, "KeyC", key(true));
    let layout = p.layout(&cfg);
    let mut skin = Skin::new(&cfg, layout, 460, &Caps::new(), false);
    skin.draw(&Pet::default(), 0, false, false, false);
    let rest = skin.frame.px.clone();
    skin.draw(&p, 95, false, false, false);
    let fingertip = |skin: &Skin, code: &str| {
        let [x, y] = layout.center(code).unwrap();
        let row = (y / 2.) as usize - 3;
        let i = row * 460 + (x / 2.) as usize;
        let [a, r, g, b] = skin.frame.px[i].to_be_bytes();
        assert!(
            a > 200 && r > g && g > b,
            "expected a warm fingertip for {character} at {code}, found {a},{r},{g},{b}"
        );
    };
    fingertip(&skin, "ControlLeft");
    fingertip(&skin, "KeyC");
    // The two ends cannot be reached at once. Keep Ctrl illuminated.
    p.key(300, &cfg, "NumpadEnter", key(true));
    skin.draw(&p, 395, false, false, false);
    let moving = skin.frame.px.clone();
    skin.draw(&p, 480, false, false, false);
    assert!(moving != skin.frame.px);
    fingertip(&skin, "NumpadEnter");
    assert!(
        skin.frame.px[..460 * 135]
            .chunks_exact(460)
            .all(|row| row[459] == 0),
        "{character} cropped on the right edge"
    );
    let [x, y] = layout.center("ControlLeft").unwrap();
    assert_eq!(
        skin.frame.px[(y / 2.) as usize * 460 + (x / 2.) as usize],
        0xff18c8ff
    );
    skin.clear();
    assert!(skin.frame.px == rest);
    let mut poses = std::collections::BTreeSet::new();
    for (count, now) in [(0, 0), (1, 95), (3, 95), (6, 95), (9, 95), (0, 20_000)] {
        skin.clear();
        let mut pet = Pet::default();
        for _ in 0..count {
            pet.key(0, &cfg, "KeyH", key(true));
        }
        skin.draw(&pet, now, false, false, false);
        skin.draw(&pet, now + 350, false, false, false);
        assert!(poses.insert(skin.frame.px[..460 * 115].to_vec()));
    }
    // Compare only the portrait. The hands/keys still move on the first frame.
    let face = |skin: &Skin| skin.frame.px[..460 * 105].to_vec();
    skin.clear();
    let mut burst = Pet::default();
    for _ in 0..9 {
        burst.key(0, &cfg, "KeyH", key(true));
    }
    // Keep the torso still while comparing the silhouettes.
    burst.held.clear();
    let idle = face(&skin);
    skin.draw(&burst, 0, false, false, false);
    assert!(face(&skin) == idle);
    skin.draw(&burst, 93, false, false, false);
    let between = face(&skin);
    assert!(between != idle);
    skin.draw(&burst, 200, false, false, false);
    let bonus = face(&skin);
    assert!(bonus != between && bonus != idle);
    // At this size the nod moves the portrait down by up to three pixels.
    // Check every pixel that stays inside both silhouettes through the nod.
    let mut covered = 0;
    for (i, mid) in between.iter().enumerate().skip(3 * 460) {
        if (0..=3).all(|dy| {
            let at = i - dy * 460;
            idle[at] >> 24 == 255 && bonus[at] >> 24 == 255
        }) {
            assert!(mid >> 24 >= 253);
            covered += 1;
        }
    }
    assert!(covered > 5000);
    skin.draw(&burst, 1200, false, false, false);
    skin.draw(&burst, 1260, false, false, false);
    assert!(face(&skin) != idle);
    skin.clear();
    assert!(skin.frame.px == rest);
    skin.draw(&burst, 0, false, true, false);
    let reduced = face(&skin);
    assert!(reduced != idle);
    burst.key(300, &cfg, "KeyA", key(true));
    skin.draw(&burst, 405, false, true, false);
    assert!(face(&skin) == reduced);
    skin.draw(&burst, 405, false, false, false);
    fingertip(&skin, "KeyA");
    burst.key(450, &cfg, "KeyH", key(true));
    skin.draw(&burst, 555, false, false, false);
    assert_eq!(burst.typing.mood(555), Mood::Bonus);
    fingertip(&skin, "KeyH");
}

#[test]
fn portrait_hands_return_to_rest_and_keep_distant_keys_visible() {
    let cfg = PetSettings {
        character: "doubao".into(),
        ..Default::default()
    };
    let mut pet = Pet::default();
    pet.key(0, &cfg, "NumpadEnter", key(true));
    let layout = pet.layout(&cfg);
    let [x, y] = layout.center("NumpadEnter").unwrap();
    for width in [230, 322, 460] {
        let mut skin = Skin::new(&cfg, layout, width, &Caps::default(), false);
        skin.draw(&Pet::default(), 0, false, false, false);
        let rest = skin.frame.px.clone();
        let scale = width as f32 / 920.;
        let index = |x: f32, y: f32| (y * scale) as usize * width as usize + (x * scale) as usize;
        let head = index(0., 260.);
        skin.draw(&pet, 96, false, true, false);
        // Doubao now has a tapping face even in reduced motion. No reaching
        // or torso shift until motion is enabled, even on the furthest keys.
        assert!(skin.frame.px[..head] != rest[..head]);
        let stationary = skin.frame.px[..head].to_vec();
        skin.draw(&pet, 185, false, true, false);
        assert!(skin.frame.px[..head] == stationary);
        assert_eq!(skin.frame.px[index(x, y)], 0xff18c8ff);
        skin.draw(&pet, 185, false, false, false);
        assert!(skin.frame.px[..head] != stationary);
        assert_ne!(skin.frame.px[index(x, y - 20.)], rest[index(x, y - 20.)]);
        let click = Pet {
            click_until: 510,
            ..Default::default()
        };
        skin.draw(&click, 400, false, false, false);
        assert_ne!(skin.frame.px[index(126., 334.)], rest[index(126., 334.)]);
        skin.draw(&Pet::default(), 550, false, false, false);
        skin.draw(&Pet::default(), 800, false, false, false);
        assert!(skin.frame.px == rest);
    }
}

#[test]
fn every_companion_has_six_faces_and_idle_blink() {
    for (id, _, series) in mousetroke_labs::render::characters() {
        if matches!(series, "dolls" | "variants") {
            continue;
        }
        let cfg = PetSettings {
            character: id.into(),
            ..Default::default()
        };
        let mut skin = Skin::new(&cfg, Pet::default().layout(&cfg), 322, &Caps::new(), false);
        let mut faces = std::collections::BTreeSet::new();
        for (n, now, blink) in [
            (0, 0, false),
            (0, 0, true),
            (1, 0, false),
            (3, 0, false),
            (6, 0, false),
            (9, 0, false),
            (0, 20_000, false),
        ] {
            let mut pet = Pet::default();
            for _ in 0..n {
                pet.key(0, &cfg, "KeyH", key(true));
            }
            pet.held.clear();
            skin.clear();
            skin.draw(&pet, now, blink, false, false);
            skin.draw(&pet, now + 350, blink, false, false);
            let face = skin.frame.px[..322 * 90].to_vec();
            assert!(faces.insert(face.clone()), "{id} {n} {now} {blink}");
            if !blink {
                skin.draw(&pet, now, false, true, false);
                assert!(skin.frame.px[..322 * 90] == face);
            }
        }
    }
}
#[test]
fn every_skin_has_usable_layers_and_menu_entries() {
    use mousetroke_labs::{
        assets,
        controls::{menu, Command},
        render,
    };
    use std::collections::BTreeSet;
    let mut ids = BTreeSet::new();
    let items = menu();
    let manifest: serde_json::Value = serde_json::from_slice(assets::MANIFEST).unwrap();
    for category in ["characters", "board", "pad", "mouse"] {
        for item in manifest[category].as_array().unwrap() {
            let id = item["id"].as_str().unwrap();
            assert!(ids.insert(id));
            for file in item["layers"]
                .as_array()
                .unwrap()
                .iter()
                .take(if category == "characters" { 2 } else { 1 })
            {
                let path = file.as_str().unwrap();
                if path.ends_with(".png") {
                    let image = resvg::tiny_skia::Pixmap::decode_png(assets::layer(path)).unwrap();
                    let [x, y, w, h]: [u32; 4] =
                        serde_json::from_value(item["tile"].clone()).unwrap();
                    assert!(w > 0 && h > 0 && x + w <= image.width() && y + h <= image.height());
                } else {
                    assert!(
                        resvg::usvg::Tree::from_data(assets::layer(path), &Default::default(), &Default::default())
                            .is_ok(),
                        "{path}"
                    );
                }
            }
        }
    }
    let mut faces = BTreeSet::new();
    for (id, _, _) in render::characters() {
        let pet = PetSettings {
            character: id.into(),
            ..Default::default()
        };
        let mut skin = Skin::new(&pet, Pet::default().layout(&pet), 230, &Caps::new(), false);
        skin.draw(&Pet::default(), 0, true, false, false);
        assert!(faces.insert(skin.frame.px[..230 * 60].to_vec()), "{id}");
        assert_eq!(
            items
                .iter()
                .filter(|item| item.command == Command::Character(id))
                .count(),
            1
        );
    }
    let mut boards = BTreeSet::new();
    for (id, _) in render::boards() {
        let pet = PetSettings {
            board: id.into(),
            ..Default::default()
        };
        let skin = Skin::new(&pet, Pet::default().layout(&pet), 230, &Caps::new(), false);
        assert!(boards.insert(skin.frame.px[230 * 82..].to_vec()), "{id}");
        assert_eq!(
            items
                .iter()
                .filter(|item| item.command == Command::Board(id))
                .count(),
            1
        );
    }
    assert!(faces.len() >= 27 && boards.len() >= 9);
}

#[test]
fn mouse_and_pad_choices_render_independently() {
    let catalog: serde_json::Value =
        serde_json::from_slice(mousetroke_labs::assets::MANIFEST).unwrap();
    let mice = catalog["mouse"].as_array().unwrap();
    let pads = catalog["pad"].as_array().unwrap();
    assert!(mice.len() >= 7 && pads.len() >= 7);
    let mut combinations = std::collections::BTreeSet::new();
    for mouse in mice {
        for pad in pads {
            let cfg = PetSettings {
                mouse: mouse["id"].as_str().unwrap().into(),
                pad: pad["id"].as_str().unwrap().into(),
                ..Default::default()
            };
            let skin = Skin::new(&cfg, Pet::default().layout(&cfg), 230, &Caps::new(), false);
            let corner: Vec<_> = skin
                .frame
                .px
                .chunks_exact(230)
                .skip(65)
                .flat_map(|line| line[..63].iter().copied())
                .collect();
            assert!(combinations.insert(corner), "{} + {}", cfg.mouse, cfg.pad);
        }
    }
}

#[test]
fn gear_toggles_keep_selections_and_only_hide_their_own_layer() {
    use mousetroke_core::schema::Config;
    use mousetroke_labs::controls::{menu, Command};
    let mut data = Config::default();
    let cfg = &mut data.settings.labs.pet;
    cfg.enabled = true;
    cfg.character = "chatgpt".into();
    cfg.mouse = "lilac-mouse".into();
    cfg.pad = "citrus-pad".into();
    let original = cfg.clone();
    let dir = std::env::temp_dir().join(format!("mousetroke-gear-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("config.json");
    data.save(&path).unwrap();
    let mut layers = std::collections::BTreeSet::new();
    for (cmd, mouse, pad) in [
        (Command::ShowMouse, false, true),
        (Command::ShowPad, false, false),
        (Command::ShowMouse, true, false),
        (Command::ShowPad, true, true),
    ] {
        assert!(menu().iter().any(|item| item.command == cmd));
        cmd.apply(&path).unwrap();
        let p = Config::load(&path).unwrap().settings.labs.pet;
        assert_eq!(Command::ShowMouse.checked(&p), mouse);
        assert_eq!(Command::ShowPad.checked(&p), pad);
        assert_eq!(p.mouse, original.mouse);
        assert_eq!(p.pad, original.pad);
        let pet = Pet::default();
        let mut skin = Skin::new(&p, pet.layout(&p), 460, &Caps::new(), false);
        skin.draw(&pet, 0, false, false, false);
        let gear: Vec<_> = skin
            .frame
            .px
            .chunks_exact(460)
            .skip(130)
            .flat_map(|row| row[..126].iter().copied())
            .collect();
        assert_eq!(gear.iter().any(|pixel| *pixel != 0), mouse || pad);
        assert!(layers.insert(gear));
    }
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn old_settings_roundtrip() {
    let s = serde_json::to_string(&Settings::default()).unwrap();
    assert!(!s.contains("labs"));
    let mut v: Settings = serde_json::from_str(&s).unwrap();
    assert!(!v.labs.pet.enabled && !v.labs.keyviz.enabled);
    assert_eq!(s, serde_json::to_string(&v).unwrap());
    v.labs.pet.enabled = true;
    assert!(serde_json::to_string(&v).unwrap().contains("labs"));
}

#[test]
fn password_is_visible_only_when_no_stronger_privacy_rule_applies() {
    let gate = Gate::new();
    let password = Signals {
        password: Some(true),
        ..Signals::default()
    };
    for blocked in [
        Signals {
            locked: true,
            ..password
        },
        Signals {
            fullscreen: true,
            ..password
        },
        Signals {
            excluded: true,
            ..password
        },
        Signals {
            labs_paused: true,
            ..password
        },
        Signals {
            gestures_paused: true,
            ..password
        },
    ] {
        let Presentation::Covered(v) = gate.resolve(gate.version(), password) else {
            panic!()
        };
        assert!(gate.covered(v) && gate.ticket().is_none());
        assert_eq!(gate.resolve(v, password), Presentation::Covered(v));
        assert_eq!(gate.resolve(v, blocked), Presentation::Hidden);
        assert!(!gate.covered(v) && gate.ticket().is_none());
        assert_eq!(gate.resolve(v, password), Presentation::Hidden);
    }
}

#[test]
fn every_pet_can_cover_its_eyes_and_return_to_rest_without_changing_the_keyboard() {
    for (id, _, _) in mousetroke_labs::render::characters() {
        let cfg = PetSettings {
            character: id.into(),
            ..Default::default()
        };
        let mut p = Pet::default();
        let mut skin = Skin::new(&cfg, p.layout(&cfg), 322, &Caps::new(), false);
        skin.draw(&p, 0, false, false, false);
        let idle = skin.frame.px.clone();
        p.covered = true;
        skin.draw(&p, 20, false, false, false);
        skin.draw(&p, 130, false, false, false);
        let halfway = skin.frame.px.clone();
        skin.draw(&p, 300, false, false, false);
        let covered = skin.frame.px.clone();
        assert!(
            idle != halfway && halfway != covered && idle != covered,
            "{id}"
        );
        assert_eq!(skin.frame.labels.len(), skin.frame.legends);
        assert!(idle[117 * 322..] == covered[117 * 322..], "{id}");
        skin.draw(&p, 30_000, true, false, false);
        assert!(skin.frame.px == covered, "fell asleep or blinked: {id}");
        p.covered = false;
        p.typing.wake(30_000);
        skin.draw(&p, 30_000, false, false, false);
        skin.draw(&p, 30_300, false, false, false);
        assert!(skin.frame.px == idle, "{id}");
        p.covered = true;
        skin.draw(&p, 30_400, false, true, false);
        assert!(skin.frame.px == covered, "reduced motion: {id}");
    }
}

#[test]
fn delayed_focus_never_replays_or_resurrects_frames() {
    use mousetroke_core::schema::Config;
    use mousetroke_labs::{
        input::{self, Kind, GATE},
        runtime::Runtime,
    };
    let mut cfg = Config::default();
    let labs = &mut cfg.settings.labs;
    labs.keyviz.enabled = true;
    labs.keyviz.mode = All;
    labs.pet.enabled = true;
    let mut rt = Runtime::new(labs.clone(), false);
    rt.reduced = true;
    input::start(&cfg);
    let allowed = Signals {
        password: Some(false),
        ..Signals::default()
    };
    let press = Kind::Key(Key {
        scan: 30,
        vk: 65,
        ..key(true)
    });
    input::send(press, false);
    assert_eq!(input::queued(), 0);
    assert!(GATE.decide(GATE.version(), allowed));
    let version = GATE.ticket().unwrap();
    let checked = input::queued();
    input::send(press, false);
    rt.tick(version, 1., 1., checked);
    assert!(rt.keyframe.is_none());
    assert_eq!(input::queued(), 1);
    rt.tick(version, 1., 1., input::queued());
    assert!(rt.keyframe.is_some() && rt.pet.bubble.is_some());
    let base = rt.skin.as_ref().unwrap().frame.w;
    input::send(press, false);
    GATE.invalidate();
    assert!(!rt.valid());
    rt.idle(1.);
    assert!(rt.pet_dirty && rt.keyframe.is_none() && !rt.valid());
    rt.idle(1.);
    assert!(!rt.pet_dirty);
    rt.clear();
    assert!(rt.pet.bubble.is_none() && rt.pet.held.is_empty() && rt.model.rows.is_empty());
    assert!(rt
        .skin
        .as_ref()
        .unwrap()
        .frame
        .labels
        .iter()
        .all(|l| l.y > 60));
    assert!(!GATE.decide(version, allowed));
    assert!(!GATE.decide(
        GATE.version(),
        Signals {
            password: Some(true),
            ..allowed
        }
    ));
    rt.covered(1.);
    assert!(rt.pet.covered && rt.pet_dirty && !rt.valid());
    assert!(rt.pet.held.is_empty() && rt.pet.bubble.is_none() && rt.keyframe.is_none());
    input::send(press, false);
    input::send(Kind::Wheel(120), false);
    assert_eq!(input::queued(), 0);
    rt.covered(1.);
    assert!(!rt.pet_dirty);
    assert!(GATE.decide(GATE.version(), allowed));
    let resumed = GATE.ticket().unwrap();
    rt.tick(resumed, 1., 1., input::queued());
    assert!(rt.valid() && !rt.pet.covered && rt.keyframe.is_none() && rt.pet.held.is_empty());
    rt.tick(resumed, 1., 1., 0);
    assert!(!rt.key_dirty && !rt.pet_dirty);
    rt.tick(resumed, 1.5, 1.5, 0);
    assert!(rt.pet_dirty && rt.skin.as_ref().unwrap().frame.w == base * 3 / 2);
    rt.cfg.pet.show_keys = false;
    input::send(press, false);
    rt.tick(resumed, 1.5, 1.5, input::queued());
    assert!(rt.keyframe.is_some() && !rt.pet.held.is_empty() && rt.pet.bubble.is_none());
    // The hardware mouse can still wake the character and feed the key
    // overlay, but there is nothing to tap or light up on the hidden layer.
    rt.cfg.pet.show_mouse = false;
    rt.cfg.keyviz.clicks = true;
    input::send(
        Kind::Button(mousetroke_core::schema::MouseButton::Left, true),
        false,
    );
    input::send(Kind::Wheel(120), false);
    rt.tick(resumed, 1.5, 1.5, input::queued());
    assert_eq!((rt.pet.click_until, rt.pet.wheel_until), (0, 0));
    assert!(rt.keyframe.is_some());
    rt.cfg.pet.show_mouse = true;
    rt.cfg.pet.show_pad = false;
    input::send(
        Kind::Button(mousetroke_core::schema::MouseButton::Left, true),
        false,
    );
    input::send(Kind::Wheel(120), false);
    rt.tick(resumed, 1.5, 1.5, input::queued());
    assert!(rt.pet.click_until > 0 && rt.pet.wheel_until > 0);
    // Only a waiting key-down asks a browser about its focus.
    input::send(Kind::Wheel(120), false);
    input::send(Kind::Key(key(false)), false);
    assert!(!input::typed());
    input::send(press, false);
    assert!(input::typed());
    rt.tick(resumed, 1.5, 1.5, input::queued());
    assert!(!input::typed());
    for _ in 0..1000 {
        input::send(press, false);
    }
    assert_eq!(input::queued(), 256);
    input::stop();
    assert_eq!(input::queued(), 0);
    assert!(!input::typed());
    assert!(!rt.valid());
}

#[test]
fn mac_and_international_keys() {
    let cfg = KeyvizSettings {
        mode: Controls,
        ..Default::default()
    };
    let mut m = Keyviz::default();
    for (i, name) in ["MetaLeft", "AltLeft", "ShiftRight", "ControlRight"]
        .iter()
        .enumerate()
    {
        assert!(m.key(&cfg, i as u64, name, "", key(true), true).is_none());
    }
    assert_eq!(
        m.key(&cfg, 10, "KeyC", "C", key(true), true).as_deref(),
        Some("⌃⌥⇧⌘C")
    );
    let mut option = Keyviz::default();
    option.key(&cfg, 0, "AltLeft", "", key(true), true);
    assert!(option.key(&cfg, 1, "KeyE", "E", key(true), true).is_none());
    for (scan, expected) in [
        (0, "KeyA"),
        (10, "IntlBackslash"),
        (83, "Numpad1"),
        (123, "ArrowLeft"),
    ] {
        assert_eq!(
            physical(Key { scan, ..key(true) }, true).as_deref(),
            Some(expected)
        );
    }
    for vk in [0xe5, 0xe7] {
        assert!(physical(
            Key {
                vk,
                scan: 30,
                ..key(true)
            },
            false
        )
        .is_none());
    }
    assert_eq!(
        physical(
            Key {
                vk: 0x87,
                scan: 118,
                ..key(true)
            },
            false
        )
        .as_deref(),
        Some("F24")
    );
    assert_eq!(
        physical(
            Key {
                extended: true,
                scan: 28,
                ..key(true)
            },
            false
        )
        .as_deref(),
        Some("NumpadEnter")
    );
}
