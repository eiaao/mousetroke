//! 原生预设沿用执行器锁定的目标；阻塞能力只在动作工作线程调用。
use crate::{preset_datetime, preset_layout, preset_power, preset_text, targeting::Target};
use mousetroke_core::presets::native::{LayoutOp, NativeAction, SnipSelection, TextMethod};
use std::time::Duration;

pub(crate) fn execute(action: NativeAction, target: Option<&Target>, vars: &mousetroke_core::vars::Vars) -> Result<(), String> {
    match action {
        NativeAction::Layout(op) => {
            let target = target.ok_or("Gesture target window is missing")?;
            if !mousetroke_core::action_geometry::layout_target_allowed(mousetroke_core::caps::Platform::Windows, target.is_desktop, &target.class, 0) {
                crate::log!("跳过桌面或外壳窗口的布局动作");
                return Ok(());
            }
            let hwnd = target.hwnd;
            match op {
                LayoutOp::SnapLeft => preset_layout::snap_left(hwnd),
                LayoutOp::SnapRight => preset_layout::snap_right(hwnd),
                LayoutOp::Center => preset_layout::center(hwnd),
                LayoutOp::NextMonitor => preset_layout::move_to_next_monitor(hwnd),
                LayoutOp::PrevMonitor => preset_layout::move_to_prev_monitor(hwnd),
                LayoutOp::Maximize => preset_layout::maximize(hwnd),
                LayoutOp::Restore => preset_layout::restore_window(hwnd),
            }
        }
        NativeAction::TypeText { ref text, method, paste_delay_ms } => type_text(text, method, paste_delay_ms),
        NativeAction::DateTime { method, paste_delay_ms, .. } => type_text(
            &action.formatted_text(preset_datetime::local_now())?,
            method,
            paste_delay_ms,
        ),
        NativeAction::CopyPlain => preset_text::copy_plain(),
        NativeAction::DisplayOff => preset_power::display_off(),
        NativeAction::Lock => preset_power::lock(),
        NativeAction::Sleep => preset_power::sleep(),
        NativeAction::TogglePause => {
            if crate::tray::post_engine_cmd(crate::tray::CMD_TOGGLE_PAUSE) {
                Ok(())
            } else {
                Err("Engine control window is unavailable".into())
            }
        }
        NativeAction::Settings => crate::tray::try_open_settings(),
        // 手势列表由执行器交给引擎线程打开（见 engine::execute）；禁用当前程序由引擎处理。
        NativeAction::Cheatsheet | NativeAction::DisableHere => Ok(()),
        NativeAction::Floater(op) => crate::floater::request(op),
        // 在鼠标所在的显示器上播放（不用手势起点：动作可能来自弹出菜单）。
        NativeAction::SetVolume(level) => crate::volume::set_master(level),
        NativeAction::AppVolume { ref app, change } => crate::volume::app(app.as_deref(), change, target),
        NativeAction::MicVolume(change) => crate::volume::mic(change),
        NativeAction::Contrast(delta) => {
            crate::brightness::adjust_contrast(i32::from(delta));
            Ok(())
        }
        NativeAction::Snip { folder, selection } => crate::snip::start(folder, selection, gesture_rect(vars), None, false),
        NativeAction::SnipPin { selection } => crate::snip::start(None, selection, gesture_rect(vars), None, true),
        NativeAction::Ocr { engine, selection, panel } => {
            let area = gesture_rect(vars);
            match (panel, area.filter(|_| selection == SnipSelection::GestureCopy).and_then(crate::read::usable)) {
                // 按手势范围直接显示：记事本这类程序能直接读到文字，不用截整个屏幕
                (Some(panel), Some(area)) => crate::read::start(engine, panel, area),
                (panel, _) => crate::snip::start(None, selection, area, Some(crate::snip::Job::Read { engine, panel }), false),
            }
        }
        NativeAction::Ask { ask, selection, panel } => match crate::llm::ready() {
            Ok(_) => crate::snip::start(None, selection, gesture_rect(vars), Some(crate::snip::Job::Ask { ask, panel }), false),
            // 没设置好就先说清楚，不让人白选一次区域
            Err(e) => {
                mousetroke_engine::push_toast(e.message(), 3200);
                Ok(())
            }
        },
        NativeAction::Effect(effect) => {
            crate::fx::play(effect, None);
            Ok(())
        }
    }
}

/// 手势轨迹的外框（物理像素），没有时为 `None`。
fn gesture_rect(vars: &mousetroke_core::vars::Vars) -> Option<mousetroke_core::snip::Rect> {
    let num = |k: &str| vars.get(k).and_then(|v| v.parse::<i32>().ok());
    Some(mousetroke_core::snip::Rect::from_points((num("MS_GESTURE_LEFT")?, num("MS_GESTURE_TOP")?), (num("MS_GESTURE_RIGHT")?, num("MS_GESTURE_BOTTOM")?)))
}

fn type_text(text: &str, method: TextMethod, paste_delay_ms: u32) -> Result<(), String> {
    match method {
        TextMethod::Paste => preset_text::type_text_via_paste_with_delay(text, Duration::from_millis(paste_delay_ms.into())),
        TextMethod::Type => preset_text::type_text_direct(text),
    }
}
