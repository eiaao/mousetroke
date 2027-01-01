//! 程序名 → 完整路径：取图标和检测是否安装用，设置界面与弹出菜单共用。
//!
//! 配置里常常只存了文件名（`chrome.exe`），按 完整路径 → 运行中的同名进程 →
//! 注册表 App Paths → 卸载列表的程序图标 → PATH 的顺序找。

use std::path::{Path, PathBuf};

use windows::core::PCWSTR;

/// 找到 exe 的完整路径。
pub fn resolve_exe(exe: &str) -> Option<PathBuf> {
    let exe = &crate::input::expand_environment(exe);
    let p = Path::new(exe);
    if p.is_absolute() {
        return p.exists().then(|| p.to_path_buf());
    }
    let name = mousetroke_core::matcher::file_name(exe);
    if let Some(path) = crate::targeting::running_exe_path(name) {
        return Some(PathBuf::from(path));
    }
    if let Some(path) = app_paths(name) {
        return Some(path);
    }
    if let Some(path) = uninstall_icons().get(&name.to_lowercase()) {
        return Some(path.clone());
    }
    std::env::var_os("PATH").and_then(|paths| std::env::split_paths(&paths).map(|d| d.join(name)).find(|c| c.exists()))
}

/// 注册表 `…\CurrentVersion\App Paths\<name>` 的默认值（大多数安装程序会登记）。
fn app_paths(name: &str) -> Option<PathBuf> {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let key: Vec<u16> = format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{name}").encode_utf16().chain([0]).collect();
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let mut buf = [0u16; 1024];
        let mut len = (buf.len() * 2) as u32;
        let ok = unsafe {
            RegGetValueW(root, PCWSTR(key.as_ptr()), PCWSTR::null(), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut len))
        };
        if ok.is_ok() {
            let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
            let path = PathBuf::from(String::from_utf16_lossy(&buf[..n]).trim_matches('"'));
            if path.exists() {
                return Some(path);
            }
        }
    }
    None
}

/// 卸载列表（“程序和功能”）里登记的程序图标：exe 文件名（小写）→ 路径。
/// QQ、微信、JetBrains 系列等常常不登记 App Paths，但卸载项的 DisplayIcon 多半就是主程序。
/// 每个进程只读一次。
fn uninstall_icons() -> &'static std::collections::HashMap<String, PathBuf> {
    use windows::core::PWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_SZ,
    };
    static ICONS: std::sync::OnceLock<std::collections::HashMap<String, PathBuf>> = std::sync::OnceLock::new();
    ICONS.get_or_init(|| {
        let mut icons = std::collections::HashMap::new();
        let value: Vec<u16> = "DisplayIcon".encode_utf16().chain([0]).collect();
        for (root, path) in [
            (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
            (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
            (HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
        ] {
            let path: Vec<u16> = path.encode_utf16().chain([0]).collect();
            let mut key = HKEY::default();
            if unsafe { RegOpenKeyExW(root, PCWSTR(path.as_ptr()), Some(0), KEY_READ, &mut key) }.0 != 0 {
                continue;
            }
            for index in 0.. {
                let mut name = [0u16; 256];
                let mut name_len = name.len() as u32;
                if unsafe { RegEnumKeyExW(key, index, Some(PWSTR(name.as_mut_ptr())), &mut name_len, None, None, None, None) }.0 != 0 {
                    break;
                }
                let mut buf = [0u16; 1024];
                let mut len = (buf.len() * 2) as u32;
                let read = unsafe {
                    RegGetValueW(key, PCWSTR(name.as_ptr()), PCWSTR(value.as_ptr()), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut len))
                };
                if read.is_err() {
                    continue;
                }
                let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
                let icon = String::from_utf16_lossy(&buf[..n]);
                // 形如 `"C:\…\QQ.exe",0`：去掉图标序号和引号
                let icon = icon.rsplit_once(',').filter(|(_, i)| i.trim().parse::<i32>().is_ok()).map_or(icon.as_str(), |(p, _)| p);
                let exe = PathBuf::from(icon.trim().trim_matches('"'));
                if exe.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) && exe.exists() {
                    if let Some(file) = exe.file_name() {
                        icons.entry(file.to_string_lossy().to_lowercase()).or_insert(exe);
                    }
                }
            }
            unsafe {
                let _ = RegCloseKey(key);
            }
        }
        icons
    })
}
