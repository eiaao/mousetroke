//! Worker-owned model. The input queue carries only ephemeral events.
use crate::{
    controls,
    input::{self, Kind, GATE},
    keyviz::{modifier, Keyviz},
    pet::{self, Bubble, Pet},
    render::{self, Caps, Frame, Skin},
};
use mousetroke_core::schema::{KeyvizMode, LabsSettings, PetSettings};
use std::{
    sync::atomic::Ordering::Acquire,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Unchanged,
    Update,
    Restart,
}

pub fn classify(old: &LabsSettings, next: &LabsSettings) -> Change {
    let (a, b) = (&old.pet, &next.pet);
    if old.keyviz.enabled != next.keyviz.enabled
        || a.enabled != b.enabled
        || (b.enabled
            && (a.character != b.character
                || a.board != b.board
                || a.mouse != b.mouse
                || a.pad != b.pad))
    {
        Change::Restart
    } else if old == next {
        Change::Unchanged
    } else {
        // A position edit needs to reach the owner. It will already match
        // the owner's live coordinates if it came from a completed drag.
        Change::Update
    }
}

pub const FRAME_INTERVAL: Duration = Duration::from_millis(34);
pub const IDLE_INTERVAL: Duration = Duration::from_millis(250);

pub struct Runtime {
    pub cfg: LabsSettings,
    pub model: Keyviz,
    pub pet: Pet,
    pub skin: Option<Skin>,
    pub keyframe: Option<Frame>,
    pub caps: Caps,
    pub reduced: bool,
    pub drag: bool,
    /// The focused window is a web page whose password fields are not checked.
    pub unchecked: bool,
    pub key_dirty: bool,
    pub pet_dirty: bool,
    mac: bool,
    version: u64,
    start: Instant,
    last_pet: u64,
    key_scale: f32,
    blink: bool,
    drag_drawn: bool,
    idle_dirty: bool,
    redraw: bool,
}
impl Runtime {
    pub fn new(cfg: LabsSettings, mac: bool) -> Self {
        Self {
            cfg,
            model: Keyviz::default(),
            pet: Pet::default(),
            skin: None,
            keyframe: None,
            caps: Caps::new(),
            reduced: false,
            drag: false,
            unchecked: false,
            key_dirty: true,
            pet_dirty: true,
            mac,
            version: 0,
            start: Instant::now(),
            last_pet: 0,
            key_scale: 0.,
            blink: false,
            drag_drawn: false,
            idle_dirty: true,
            redraw: false,
        }
    }

    /// Whether any surface shows ordinary characters.
    pub fn every_key(&self) -> bool {
        let cfg = &self.cfg;
        cfg.keyviz.enabled && cfg.keyviz.mode == KeyvizMode::All
            || cfg.pet.enabled && !controls::hidden() && cfg.pet_key_mode() == KeyvizMode::All
    }

    /// Called on the window owner. Returns true when the previous focus
    /// authorization and any visible input must be revoked before a probe.
    pub fn apply_settings(&mut self, next: LabsSettings) -> bool {
        if self.cfg == next {
            return false;
        }
        let old = &self.cfg;
        let revoke = old.keyviz.mode != next.keyviz.mode
            || old.pet_key_mode() != next.pet_key_mode()
            || old.excluded_apps != next.excluded_apps;
        if old.keyviz != next.keyviz {
            self.key_scale = 0.;
            if old.keyviz.clicks != next.keyviz.clicks || old.keyviz.wheel != next.keyviz.wheel {
                self.model.rows.clear();
                self.keyframe = None;
            }
            let remove = self
                .model
                .rows
                .len()
                .saturating_sub(next.keyviz.rows.clamp(1, 6) as usize);
            self.model.rows.drain(..remove);
        }
        let (a, b) = (&old.pet, &next.pet);
        if a.show_keys && !b.show_keys && self.pet.bubble.as_ref().is_some_and(|b| b.key.is_some())
        {
            self.pet.bubble = None;
        }
        if a.show_mouse && !b.show_mouse {
            self.pet.click_until = 0;
            self.pet.wheel_until = 0;
        }
        if a.show_mouse != b.show_mouse || a.show_pad != b.show_pad || a.legends != b.legends {
            self.skin = None;
        }
        self.redraw |= a != b;
        self.idle_dirty |= self.redraw;
        self.cfg = next;
        if revoke {
            GATE.invalidate();
            self.clear();
        }
        revoke
    }

    /// The worker can sleep between visible changes. Keep the short blink
    /// window reachable even when a full idle interval would skip it.
    pub fn next_poll(&self) -> Duration {
        if self.version == 0 && !self.drag {
            if self.cfg.pet.enabled
                && !controls::hidden()
                && self
                    .skin
                    .as_ref()
                    .is_some_and(|s| s.mood_needs_frame(&self.pet, 0, self.reduced))
            {
                return FRAME_INTERVAL;
            }
            return IDLE_INTERVAL;
        }
        let now = self.start.elapsed().as_millis() as u64;
        if self.drag
            || self.keyframe.is_some()
            || !self.pet.held.is_empty()
            || self.pet.gesture.is_some()
            || self.pet.bubble.is_some()
            || self.pet.click_until > self.last_pet
            || self.pet.wheel_until > self.last_pet
            || self.blink
            || self.redraw
            || self
                .skin
                .as_ref()
                .is_some_and(|s| s.mood_needs_frame(&self.pet, now, self.reduced))
        {
            return FRAME_INTERVAL;
        }
        if !self.reduced && self.skin.as_ref().is_some_and(Skin::blinks) {
            return Duration::from_millis(5080u64.saturating_sub(now % 5200))
                .clamp(FRAME_INTERVAL, IDLE_INTERVAL);
        }
        IDLE_INTERVAL
    }
    pub fn clear(&mut self) {
        self.model = Keyviz::default();
        self.keyframe = None;
        self.pet.covered = false;
        if self.version != 0 {
            self.clear_pet();
        }
        self.version = 0;
    }
    fn clear_pet(&mut self) {
        self.pet = Pet {
            num: self.pet.num,
            iso: self.pet.iso,
            ..Pet::default()
        };
        if let Some(skin) = &mut self.skin {
            skin.clear();
        }
        self.idle_dirty = true;
    }
    /// A known, non-excluded app can have no focused control. Render only
    /// the resting pose, without granting an input ticket or processing input.
    pub fn idle(&mut self, scale: f32) {
        self.passive(scale, false);
    }
    /// No input ticket is issued in a password field. Animate only from
    /// the clean resting pose, never from a screenshot of the last key.
    pub fn covered(&mut self, scale: f32) {
        self.passive(scale, true);
    }
    fn passive(&mut self, scale: f32, covered: bool) {
        self.clear();
        // Discard stale work from the preceding focus without inspecting it.
        for _ in 0..input::queued() {
            input::pop();
        }
        self.pet_dirty = false;
        if self.cfg.pet.enabled && !controls::hidden() {
            let now = self.start.elapsed().as_millis() as u64;
            self.pet.covered = covered;
            self.pet.typing.wake(now);
            self.draw_pet(now, scale, self.idle_dirty);
            self.idle_dirty = false;
        }
    }
    pub fn update_caps(&mut self, caps: Caps) {
        if self.caps != caps {
            self.caps = caps;
            self.skin = None
        }
    }
    // The bubble follows the pet. Only the independent text overlay writes rows.
    fn key(&mut self, at: u64, code: &str, cap: &str, k: input::Key, show_pet: bool) -> bool {
        let fresh = self.model.track_key(at, code, k);
        let label = || pet::label(code, cap);
        let text = if fresh && self.cfg.keyviz.enabled {
            self.model
                .display_key(&self.cfg.keyviz, at, code, &label(), self.mac)
        } else {
            None
        };
        let overlay = text.is_some();
        if !show_pet {
            return overlay;
        }
        let mode = self.cfg.pet_key_mode();
        let all = mode == KeyvizMode::All;
        let disclosed = fresh && self.model.allows(mode, code, self.mac);
        // A release or repeat may only affect a key we actually showed.
        // Otherwise a later anonymous tap could extend a previous shortcut.
        if !all && !disclosed && !((!k.down || k.repeat) && self.pet.is_pressed(code)) {
            if k.down && !k.repeat && modifier(code).is_none() {
                self.pet.anonymous_tap(at);
            }
            return overlay;
        }
        if disclosed && self.cfg.pet.show_keys {
            self.pet.bubble = Some(Bubble {
                text: text.unwrap_or_else(|| self.model.chord(&label(), self.mac)),
                until: at + 8000,
                key: Some(code.to_owned()),
            });
        } else if let Some(bubble) = self
            .pet
            .bubble
            .as_mut()
            .filter(|b| b.key.as_deref() == Some(code))
        {
            // Keep the cue for 500 ms after the cap's 215 ms release.
            bubble.until = at + if k.down { 8000 } else { 715 };
        }
        if disclosed && !all {
            // Shift or a composition modifier alone must not reveal a position.
            for name in self.model.held_modifiers() {
                if !self.pet.is_pressed(name) {
                    self.pet.key(at, &self.cfg.pet, name, k);
                }
            }
        }
        self.pet.key(at, &self.cfg.pet, code, k);
        overlay
    }
    pub fn tick(&mut self, version: u64, key_scale: f32, pet_scale: f32, checked: usize) {
        let resumed = self.version != version;
        if resumed {
            self.clear();
            self.version = version
        }
        self.model.unchecked = self.unchecked;
        let now = self.start.elapsed().as_millis() as u64;
        let show_pet = self.cfg.pet.enabled && !controls::hidden();
        if resumed || self.skin.is_none() {
            self.pet.typing.wake(now);
        }
        let mut change = std::mem::take(&mut self.redraw);
        let mut key_change = false;
        // Keys typed in a web page wait for the browser before they get here.
        let limit = if self.unchecked { 500 } else { 250 };
        for _ in 0..checked.min(256) {
            let Some(e) = input::pop() else { break };
            if e.version != version || !GATE.accepts(version) || e.at.elapsed().as_millis() > limit
            {
                // This may be the release of a modifier. Do not let the next
                // letter pass as a shortcut.
                self.model.release_all();
                continue;
            }
            let at = (e.at.saturating_duration_since(self.start).as_millis() as u64).min(now);
            match e.kind {
                Kind::Key(k) => {
                    let Some(code) = pet::physical(k, self.mac) else {
                        continue;
                    };
                    let cap = self
                        .caps
                        .get(&code)
                        .cloned()
                        .unwrap_or_else(|| pet::legend(&code, "us", self.mac));
                    if cap.is_empty() && code != "Space" {
                        continue;
                    }
                    key_change |= self.key(at, &code, &cap, k, show_pet);
                }
                Kind::Wheel(delta) => {
                    key_change |= self.cfg.keyviz.wheel;
                    self.model
                        .mouse(&self.cfg.keyviz, at, None, delta > 0, self.mac);
                    if show_pet {
                        self.pet.typing.wake(at);
                        if self.cfg.pet.show_mouse {
                            self.pet.wheel_until = at + 220;
                        }
                    }
                }
                Kind::Button(b, true) => {
                    key_change |= self.cfg.keyviz.clicks;
                    self.model
                        .mouse(&self.cfg.keyviz, at, Some(b), true, self.mac);
                    if show_pet {
                        self.pet.typing.wake(at);
                        if self.cfg.pet.show_mouse {
                            self.pet.click_until = at + 290;
                        }
                    }
                }
                Kind::Gesture(g) if show_pet => {
                    self.pet.gesture = Some((g, at));
                    let name: String = g.name.into_iter().take_while(|ch| *ch != '\0').collect();
                    self.pet.bubble = (!name.is_empty()).then_some(Bubble {
                        text: name,
                        until: at + 1050,
                        key: None,
                    });
                }
                _ => continue,
            }
            change = true;
        }
        self.key_dirty = false;
        self.pet_dirty = false;
        let key = &self.cfg.keyviz;
        let before = self.model.rows.len();
        self.model.expire(now, key);
        let fade = self.model.rows.iter().any(|r| r.alpha(now, key) < 255);
        // The platform schedules ticks no faster than 30 Hz. Key-up and
        // filtered events need no new key window bitmap.
        if key.enabled
            && (key_change
                || fade
                || before != self.model.rows.len()
                || self.key_scale != key_scale)
        {
            self.key_scale = key_scale;
            self.key_dirty = true;
            self.keyframe = (!self.model.rows.is_empty())
                .then(|| render::keys(&self.model, key, now, key_scale));
        }
        if !show_pet {
            if self.skin.take().is_some() {
                self.clear_pet();
            }
            return;
        }
        self.draw_pet(now, pet_scale, resumed || change);
    }
    fn draw_pet(&mut self, now: u64, pet_scale: f32, change: bool) {
        let blink = self.version != 0
            && !self.reduced
            && now % 5200 >= 5080
            && self.skin.as_ref().is_some_and(Skin::blinks);
        let mood_needs_frame = self
            .skin
            .as_ref()
            .is_some_and(|skin| skin.mood_needs_frame(&self.pet, now, self.reduced));
        let anim = self.pet.held.iter().any(|p| {
            self.last_pet < p.start + p.travel_ms.max(145)
                || now >= p.up && self.last_pet < p.up + p.travel_ms
        }) || self.pet.gesture.is_some()
            || self.pet.click_until > self.last_pet
                && (self.pet.click_until <= now
                    || self.skin.as_ref().is_some_and(Skin::has_typing_poses))
            || self.pet.wheel_until > self.last_pet && self.pet.wheel_until <= now
            || self.pet.bubble.as_ref().is_some_and(|b| b.until <= now);
        let layout = self.pet.layout(&self.cfg.pet);
        let width = (pet_width(&self.cfg.pet) as f32 * pet_scale).clamp(120., 1600.) as u32;
        let rebuild = !self.skin.as_ref().is_some_and(|s| s.matches(layout, width));
        if rebuild
            || change
            || anim
            || mood_needs_frame
            || blink != self.blink
            || self.drag_drawn != self.drag
        {
            self.pet.tick(now);
            if rebuild {
                let manual = Caps::new();
                self.skin = Some(Skin::new(
                    &self.cfg.pet,
                    layout,
                    width,
                    if self.cfg.pet.legends == "auto" {
                        &self.caps
                    } else {
                        &manual
                    },
                    self.mac,
                ));
            }
            self.skin
                .as_mut()
                .unwrap()
                .draw(&self.pet, now, blink, self.reduced, self.drag);
            self.last_pet = now;
            self.blink = blink;
            self.drag_drawn = self.drag;
            self.pet_dirty = true;
        }
    }
    pub fn valid(&self) -> bool {
        GATE.accepts(self.version) && !input::PAUSED.load(Acquire)
    }
}

#[cfg(test)]
mod tests;

pub fn pet_width(c: &PetSettings) -> i32 {
    [230, 322, 460][c.size.min(2) as usize]
}
pub fn place(
    area: [i32; 4],
    size: [i32; 2],
    position: &str,
    offset: [i32; 2],
    cursor: [i32; 2],
    scale: f32,
) -> [i32; 2] {
    let [left, top, right, bottom] = area;
    let [w, h] = size;
    let margin = (16. * scale) as i32;
    let (x, y) = match position {
        "bottom_center" => (left + (right - left - w) / 2, bottom - h - margin),
        "follow" => (cursor[0] + margin, cursor[1] + margin),
        "custom" => (
            left.saturating_add((offset[0] as f32 * scale) as i32),
            top.saturating_add((offset[1] as f32 * scale) as i32),
        ),
        _ => (
            if position.ends_with("right") {
                right - w - margin
            } else {
                left + margin
            },
            if position.starts_with("top") {
                top + margin
            } else {
                bottom - h - margin
            },
        ),
    };
    [
        x.clamp(left, (right - w).max(left)),
        y.clamp(top, (bottom - h).max(top)),
    ]
}
