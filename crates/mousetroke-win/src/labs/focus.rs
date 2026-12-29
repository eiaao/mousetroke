//! Focus changes revoke the generation immediately. A password query that
//! hangs can only stall the dedicated MTA, never the hook or engine.
use super::*;
use mousetroke_labs::{
    pet,
    privacy::{excluded, Signals},
    render::Caps,
};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use windows::Win32::{
    Foundation::HWND,
    System::{Com::*, StationsAndDesktops::*, Variant::VariantToBoolean},
    UI::Accessibility::*,
};

unsafe extern "system" fn revoke(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    GATE.invalidate()
}

/// Chromium builds its web accessibility tree as soon as UIA asks for the
/// focused element. It slows heavy pages down several times and stays on until
/// the browser exits, so web pages must not be polled.
/// Chrome, Edge, Electron, CEF and WebView2 all use these window classes.
fn is_web(class: &str) -> bool {
    class.starts_with("chrome_widgetwin_") || class == "chrome_renderwidgethosthwnd"
}

/// Ordinary pages report a focus change within about 70 ms.
const WEB_SETTLE: Duration = Duration::from_millis(80);
/// A busy page reports it much later, up to 2 s if it redraws nonstop, while the
/// browser still answers promptly.
const WEB_LATE: Duration = Duration::from_secs(2);

/// The foreground and focused windows as numbers, to cross threads.
type Handles = (usize, usize);
type Query = (u64, Handles, u32, SyncSender<Answer>);
type Answer = (u64, Option<bool>, bool);
fn uia(rx: Receiver<Query>) {
    unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return;
        }
        if let Ok(client) =
            CoCreateInstance::<_, IUIAutomation2>(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)
        {
            // Windows looks up the focus again after waiting for a slow program,
            // and by then it may be a web page. Give up after one polling interval.
            let _ = client.SetConnectionTimeout(240);
            let _ = client.SetTransactionTimeout(240);
            let mut last: Option<IUIAutomationElement> = None;
            while let Ok((v, handles, pid, reply)) = rx.recv() {
                let mut changed = false;
                let password = (|| {
                    // A slow program can hold this request until the user has
                    // moved on, perhaps to a web page which must not be asked.
                    if focused().map(handles_of) != Some(handles) {
                        return None;
                    }
                    let element = client.GetFocusedElement().ok()?;
                    if element.CurrentProcessId().ok()? as u32 != pid
                        || !element.CurrentHasKeyboardFocus().ok()?.as_bool()
                    {
                        return None;
                    }
                    changed = last.as_ref().is_none_or(|old| {
                        !client
                            .CompareElements(old, &element)
                            .is_ok_and(|b| b.as_bool())
                    });
                    // Do not turn a provider's missing property into a false default.
                    let prop = element
                        .GetCurrentPropertyValueEx(UIA_IsPasswordPropertyId, true)
                        .ok()?;
                    let result = VariantToBoolean(&prop).ok()?.as_bool();
                    last = Some(element);
                    Some(result)
                })();
                // A timeout drops only this reply. COM startup or a busy provider
                // must never stop the worker or contaminate a subsequent probe.
                let _ = reply.try_send((v, password, changed));
            }
        }
        CoUninitialize()
    }
}
type Identity = (HWND, HWND, u32, u32);
fn handles_of((window, focus, ..): Identity) -> Handles {
    (window.0 as usize, focus.0 as usize)
}
fn focused() -> Option<Identity> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }
        let mut pid = 0;
        let thread = GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let mut info = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        GetGUIThreadInfo(thread, &mut info).ok()?;
        Some((hwnd, info.hwndFocus, thread, pid))
    }
}
pub struct Guard {
    pub thread: u32,
    pub desktop: bool,
    last_idle: Option<u64>,
    identity: Option<Identity>,
    hooks: Vec<HWINEVENTHOOK>,
    tx: SyncSender<Query>,

    next: Instant,
    edit: bool,
    /// The focus is in a Chromium window.
    pub web: bool,
    /// The generation in which the last key went to a web password field.
    covered: Option<u64>,
    /// Generation, start and size of the batch waiting for its answer.
    batch: Option<(u64, Instant, usize)>,
    /// How many queued events this check allows to be processed.
    pub ready: usize,
    deny: bool,
}
impl Guard {
    pub fn new() -> Self {
        let (tx, requests) = sync_channel(1);

        let _ = thread::Builder::new()
            .name("labs-uia".into())
            .spawn(move || uia(requests));
        let hooks = [
            EVENT_SYSTEM_FOREGROUND,
            EVENT_OBJECT_FOCUS,
            EVENT_SYSTEM_DESKTOPSWITCH,
        ]
        .into_iter()
        .map(|ev| unsafe {
            SetWinEventHook(
                ev,
                ev,
                None,
                Some(revoke),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        })
        .collect();
        Self {
            thread: 0,
            desktop: false,
            last_idle: None,
            identity: None,
            hooks,
            tx,

            next: Instant::now(),
            edit: false,
            web: false,
            covered: None,
            batch: None,
            ready: 0,
            deny: true,
        }
    }
    pub fn same_focus(&self) -> bool {
        self.identity == focused()
    }
    // Poll as well as listening for events. A change found here must revoke
    // the displayed input before the worker can block waiting for UIA.
    pub fn refresh_identity(&mut self) {
        let id = focused();
        if id != self.identity {
            GATE.invalidate();
            self.identity = id;
            input::focus_moved();
            self.next = Instant::now()
        }
    }
    /// Ask UIA about the focused element. A focus change found by the answer
    /// revokes the generation, so the new one is returned as well.
    fn probe(&self, v: u64, pid: u32) -> (u64, Option<bool>) {
        let Some(handles) = self.identity.map(handles_of) else {
            return (v, None);
        };
        let (reply, answer) = sync_channel(1);
        if self.tx.try_send((v, handles, pid, reply)).is_ok() {
            if let Ok((generation, result, changed)) =
                answer.recv_timeout(Duration::from_millis(60))
            {
                if generation == v && GATE.version() == v && self.same_focus() {
                    if changed {
                        GATE.invalidate();
                        return (GATE.version(), result);
                    }
                    return (v, result);
                }
            }
        }
        (v, None)
    }
    /// Web pages stay open to input without a probe. Only a key-down waiting to
    /// be shown one by one asks UIA, again for every batch: `typed` is set only
    /// in that mode. The gate keeps accepting events, or no later key could ask.
    ///
    /// The browser reports a focus change late, and the first answer may describe
    /// a page still being read. So every batch needs two answers, before and after
    /// a pause: the focus may also leave a password field meanwhile. A changed
    /// element drops the keys typed before the answer. For 2 s after a
    /// click, Tab or Enter, no answer can prove the focus is not a password.
    fn check_web(
        &mut self,
        mut v: u64,
        pid: u32,
        mut s: Signals,
        queued: usize,
        typed: bool,
    ) -> Presentation {
        self.last_idle = None;
        s.password = Some(false);
        // Without a ticket, everything in the queue belongs to an older focus.
        // A key which came after the count waits for the next check.
        let typed = typed && queued != 0 && GATE.accepts(v);
        let mut password = Some(false);
        if typed {
            let first = self.batch.is_none_or(|(generation, ..)| generation != v);
            if first {
                self.batch = Some((v, Instant::now(), queued));
            }
            let (generation, since, count) = self.batch.unwrap();
            let settled = !first && since.elapsed() >= WEB_SETTLE;
            if first || settled {
                (v, password) = self.probe(v, pid);
                if password == Some(false) && input::since_focus_moved() < WEB_LATE {
                    password = None;
                }
                self.covered = None;
                // The two answers must follow each other. Start over even if
                // the caller skips this frame and keeps the keys.
                if password != Some(false) {
                    self.batch = None;
                }
            }
            // Ordinary so far: keep the keys and ask again after the pause.
            let waiting = !settled && password == Some(false) && generation == v;
            self.ready = if waiting { 0 } else { count };
        }
        if !self.same_focus() {
            GATE.invalidate();
            return Presentation::Hidden;
        }
        let Presentation::Active(generation) = GATE.resolve(v, s) else {
            return Presentation::Hidden;
        };
        if password == Some(true) {
            self.covered = Some(generation);
        }
        if self.covered == Some(generation) {
            Presentation::Covered(generation)
        } else if password.is_none() {
            Presentation::Idle(generation)
        } else {
            Presentation::Active(generation)
        }
    }
    /// The first `ready` events have been processed.
    pub fn consumed(&mut self) {
        if self.ready != 0 {
            self.batch = None;
        }
    }
    pub fn check(&mut self, apps: &[String], queued: usize, typed: bool) -> Presentation {
        self.ready = queued;
        let mut v = GATE.version();
        let mut s = Signals {
            labs_paused: paused(),
            gestures_paused: mousetroke_engine::PAUSED.load(Acquire),
            locked: window::LOCKED.load(Acquire),
            ..Default::default()
        };
        let Some((fg, focus, thread, pid)) = self.identity else {
            GATE.decide(v, s);
            return Presentation::Hidden;
        };
        self.thread = thread;
        if s.labs_paused
            || s.gestures_paused
            || s.locked
            || self.hooks.iter().any(|h| h.is_invalid())
        {
            GATE.decide(v, s);
            return Presentation::Hidden;
        }
        let refresh = Instant::now() >= self.next || (v & 3 == 0 && self.last_idle != Some(v));
        if refresh {
            self.next = Instant::now() + Duration::from_millis(240);
            self.desktop = matches!(
                crate::targeting::class_name(fg).as_str(),
                "Progman" | "WorkerW"
            );
            let class = crate::targeting::class_name(focus).to_ascii_lowercase();
            self.edit = class == "edit" || class.starts_with("windowsforms10.edit.");
            self.web = is_web(&class);
            self.deny = crate::targeting::exe_of(pid).is_none_or(|exe| excluded(apps, &exe));
            unsafe {
                if let Ok(d) =
                    OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_SWITCHDESKTOP)
                {
                    let _ = CloseDesktop(d);
                } else {
                    self.deny = true
                }
            }
        }
        s.excluded = self.deny;
        s.fullscreen = crate::targeting::is_fullscreen_window(fg);
        if s.excluded || s.fullscreen {
            return GATE.resolve(v, s);
        }
        if self.edit {
            s.password =
                Some(unsafe { GetWindowLongPtrW(focus, GWL_STYLE) } & ES_PASSWORD as isize != 0)
        } else if self.desktop {
            // The desktop has no password field; renaming an icon focuses an Edit, handled above.
            // Its focus is often null or a list view that reports no IsPassword (#221).
            s.password = Some(false);
        } else if focus.0.is_null() {
            // Borderless surfaces can have no keyboard focus.
            s.password = None;
        } else if self.web {
            return self.check_web(v, pid, s, queued, typed);
        } else if refresh || queued != 0 {
            (v, s.password) = self.probe(v, pid);
        } else {
            return if self.last_idle == Some(v) {
                Presentation::Idle(v)
            } else if GATE.covered(v) {
                Presentation::Covered(v)
            } else if GATE.accepts(v) {
                Presentation::Active(v)
            } else {
                Presentation::Hidden
            };
        }
        if !self.same_focus() {
            GATE.invalidate();
            return Presentation::Hidden;
        }
        let result = GATE.resolve(v, s);
        self.last_idle = match result {
            Presentation::Idle(generation) => {
                // Retry a missed probe next frame, then resume normal polling
                // for a control which consistently has no focus information.
                if generation != v {
                    self.next = Instant::now();
                }
                Some(generation)
            }
            _ => None,
        };
        result
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        for hook in &self.hooks {
            unsafe {
                let _ = UnhookWinEvent(*hook);
            }
        }
    }
}
pub fn keycaps(hkl: HKL) -> Caps {
    let mut map = Caps::new();
    for scan in 1..=86 {
        let Some(code) = pet::physical(
            Key {
                scan,
                ..Default::default()
            },
            false,
        ) else {
            continue;
        };
        if !matches!(scan,2..=13|16..=27|30..=41|43..=53|86) {
            continue;
        }
        let mut buf = [0u16; 8];
        // Translate an unmodified physical location only, never the active IME buffer.
        unsafe {
            let vk = MapVirtualKeyExW(scan as u32, MAPVK_VSC_TO_VK_EX, Some(hkl));
            let n = ToUnicodeEx(vk, scan as u32, &[0; 256], &mut buf, 4, Some(hkl));
            let value = if n.abs() == 1 {
                String::from_utf16(&buf[..1]).unwrap_or_default()
            } else {
                String::new()
            };
            map.insert(
                code,
                if value.is_ascii() {
                    value.to_ascii_uppercase()
                } else {
                    value
                },
            );
        }
    }
    map
}
