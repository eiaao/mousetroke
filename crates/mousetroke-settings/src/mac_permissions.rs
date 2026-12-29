//! 设置与引擎共用已签名的 bundle 和二进制；TCC 授权身份相同，不向开发用辅助程序授予权限。
use crate::{keys, Msg, MsgResult};
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
pub struct PermissionStatus {
    accessibility: bool,
    input_monitoring: bool,
    engine_ready: Option<bool>,
}

#[tauri::command(async)]
pub fn get_permissions() -> PermissionStatus {
    let engine_ready = mousetroke_mac::instance::input_state().map(|(_, active)| active);
    // 该同步函数作为异步命令在工作线程执行；短命探针让开着的引导也能看到新授权。
    let status = if engine_ready == Some(true) {
        mousetroke_mac::permissions::check()
    } else {
        mousetroke_mac::permissions::check_fresh().unwrap_or_else(mousetroke_mac::permissions::check)
    };
    // CoreGraphics 可能缓存当前进程的拒绝结果；引擎实际装好 tap 也是授权已生效的可靠证据。
    PermissionStatus {
        accessibility: status.accessibility || engine_ready == Some(true),
        input_monitoring: status.input_monitoring || engine_ready == Some(true),
        engine_ready,
    }
}

/// 辅助功能授权页随系统版本变化的样子，界面据此选步骤文案和示意图。
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PermissionPage {
    /// 11–12：系统偏好设置，复选框，修改前可能要先解锁。
    Checkbox,
    /// 13–26：系统设置的“辅助功能”，开关。
    Accessibility,
    /// 27.0–27.2：同一页改名为“设备控制和数据访问”。
    DeviceControl,
    /// 27.3 起：可能要先点“＋”添加，再选允许控制的应用。
    AddApp,
}

impl PermissionPage {
    pub fn current() -> Self {
        let version = objc2_foundation::NSProcessInfo::processInfo().operatingSystemVersion();
        Self::for_version(version.majorVersion, version.minorVersion)
    }

    fn for_version(major: isize, minor: isize) -> Self {
        match (major, minor) {
            (..=12, _) => Self::Checkbox,
            (13..=26, _) => Self::Accessibility,
            (27, ..=2) => Self::DeviceControl,
            _ => Self::AddApp,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    Accessibility,
    InputMonitoring,
}

/// 同步 Tauri 命令在主线程执行；只请求用户点击的那一项，随后打开对应系统面板。
#[tauri::command]
pub fn request_permission(permission: Permission) -> MsgResult<()> {
    let accessibility = matches!(permission, Permission::Accessibility);
    // 有引擎时由真正持有事件 tap 的进程请求并打开面板；仅无引擎时本地回退。
    let result = if mousetroke_mac::instance::engine_running() {
        mousetroke_mac::instance::request_permission(accessibility).map_err(|error| error.to_string())
    } else {
        mousetroke_mac::permissions::request(accessibility)
    };
    result.map_err(|_| Msg::new(keys::MAC_SETTINGS_OPEN_FAILED, &[]))
}

#[tauri::command]
pub fn restart_engine() -> MsgResult<()> {
    mousetroke_mac::instance::request_restart()
        .map_err(|error| Msg::new(keys::ERROR_START_ENGINE, &[("err", error.to_string())]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permission_page_follows_the_system_version() {
        for (major, minor, page, name) in [
            // 按旧 SDK 构建的程序在 Big Sur 上可能读到 10.16，在 Tahoe 上可能读到 16.x。
            (10, 16, PermissionPage::Checkbox, "checkbox"),
            (11, 0, PermissionPage::Checkbox, "checkbox"),
            (12, 7, PermissionPage::Checkbox, "checkbox"),
            (13, 0, PermissionPage::Accessibility, "accessibility"),
            (16, 3, PermissionPage::Accessibility, "accessibility"),
            (26, 4, PermissionPage::Accessibility, "accessibility"),
            (27, 0, PermissionPage::DeviceControl, "device_control"),
            (27, 2, PermissionPage::DeviceControl, "device_control"),
            (27, 3, PermissionPage::AddApp, "add_app"),
            (28, 0, PermissionPage::AddApp, "add_app"),
        ] {
            assert_eq!(PermissionPage::for_version(major, minor), page, "{major}.{minor}");
            // 前端 types.ts 的 PermissionPage 依赖这些名字。
            assert_eq!(serde_json::to_value(page).unwrap(), name);
        }
    }
}
