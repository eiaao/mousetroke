//! 路径、本地时间、系统语言等零碎的系统查询。
use std::path::PathBuf;

use mousetroke_core::action_datetime::LocalDateTime;

/// XDG 目录：环境变量优先，否则为 `$HOME/<fallback>`。
fn xdg(variable: &str, fallback: &str) -> PathBuf {
    let set = std::env::var_os(variable).map(PathBuf::from).filter(|p| p.is_absolute());
    set.unwrap_or_else(|| std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| ".".into()).join(fallback))
}

pub fn log_path() -> PathBuf {
    xdg("XDG_STATE_HOME", ".local/state").join("mousetroke/mousetroke.log")
}

fn local_tm() -> (libc::tm, u32) {
    // 安全：两个结构体都由调用填写，全零是有效初值。
    unsafe {
        let (mut now, mut tm): (libc::timespec, libc::tm) = (std::mem::zeroed(), std::mem::zeroed());
        libc::clock_gettime(libc::CLOCK_REALTIME, &mut now);
        libc::localtime_r(&now.tv_sec, &mut tm);
        (tm, (now.tv_nsec / 1_000_000) as u32)
    }
}

pub fn timestamp() -> String {
    let (t, ms) = local_tm();
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{ms:03}", t.tm_year + 1900, t.tm_mon + 1, t.tm_mday, t.tm_hour, t.tm_min, t.tm_sec)
}

pub fn local_now() -> LocalDateTime {
    let (t, _) = local_tm();
    LocalDateTime { year: (t.tm_year + 1900) as u16, month: (t.tm_mon + 1) as u8, day: t.tm_mday as u8, hour: t.tm_hour as u8, minute: t.tm_min as u8, second: t.tm_sec as u8 }
}

/// 界面语言，按优先级：`zh_CN.UTF-8` → `zh-CN`。
pub fn languages() -> Vec<String> {
    parse_languages(|name| std::env::var(name).ok())
}

fn parse_languages(var: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"].into_iter().filter_map(&var).find(|v| !v.is_empty()).unwrap_or_default();
    // 与 gettext 相同：区域设置是 C 时忽略 LANGUAGE
    let preferred = if locale.is_empty() || locale.starts_with("C") || locale == "POSIX" { String::new() } else { var("LANGUAGE").unwrap_or_default() };
    preferred
        .split(':')
        .chain([locale.as_str()])
        .map(|l| l.split(['.', '@']).next().unwrap_or_default().replace('_', "-"))
        .filter(|l| !l.is_empty() && l != "C" && l != "POSIX")
        .collect()
}

/// 查找 `applications`、`icons` 的目录，用户目录在前。
pub fn data_dirs() -> Vec<PathBuf> {
    let shared = std::env::var("XDG_DATA_DIRS").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    std::iter::once(data_home()).chain(std::env::split_paths(&shared)).collect()
}

pub fn data_home() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share")
}

pub fn config_home() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config")
}

/// 有没有这个程序标识对应的 .desktop 文件（决定默认配置建哪些程序分组）。
pub fn installed(identity: &str) -> bool {
    data_dirs().iter().any(|d| d.join(format!("applications/{identity}.desktop")).exists())
}

/// 同一文件夹里的另一个程序；没有时交给 PATH 去找。
pub fn sibling(name: &str) -> PathBuf {
    std::env::current_exe().ok().map(|p| p.with_file_name(name)).filter(|p| p.exists()).unwrap_or_else(|| name.into())
}

/// 启动设置程序，`about` 为 true 时打开关于页。返回 false 表示没找到。
pub fn open_settings(config: &std::path::Path, about: bool) -> bool {
    let program = sibling("mousetroke-settings");
    let about = about.then_some("--about".as_ref());
    crate::launch::run(&program, std::iter::once(config.as_os_str()).chain(about)).map_err(|e| crate::log!("启动 {} 失败: {e}", program.display())).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_follow_gettext_precedence() {
        let with = |pairs: &'static [(&str, &str)]| parse_languages(|n| pairs.iter().find(|(k, _)| *k == n).map(|(_, v)| v.to_string()));
        assert_eq!(with(&[("LANG", "zh_CN.UTF-8")]), ["zh-CN"]);
        assert_eq!(with(&[("LANG", "en_US.UTF-8"), ("LANGUAGE", "zh_TW:de")]), ["zh-TW", "de", "en-US"]);
        assert!(with(&[("LANG", "C.UTF-8"), ("LANGUAGE", "de")]).is_empty());
    }
}
