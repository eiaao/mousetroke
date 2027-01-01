//! 预置动作在 Linux（KDE Plasma 6）上的做法。没列出的动作还没有实现，设置里不提供、默认手势也不放。
//! 桌面类动作直接请 Plasma 执行它自己的快捷键动作，用户改过或去掉快捷键也不影响。
use super::actions::{Expansion, Implementation};
use super::native::{LayoutOp, LevelOp, NativePreset};
use crate::schema::WindowOpKind;

/// 执行 Plasma 注册的全局快捷键动作。
macro_rules! plasma {
    ($component:literal, $action:literal) => {
        Expansion::Shell(concat!("busctl --user call org.kde.kglobalaccel /component/", $component, " org.kde.kglobalaccel.Component invokeShortcut s '", $action, "'"))
    };
}

pub(super) fn implementation(id: &str) -> Implementation {
    use Expansion::{App, Keys, Launch, Native, OpenPath, Search, SelectedUrl, Shell, SystemKey, Translate, Website, Window};
    Implementation::Implemented(match id {
        "capture.snip" => Native(NativePreset::Snip),
        "capture.ocr" => Native(NativePreset::Ocr),
        "capture.llm" => Native(NativePreset::Ask),
        "browser.back" => Keys("%{LEFT}"),
        "browser.forward" => Keys("%{RIGHT}"),
        "browser.reload" => Keys("{F5}"),
        "browser.hard_reload" => Keys("^{F5}"),
        "browser.new_tab" => Keys("^t"),
        "browser.close_tab" => Keys("^w"),
        "browser.reopen_tab" => Keys("^+t"),
        "browser.prev_tab" => Keys("^+{TAB}"),
        "browser.next_tab" => Keys("^{TAB}"),
        "browser.new_window" => Keys("^n"),
        "browser.private_window" => Keys("^+n"),
        "browser.address_bar" => Keys("^l"),
        "browser.find" => Keys("^f"),
        "browser.bookmark" => Keys("^d"),
        "view.zoom_in" => Keys("^="),
        "view.zoom_out" => Keys("^-"),
        "view.zoom_reset" => Keys("^0"),
        "view.top" => Keys("^{HOME}"),
        "view.bottom" => Keys("^{END}"),
        "view.page_up" => Keys("{PGUP}"),
        "view.page_down" => Keys("{PGDN}"),
        "view.fullscreen" => Keys("{F11}"),
        "edit.copy" => Keys("^c"),
        "edit.cut" => Keys("^x"),
        "edit.paste" => Keys("^v"),
        "edit.paste_enter" => Keys("^v{ENTER}"),
        "edit.paste_plain" => Keys("^+v"),
        "edit.select_all" => Keys("^a"),
        "edit.undo" => Keys("^z"),
        "edit.redo" => Keys("^+z"),
        "edit.save" => Keys("^s"),
        "key.enter" => Keys("{ENTER}"),
        "key.backspace" => Keys("{BACKSPACE}"),
        "key.delete" => Keys("{DELETE}"),
        "key.escape" => Keys("{ESC}"),
        "app.quit" => Keys("^q"),
        "window.minimize" => Window(WindowOpKind::Minimize),
        "window.toggle_maximize" => Window(WindowOpKind::ToggleMaximize),
        "window.close" => Window(WindowOpKind::Close),
        "window.toggle_topmost" => Window(WindowOpKind::ToggleTopmost),
        "window.maximize" => Native(NativePreset::Layout(LayoutOp::Maximize)),
        "window.restore" => Native(NativePreset::Layout(LayoutOp::Restore)),
        "window.snap_left" => Native(NativePreset::Layout(LayoutOp::SnapLeft)),
        "window.snap_right" => Native(NativePreset::Layout(LayoutOp::SnapRight)),
        "window.center" => Native(NativePreset::Layout(LayoutOp::Center)),
        "window.next_monitor" => Native(NativePreset::Layout(LayoutOp::NextMonitor)),
        "window.prev_monitor" => Native(NativePreset::Layout(LayoutOp::PrevMonitor)),
        "app.kill" => Shell("kill -9 %MS_PID%"),
        "text.type" => Native(NativePreset::TypeText),
        "text.datetime" => Native(NativePreset::DateTime),
        "text.search" => Search,
        "text.translate" => Translate,
        "text.open_selected_url" => SelectedUrl,
        "text.copy_plain" => Native(NativePreset::CopyPlain),
        "open.website" => Website,
        "open.folder" => OpenPath,
        "open.file" => OpenPath,
        "open.app" => App,
        "desktop.switch_app" => Keys("%{TAB}"),
        "desktop.task_view" => plasma!("kwin", "Overview"),
        "desktop.show" => plasma!("kwin", "Show Desktop"),
        "desktop.prev" => plasma!("kwin", "Switch One Desktop to the Left"),
        "desktop.next" => plasma!("kwin", "Switch One Desktop to the Right"),
        "desktop.launcher" => plasma!("plasmashell", "activate application launcher"),
        "desktop.files" => Shell("xdg-open \"$HOME\""),
        "desktop.clipboard_history" => plasma!("plasmashell", "show-on-mouse-pos"),
        "desktop.emoji" => Launch("org.kde.plasma.emojier"),
        "capture.region" => plasma!("org_kde_spectacle_desktop", "RectangularRegionScreenShot"),
        "capture.screen" => plasma!("org_kde_spectacle_desktop", "FullScreenScreenShot"),
        "capture.tool" => Launch("org.kde.spectacle"),
        "system.lock" => Shell("busctl --user call org.freedesktop.ScreenSaver /ScreenSaver org.freedesktop.ScreenSaver Lock"),
        "system.task_manager" => Launch("org.kde.plasma-systemmonitor"),
        "system.settings" => Launch("systemsettings"),
        "system.calculator" => Launch("org.kde.kcalc"),
        "system.display_off" => Native(NativePreset::DisplayOff),
        "system.sleep" => Native(NativePreset::Sleep),
        "display.brightness_up" => SystemKey("BRIGHTNESS_UP"),
        "display.brightness_down" => SystemKey("BRIGHTNESS_DOWN"),
        "media.play_pause" => SystemKey("PLAY_PAUSE"),
        "media.previous" => SystemKey("PREVIOUS"),
        "media.next" => SystemKey("NEXT"),
        "media.volume_up" => SystemKey("VOLUME_UP"),
        "media.volume_down" => SystemKey("VOLUME_DOWN"),
        "media.mute" => SystemKey("MUTE"),
        "media.set_volume" => Native(NativePreset::SetVolume),
        "media.app_volume_up" => Native(NativePreset::AppVolume(LevelOp::Up)),
        "media.app_volume_down" => Native(NativePreset::AppVolume(LevelOp::Down)),
        "media.app_set_volume" => Native(NativePreset::AppVolume(LevelOp::Set)),
        "media.mic_volume_up" => Native(NativePreset::MicVolume(LevelOp::Up)),
        "media.mic_volume_down" => Native(NativePreset::MicVolume(LevelOp::Down)),
        "media.mic_set_volume" => Native(NativePreset::MicVolume(LevelOp::Set)),
        "media.mic_mute" => Native(NativePreset::MicVolume(LevelOp::Mute)),
        "mousetroke.toggle_pause" => Native(NativePreset::TogglePause),
        "mousetroke.settings" => Native(NativePreset::Settings),
        "mousetroke.cheatsheet" => Native(NativePreset::Cheatsheet),
        "mousetroke.disable_here" => Native(NativePreset::DisableHere),
        _ => return Implementation::Pending { reason_key: "preset.status.pending" },
    })
}

#[cfg(test)]
mod tests {
    use crate::caps::{action_supported, Platform};
    use crate::presets::actions::{Implementation, REGISTRY};
    use crate::schema::{Action, Config, Step};

    /// 上面的表按名称对应：写错名称会悄悄变成“未实现”。
    #[test]
    fn every_entry_names_a_registered_preset() {
        let entries = include_str!("linux.rs").split("#[cfg(test)]").next().unwrap().matches("\" => ").count();
        let implemented = REGISTRY.iter().filter(|p| matches!(p.implementation(Platform::Linux), Implementation::Implemented(_))).count();
        assert_eq!(implemented, entries);
    }

    #[test]
    fn defaults_only_contain_gestures_that_work() {
        let cfg = Config::builtin_for(Platform::Linux);
        assert!(cfg.all_bindings().count() > 25);
        assert_eq!(cfg.all_bindings().filter(|b| b.disabled).count(), 4);
        for b in cfg.all_bindings() {
            assert_eq!(b.disabled, matches!(b.pattern.as_slice(), [Step::Edge { .. }]));
            assert!(action_supported(&b.action, Platform::Linux), "{}", b.name);
            assert!(crate::caps::usable_on(b, Platform::Linux), "{}", b.name);
            assert!(matches!(b.action, Action::Preset { .. }), "{}", b.name);
        }
    }
}
