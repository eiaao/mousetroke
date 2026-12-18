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

type Query = (u64, u32, SyncSender<Answer>);
type Answer = (u64, Option<bool>, bool);
fn uia(rx: Receiver<Query>) {
    unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return;
        }
        if let Ok(client) =
            CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
        {
            let mut last: Option<IUIAutomationElement> = None;
            while let Ok((v, pid, reply)) = rx.recv() {
                let mut changed = false;
                let password = (|| {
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
fn focused() -> Option<(HWND, HWND, u32, u32)> {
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
    identity: Option<(HWND, HWND, u32, u32)>,
    hooks: Vec<HWINEVENTHOOK>,
    tx: SyncSender<Query>,

    next: Instant,
    edit: bool,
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
            self.next = Instant::now()
        }
    }
    pub fn check(&mut self, apps: &[String], pending: bool) -> Presentation {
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
        } else if refresh || pending {
            let (reply, answer) = sync_channel(1);
            if self.tx.try_send((v, pid, reply)).is_ok() {
                if let Ok((generation, result, changed)) =
                    answer.recv_timeout(Duration::from_millis(60))
                {
                    if generation == v && GATE.version() == v && self.same_focus() {
                        if changed {
                            GATE.invalidate();
                            v = GATE.version()
                        }
                        s.password = result;
                    }
                }
            }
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
