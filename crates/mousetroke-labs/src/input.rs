//! One producer fast path per OS callback. No locks, I/O or unbounded channel.
//! Queue storage is allocated before enabling the observer.
use crate::privacy::Gate;
use crossbeam_queue::ArrayQueue;
use mousetroke_core::{
    recognizer::{arrows, Segment},
    schema::{Action, Config, MouseButton, Step},
};
use std::{
    cell::RefCell,
    sync::{
        atomic::{AtomicBool, Ordering::*},
        OnceLock,
    },
    time::Instant,
};
pub static ENABLED: AtomicBool = AtomicBool::new(false);
pub static PAUSED: AtomicBool = AtomicBool::new(false);
pub static MOVE: AtomicBool = AtomicBool::new(false);
pub static GATE: Gate = Gate::new();
static ALLOW: AtomicBool = AtomicBool::new(false);
static QUEUE: OnceLock<ArrayQueue<Event>> = OnceLock::new();
#[derive(Clone, Copy, Default)]
pub struct Key {
    pub vk: u16,
    pub scan: u16,
    pub extended: bool,
    pub down: bool,
    pub repeat: bool,
}
#[derive(Clone, Copy, Default)]
pub struct Gesture {
    pub name: [char; 32],
    pub directions: [char; 16],
}
#[derive(Clone, Copy)]
pub enum Kind {
    Key(Key),
    Button(MouseButton, bool),
    Wheel(i32),
    Gesture(Gesture),
}
pub struct Event {
    pub version: u64,
    pub at: Instant,
    pub kind: Kind,
    pub injected: bool,
}
thread_local! {
 static ACTIONS:RefCell<Vec<(Action,Option<Gesture>)>>=const {RefCell::new(Vec::new())};
}
pub fn start(cfg: &Config) {
    GATE.invalidate();
    QUEUE.get_or_init(|| ArrayQueue::new(256));
    // Only our isolated SendInput tests opt in. Platform code always rejects INJECT_TAG first.
    ALLOW.store(
        std::env::var_os("MOUSETROKE_LABS_ALLOW_INJECTED").is_some_and(|s| s == "1"),
        Relaxed,
    );
    refresh_actions(cfg);
    ENABLED.store(true, Release);
}

/// Refresh on the engine thread. Never reset the input gate or restart an
/// overlay just because a gesture was renamed, rebound, or removed.
pub fn refresh_actions(cfg: &Config) {
    ACTIONS.with_borrow_mut(Vec::clear);
    if cfg.settings.labs.pet.enabled {
        ACTIONS.with_borrow_mut(|actions| {
            for b in cfg.all_bindings().filter(|b| !b.disabled && !b.draft) {
                let mut g = Gesture::default();
                if !b.hide_label {
                    for (dst, c) in g
                        .name
                        .iter_mut()
                        .zip(mousetroke_core::i18n::display_name(&b.name, &b.name_key).chars())
                    {
                        *dst = c
                    }
                }
                let mut segments = Vec::new();
                for step in &b.pattern {
                    if let Step::Trace { points } = step {
                        for pair in points.windows(4).step_by(2).take(16) {
                            segments.push(Segment {
                                x: pair[2].saturating_sub(pair[0]),
                                y: pair[3].saturating_sub(pair[1]),
                            });
                        }
                    }
                }
                for (dst, c) in g
                    .directions
                    .iter_mut()
                    .zip(arrows(&segments).chars().filter(|c| !c.is_whitespace()))
                {
                    *dst = c
                }
                actions.push((b.action.clone(), (!segments.is_empty()).then_some(g)));
            }
        });
    }
}
pub fn stop() {
    ENABLED.store(false, Release);
    GATE.invalidate();
    MOVE.store(false, Release);
    ACTIONS.with_borrow_mut(Vec::clear);
    if let Some(q) = QUEUE.get() {
        while q.pop().is_some() {}
    }
}
pub fn toggle() {
    PAUSED.fetch_xor(true, AcqRel);
    GATE.invalidate()
}
pub fn request_move() {
    MOVE.store(true, Release)
}
/// Snapshot the queue before a focus probe. Events arriving during that
/// probe must wait for the following validation.
pub fn queued() -> usize {
    QUEUE.get().map_or(0, ArrayQueue::len)
}
pub fn pop() -> Option<Event> {
    QUEUE.get()?.pop()
}
pub fn allowed_source(injected: bool) -> bool {
    !injected || ALLOW.load(Relaxed)
}
pub fn send(kind: Kind, injected: bool) {
    if injected && !ALLOW.load(Relaxed) {
        return;
    }
    let Some(version) = GATE.ticket() else { return };
    if let Some(q) = QUEUE.get() {
        let _ = q.push(Event {
            version,
            at: Instant::now(),
            kind,
            injected,
        });
    }
}
/// Host::execute exposes the prepared action, not the binding. Never send its
/// arguments or actual trace points. Ambiguous or transformed actions are skipped.
pub fn gesture(action: &Action) {
    if !ENABLED.load(Relaxed) || GATE.ticket().is_none() {
        return;
    }
    ACTIONS.with_borrow(|actions| {
        let mut hits = actions.iter().filter(|(a, _)| a == action);
        if let Some((_, Some(g))) = hits.next() {
            if hits.next().is_none() {
                send(Kind::Gesture(*g), false)
            }
        }
    });
}
