//! Run AX messaging off the event tap and the AppKit thread. Never request AXValue.
use super::*;
use crate::ax::{self, Cf, Raw};
use mousetroke_labs::{pet, render::Caps};
use objc2_core_foundation::CFString;
use std::ptr;

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXUIElementCreateSystemWide() -> Raw;
    fn AXUIElementSetMessagingTimeout(element: Raw, seconds: f32) -> i32;
    fn AXUIElementCopyAttributeValue(element: Raw, attribute: Raw, value: *mut Raw) -> i32;
    fn AXUIElementGetPid(element: Raw, pid: *mut i32) -> i32;
    fn CGSessionCopyCurrentDictionary() -> Raw;
}
#[link(name = "Carbon", kind = "framework")]
extern "C" {
    fn IsSecureEventInputEnabled() -> bool;
    fn TISCopyCurrentKeyboardLayoutInputSource() -> Raw;
    fn TISGetInputSourceProperty(source: Raw, key: Raw) -> Raw;
    static kTISPropertyUnicodeKeyLayoutData: Raw;
    static kTISPropertyInputSourceID: Raw;
    fn LMGetKbdType() -> u8;
    fn UCKeyTranslate(
        layout: Raw,
        key: u16,
        action: u16,
        mods: u32,
        kind: u32,
        options: u32,
        dead: *mut u32,
        max: u32,
        len: *mut u32,
        chars: *mut u16,
    ) -> i32;
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFBooleanGetValue(value: Raw) -> bool;
    fn CFEqual(a: Raw, b: Raw) -> bool;
    fn CFDataGetBytePtr(data: Raw) -> Raw;
}
fn key(name: &CFString) -> Raw {
    (name as *const CFString).cast()
}

pub fn secure() -> bool {
    unsafe { IsSecureEventInputEnabled() }
}
fn locked() -> bool {
    unsafe {
        let Some(session) = Cf::owned(CGSessionCopyCurrentDictionary()) else {
            return true;
        };
        let get = |s| ax::dict(session.raw(), key(&CFString::from_str(s)));
        let lock = get("CGSSessionScreenIsLocked");
        let active = get("kCGSSessionOnConsoleKey");
        active.is_null()
            || !CFBooleanGetValue(active)
            || (!lock.is_null() && CFBooleanGetValue(lock))
    }
}
fn attr(element: &Cf, name: &str) -> Result<Option<Cf>, ()> {
    let mut value = ptr::null();
    let k = CFString::from_str(name);
    unsafe {
        match AXUIElementCopyAttributeValue(element.raw(), key(&k), &mut value) {
            0 => Ok(Cf::owned(value)),
            -25205 | -25212 => Ok(None), // unsupported attribute / no value
            _ => Err(()),
        }
    }
}
#[derive(Default)]
pub struct Focus {
    last: Option<Cf>,
    pub blocked: bool,
}
impl Focus {
    pub fn check(&mut self) -> Option<(i32, bool)> {
        self.blocked = true;
        if locked() {
            return None;
        }
        // Secure Event Input alone does not identify a password field.
        // Read only AX metadata, even when secure input is enabled.
        self.blocked = secure();
        if self.blocked && GATE.ticket().is_some() {
            GATE.invalidate();
        }
        unsafe {
            let system = Cf::owned(AXUIElementCreateSystemWide())?;
            if AXUIElementSetMessagingTimeout(system.raw(), 0.045) != 0 {
                return None;
            }
            let element = attr(&system, "AXFocusedUIElement").ok()??;
            if AXUIElementSetMessagingTimeout(element.raw(), 0.045) != 0 {
                return None;
            }
            let mut pid = 0;
            if AXUIElementGetPid(element.raw(), &mut pid) != 0 || pid <= 0 {
                return None;
            }
            let role = attr(&element, "AXRole").ok()??.string()?;
            let password = role == "AXSecureTextField"
                || match attr(&element, "AXSubrole").ok()? {
                    Some(sub) => sub.string()? == "AXSecureTextField",
                    None => false,
                };
            if self
                .last
                .as_ref()
                .is_none_or(|old| !CFEqual(old.raw(), element.raw()))
            {
                GATE.invalidate()
            }
            self.last = Some(element);
            // The session lock check above always returns before this point.
            // A verified secure field permits only the non-interactive pose.
            self.blocked &= !password;
            Some((pid, password))
        }
    }
}

// Translate unmodified key locations with a private dead-key state, never the IME composition.
pub fn keycaps(previous: &mut String) -> Option<Caps> {
    unsafe {
        let source = Cf::owned(TISCopyCurrentKeyboardLayoutInputSource())?;
        let id = ax::string(TISGetInputSourceProperty(
            source.raw(),
            kTISPropertyInputSourceID,
        ))?;
        if id == *previous {
            return None;
        }
        let data = TISGetInputSourceProperty(source.raw(), kTISPropertyUnicodeKeyLayoutData);
        if data.is_null() {
            return None;
        }
        let layout = CFDataGetBytePtr(data);
        if layout.is_null() {
            return None;
        }
        let mut caps = Caps::new();
        for scan in (0..=50).filter(|v| !matches!(v, 36 | 48 | 49)) {
            let Some(code) = pet::physical(
                Key {
                    scan,
                    ..Default::default()
                },
                true,
            ) else {
                continue;
            };
            let mut buf = [0u16; 8];
            let mut len = 0;
            let mut dead = 0;
            let status = UCKeyTranslate(
                layout,
                scan,
                0,
                0,
                LMGetKbdType() as u32,
                1,
                &mut dead,
                8,
                &mut len,
                buf.as_mut_ptr(),
            );
            let cap = if status == 0 && len == 1 {
                String::from_utf16(&buf[..1])
                    .unwrap_or_default()
                    .to_ascii_uppercase()
            } else {
                String::new()
            };
            caps.insert(code, cap);
        }
        *previous = id;
        Some(caps)
    }
}
