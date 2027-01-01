//! 原生预设的平台能力。AX 和等待在工作线程，屏幕快照在主线程。
pub use crate::ax::preset_layout::{
    center, maximize, move_to_next_monitor, move_to_prev_monitor, restore_window, snap_left, snap_right, WindowTarget,
};
pub use crate::helpers::Window as GestureWindow;
pub use crate::input::preset_text::{
    copy_plain, type_text_direct, type_text_via_paste, type_text_via_paste_with_delay,
};
pub use mousetroke_core::action_geometry::Monitor;

mod datetime;
mod main_thread;
mod mic;
mod power;
pub use datetime::local_now;
pub(crate) use main_thread::on_main;
pub use power::{display_off, sleep};

use mousetroke_core::presets::native::{LayoutOp, LevelChange, NativeAction, TextMethod};
use std::time::Duration;

pub(crate) fn execute(
    action: NativeAction,
    target: Option<mousetroke_engine::Target>,
    window: Option<GestureWindow>,
    pos: (i32, i32),
    monitors: Vec<Monitor>,
) -> Result<(), String> {
    match action {
        NativeAction::Layout(op) => {
            let target = target.ok_or("Gesture target window is missing")?;
            if !mousetroke_core::action_geometry::layout_target_allowed(mousetroke_core::caps::Platform::Macos, target.is_desktop, &target.class, window.as_ref().map_or(-1, |w| w.layer)) {
                crate::log!("跳过 Finder 桌面或 Dock 的布局动作");
                return Ok(());
            }
            let w = WindowTarget {
                pid: target.pid,
                window: window.as_ref(),
                pos,
                monitors: &monitors,
            };
            match op {
                LayoutOp::SnapLeft => snap_left(w),
                LayoutOp::SnapRight => snap_right(w),
                LayoutOp::Center => center(w),
                LayoutOp::NextMonitor => move_to_next_monitor(w),
                LayoutOp::PrevMonitor => move_to_prev_monitor(w),
                LayoutOp::Maximize => maximize(w),
                LayoutOp::Restore => restore_window(w),
            }
        }
        NativeAction::TypeText { ref text, method, paste_delay_ms } => type_text(text, method, paste_delay_ms),
        NativeAction::DateTime { method, paste_delay_ms, .. } => {
            type_text(&action.formatted_text(local_now()?)?, method, paste_delay_ms)
        }
        NativeAction::CopyPlain => copy_plain(),
        NativeAction::DisplayOff => display_off(),
        NativeAction::Sleep => sleep(),
        NativeAction::TogglePause => on_main(|| {
            crate::app::request_toggle_pause();
            crate::app::wake();
            Ok(())
        }),
        NativeAction::Settings => crate::settings::open_checked(),
        // 这两个由动作队列交给引擎处理（见 actions::tick），不会走到这里。
        NativeAction::Cheatsheet | NativeAction::DisableHere => Ok(()),
        // 悬浮按钮暂只支持 Windows（#215），动作在 Mac 上标为不支持
        NativeAction::Floater(_) => Err("The floating button is Windows-only".into()),
        NativeAction::SetVolume(level) => set_volume(level),
        NativeAction::MicVolume(change) => mic_volume(change),
        // 由动作队列直接交给 `ocr`，不占用执行动作的线程（见 actions::dispatch_native）
        NativeAction::Snip { .. } | NativeAction::SnipPin { .. } | NativeAction::Ocr { .. } | NativeAction::Ask { .. } => Ok(()),
        // 程序音量、对比度没有公开接口，动作在 Mac 上标为不支持；锁屏在 Mac 上用按键
        NativeAction::Lock | NativeAction::AppVolume { .. } | NativeAction::Contrast(_) => Err("This action is Windows-only".into()),
        // 在鼠标所在的屏幕上播放（不用手势起点：动作可能来自弹出菜单）。
        NativeAction::Effect(effect) => {
            crate::fx::play(effect, None);
            Ok(())
        }
    }
}

/// 静音前的输入音量（只在本次运行内记住）：给没有静音开关、用音量 0 模拟静音的设备用。
static MIC_BEFORE_MUTE: std::sync::Mutex<Option<u8>> = std::sync::Mutex::new(None);

/// 默认录音设备的音量和静音。调音量不碰设备的静音；静音切换用设备自己的开关，不改音量，
/// 设备没有静音开关时才用音量 0 模拟。
fn mic_volume(change: LevelChange) -> Result<(), String> {
    use mousetroke_core::i18n::{keys, t, tf};
    let mic = match mic::Mic::default_input() {
        Ok(mic) => mic,
        Err(mic::Missing::NoDevice) => {
            // 没有录音设备：只给友好提示，不当执行失败报出技术错误
            crate::log!("麦克风音量：没有默认录音设备");
            mousetroke_engine::push_toast(t(keys::OVERLAY_MIC_UNAVAILABLE).into(), 1500);
            return Ok(());
        }
        Err(mic::Missing::Other(e)) => return Err(format!("Microphone volume failed: {e}")),
    };
    let result = (|| -> Result<String, String> {
        let LevelChange::ToggleMute { restore } = change else {
            let level = change.level_from(mic.volume()?);
            mic.set_volume(level)?;
            return Ok(tf(keys::OVERLAY_MIC_VOLUME, &[("value", &level.to_string())]));
        };
        let muted = match mic.muted()? {
            Some(muted) => {
                mic.set_muted(!muted)?;
                !muted
            }
            None => {
                let mut remembered = MIC_BEFORE_MUTE.lock().unwrap_or_else(|e| e.into_inner());
                let level = LevelChange::toggle_by_level(mic.volume()?, &mut remembered, restore);
                mic.set_volume(level)?;
                level == 0
            }
        };
        Ok(t(if muted { keys::OVERLAY_MIC_MUTED } else { keys::OVERLAY_MIC_UNMUTED }).to_string())
    })();
    let msg = result.map_err(|e| format!("Microphone volume failed: {e}"))?;
    mousetroke_engine::push_toast(msg, 900);
    Ok(())
}

/// 系统输出音量百分比（AppleScript，不需要额外权限）。
fn set_volume(level: u8) -> Result<(), String> {
    let status = std::process::Command::new("/usr/bin/osascript")
        .args(["-e", &format!("set volume output volume {}", level.min(100))])
        .status()
        .map_err(|e| format!("Run osascript failed: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("osascript exited with {status}")) }
}

fn type_text(text: &str, method: TextMethod, paste_delay_ms: u32) -> Result<(), String> {
    match method {
        TextMethod::Paste => type_text_via_paste_with_delay(text, Duration::from_millis(paste_delay_ms.into())),
        TextMethod::Type => type_text_direct(text),
    }
}

/// 将此快照与 WindowOp 已有的 pid/window/pos 一起交给 AX 工作线程。
pub fn monitors(mtm: objc2::MainThreadMarker) -> Result<Vec<Monitor>, String> {
    use mousetroke_core::action_geometry::{from_bottom_left, Rect};
    use objc2_app_kit::NSScreen;
    objc2::rc::autoreleasepool(|_| {
        let screens = NSScreen::screens(mtm);
        let primary = screens.firstObject().ok_or("No screens available")?;
        let primary_top = primary.frame().origin.y + primary.frame().size.height;
        let rect = |r: objc2_foundation::NSRect| {
            from_bottom_left(
                Rect {
                    x: r.origin.x,
                    y: r.origin.y,
                    width: r.size.width,
                    height: r.size.height,
                },
                primary_top,
            )
            .ok_or_else(|| "Invalid screen coordinates".to_string())
        };
        screens
            .iter()
            .map(|screen| {
                Ok(Monitor {
                    bounds: rect(screen.frame())?,
                    work_area: rect(screen.visibleFrame())?,
                })
            })
            .collect()
    })
}
