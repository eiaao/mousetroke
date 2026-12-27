//! `.desktop` 文件：程序标识 ↔ 名称、图标与启动命令。
use std::path::{Path, PathBuf};

use crate::system;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry {
    /// 文件名去掉 `.desktop`，就是配置里的程序标识。
    pub id: String,
    pub name: String,
    pub icon: String,
    pub exec: String,
    pub terminal: bool,
    /// 启动时的工作目录。
    pub directory: Option<String>,
    pub wm_class: String,
    /// .desktop 文件。
    pub path: PathBuf,
    /// 不在程序列表里显示。
    pub hidden: bool,
}

/// 解析 `[Desktop Entry]` 一节；不是程序或已删除（`Hidden=true`）时返回 None。
pub fn parse(id: &str, text: &str, languages: &[String]) -> Option<Entry> {
    let mut entry = Entry { id: id.into(), ..Default::default() };
    let (mut inside, mut application, mut rank) = (false, false, usize::MAX);
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == "[Desktop Entry]";
            continue;
        }
        let Some((key, value)) = line.split_once('=').filter(|_| inside && !line.starts_with('#')) else { continue };
        let (key, value) = (key.trim_end(), value.trim_start());
        match key {
            "Type" => application = value == "Application",
            "Hidden" if value == "true" => return None,
            "NoDisplay" => entry.hidden = value == "true",
            "Icon" => entry.icon = unescape(value),
            "Exec" => entry.exec = unescape(value),
            "Terminal" => entry.terminal = value == "true",
            "Path" if !value.is_empty() => entry.directory = Some(unescape(value)),
            "StartupWMClass" => entry.wm_class = unescape(value),
            _ => {
                // Name[zh_CN]：语言越靠前越优先，没有对应语言时用不带语言的
                let order = match key.strip_prefix("Name") {
                    Some("") => languages.len() * 2,
                    Some(locale) => match locale.strip_prefix('[').and_then(|l| l.strip_suffix(']')).and_then(|l| language_rank(l, languages)) {
                        Some(order) => order,
                        None => continue,
                    },
                    None => continue,
                };
                if order < rank {
                    rank = order;
                    entry.name = unescape(value);
                }
            }
        }
    }
    application.then_some(entry)
}

/// `zh_CN` 对 `zh-CN` 完全相符排在前面，只有语言相符（`de` 对 `de-DE`）排在后面。
fn language_rank(locale: &str, languages: &[String]) -> Option<usize> {
    let locale = locale.split('@').next().unwrap_or_default().replace('_', "-");
    languages.iter().position(|l| *l == locale).map(|i| i * 2).or_else(|| languages.iter().position(|l| l.split('-').next() == Some(&locale)).map(|i| i * 2 + 1))
}

fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        match (c, if c == '\\' { chars.next() } else { None }) {
            (_, None) => out.push(c),
            (_, Some('s')) => out.push(' '),
            (_, Some('n')) => out.push('\n'),
            (_, Some('t')) => out.push('\t'),
            (_, Some('r')) => out.push('\r'),
            (_, Some('\\')) => out.push('\\'),
            (_, Some(other)) => out.extend(['\\', other]),
        }
    }
    out
}

fn load(id: &str, path: &Path, languages: &[String]) -> Option<Entry> {
    let entry = parse(id, &String::from_utf8_lossy(&std::fs::read(path).ok()?), languages)?;
    Some(Entry { path: path.into(), ..entry })
}

/// 程序标识：去掉 .desktop 后缀；有的标识本身就这样结尾（`org.telegram.desktop`），装了的以原样为准。
pub fn identity(name: &str) -> &str {
    name.strip_suffix(".desktop").filter(|_| !system::installed(name)).unwrap_or(name)
}

/// 按标识找：先看文件名，再看窗口类名（`StartupWMClass`）。
pub fn find(identity: &str) -> Option<Entry> {
    let languages = system::languages();
    if !identity.contains('/') {
        for dir in system::data_dirs() {
            for name in [identity.to_owned(), identity.to_lowercase()] {
                if let Some(entry) = load(&name, &dir.join("applications").join(format!("{name}.desktop")), &languages) {
                    return Some(entry);
                }
            }
        }
    }
    all().into_iter().find(|e| !e.wm_class.is_empty() && e.wm_class.eq_ignore_ascii_case(identity))
}

/// 已安装的全部程序；用户目录里的同名文件优先。
pub fn all() -> Vec<Entry> {
    let languages = system::languages();
    let mut seen = std::collections::HashSet::new();
    let mut entries = Vec::new();
    for dir in system::data_dirs() {
        let Ok(files) = std::fs::read_dir(dir.join("applications")) else { continue };
        for path in files.flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "desktop")) {
            let Some(id) = path.file_stem().map(|s| s.to_string_lossy().into_owned()) else { continue };
            if seen.insert(id.clone()) {
                entries.extend(load(&id, &path, &languages));
            }
        }
    }
    entries
}

/// 图标文件：绝对路径直接用；名称在图标主题里找，优先矢量图和大尺寸。
pub fn icon_path(icon: &str) -> Option<PathBuf> {
    if icon.starts_with('/') {
        return Some(icon.into()).filter(|p: &PathBuf| p.is_file());
    }
    if icon.is_empty() || icon.contains('/') {
        return None;
    }
    const FOLDERS: [&str; 11] = [
        "hicolor/scalable/apps", "breeze/apps/48", "breeze/apps/64", "hicolor/256x256/apps", "hicolor/128x128/apps", "hicolor/64x64/apps", "hicolor/48x48/apps",
        "breeze/preferences/32", "breeze/places/64", "hicolor/512x512/apps", "hicolor/32x32/apps",
    ];
    let icons = system::data_dirs().into_iter().map(|d| d.join("icons")).collect::<Vec<_>>();
    let themed = FOLDERS.iter().flat_map(|f| icons.iter().map(move |d| d.join(f)));
    let plain = system::data_dirs().into_iter().map(|d| d.join("pixmaps"));
    themed.chain(plain).flat_map(|d| ["svg", "png"].map(|e| d.join(format!("{icon}.{e}")))).find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_use_the_best_matching_name_and_skip_other_sections() {
        let text = "[Desktop Entry]\nType=Application\nName=Files\nName[zh]=文件\nName[zh_CN]=文件管理器\nName[de]=Dateien\nExec=\"/opt/a b/run\" --new %U\nIcon=x\n[Desktop Action new]\nName=New\nExec=other\n";
        let named = |l: &[&str]| parse("a", text, &l.iter().map(|s| s.to_string()).collect::<Vec<_>>()).unwrap().name;
        assert_eq!(named(&["zh-CN"]), "文件管理器");
        assert_eq!(named(&["zh-TW"]), "文件");
        assert_eq!(named(&["fr-FR", "de-DE"]), "Dateien");
        assert_eq!(named(&["fr-FR"]), "Files");
        assert_eq!(parse("a", text, &[]).unwrap().exec, "\"/opt/a b/run\" --new %U");
        assert!(parse("a", "[Desktop Entry]\nType=Link\nName=x\n", &[]).is_none());
        assert!(parse("a", "[Desktop Entry]\nType=Application\nHidden=true\n", &[]).is_none());
    }
}
