use mousetroke_core::{
    i18n::t,
    schema::{KeyvizMode as Mode, KeyvizSettings, MouseButton},
};
use std::collections::BTreeMap;

#[derive(Clone)]
pub struct Row {
    pub text: String,
    pub count: u32,
    pub at: u64,
    wheel: bool,
    released: Option<u64>,
}
impl Row {
    pub fn alpha(&self, now: u64, cfg: &KeyvizSettings) -> u8 {
        let elapsed = now.saturating_sub(self.at + cfg.hold_ms.clamp(200, 10000) as u64);
        ((150 - elapsed.min(150)) * 255 / 150) as u8
    }
    pub fn label(&self) -> String {
        if self.count > 1 {
            format!("{} ×{}", self.text, self.count)
        } else {
            self.text.clone()
        }
    }
}
#[derive(Default)]
pub struct Keyviz {
    pub rows: Vec<Row>,
    held: BTreeMap<String, u64>,
    /// The focus may be a password field nobody checked (web pages on
    /// Windows). Never show a chord which can type a character.
    pub(crate) unchecked: bool,
    last_code: String,
}
pub(crate) fn modifier(code: &str) -> Option<usize> {
    ["Control", "Alt", "Shift", "Meta"]
        .iter()
        .position(|m| code.starts_with(m))
}
fn control(code: &str) -> bool {
    matches!(
        code,
        "Escape"
            | "Tab"
            | "Enter"
            | "NumpadEnter"
            | "Backspace"
            | "Home"
            | "End"
            | "PageUp"
            | "PageDown"
            | "Insert"
            | "Delete"
            | "CapsLock"
            | "NumLock"
            | "PrintScreen"
            | "ScrollLock"
            | "Pause"
            | "ContextMenu"
    ) || code.starts_with("Arrow")
        || code
            .strip_prefix('F')
            .and_then(|s| s.parse::<u8>().ok())
            .is_some_and(|n| (1..=24).contains(&n))
}
impl Keyviz {
    pub(crate) fn held_modifiers(&self) -> impl Iterator<Item = &str> {
        self.held
            .keys()
            .map(String::as_str)
            .filter(|code| modifier(code).is_some())
    }

    fn mods(&self) -> [bool; 4] {
        let mut result = [false; 4];
        for m in self.held.keys().filter_map(|s| modifier(s)) {
            result[m] = true
        }
        result
    }
    pub(crate) fn chord(&self, label: &str, mac: bool) -> String {
        let keys = if mac {
            ["⌃", "⌥", "⇧", "⌘"]
        } else {
            ["Ctrl+", "Alt+", "Shift+", "Win+"]
        };
        let mut s = String::new();
        for (m, on) in self.mods().into_iter().enumerate() {
            if on {
                s.push_str(keys[m])
            }
        }
        s.push_str(label);
        s
    }
    pub fn expire(&mut self, now: u64, cfg: &KeyvizSettings) {
        self.held.retain(|_, when| now.saturating_sub(*when) < 8000);
        self.rows.retain(|r| r.alpha(now, cfg) > 0)
    }
    pub fn key(
        &mut self,
        cfg: &KeyvizSettings,
        now: u64,
        code: &str,
        label: &str,
        key: crate::input::Key,
        mac: bool,
    ) -> Option<String> {
        if !self.track_key(now, code, key) {
            return None;
        }
        self.display_key(cfg, now, code, label, mac)
    }
    // Update the physical key state once, even if only the pet is visible.
    pub(crate) fn track_key(&mut self, now: u64, code: &str, key: crate::input::Key) -> bool {
        if !key.down {
            if self.held.remove(code).is_some() && self.last_code == code {
                if let Some(last) = self.rows.last_mut() {
                    last.released = Some(now)
                }
            }
            return false;
        }
        let held = self.held.insert(code.to_owned(), now).is_some();
        !held && !key.repeat && modifier(code).is_none()
    }
    pub(crate) fn release_all(&mut self) {
        self.held.clear();
    }
    /// AltGr, Ctrl+Alt (the same thing on many layouts) and Alt+numpad codes.
    /// The Ctrl which Windows adds to AltGr has no usable scan code, so the
    /// right Alt counts on its own.
    fn types_character(&self, code: &str) -> bool {
        let [ctrl, alt, ..] = self.mods();
        !control(code)
            && (self.held.contains_key("AltRight") || alt && (ctrl || code.starts_with("Numpad")))
    }
    pub(crate) fn allows(&self, mode: Mode, code: &str, mac: bool) -> bool {
        let [ctrl, alt, _, meta] = self.mods();
        if self.unchecked && mode != Mode::All && self.types_character(code) {
            return false;
        }
        let composed = if mac {
            alt && !ctrl && !meta
        } else {
            self.held.contains_key("AltRight") && ctrl
        };
        mode == Mode::All
            || ((!composed || control(code))
                && (ctrl || alt || meta || mode == Mode::Controls && control(code)))
    }
    pub(crate) fn display_key(
        &mut self,
        cfg: &KeyvizSettings,
        now: u64,
        code: &str,
        label: &str,
        mac: bool,
    ) -> Option<String> {
        if label.is_empty() || !self.allows(cfg.mode, code, mac) {
            return None;
        }
        let text = self.chord(label, mac);
        self.add(cfg, now, code, text.clone(), false);
        Some(text)
    }
    pub fn mouse(
        &mut self,
        cfg: &KeyvizSettings,
        now: u64,
        btn: Option<MouseButton>,
        down: bool,
        mac: bool,
    ) {
        let label = match btn {
            Some(_) if !cfg.clicks => return,
            None if !cfg.wheel => return,
            Some(MouseButton::Left) => t("button.left"),
            Some(MouseButton::Middle) => t("button.middle"),
            Some(MouseButton::Right) => t("button.right"),
            Some(MouseButton::X1) => "X1",
            Some(MouseButton::X2) => "X2",
            None if down => t("labs.down"),
            None => t("labs.up"),
        };
        self.add(cfg, now, "", self.chord(label, mac), btn.is_none());
    }
    fn add(&mut self, cfg: &KeyvizSettings, now: u64, code: &str, text: String, wheel: bool) {
        if let Some(last) = self.rows.last_mut() {
            let merge = if wheel {
                now.saturating_sub(last.at) <= 180
            } else {
                cfg.collapse
                    && last
                        .released
                        .is_some_and(|up| now.saturating_sub(up) <= 450)
            };
            if last.text == text && last.wheel == wheel && merge {
                last.at = now;
                last.count = last.count.saturating_add(1);
                last.released = None;
                return;
            }
        }
        self.last_code = code.to_owned();
        self.rows.push(Row {
            text,
            count: 1,
            at: now,
            wheel,
            released: None,
        });
        if self.rows.len() > cfg.rows.clamp(1, 6) as usize {
            self.rows.remove(0);
        }
    }
}
