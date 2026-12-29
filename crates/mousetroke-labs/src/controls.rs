//! Pet-only commands. Visibility is session state. Edits are merged with
//! the latest disk configuration so they never replace other Labs options.
use crate::{input, render};
use mousetroke_core::{
    i18n::t,
    schema::{Config, PetSettings},
};
use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering::*},
    time::{Duration, Instant},
};

static HIDDEN: AtomicBool = AtomicBool::new(false);
static PET_ENABLED: AtomicBool = AtomicBool::new(false);

pub fn configure(enabled: bool) {
    PET_ENABLED.store(enabled, Release);
    if !enabled {
        HIDDEN.store(false, Release);
    }
}
pub fn enabled() -> bool {
    PET_ENABLED.load(Acquire)
}
pub fn hidden() -> bool {
    HIDDEN.load(Acquire)
}
pub fn toggle_hidden() {
    // Keys taken while the pet was hidden were not checked for it.
    input::GATE.invalidate();
    HIDDEN.fetch_xor(true, AcqRel);
    input::MOVE.store(false, Release);
}
pub fn visibility_label() -> &'static str {
    t(if hidden() {
        "labs.show_pet"
    } else {
        "labs.hide_pet"
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Character(&'static str),
    Board(&'static str),
    Keys,
    ShowMouse,
    ShowPad,
    Hide,
    Disable,
}
/// Each category opens its own native submenu. Keep command IDs stable
/// across the Windows popup and the macOS NSMenuItem tag callbacks.
pub struct Choice {
    pub command: Command,
    pub label: &'static str,
    pub group: Option<&'static str>,
}
pub fn menu() -> Vec<Choice> {
    let mut items = Vec::new();
    for (series, key) in [
        ("dolls", "labs.dolls"),
        ("variants", "labs.variants"),
        ("cats", "labs.cats"),
        ("dogs", "labs.dogs"),
        ("friends", "labs.friends"),
    ] {
        items.extend(
            render::characters()
                .filter(|c| c.2 == series)
                .map(|(id, name, _)| Choice {
                    command: Command::Character(id),
                    label: t(name),
                    group: Some(t(key)),
                }),
        );
    }
    items.extend(render::boards().map(|(id, name)| Choice {
        command: Command::Board(id),
        label: t(name),
        group: Some(t("labs.board")),
    }));
    for (command, key) in [
        (Command::Keys, "labs.show_keys"),
        (Command::ShowMouse, "labs.show_mouse"),
        (Command::ShowPad, "labs.show_pad"),
        (Command::Hide, "labs.hide_pet"),
        (Command::Disable, "labs.disable_pet"),
    ] {
        items.push(Choice {
            command,
            label: t(key),
            group: None,
        });
    }
    items
}

fn edit(path: &Path, change: impl FnOnce(&mut PetSettings)) -> Result<(), String> {
    let mut latest = Config::load(path)?;
    let pet = &mut latest.settings.labs.pet;
    if pet.enabled {
        change(pet);
        latest.save_live(path)?;
    }
    Ok(())
}

impl Command {
    pub fn checked(self, cfg: &PetSettings) -> bool {
        match self {
            Self::Character(id) => cfg.character == id,
            Self::Board(id) => cfg.board == id,
            Self::Keys => cfg.show_keys,
            Self::ShowMouse => cfg.show_mouse,
            Self::ShowPad => cfg.show_pad,
            _ => false,
        }
    }
    pub fn apply(self, path: &Path) -> Result<(), String> {
        if self == Self::Hide {
            HIDDEN.store(true, Release);
            input::MOVE.store(false, Release);
            return Ok(());
        }
        edit(path, |pet| match self {
            Self::Character(id) => pet.character = id.into(),
            Self::Board(id) => pet.board = id.into(),
            Self::Keys => pet.show_keys = !pet.show_keys,
            Self::ShowMouse => pet.show_mouse = !pet.show_mouse,
            Self::ShowPad => pet.show_pad = !pet.show_pad,
            Self::Disable => pet.enabled = false,
            Self::Hide => unreachable!(),
        })
    }
}

#[derive(Default)]
pub struct Drag {
    until: Option<Instant>,
    grab: Option<Grab>,
}
struct Grab {
    // Only the placement. A settings reload during the grab must survive a cancel.
    original: (String, String, [i32; 2]),
    start: [i32; 2],
    delta: [f32; 2],
    moved: bool,
}

pub struct Pointer<'a> {
    pub cursor: [i32; 2],
    pub display: &'a str,
    pub area: [i32; 4],
    pub scale: f32,
    pub down: bool,
    pub escape: bool,
}

impl Drag {
    pub fn active(&self) -> bool {
        self.until.is_some() || self.grab.is_some()
    }
    pub fn cancel(&mut self, pet: &mut PetSettings) {
        self.until = None;
        if let Some(g) = self.grab.take() {
            (pet.position, pet.display, pet.offset) = g.original;
        }
    }
    pub fn press(&mut self, pet: &PetSettings, origin: [i32; 2], local: [i32; 2], scale: f32) {
        if self.grab.is_none() && (!pet.click_through || self.until.is_some()) {
            self.grab = Some(Grab {
                original: (pet.position.clone(), pet.display.clone(), pet.offset),
                start: std::array::from_fn(|i| origin[i] + local[i]),
                delta: local.map(|d| d as f32 / scale),
                moved: false,
            });
        }
    }
    /// Returns true only on a completed drag. A click never converts a
    /// corner anchor to a custom position. Keep the grab offset in DIPs.
    pub fn update(&mut self, pet: &mut PetSettings, p: Pointer<'_>, now: Instant) -> bool {
        if input::MOVE.swap(false, AcqRel) {
            self.until = Some(now + Duration::from_secs(10));
        }
        if p.escape || self.until.is_some_and(|end| now >= end) {
            self.cancel(pet);
            return false;
        }
        let Some(g) = &mut self.grab else {
            return false;
        };
        g.moved |= (0..2).any(|i| p.cursor[i].abs_diff(g.start[i]) >= 3);
        if g.moved {
            pet.position = "custom".into();
            if pet.display != p.display {
                pet.display = p.display.to_owned();
            }
            pet.offset = std::array::from_fn(|i| {
                ((p.cursor[i] - p.area[i]) as f32 / p.scale - g.delta[i]).round() as i32
            });
        }
        if p.down {
            self.until = Some(now + Duration::from_secs(10));
            false
        } else {
            self.until = None;
            self.grab.take().is_some_and(|g| g.moved)
        }
    }
}
pub fn save_position(path: &Path, pos: &PetSettings) -> Result<(), String> {
    edit(path, |pet| {
        pet.position.clone_from(&pos.position);
        pet.display.clone_from(&pos.display);
        pet.offset = pos.offset;
    })
}
