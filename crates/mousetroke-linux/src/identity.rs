//! 程序标识：设置里选取程序、引擎匹配、忽略程序都用这一个函数，配置里存的就是它的返回值。
use mousetroke_core::matcher::file_name;

/// desktopFileName → 窗口类名 → 可执行文件名。Flatpak、Python、Electron 程序的可执行文件名常常相同，放最后。
/// 大小写保持原样，比较沿用 [`mousetroke_core::matcher::exe_matches`]。
pub fn app_identity(desktop_file: &str, class: &str, exe: Option<&str>) -> Option<String> {
    let desktop = file_name(desktop_file.trim());
    let desktop = desktop.strip_suffix(".desktop").unwrap_or(desktop);
    [desktop, class.trim(), exe.map(file_name).unwrap_or_default()].into_iter().find(|s| !s.is_empty()).map(str::to_owned)
}

/// 进程的可执行文件路径；没有权限或进程已退出时返回 None。
pub fn exe_of(pid: u32) -> Option<String> {
    let path = std::fs::read_link(format!("/proc/{pid}/exe")).ok()?;
    let path = path.to_string_lossy();
    // 程序更新后旧文件被删，内核会加这个后缀
    Some(path.strip_suffix(" (deleted)").unwrap_or(&path).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mousetroke_core::matcher::exe_matches;

    #[test]
    fn identity_prefers_desktop_file_then_class_then_exe() {
        let id = |d, c, e| app_identity(d, c, e).unwrap_or_default();
        assert_eq!(id("org.kde.konsole", "konsole", Some("/usr/bin/konsole")), "org.kde.konsole");
        assert_eq!(id("/usr/share/applications/org.kde.kate.desktop", "", None), "org.kde.kate");
        assert_eq!(id("", "Steam", Some("/usr/bin/python3.13")), "Steam");
        assert_eq!(id(" ", "", Some("/opt/app/run")), "run");
        assert_eq!(app_identity("", "", None), None);
        // 存进配置后，用现有规则能匹配回来（不分大小写）
        assert!(exe_matches("Org.KDE.Konsole", &id("org.kde.konsole", "", None)));
    }
}
