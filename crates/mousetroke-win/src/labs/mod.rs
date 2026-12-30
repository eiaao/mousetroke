//! The hook never calls UIA, resolves a layout, or waits on a window.
mod focus;
pub(crate) mod window;
use mousetroke_core::schema::{Config, LabsSettings};
use mousetroke_engine::InputEvent;
pub(super) use mousetroke_labs::input::{gesture, request_move, toggle};
use mousetroke_labs::{
    controls::{self, Drag},
    input::{self, Key, Kind, GATE},
    privacy::Presentation,
    runtime::{classify, place, Change, Runtime},
};
use std::{
    cell::{Cell, RefCell},
    os::windows::io::AsRawHandle,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering::*},
    sync::mpsc::{self, Receiver, Sender},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use window::{Screen, Window};
use windows::Win32::{
    Foundation::{HANDLE, LPARAM, POINT, WPARAM},
    System::Threading::GetThreadId,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

static EXIT: AtomicBool = AtomicBool::new(false);
struct Worker {
    thread: JoinHandle<()>,
    updates: Sender<LabsSettings>,
    last: LabsSettings,
}
impl Worker {
    fn wake(&self) {
        // The renderer sleeps in MsgWaitForMultipleObjectsEx, not park().
        // The join handle owns this native handle until the thread exits.
        unsafe {
            let id = GetThreadId(HANDLE(self.thread.as_raw_handle()));
            if id != 0 {
                let _ = PostThreadMessageW(id, WM_NULL, WPARAM(0), LPARAM(0));
            }
        }
    }
}
thread_local! {
 static WORKER:RefCell<Option<Worker>>=const{RefCell::new(None)};
 static DOWN:Cell<[u64;8]>=const{Cell::new([0;8])};
}
pub fn enabled() -> bool {
    input::ENABLED.load(Relaxed)
}
pub fn paused() -> bool {
    input::PAUSED.load(Acquire)
}
pub fn stop() {
    if !enabled() {
        return;
    }
    input::stop();
    EXIT.store(true, Release);
    if let Some(worker) = WORKER.take() {
        worker.wake();
        let _ = worker.thread.join();
    }
    DOWN.set([0; 8]);
}
pub fn configure(cfg: &Config, path: Option<PathBuf>) {
    let settings = &cfg.settings.labs;
    if WORKER.with_borrow_mut(|slot| {
        let Some(worker) = slot else { return false };
        if worker.thread.is_finished() {
            return false;
        }
        match classify(&worker.last, settings) {
            Change::Restart => return false,
            Change::Unchanged => {}
            Change::Update => {
                if worker.updates.send(settings.clone()).is_err() {
                    return false;
                }
                worker.last.clone_from(settings);
                worker.wake();
            }
        }
        input::refresh_actions(cfg);
        true
    }) {
        return;
    }
    stop();
    controls::configure(settings.pet.enabled);
    if !(settings.keyviz.enabled || settings.pet.enabled) {
        input::PAUSED.store(false, Release);
        return;
    }
    EXIT.store(false, Release);
    input::start(cfg);
    let (updates, rx) = mpsc::channel();
    let initial = settings.clone();
    match thread::Builder::new()
        .name("labs-overlay".into())
        .spawn(move || run(initial, path, rx))
    {
        Ok(thread) => WORKER.set(Some(Worker {
            thread,
            updates,
            last: settings.clone(),
        })),
        Err(_) => input::stop(),
    }
}
/// A modifier release can be swallowed by a gesture or injected by another tool.
/// Report it before the next key, or that key would pass as a shortcut.
fn release_missed(state: &mut [u64; 8]) {
    const MODIFIERS: [(u16, bool, VIRTUAL_KEY); 6] = [
        (29, false, VK_LCONTROL),
        (29, true, VK_RCONTROL),
        (56, false, VK_LMENU),
        (56, true, VK_RMENU),
        (91, true, VK_LWIN),
        (92, true, VK_RWIN),
    ];
    for (scan, extended, vk) in MODIFIERS {
        let i = scan as usize + 256 * usize::from(extended);
        let bit = 1u64 << (i % 64);
        // The system state is updated only after the hook returns.
        if state[i / 64] & bit != 0 && unsafe { GetAsyncKeyState(vk.0 as i32) } >= 0 {
            state[i / 64] &= !bit;
            let up = Key {
                vk: vk.0,
                scan,
                extended,
                ..Default::default()
            };
            input::send(Kind::Key(up), false);
        }
    }
}
#[inline]
pub fn observe(ev: InputEvent, swallowed: bool, mouse_injected: bool, param: LPARAM) {
    if !enabled() || swallowed {
        return;
    }
    #[cfg(feature = "labs-profile")]
    let _metric = profile::Sample::start();
    let (kind, injected) = match ev {
        InputEvent::KeyDown(vk) | InputEvent::KeyUp(vk) => {
            // forward is called synchronously from kbd_proc with a borrowed LL struct.
            let info = unsafe { &*(param.0 as *const KBDLLHOOKSTRUCT) };
            let injected = info.flags.contains(LLKHF_INJECTED);
            if !input::allowed_source(injected) {
                return;
            }
            let down = matches!(ev, InputEvent::KeyDown(_));
            let extended = info.flags.contains(LLKHF_EXTENDED);
            let i = (info.scanCode as usize & 255) + 256 * usize::from(extended);
            let mut state = DOWN.get();
            let bit = 1u64 << (i % 64);
            let repeat = down && state[i / 64] & bit != 0;
            if down {
                release_missed(&mut state);
                state[i / 64] |= bit
            } else {
                state[i / 64] &= !bit
            }
            DOWN.set(state);
            (
                Kind::Key(Key {
                    vk,
                    scan: info.scanCode as u16,
                    extended,
                    repeat,
                    down,
                }),
                injected,
            )
        }
        InputEvent::MouseDown { btn, .. } => (Kind::Button(btn, true), mouse_injected),
        InputEvent::MouseUp { btn, .. } => (Kind::Button(btn, false), mouse_injected),
        InputEvent::Wheel(d) => (Kind::Wheel(d), mouse_injected),
        // Drag and follow use GetCursorPos once per frame. Queued motion
        // would force redundant focus probes while the pointer is moving.
        InputEvent::MouseMove { .. } => return,
    };
    input::send(kind, injected)
}
fn pump() {
    unsafe {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
fn suspended() -> bool {
    paused() || mousetroke_engine::PAUSED.load(Acquire) || window::LOCKED.load(Acquire)
}

fn wait_for_messages(ms: u32) {
    if EXIT.load(Acquire) {
        return;
    }
    unsafe {
        let _ = MsgWaitForMultipleObjectsEx(None, ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
    }
}

// Focus notifications can arrive both before a probe and while drawing.
// Discard input immediately, including the bitmap containing the bubble.
// Keep a visible pet at rest until the new focus has been checked.
fn revoke_frame(rt: &mut Runtime, keys: &mut Option<Window>, pet: &mut Option<Window>) {
    if let Some(w) = keys {
        w.hide();
    }
    let generation = GATE.version();
    rt.clear();
    if let Some(w) = pet {
        if suspended() || controls::hidden() || EXIT.load(Acquire) {
            w.hide();
        } else {
            w.rest_if_visible(rt.skin.as_ref().map(|skin| &skin.frame), generation);
        }
    }
}

fn run(cfg: LabsSettings, path: Option<PathBuf>, updates: Receiver<LabsSettings>) {
    let mut rt = Runtime::new(cfg, false);
    let mut pet = rt.cfg.pet.enabled.then(|| Window::new(true)).flatten();
    let mut keys = rt.cfg.keyviz.enabled.then(|| Window::new(false)).flatten();
    let mut guard = focus::Guard::new();
    let mut drag = Drag::default();
    let mut last_generation = None;
    let mut layout = usize::MAX;
    let mut screens = window::screens();
    let mut check = Instant::now();
    let mut frame = Instant::now();
    while !EXIT.load(Acquire) {
        pump();
        let now = Instant::now();
        if let Some(next) = updates.try_iter().last() {
            rt.apply_settings(next);
            frame = now;
        }
        guard.refresh_identity();
        // Remove any old input before waiting for a password provider.
        if GATE.ticket().is_none() && last_generation.is_some_and(|v| v != GATE.version()) {
            revoke_frame(&mut rt, &mut keys, &mut pet);
            last_generation = None;
        }
        let checked = input::queued();
        let presentation = guard.check(
            &rt.cfg.excluded_apps,
            checked,
            rt.every_key() && input::typed(),
        );
        let checked = guard.ready;
        rt.unchecked = guard.web;
        if presentation == Presentation::Hidden || suspended() {
            if let Some(w) = &mut keys {
                w.hide();
            }
            if let Some(w) = &mut pet {
                w.cancel(&mut drag, &mut rt.cfg.pet);
            }
            rt.clear();
            last_generation = None;
        } else if let Presentation::Idle(generation)
        | Presentation::Covered(generation)
        | Presentation::Active(generation) = presentation
        {
            if now < frame && last_generation == Some(generation) {
                // An early window message need not delay the next animation frame.
                let wait = frame.saturating_duration_since(Instant::now()).as_millis() as u32;
                wait_for_messages(wait.max(1));
                continue;
            }
            frame = now + Duration::from_millis(34);
            if now >= check || window::CHANGED.swap(false, AcqRel) {
                screens = window::screens();
                check = now + Duration::from_secs(1);
                rt.reduced = window::reduced();
            }
            let hkl = unsafe { GetKeyboardLayout(guard.thread) };
            if layout != hkl.0 as usize {
                layout = hkl.0 as usize;
                rt.update_caps(focus::keycaps(hkl))
            }
            let mut pt = POINT::default();
            unsafe {
                let _ = GetCursorPos(&mut pt);
            }
            let cursor = [pt.x, pt.y];
            let primary = screens.iter().find(|s| s.primary).unwrap_or(&screens[0]);
            let under = screens
                .iter()
                .find(|s| s.contains(cursor))
                .unwrap_or(primary);
            let pc = &mut rt.cfg.pet;
            if let Some(w) = &mut pet {
                if controls::hidden() {
                    w.cancel(&mut drag, pc);
                    rt.drag = false;
                } else {
                    rt.drag = w.interact(&mut drag, pc, path.as_deref(), under, cursor);
                }
            }
            let ps = screens
                .iter()
                .find(|s| s.name == pc.display)
                .unwrap_or(primary);
            let ks = if rt.cfg.keyviz.position == "follow" {
                under
            } else {
                primary
            };
            let active = matches!(presentation, Presentation::Active(_));
            if active {
                rt.tick(generation, ks.scale, ps.scale, checked);
            } else if matches!(presentation, Presentation::Covered(_)) {
                rt.covered(ps.scale);
            } else {
                rt.idle(ps.scale);
            }
            guard.consumed();
            pump();
            if GATE.version() != generation
                || active && !rt.valid()
                || !guard.same_focus()
                || suspended()
            {
                GATE.invalidate();
                revoke_frame(&mut rt, &mut keys, &mut pet);
                last_generation = None;
                continue;
            }
            let mut avoid = 0;
            if let Some(w) = &mut keys {
                if let Some(f) = &rt.keyframe {
                    let pos = place(
                        ks.area,
                        [f.w as i32, f.h as i32],
                        &rt.cfg.keyviz.position,
                        [0; 2],
                        cursor,
                        ks.scale,
                    );
                    w.show(f, pos, rt.key_dirty, generation);
                    if rt.cfg.keyviz.position == rt.cfg.pet.position && ks.name == ps.name {
                        avoid = f.h as i32 + 8
                    }
                } else {
                    w.hide()
                }
            }
            if let (Some(w), Some(skin)) = (pet.as_mut().filter(|_| !controls::hidden()), &rt.skin)
            {
                let f = &skin.frame;
                let pc = &rt.cfg.pet;
                let Screen { mut area, .. } = *ps;
                if pc.position.starts_with("top") {
                    area[1] += avoid
                } else {
                    area[3] -= avoid
                }
                let pos = place(
                    area,
                    [f.w as i32, f.h as i32],
                    &pc.position,
                    pc.offset,
                    cursor,
                    ps.scale,
                );
                w.scale = ps.scale;
                w.raise |= guard.desktop && last_generation != Some(generation);
                w.show(f, pos, rt.pet_dirty, generation);
            }
            last_generation = Some(generation);
        }
        wait_for_messages(34);
    }
    #[cfg(feature = "labs-profile")]
    profile::finish();
}
#[cfg(feature = "labs-profile")]
mod profile {
    use std::{
        sync::atomic::{AtomicU64, Ordering::Relaxed},
        time::Instant,
    };
    static HIST: [AtomicU64; 1001] = [const { AtomicU64::new(0) }; 1001];
    pub struct Sample(Instant);
    impl Sample {
        pub fn start() -> Self {
            Self(Instant::now())
        }
    }
    impl Drop for Sample {
        fn drop(&mut self) {
            HIST[self.0.elapsed().as_micros().min(1000) as usize].fetch_add(1, Relaxed);
        }
    }
    pub fn finish() {
        let buckets: Vec<_> = HIST.iter().map(|n| n.swap(0, Relaxed)).collect();
        let n: u64 = buckets.iter().sum();
        let mut seen = 0;
        for (i, b) in buckets.iter().enumerate() {
            seen += b;
            if seen * 100 >= n * 99 {
                if let Some(file) = std::env::var_os("MOUSETROKE_LABS_TIMING") {
                    let _ = std::fs::write(file, format!("samples={n} p99_us_upper={}", i + 1));
                }
                break;
            }
        }
    }
}
