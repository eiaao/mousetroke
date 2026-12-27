//! 音量：用 WirePlumber 的 `wpctl` 调系统默认的输出、录音设备，并显示 Plasma 自己的音量提示。
use mousetroke_core::presets::native::LevelChange;

use crate::kwin::Bridge;
use crate::launch;

#[derive(Clone, Copy, PartialEq)]
pub enum Device {
    Speaker,
    Microphone,
}

/// 音量按默认步进时每次的百分点，与 Plasma 的音量键相同。
pub const DEFAULT_STEP: i8 = 5;

pub fn change(bridge: &Bridge, device: Device, change: LevelChange) -> Result<(), String> {
    let id = match device {
        Device::Speaker => "@DEFAULT_AUDIO_SINK@",
        Device::Microphone => "@DEFAULT_AUDIO_SOURCE@",
    };
    let volume = |level: String| launch::output("wpctl", &["set-volume", "-l", "1.0", id, &level]);
    match change {
        LevelChange::By(step) => volume(format!("{}%{}", step.unsigned_abs(), if step < 0 { '-' } else { '+' }))?,
        LevelChange::To(level) => volume(format!("{level}%"))?,
        LevelChange::ToggleMute { .. } => launch::output("wpctl", &["set-mute", id, "toggle"])?,
    };
    let state = launch::output("wpctl", &["get-volume", id])?;
    bridge.volume_osd(device == Device::Microphone, percent(&state));
    Ok(())
}

/// `Volume: 0.45 [MUTED]` → 百分比，静音为 0。
fn percent(state: &str) -> i32 {
    let level = state.split_whitespace().nth(1).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
    if state.contains("[MUTED]") { 0 } else { (level * 100.0).round() as i32 }
}
