//! Handshake between the AX worker and the AppKit owner. There is at most
//! one outstanding probe. A wake during a probe belongs to the NEXT probe.
use crate::runtime::FRAME_INTERVAL;
use std::{
    sync::atomic::{AtomicBool, AtomicU64, Ordering::*},
    thread::{self, Thread},
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Poll {
    stopped: AtomicBool,
    requested: AtomicBool,
    delay_ms: AtomicU64,
}

impl Poll {
    pub fn running(&self) -> bool {
        !self.stopped.load(Acquire)
    }
    pub fn stop(&self, worker: &Thread) {
        self.stopped.store(true, Release);
        worker.unpark();
    }
    pub fn request(&self, worker: &Thread) {
        if !self.requested.swap(true, AcqRel) {
            worker.unpark();
        }
    }
    pub fn begin(&self) {
        self.delay_ms.store(0, Release);
        self.requested.swap(false, AcqRel);
    }
    pub fn complete(&self, worker: &Thread, delay: Duration) {
        self.delay_ms
            .store(delay.as_millis().max(1) as u64, Release);
        worker.unpark();
    }
    fn delay(&self) -> Option<Duration> {
        match self.delay_ms.load(Acquire) {
            0 => None,
            _ if self.requested.load(Acquire) => Some(FRAME_INTERVAL),
            ms => Some(Duration::from_millis(ms)),
        }
    }
    pub fn wait(&self, start: Instant) {
        while self.running() {
            if let Some(delay) = self.delay() {
                let Some(remaining) = delay.checked_sub(start.elapsed()) else {
                    break;
                };
                thread::park_timeout(remaining);
            } else {
                thread::park();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::IDLE_INTERVAL;

    #[test]
    fn wake_during_a_probe_survives_completion_and_idle_wakes_early() {
        let p = Poll::default();
        let worker = thread::current();
        p.begin();
        p.request(&worker);
        assert_eq!(p.delay(), None);
        p.complete(&worker, IDLE_INTERVAL);
        assert_eq!(p.delay(), Some(FRAME_INTERVAL));
        p.begin();
        p.complete(&worker, IDLE_INTERVAL);
        assert_eq!(p.delay(), Some(IDLE_INTERVAL));
        p.request(&worker);
        assert_eq!(p.delay(), Some(FRAME_INTERVAL));
        p.begin();
        p.stop(&worker);
        p.wait(Instant::now());
        assert!(!p.running());
    }
}
