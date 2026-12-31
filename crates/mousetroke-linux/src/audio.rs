//! 音量：用 WirePlumber 的 `wpctl` 调系统默认的输出、录音设备，并显示 Plasma 自己的音量提示。
use mousetroke_core::i18n::{keys, t, tf};
use mousetroke_core::matcher::file_name;
use mousetroke_core::presets::native::LevelChange;
use mousetroke_engine::{push_toast, Target};
use serde_json::Value;

use crate::kwin::Bridge;
use crate::{desktop, identity, kwin, launch};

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
    if state.contains("[MUTED]") {
        0
    } else {
        (level * 100.0).round() as i32
    }
}

struct Stream {
    index: u32,
    pid: u32,
    exe: String,
    level: u8,
}

// PipeWire 的节点号会复用。只用本机 Pulse 兼容层的播放流索引（object.serial），
// 绝不把节点号传给 wpctl，也不按可随意设置的应用显示名称猜测。
fn stream(row: &Value, lookup: impl FnOnce(u32) -> Option<String>) -> Option<Stream> {
    let props = &row["properties"];
    let index = u32::try_from(row["index"].as_u64()?).ok()?;
    if props["media.class"] != "Stream/Output/Audio" || props["object.serial"].as_str()?.parse::<u32>().ok()? != index {
        return None;
    }
    let pid = props["application.process.id"].as_str()?.parse().ok()?;
    let exe = lookup(pid)?;
    if pid == 0 || file_name(&exe) != props["application.process.binary"].as_str()? {
        return None;
    }
    let volume = row["volume"]
        .as_object()?
        .values()
        .map(|v| v["value"].as_u64())
        .collect::<Option<Vec<_>>>()?
        .into_iter()
        .max()?;
    Some(Stream {
        index,
        pid,
        exe,
        level: ((volume.min(65536) * 100 + 32768) / 65536) as u8,
    })
}

fn matches_app<'a>(streams: &'a [Stream], pids: &[u32], chosen: Option<&str>) -> Option<Vec<&'a Stream>> {
    if !pids.is_empty() {
        return Some(streams.iter().filter(|s| pids.contains(&s.pid)).collect());
    }
    let name = chosen?;
    let matches: Vec<_> = streams
        .iter()
        .filter(|s| if name.contains('/') { s.exe == name } else { file_name(&s.exe) == name })
        .collect();
    // 不同程序可能共用同一个解释器。没有窗口标识，只接受唯一的播放进程。
    if let Some(first) = matches.first() {
        if matches.iter().any(|s| s.pid != first.pid) {
            return None;
        }
    }
    Some(matches)
}

/// None 表示类名有歧义，不能再尝试按可执行文件名匹配。空列表才是没有匹配窗口。
fn chosen_pids(windows: &[kwin::AppWindow], name: &str) -> Option<Vec<u32>> {
    if name.contains('/') && !name.ends_with(".desktop") {
        return Some(Vec::new());
    }
    let id = desktop::identity(file_name(name));
    let mut explicit = Vec::new();
    let mut class = None;
    let mut ambiguous = false;
    for w in windows.iter().filter(|w| w.pid != 0) {
        if let Some(desktop) = identity::app_identity(&w.desktop, "", None) {
            if desktop == id {
                explicit.push(w.pid);
            }
        } else if !id.is_empty() && w.class.trim() == id {
            ambiguous |= class.replace(w.pid).is_some_and(|pid| pid != w.pid);
        }
    }
    if !explicit.is_empty() {
        return Some(explicit);
    }
    (!ambiguous).then(|| class.into_iter().collect())
}

pub fn app(chosen: Option<&str>, change: LevelChange, target: Option<&Target>) -> Result<(), String> {
    let missing = || push_toast(t(keys::OVERLAY_APP_MISSING).into(), 1500);
    let target = target.filter(|t| !t.is_desktop && t.pid != 0 && t.wid != 0);
    let Some(name) = chosen.or_else(|| target?.exe.as_deref()).filter(|s| !s.is_empty()) else {
        missing();
        return Ok(());
    };
    let windows = kwin::windows("mousetroke-volume")?;
    let pids = if let Some(chosen) = chosen {
        let Some(pids) = chosen_pids(&windows, chosen) else {
            missing();
            return Ok(());
        };
        pids
    } else {
        let Some(w) = windows.iter().find(|w| target.is_some_and(|t| w.wid() == t.wid && w.pid == t.pid)) else {
            missing();
            return Ok(());
        };
        vec![w.pid]
    };
    // 不跟随 PULSE_SERVER 连接远程服务器，远端的 PID 和本机窗口没有对应关系。
    let runtime = std::env::var("XDG_RUNTIME_DIR").map_err(|_| t(keys::LINUX_AUDIO_SERVICE).to_owned())?;
    let server = format!("--server=unix:{runtime}/pulse/native");
    let output =
        launch::output("/usr/bin/pactl", &[&server, "-f", "json", "list", "sink-inputs"]).map_err(|_| t(keys::LINUX_AUDIO_SERVICE).to_owned())?;
    let rows: Vec<Value> = serde_json::from_str(&output).map_err(|e| e.to_string())?;
    let streams: Vec<_> = rows.iter().filter_map(|row| stream(row, identity::exe_of)).collect();
    let Some(selected) = matches_app(&streams, &pids, chosen) else {
        missing();
        return Ok(());
    };
    let mut shown = None;
    for s in selected {
        let level = change.level_from(s.level);
        launch::output(
            "/usr/bin/pactl",
            &[&server, "set-sink-input-volume", &s.index.to_string(), &format!("{level}%")],
        )?;
        shown.get_or_insert(level);
    }
    let label = file_name(name);
    match shown {
        Some(level) => push_toast(tf(keys::OVERLAY_APP_VOLUME, &[("app", label), ("value", &level.to_string())]), 900),
        None => push_toast(tf(keys::LINUX_AUDIO_UNMATCHED, &[("app", label)]), 1500),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn desktop_identity_precedes_class_and_ambiguous_classes_stop_matching() {
        let w = |pid, desktop: &str| kwin::AppWindow {
            pid,
            desktop: desktop.into(),
            class: "Shared".into(),
            id: String::new(),
            title: String::new(),
            state: String::new(),
        };
        let select = |windows: &[kwin::AppWindow]| chosen_pids(windows, "Shared");
        assert_eq!(select(&[w(1, ""), w(2, "")]), None);
        assert_eq!(select(&[w(1, ""), w(1, "")]), Some(vec![1]));
        assert_eq!(select(&[w(1, ""), w(2, ""), w(3, "Shared.desktop")]), Some(vec![3]));
        assert_eq!(select(&[w(1, "Shared"), w(2, "Shared")]), Some(vec![1, 2]));
        assert_eq!(select(&[w(1, "Other")]), Some(vec![]));
    }

    #[test]
    fn require_live_playback_identity_and_serial() {
        let row = json!({"index": 10, "volume":{"left":{"value":32768},"right":{"value":16384}},
            "properties":{"media.class":"Stream/Output/Audio","object.serial":"10",
            "application.process.id":"7","application.process.binary":"player"}});
        let read = |v: &Value| stream(v, |pid| (pid == 7).then(|| "/opt/player".to_owned()));
        assert_eq!(read(&row).unwrap().level, 50);
        for (name, value) in [
            ("media.class", "Audio/Sink"),
            ("object.serial", "9"),
            ("application.process.id", "0"),
            ("application.process.binary", "other"),
        ] {
            let mut bad = row.clone();
            bad["properties"][name] = json!(value);
            assert!(read(&bad).is_none());
        }
        assert!(stream(&row, |_| None).is_none());
    }

    #[test]
    fn isolate_processes_and_adjust_each_stream_independently() {
        let make = |index, pid, level, exe: &str| Stream {
            index,
            pid,
            level,
            exe: exe.into(),
        };
        let rows = [
            make(10, 7, 95, "/a/play"),
            make(11, 7, 6, "/a/play"),
            make(12, 8, 55, "/a/play"),
            make(13, 9, 50, "/b/play"),
        ];
        let selected = matches_app(&rows, &[7], None).unwrap();
        let levels = |step| {
            selected
                .iter()
                .map(|s| (s.index, LevelChange::By(step).level_from(s.level)))
                .collect::<Vec<_>>()
        };
        assert_eq!(levels(10), [(10, 100), (11, 16)]);
        assert_eq!(levels(-20), [(10, 75), (11, 0)]);
        assert!(matches_app(&rows, &[], None).is_none());
        assert!(matches_app(&rows, &[], Some("play")).is_none());
        assert!(matches_app(&rows, &[], Some("/a/play")).is_none());
        assert!(matches_app(&rows, &[99], Some("play")).unwrap().is_empty());
        assert_eq!(matches_app(&rows, &[], Some("/b/play")).unwrap()[0].index, 13);
    }
}
