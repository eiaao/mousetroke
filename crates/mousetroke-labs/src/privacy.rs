//! The version and disposition are one atomic word: a late answer cannot
//! authorize a different focus, nor can an old frame survive pause/resume.
use std::sync::atomic::{AtomicU64, Ordering::*};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u64)]
pub enum State {
    Unknown,
    Allowed,
    Paused,
    Password,
}

/// Only Active grants access to input. Both other visible poses are input-free.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Presentation {
    Hidden,
    Idle(u64),
    Covered(u64),
    Active(u64),
}

#[derive(Default, Clone, Copy)]
pub struct Signals {
    pub password: Option<bool>,
    pub locked: bool,
    pub excluded: bool,
    pub fullscreen: bool,
    pub gestures_paused: bool,
    pub labs_paused: bool,
}
impl Signals {
    pub fn state(self) -> State {
        if self.locked
            || self.excluded
            || self.fullscreen
            || self.gestures_paused
            || self.labs_paused
        {
            State::Paused
        } else if self.password == Some(true) {
            State::Password
        } else if self.password == Some(false) {
            State::Allowed
        } else {
            State::Unknown
        }
    }
}
pub struct Gate(AtomicU64);
impl Default for Gate {
    fn default() -> Self {
        Self::new()
    }
}
impl Gate {
    pub const fn new() -> Self {
        Self(AtomicU64::new(0))
    }
    pub fn version(&self) -> u64 {
        self.0.load(Acquire)
    }
    pub fn ticket(&self) -> Option<u64> {
        let v = self.version();
        (v & 3 == State::Allowed as u64).then_some(v)
    }
    pub fn accepts(&self, version: u64) -> bool {
        self.ticket() == Some(version)
    }
    /// A cached password probe permits only the covered pose, never input.
    pub fn covered(&self, version: u64) -> bool {
        version & 3 == State::Password as u64 && self.version() == version
    }
    pub fn invalidate(&self) {
        let _ = self
            .0
            .fetch_update(AcqRel, Acquire, |v| Some((v & !3).wrapping_add(4)));
    }
    pub fn decide(&self, version: u64, s: Signals) -> bool {
        matches!(self.resolve(version, s), Presentation::Active(_))
    }
    /// Return the generation committed by this probe. A change to Unknown
    /// advances it just like a change to Allowed. Reading the old version as
    /// the idle ticket would hide the entire window for one probe cycle.
    pub fn resolve(&self, version: u64, s: Signals) -> Presentation {
        let state = s.state();
        let next = if version & 3 == state as u64 {
            version
        } else {
            (version & !3).wrapping_add(4) | state as u64
        };
        match self.0.compare_exchange(version, next, AcqRel, Acquire) {
            Err(_) => Presentation::Hidden,
            Ok(_) => match state {
                State::Allowed => Presentation::Active(next),
                State::Unknown => Presentation::Idle(next),
                State::Password => Presentation::Covered(next),
                State::Paused => Presentation::Hidden,
            },
        }
    }
}
pub fn excluded(list: &[String], app: &str) -> bool {
    fn normalized(s: &str) -> String {
        let s = s
            .trim()
            .trim_end_matches('/')
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or("")
            .to_lowercase();
        s.trim_end_matches(".exe")
            .trim_end_matches(".app")
            .to_string()
    }
    let app = normalized(app);
    list.iter().any(|n| {
        let n = normalized(n);
        !n.is_empty() && (n == app || app.strip_suffix(&n).is_some_and(|s| s.ends_with('.')))
    })
}
