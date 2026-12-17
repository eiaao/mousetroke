//! 默认录音设备的音量和静音（Core Audio）。
//! 不用 AppleScript：它读不到设备静音，设输入音量时还会顺带取消静音。
use std::ffi::c_void;

#[repr(C)]
struct Address {
    selector: u32,
    scope: u32,
    element: u32,
}

#[link(name = "CoreAudio", kind = "framework")]
unsafe extern "C" {
    fn AudioObjectHasProperty(id: u32, address: *const Address) -> u8;
    fn AudioObjectIsPropertySettable(id: u32, address: *const Address, settable: *mut u8) -> i32;
    fn AudioObjectGetPropertyData(id: u32, address: *const Address, qualifier_size: u32, qualifier: *const c_void, size: *mut u32, data: *mut c_void) -> i32;
    fn AudioObjectSetPropertyData(id: u32, address: *const Address, qualifier_size: u32, qualifier: *const c_void, size: u32, data: *const c_void) -> i32;
}

const SYSTEM: u32 = 1;
const fn code(s: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*s)
}
const DEFAULT_INPUT: u32 = code(b"dIn ");
const GLOBAL: u32 = code(b"glob");
const INPUT: u32 = code(b"inpt");
const VOLUME: u32 = code(b"volm");
const MUTE: u32 = code(b"mute");
/// 主通道；没有主通道音量的设备逐个声道调。
const MAIN: u32 = 0;
const MAX_CHANNEL: u32 = 16;

fn address(selector: u32, scope: u32, element: u32) -> Address {
    Address { selector, scope, element }
}

fn get<T: Default>(id: u32, a: &Address) -> Result<T, String> {
    let mut value = T::default();
    let mut size = size_of::<T>() as u32;
    let status = unsafe { AudioObjectGetPropertyData(id, a, 0, std::ptr::null(), &mut size, (&mut value as *mut T).cast()) };
    if status == 0 { Ok(value) } else { Err(format!("Core Audio read failed ({status})")) }
}

fn set<T>(id: u32, a: &Address, value: T) -> Result<(), String> {
    let status = unsafe { AudioObjectSetPropertyData(id, a, 0, std::ptr::null(), size_of::<T>() as u32, (&value as *const T).cast()) };
    if status == 0 { Ok(()) } else { Err(format!("Core Audio write failed ({status})")) }
}

fn settable(id: u32, a: &Address) -> bool {
    let mut yes = 0u8;
    unsafe { AudioObjectHasProperty(id, a) != 0 && AudioObjectIsPropertySettable(id, a, &mut yes) == 0 && yes != 0 }
}

/// 拿不到默认录音设备的原因：没有设备时只给友好提示，其他错误照常报失败。
#[derive(Debug)]
pub enum Missing {
    NoDevice,
    Other(String),
}

/// 默认录音设备。
pub struct Mic {
    id: u32,
    /// 能调音量的声道：有主通道就只有主通道。
    channels: Vec<u32>,
}

impl Mic {
    pub fn default_input() -> Result<Self, Missing> {
        let id: u32 = get(SYSTEM, &address(DEFAULT_INPUT, GLOBAL, MAIN)).map_err(Missing::Other)?;
        if id == 0 {
            return Err(Missing::NoDevice);
        }
        let channels = if settable(id, &address(VOLUME, INPUT, MAIN)) {
            vec![MAIN]
        } else {
            (1..=MAX_CHANNEL).filter(|&ch| settable(id, &address(VOLUME, INPUT, ch))).collect()
        };
        if channels.is_empty() {
            return Err(Missing::Other("Input volume is not adjustable".into()));
        }
        Ok(Self { id, channels })
    }

    /// 音量百分比；逐个声道时取平均。
    pub fn volume(&self) -> Result<u8, String> {
        let mut sum = 0.0;
        for &ch in &self.channels {
            sum += get::<f32>(self.id, &address(VOLUME, INPUT, ch))?;
        }
        Ok((sum / self.channels.len() as f32 * 100.0).round().clamp(0.0, 100.0) as u8)
    }

    pub fn set_volume(&self, level: u8) -> Result<(), String> {
        for &ch in &self.channels {
            set(self.id, &address(VOLUME, INPUT, ch), f32::from(level.min(100)) / 100.0)?;
        }
        Ok(())
    }

    /// 设备自己的静音开关；没有可设置的开关时为 `None`。
    pub fn muted(&self) -> Result<Option<bool>, String> {
        let a = address(MUTE, INPUT, MAIN);
        if !settable(self.id, &a) {
            return Ok(None);
        }
        Ok(Some(get::<u32>(self.id, &a)? != 0))
    }

    pub fn set_muted(&self, muted: bool) -> Result<(), String> {
        set(self.id, &address(MUTE, INPUT, MAIN), u32::from(muted))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mousetroke_core::presets::native::LevelChange;

    #[test]
    #[ignore] // 真实的默认录音设备（要有静音开关），会改音量和静音，结束时恢复。单独运行。
    fn volume_changes_keep_the_device_mute_and_toggle_flips_only_the_mute() {
        let mic = Mic::default_input().unwrap();
        let original = (mic.volume().unwrap(), mic.muted().unwrap().expect("这台设备没有静音开关"));
        let read = || (Mic::default_input().unwrap().volume().unwrap(), Mic::default_input().unwrap().muted().unwrap().unwrap());
        mic.set_volume(37).unwrap();
        mic.set_muted(true).unwrap();
        let steps = [
            (LevelChange::By(10), (47, true)),
            (LevelChange::By(-10), (37, true)),
            (LevelChange::To(30), (30, true)),
            (LevelChange::ToggleMute { restore: 50 }, (30, false)),
            (LevelChange::ToggleMute { restore: 50 }, (30, true)),
        ];
        let results: Vec<_> = steps.iter().map(|(change, _)| (super::super::mic_volume(*change), read())).collect();
        mic.set_volume(original.0).unwrap();
        mic.set_muted(original.1).unwrap();
        for ((change, expected), (ran, got)) in steps.iter().zip(results) {
            assert!(ran.is_ok(), "{change:?}");
            assert_eq!(got, *expected, "{change:?}");
        }
    }
}
