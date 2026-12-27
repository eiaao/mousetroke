//! 开机自启：用户的 `autostart` 文件夹里的 .desktop 文件。系统设置的“自动启动”里也能看到、能关闭。
use std::path::{Path, PathBuf};

use mousetroke_linux::system;

fn file() -> PathBuf {
    system::config_home().join("autostart/org.mousetroke.Mousetroke.desktop")
}

pub fn is_enabled() -> bool {
    std::fs::read_to_string(file()).is_ok_and(|t| !t.lines().any(|l| l.trim() == "Hidden=true"))
}

pub fn set(on: bool, exe: &Path) -> std::io::Result<()> {
    let file = file();
    if !on {
        return match std::fs::remove_file(file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    std::fs::create_dir_all(file.parent().unwrap_or(Path::new("/")))?;
    std::fs::write(file, entry(exe))
}

fn entry(exe: &Path) -> String {
    // 引号里的特殊字符先按 Exec 规则转义，再按 .desktop 的字符串规则转义反斜杠；% 是占位符，要写两个
    let mut quoted = String::new();
    for c in exe.to_string_lossy().chars() {
        match c {
            '"' | '`' | '$' | '\\' => quoted.extend(['\\', '\\', c]),
            '%' => quoted.push_str("%%"),
            c => quoted.push(c),
        }
        if c == '\\' {
            quoted.push('\\');
        }
    }
    format!("[Desktop Entry]\nType=Application\nName=Mousetroke\nIcon=org.mousetroke.Mousetroke\nExec=\"{quoted}\" run\nX-KDE-autostart-phase=2\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use mousetroke_linux::{desktop, launch};

    /// 用启动程序的同一套解析读回来：路径里的特殊字符不走样。
    #[test]
    fn unusual_paths_survive_the_exec_line() {
        let path = r#"/home/a b/100%/$x`"\y/mousetroke"#;
        let entry = desktop::parse("m", &entry(Path::new(path)), &[]).unwrap();
        assert_eq!(launch::command_line(&entry, vec![]).unwrap(), [path, "run"]);
    }
}
