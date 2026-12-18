use crate::{
    assets,
    input::{Gesture, Key},
};
use mousetroke_core::schema::PetSettings;
use serde::Deserialize;
use std::{collections::BTreeMap, sync::OnceLock};
#[derive(Deserialize)]
pub struct Layouts {
    pub layouts: BTreeMap<String, Layout>,
    pub keycaps: BTreeMap<String, BTreeMap<String, String>>,
}
#[derive(Deserialize)]
pub struct Layout {
    pub bounds: [f32; 4],
    pub units: [f32; 2],
    pub keys: Vec<Cap>,
}
#[derive(Deserialize)]
pub struct Cap(pub String, pub f32, pub f32, pub f32, pub f32, pub String);
pub fn layouts() -> &'static Layouts {
    static DATA: OnceLock<Layouts> = OnceLock::new();
    DATA.get_or_init(|| serde_json::from_slice(assets::LAYOUTS).expect("built-in layouts"))
}
impl Layout {
    pub fn rect(&self, k: &Cap) -> [f32; 4] {
        let [x, y, w, h] = self.bounds;
        let (u, v) = (w / self.units[0], h / self.units[1]);
        [x + u * k.1, y + v * k.2, u * k.3, v * k.4]
    }
    pub fn center(&self, code: &str) -> Option<[f32; 2]> {
        let k = self.keys.iter().find(|k| k.0 == code)?;
        let [x, y, w, h] = self.rect(k);
        Some([x + w / 2., y + h / 2. - 0.25])
    }
}
/// Platform-independent location IDs, including the two different Enter keys.
pub fn physical(k: Key, mac: bool) -> Option<String> {
    let scan = k.scan;
    if !mac && matches!(k.vk, 0xe5 | 0xe7) {
        return None;
    }
    if !mac && k.vk == 0x13 {
        return Some("Pause".into());
    }
    if !mac && k.extended {
        return Some(
            match scan {
                28 => "NumpadEnter",
                29 => "ControlRight",
                53 => "NumpadDivide",
                55 => "PrintScreen",
                56 => "AltRight",
                69 => "NumLock",
                71 => "Home",
                72 => "ArrowUp",
                73 => "PageUp",
                75 => "ArrowLeft",
                77 => "ArrowRight",
                79 => "End",
                80 => "ArrowDown",
                81 => "PageDown",
                82 => "Insert",
                83 => "Delete",
                91 => "MetaLeft",
                92 => "MetaRight",
                93 => "ContextMenu",
                _ => return None,
            }
            .into(),
        );
    }
    if !mac && (0x70..=0x87).contains(&k.vk) {
        return Some(format!("F{}", k.vk - 0x6f));
    }
    let codes = if mac {
        "KeyA KeyS KeyD KeyF KeyH KeyG KeyZ KeyX KeyC KeyV IntlBackslash KeyB KeyQ KeyW KeyE KeyR KeyY KeyT Digit1 Digit2 Digit3 Digit4 Digit6 Digit5 Equal Digit9 Digit7 Minus Digit8 Digit0 BracketRight KeyO KeyU BracketLeft KeyI KeyP Enter KeyL KeyJ Quote KeyK Semicolon Backslash Comma Slash KeyN KeyM Period Tab Space Backquote Backspace _ Escape MetaRight MetaLeft ShiftLeft CapsLock AltLeft ControlLeft ShiftRight AltRight ControlRight Fn F17 NumpadDecimal _ NumpadMultiply _ NumpadAdd _ NumLock _ _ _ NumpadDivide NumpadEnter _ NumpadSubtract F18 F19 _ Numpad0 Numpad1 Numpad2 Numpad3 Numpad4 Numpad5 Numpad6 Numpad7 F20 Numpad8 Numpad9 _ _ _ F5 F6 F7 F3 F8 F9 _ F11 _ F13 F16 F14 _ F10 _ F12 _ F15 Insert Home PageUp Delete F4 End F2 PageDown F1 ArrowLeft ArrowRight ArrowDown ArrowUp"
    } else {
        "_ Escape Digit1 Digit2 Digit3 Digit4 Digit5 Digit6 Digit7 Digit8 Digit9 Digit0 Minus Equal Backspace Tab KeyQ KeyW KeyE KeyR KeyT KeyY KeyU KeyI KeyO KeyP BracketLeft BracketRight Enter ControlLeft KeyA KeyS KeyD KeyF KeyG KeyH KeyJ KeyK KeyL Semicolon Quote Backquote ShiftLeft Backslash KeyZ KeyX KeyC KeyV KeyB KeyN KeyM Comma Period Slash ShiftRight NumpadMultiply AltLeft Space CapsLock F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 NumLock ScrollLock Numpad7 Numpad8 Numpad9 NumpadSubtract Numpad4 Numpad5 Numpad6 NumpadAdd Numpad1 Numpad2 Numpad3 Numpad0 NumpadDecimal _ _ IntlBackslash F11 F12"
    };
    codes
        .split_ascii_whitespace()
        .nth(scan as usize)
        .filter(|s| *s != "_")
        .map(String::from)
}
pub fn legend(code: &str, lang: &str, mac: bool) -> String {
    if mac {
        if code.starts_with("Meta") {
            return "⌘".into();
        }
        if code.starts_with("Alt") {
            return "⌥".into();
        }
    }
    layouts()
        .keycaps
        .get(lang)
        .unwrap_or(&layouts().keycaps["us"])
        .get(code)
        .cloned()
        .unwrap_or_else(|| code.to_string())
}
pub fn label(code: &str, cap: &str) -> String {
    match code {
        "Space" => "Space".into(),
        "Enter" => "Enter".into(),
        "Backspace" => "Backspace".into(),
        "Escape" => "Esc".into(),
        "CapsLock" => "Caps Lock".into(),
        "NumpadEnter" => "Num Enter".into(),
        _ if code.starts_with("Numpad") => format!("Num {cap}"),
        _ => cap.into(),
    }
}
/// The first six poses follow the original illustration sheet. Cover is
/// driven exclusively by the focus probe, never by typing speed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mood {
    #[default]
    Idle,
    Tap,
    Focus,
    Combo,
    Bonus,
    Sleep,
    Cover,
}

/// Only the nine most recent press times can affect a threshold. No text
/// or key identities are used. Dropping the Pet also clears the cooldown.
#[derive(Default)]
pub struct Typing {
    next_hand: usize,
    times: [u64; 9],
    count: usize,
    focus_until: u64,
    combo_until: u64,
    bonus: Option<u64>,
    awake_at: u64,
}

impl Typing {
    pub fn wake(&mut self, now: u64) {
        self.awake_at = now;
    }

    fn press(&mut self, now: u64) {
        self.wake(now);
        self.times.rotate_right(1);
        self.times[0] = now;
        self.count = (self.count + 1).min(self.times.len());
        let rate = self.times[..self.count]
            .iter()
            .take_while(|&&at| now.saturating_sub(at) < 1000)
            .count();
        // Re-evaluate speed on a press, with a 380 ms grace period when it
        // falls. A pause holds the last expression until the return to idle.
        if rate >= 3 {
            self.focus_until = self.times[2] + 1380;
        }
        if rate >= 6 {
            self.combo_until = self.times[5] + 1380;
        }
        if rate >= 9 && self.bonus.is_none_or(|at| now.saturating_sub(at) >= 8000) {
            self.bonus = Some(now);
        }
    }

    pub fn mood(&self, now: u64) -> Mood {
        if now.saturating_sub(self.awake_at) >= 20_000 {
            Mood::Sleep
        } else if self.count == 0 || now.saturating_sub(self.times[0]) >= 1500 {
            Mood::Idle
        } else if self.bonus.is_some_and(|at| now.saturating_sub(at) < 1200) {
            Mood::Bonus
        } else if self.bonus.is_some_and(|at| self.times[0] <= at + 300) {
            // If typing stopped at the burst, go straight from fatigue to idle.
            Mood::Idle
        } else if self.times[0] < self.combo_until {
            Mood::Combo
        } else if self.times[0] < self.focus_until {
            Mood::Focus
        } else {
            Mood::Tap
        }
    }
}

pub struct Bubble {
    pub text: String,
    pub until: u64,
    // Keep the originating key after the hand has returned. Gestures have no key.
    pub key: Option<String>,
}

#[derive(Default)]
pub struct Pet {
    pub typing: Typing,
    pub covered: bool,
    pub num: bool,
    pub iso: bool,
    pub held: Vec<Press>,
    pub bubble: Option<Bubble>,
    pub click_until: u64,
    pub wheel_until: u64,
    pub gesture: Option<(Gesture, u64)>,
}
pub struct Press {
    pub code: String,
    tap: Option<[f32; 2]>,
    down: bool,
    pub start: u64,
    pub up: u64,
    pub(crate) travel_ms: u64,
    from: Option<[f32; 2]>,
}
impl Press {
    pub(crate) fn center(&self, layout: &Layout) -> Option<[f32; 2]> {
        self.tap.or_else(|| layout.center(&self.code))
    }
}
impl Pet {
    pub(crate) fn mood(&self, now: u64) -> Mood {
        if self.covered {
            Mood::Cover
        } else {
            self.typing.mood(now)
        }
    }

    pub(crate) fn is_pressed(&self, code: &str) -> bool {
        self.held.iter().any(|p| p.down && p.code == code)
    }
    // A covered key carries timing only. No physical code, hand, layout
    // inference, highlight, or key-up timing can identify the original key.
    pub(crate) fn anonymous_tap(&mut self, now: u64) {
        self.typing.press(now);
        let target = [[360., 355.], [523., 355.]][self.typing.next_hand];
        self.typing.next_hand ^= 1;
        self.held.retain(|p| p.tap != Some(target));
        self.held.push(Press {
            code: String::new(),
            tap: Some(target),
            down: false,
            start: now,
            up: now + 155,
            travel_ms: 95,
            from: None,
        });
    }
    pub fn layout(&self, cfg: &PetSettings) -> &'static Layout {
        let size = match cfg.layout.as_str() {
            "auto" if self.num => "100",
            "auto" => "tkl",
            value => value,
        };
        let shape = match cfg.enter.as_str() {
            "auto" if self.iso => "iso",
            "auto" => "ansi",
            value => value,
        };
        layouts()
            .layouts
            .get(&format!("{size}-{shape}"))
            .unwrap_or(&layouts().layouts["tkl-ansi"])
    }
    pub fn key(&mut self, now: u64, cfg: &PetSettings, code: &str, k: Key) {
        if k.down {
            self.num |= code.starts_with("Numpad");
            self.iso |= code == "IntlBackslash"
        }
        let layout = self.layout(cfg);
        let Some([x, _]) = layout.center(code) else {
            return;
        };
        if let Some(p) = self.held.iter_mut().find(|p| p.code == code) {
            if !k.down {
                p.down = false;
                p.up = now + 215;
                return;
            }
            if k.repeat {
                p.up = now + 8000;
                return;
            }
        }
        if k.down && !k.repeat {
            self.typing.press(now);
            // When typing in a burst, lift from the last key instead of
            // teleporting to the resting position between every pair.
            let from = self
                .held
                .iter()
                .rev()
                .filter_map(|p| p.center(layout).map(|point| (p, point)))
                .find(|(_, point)| hand(point[0]) == hand(x))
                .filter(|(p, _)| now >= p.start + 70 && now <= p.up)
                .map(|(_, [x, y])| [x, y - 25.]);
            // A long sideways move needs more time than the usual tap.
            // Leave a visible contact frame even for an immediate key-up.
            let distance = (x - [411., 502.][hand(x)]).abs();
            let travel_ms = if distance > 140. && crate::render::moves_with_keys(&cfg.character) {
                95 + (((distance - 140.) * 0.6) as u64).min(85)
            } else {
                95
            };
            self.held.retain(|p| p.code != code);
            self.held.push(Press {
                code: code.into(),
                tap: None,
                down: true,
                start: now,
                up: now + 8000,
                travel_ms,
                from,
            });
        }
    }
    pub fn tick(&mut self, now: u64) {
        self.held.retain(|p| now < p.up + p.travel_ms);
        if self.bubble.as_ref().is_some_and(|b| now >= b.until) {
            self.bubble = None
        }
        if self.gesture.is_some_and(|(_, t)| now >= t + 1050) {
            self.gesture = None
        }
    }
    pub fn paw(
        &self,
        layout: &Layout,
        side: usize,
        now: u64,
        rest: [f32; 2],
        reduce: bool,
    ) -> [f32; 2] {
        if side == 0 && self.click_until > now {
            return [126., 329.];
        }
        self.reach(layout, side, now, rest, reduce).0
    }
    // Return the extension as well as the target so the torso can share a
    // two-handed reach without snapping when one hand lifts.
    pub(crate) fn reach(
        &self,
        layout: &Layout,
        side: usize,
        now: u64,
        rest: [f32; 2],
        reduce: bool,
    ) -> ([f32; 2], f32) {
        if side == 0 && self.click_until > now {
            let left = (self.click_until - now).min(290);
            let f = (left.min(290 - left) as f32 / 95.).min(1.);
            let s = f * f * (3. - 2. * f);
            return (
                [
                    rest[0] + (126. - rest[0]) * s,
                    rest[1] + (329. - rest[1]) * s,
                ],
                s,
            );
        }
        let Some((p, [x, y])) = self
            .held
            .iter()
            .rev()
            .filter_map(|p| p.center(layout).map(|v| (p, v)))
            .find(|(_, v)| hand(v[0]) == side)
        else {
            return (rest, 0.);
        };
        if reduce {
            return if now < p.up {
                ([x, y - 25.], 1.)
            } else {
                (rest, 0.)
            };
        }
        let releasing = now >= p.up;
        let f = if releasing {
            1. - ((now - p.up) as f32 / p.travel_ms as f32).min(1.)
        } else {
            (now.saturating_sub(p.start) as f32 / p.travel_ms as f32).min(1.)
        };
        let s = f * f * (3. - 2. * f);
        let from = if releasing { None } else { p.from };
        let [x0, y0] = from.unwrap_or(rest);
        let lift = 12. * (s * std::f32::consts::PI).sin();
        (
            [x0 + (x - x0) * s, y0 + (y - 25. - y0) * s - lift],
            if from.is_some() { 1. } else { s },
        )
    }
}
pub fn hand(x: f32) -> usize {
    usize::from(x >= 385.)
}
