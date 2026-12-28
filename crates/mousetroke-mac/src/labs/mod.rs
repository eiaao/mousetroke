//! A dedicated AX worker probes focus and coalesces main-queue work. No
//! accessibility, layout or AppKit calls run in the event tap.
mod focus;
mod window;
use block2::RcBlock;
use mousetroke_core::schema::{Action, Config};
use mousetroke_engine::InputEvent;
use mousetroke_labs::{
    controls::{self, Drag},
    input::{self, Key, Kind, GATE},
    poll::Poll,
    privacy::{excluded, Presentation, Signals},
    runtime::{classify, place, Change, Runtime, IDLE_INTERVAL},
};
use objc2::{rc::autoreleasepool, MainThreadMarker};
use objc2_app_kit::NSWorkspace;
use objc2_core_graphics::{CGEvent, CGEventField as Field, CGEventType as Event};
use objc2_foundation::NSOperationQueue;
use std::{
    cell::RefCell,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering::*},
        Arc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
pub(crate) use window::image;
use window::{Displays, Window};

static ESCAPE: AtomicBool = AtomicBool::new(false);
thread_local! {
 static PATH:RefCell<Option<PathBuf>>=const{RefCell::new(None)};
 static STATE:RefCell<Option<State>>=const{RefCell::new(None)};
}
pub(super) fn wake() {
    STATE.with(|slot| {
        if let Ok(state) = slot.try_borrow() {
            if let Some(s) = state.as_ref() {
                s.poll.request(s.worker.thread());
            }
        }
    });
}
pub(super) fn gesture(action: &Action) {
    input::gesture(action);
    if enabled() {
        wake();
    }
}
pub(super) fn toggle() {
    input::toggle();
    wake();
}
pub fn set_path(path: PathBuf) {
    PATH.set(Some(path))
}
pub fn pet_action(command: controls::Command) {
    if let Some(path) = PATH.with_borrow(Clone::clone) {
        if command.apply(&path).is_err() {
            crate::log!("无法保存桌宠设置");
        }
    }
    wake();
}
pub fn enabled() -> bool {
    input::ENABLED.load(Relaxed)
}
pub fn paused() -> bool {
    input::PAUSED.load(Acquire)
}
pub fn request_move() {
    ESCAPE.store(false, Release);
    input::request_move();
    wake();
}
#[inline]
pub fn observe(input_event: Option<InputEvent>, kind: Event, event: &CGEvent, scan: u16) {
    if !enabled() {
        return;
    }
    let injected = CGEvent::integer_value_field(Some(event), Field::EventSourceUnixProcessID) > 0;
    if !input::allowed_source(injected) {
        return;
    }
    let item = match input_event {
        Some(InputEvent::MouseDown { btn, .. }) => Kind::Button(btn, true),
        Some(InputEvent::MouseUp { btn, .. }) => Kind::Button(btn, false),
        Some(InputEvent::Wheel(n)) => Kind::Wheel(n),
        // Only entering a potentially interactive pet needs a fresh hit test.
        // The main thread samples the cursor for dragging and following.
        Some(InputEvent::MouseMove { x, y }) => {
            STATE.with(|slot| {
                if let Ok(state) = slot.try_borrow() {
                    if let Some(s) = state.as_ref() {
                        if !s.rt.cfg.pet.click_through
                            && !controls::hidden()
                            && s.pet.as_ref().is_some_and(|w| w.contains(x, y))
                        {
                            s.poll.request(s.worker.thread());
                        }
                    }
                }
            });
            return;
        }
        _ if matches!(kind, Event::KeyUp | Event::KeyDown | Event::FlagsChanged) => {
            let down =
                kind == Event::KeyDown || matches!(input_event, Some(InputEvent::KeyDown(_)));
            if down && scan == 53 {
                ESCAPE.store(true, Release)
            }
            Kind::Key(Key {
                vk: mousetroke_core::keymap::kvk_to_vk(scan).unwrap_or_default(),
                scan,
                down,
                extended: false,
                repeat: CGEvent::integer_value_field(Some(event), Field::KeyboardEventAutorepeat)
                    != 0,
            })
        }
        _ => return,
    };
    input::send(item, injected);
    wake();
}

struct State {
    poll: Arc<Poll>,
    worker: JoinHandle<()>,
    rt: Runtime,
    pet: Option<Window>,
    keys: Option<Window>,
    drag: Drag,
    layout: String,
}
pub fn stop() {
    if !enabled() {
        return;
    }
    input::stop();
    if let Some(s) = STATE.take() {
        s.poll.stop(s.worker.thread());
        let _ = s.worker.join();
    }
}
pub fn configure(config: &Config) {
    let cfg = &config.settings.labs;
    if STATE.with_borrow_mut(|slot| {
        let Some(s) = slot else { return false };
        if s.worker.is_finished() {
            return false;
        }
        match classify(&s.rt.cfg, cfg) {
            Change::Restart => return false,
            Change::Unchanged => {}
            Change::Update => {
                if s.rt.apply_settings(cfg.clone()) {
                    if let Some(w) = &s.keys {
                        w.hide();
                    }
                    if let Some(w) = &mut s.pet {
                        w.rest_if_visible(s.rt.skin.as_ref().map(|skin| &skin.frame));
                    }
                }
                s.poll.request(s.worker.thread());
            }
        }
        input::refresh_actions(config);
        true
    }) {
        return;
    }
    stop();
    controls::configure(cfg.pet.enabled);
    if !cfg.pet.enabled && !cfg.keyviz.enabled {
        input::PAUSED.store(false, Release);
        return;
    }
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let poll = Arc::new(Poll::default());
    let active = poll.clone();
    input::start(config);
    let Ok(worker) = thread::Builder::new()
        .name("labs-ax".into())
        .spawn(move || run(active))
    else {
        input::stop();
        return;
    };
    STATE.set(Some(State {
        poll,
        worker,
        rt: Runtime::new(cfg.clone(), true),
        keys: cfg.keyviz.enabled.then(|| Window::new(mtm, None)),
        pet: cfg.pet.enabled.then(|| Window::new(mtm, Some(&cfg.pet))),
        drag: Drag::default(),
        layout: String::new(),
    }));
}
fn run(poll: Arc<Poll>) {
    let mut focus = focus::Focus::default();
    while poll.running() {
        let start = Instant::now();
        // No run loop drains this thread: without a pool, every NSOperation lives until it exits.
        autoreleasepool(|_| {
            poll.begin();
            // Inputs arriving after this snapshot must wait for a fresh AX probe.
            let checked = input::queued();
            let field = focus.check();
            let blocked = focus.blocked;
            let version = GATE.version();
            let pending = poll.clone();
            let worker = thread::current();
            let block = RcBlock::new(move || {
                let mut delay = IDLE_INTERVAL;
                if pending.running() {
                    if let Some(mtm) = MainThreadMarker::new() {
                        STATE.with_borrow_mut(|state| {
                            if let Some(s) = state {
                                s.update(mtm, field, blocked, version, start, checked);
                                delay = s.rt.next_poll();
                            }
                        });
                    }
                }
                pending.complete(&worker, delay);
            });
            unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&block) }
        });
        poll.wait(start);
    }
}
impl State {
    fn hide(&mut self) {
        if let Some(w) = &self.keys {
            w.hide()
        }
        if let Some(w) = &self.pet {
            w.cancel(&mut self.drag, &mut self.rt.cfg.pet);
        }
        self.rt.drag = false;
        self.rt.clear()
    }
    fn update(
        &mut self,
        mtm: MainThreadMarker,
        field: Option<(i32, bool)>,
        blocked: bool,
        version: u64,
        at: Instant,
        checked: usize,
    ) {
        let workspace = NSWorkspace::sharedWorkspace();
        let app = workspace.frontmostApplication();
        let password = field
            .filter(|(pid, _)| {
                app.as_ref()
                    .is_some_and(|app| app.processIdentifier() == *pid)
                    && at.elapsed() < Duration::from_millis(100)
            })
            .map(|(_, password)| password);
        let deny = app.is_none_or(|app| {
            let ids = [
                app.bundleIdentifier(),
                app.localizedName(),
                app.executableURL().and_then(|url| url.lastPathComponent()),
            ];
            ids.iter().all(Option::is_none)
                || ids
                    .iter()
                    .flatten()
                    .any(|s| excluded(&self.rt.cfg.excluded_apps, &s.to_string()))
        });
        let signals = Signals {
            labs_paused: paused(),
            gestures_paused: mousetroke_engine::PAUSED.load(Acquire),
            locked: blocked || (focus::secure() && password != Some(true)),
            excluded: deny,
            fullscreen: crate::targeting::fullscreen_target().is_some(),
            password,
        };
        let presentation = GATE.resolve(version, signals);
        let generation = match presentation {
            Presentation::Active(v) | Presentation::Idle(v) | Presentation::Covered(v) => v,
            Presentation::Hidden => {
                self.hide();
                return;
            }
        };
        let Some(d) = Displays::current(mtm) else {
            GATE.invalidate();
            self.hide();
            return;
        };
        let rt = &mut self.rt;
        if let Some(caps) = focus::keycaps(&mut self.layout) {
            rt.update_caps(caps)
        }
        rt.reduced = workspace.accessibilityDisplayShouldReduceMotion();
        if let Some(w) = &self.pet {
            if controls::hidden() {
                w.cancel(&mut self.drag, &mut rt.cfg.pet);
                rt.drag = false;
            } else {
                rt.drag = w.interact(&mut self.drag, &mut rt.cfg.pet, &d, rt.skin.as_ref());
            }
        }
        let ps = d
            .screens
            .iter()
            .find(|s| s.name == rt.cfg.pet.display)
            .unwrap_or(&d.screens[0]);
        let ks = &d.screens[if rt.cfg.keyviz.position == "follow" {
            d.under
        } else {
            0
        }];
        let allowed = matches!(presentation, Presentation::Active(_));
        let covered = matches!(presentation, Presentation::Covered(_));
        if allowed {
            rt.tick(generation, ks.scale, ps.scale, checked);
        } else if covered {
            rt.covered(ps.scale);
        } else {
            rt.idle(ps.scale);
        }
        if GATE.version() != generation
            || allowed && !rt.valid()
            || !covered && focus::secure()
            || paused()
            || mousetroke_engine::PAUSED.load(Acquire)
        {
            GATE.invalidate();
            self.hide();
            return;
        }
        let mut area = ps.area;
        if let Some(w) = &mut self.keys {
            if let Some(f) = &rt.keyframe {
                let size = window::logical(f, ks.scale);
                let pos = place(ks.area, size, &rt.cfg.keyviz.position, [0; 2], d.cursor, 1.);
                w.show(f, pos, ks.scale, d.primary_height, rt.key_dirty, generation);
                if rt.cfg.keyviz.position == rt.cfg.pet.position && ks.name == ps.name {
                    if rt.cfg.pet.position.starts_with("top") {
                        area[1] += size[1] + 8
                    } else {
                        area[3] -= size[1] + 8
                    }
                }
            } else {
                w.hide()
            }
        }
        if let (Some(w), Some(skin)) = (self.pet.as_mut().filter(|_| !controls::hidden()), &rt.skin)
        {
            let f = &skin.frame;
            let pos = place(
                area,
                window::logical(f, ps.scale),
                &rt.cfg.pet.position,
                rt.cfg.pet.offset,
                d.cursor,
                1.,
            );
            w.show(f, pos, ps.scale, d.primary_height, rt.pet_dirty, generation)
        }
    }
}
