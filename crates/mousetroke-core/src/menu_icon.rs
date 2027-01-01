//! 弹出菜单项的图标（#328）：配置里的 `icon` → 画什么；没写时按动作自动配。
//! 内置图标的路径与自动规则在 `assets/icons.json`，设置界面（`menuIcon.ts`）用同一份数据，
//! 两边共用 `tests/fixtures/menu-icons.json` 的用例。

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::schema::{Action, MenuItem, WindowOpKind};

/// 上传的图片（`data:image/png;base64,…`）与程序图标（`app:<程序身份>`）的前缀，与分组图标相同。
const IMAGE: &str = "data:image/png;base64,";
const APP: &str = "app:";

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum MenuIcon {
    None,
    /// 内置线条图标，颜色跟随菜单样式。
    Builtin(&'static str),
    /// 程序的图标；本机取不到时用 `or`。
    App { id: String, or: Box<MenuIcon> },
    /// 上传的 PNG 图片（data URL）。
    Image(String),
    /// 网站图标；本机没有存时用首字色块。
    Site { host: String, letter: String },
}

#[derive(Deserialize)]
struct Data {
    paths: HashMap<String, String>,
    tiles: Vec<String>,
    auto: Auto,
}

#[derive(Deserialize)]
struct Auto {
    actions: HashMap<String, String>,
    keys: HashMap<String, String>,
    values: HashMap<String, String>,
    presets: HashMap<String, String>,
}

fn data() -> &'static Data {
    static DATA: OnceLock<Data> = OnceLock::new();
    DATA.get_or_init(|| serde_json::from_str(include_str!("../assets/icons.json")).expect("bundled icons.json is valid"))
}

fn builtin(name: &str) -> Option<MenuIcon> {
    data().paths.get_key_value(name).map(|(name, _)| MenuIcon::Builtin(name))
}

/// 内置图标在 16×16 画布里的 SVG 路径，只描边。
pub fn path(name: &str) -> &'static str {
    data().paths.get(name).map_or("", |p| p)
}

/// 首字色块的底色 0xRRGGBB，同一网站总是同一种。
pub fn tile(host: &str) -> u32 {
    let tiles = &data().tiles;
    let color = &tiles[host.bytes().map(usize::from).sum::<usize>() % tiles.len()];
    u32::from_str_radix(&color[1..], 16).unwrap_or_default()
}

pub fn resolve(item: &MenuItem) -> MenuIcon {
    match item.icon.as_deref() {
        Some("none") => MenuIcon::None,
        Some(icon) if icon.starts_with(IMAGE) => MenuIcon::Image(icon.into()),
        Some(icon) if icon.starts_with(APP) => MenuIcon::App { id: icon[APP.len()..].into(), or: Box::new(auto(item)) },
        // 不认识的名称（新版本加的图标）按自动显示
        icon => icon.and_then(builtin).unwrap_or_else(|| auto(item)),
    }
}

fn auto(item: &MenuItem) -> MenuIcon {
    let rules = &data().auto;
    let site = |url: &str| match site_host(url) {
        Some(host) => {
            let letter = item.label.trim().chars().next().or(host.chars().next()).unwrap_or('?');
            MenuIcon::Site { letter: letter.to_uppercase().collect(), host }
        }
        None => MenuIcon::Builtin("globe"),
    };
    let app = |id: &str| match id.trim() {
        "" => MenuIcon::Builtin("window"),
        id => MenuIcon::App { id: id.into(), or: Box::new(MenuIcon::Builtin("window")) },
    };
    let (kind, specific) = match &item.action {
        Action::OpenUrl { url_template, .. } => return site(url_template),
        Action::LaunchApp { exe, .. } => return app(exe),
        Action::Preset { id, params } => {
            let param = |name: &str| params.get(name).and_then(serde_json::Value::as_str).unwrap_or_default();
            match id.as_str() {
                "open.website" => return site(param("url")),
                "open.app" => return app(param("app")),
                _ => ("preset", rules.presets.get(id).or_else(|| rules.presets.get(id.split('.').next()?))),
            }
        }
        Action::KeySequence { keys, .. } => ("key_sequence", rules.keys.get(keys.trim().to_lowercase().as_str())),
        Action::WindowOp { op, .. } => ("window_op", match op {
            WindowOpKind::ToggleTopmost => rules.values.get("toggle_topmost"),
            WindowOpKind::Close => rules.values.get("close"),
            _ => None,
        }),
        Action::SystemKey { key, .. } => ("system_key", rules.values.get(key.to_lowercase().as_str())),
        Action::Shell { .. } => ("shell", None),
        Action::Lua { .. } => ("lua", None),
        Action::Menu { .. } => ("menu", None),
        Action::Unknown(_) => ("preset", None),
    };
    specific.or_else(|| rules.actions.get(kind)).and_then(|name| builtin(name)).unwrap_or(MenuIcon::None)
}

/// 网址里可以去取图标的域名（小写）。域名含变量、带端口或不是普通域名时为 None。
/// 只有域名会被发送，路径和参数在这里就丢掉了。
pub fn site_host(url: &str) -> Option<String> {
    let url = url.trim();
    let rest = match url.split_once("://") {
        Some((scheme, rest)) => (scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http")).then_some(rest)?,
        None => url,
    };
    let host = rest.split(['/', '?', '#', '\\']).next()?;
    let host = host.rsplit('@').next()?.trim_end_matches('.').to_ascii_lowercase();
    let label = |l: &str| !l.is_empty() && !l.starts_with('-') && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    let ends_with_letter = host.rsplit('.').next().is_some_and(|l| l.starts_with(|c: char| c.is_ascii_alphabetic()));
    (host.contains('.') && host.len() <= 253 && ends_with_letter && host.split('.').all(label)).then_some(host)
}

/// 网站图标存放的文件夹，与日志同在本机，不随配置同步。
pub fn site_dir(log: &std::path::Path) -> std::path::PathBuf {
    log.with_file_name("site-icons")
}

/// 设置了动作、在本系统能执行；否则菜单里变灰、不能点。
pub fn usable(action: &Action) -> bool {
    match action {
        // 只有一个空格也算：发送空格
        Action::KeySequence { keys, .. } => !keys.is_empty(),
        Action::Shell { script: text } | Action::Lua { code: text } | Action::OpenUrl { url_template: text, .. } | Action::LaunchApp { exe: text, .. } => !text.trim().is_empty(),
        Action::Menu { items, .. } => !items.is_empty(),
        Action::WindowOp { .. } | Action::SystemKey { .. } => true,
        Action::Preset { id, params } => crate::presets::actions::resolve(id, crate::caps::Platform::CURRENT, params, crate::i18n::lang()).is_ok(),
        Action::Unknown(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 用例格式：菜单项、应得的图标（`app:…|备用`、`site:域名:首字`、内置名）。
    #[test]
    fn icons_follow_the_cases_shared_with_the_settings_ui() {
        fn text(icon: &MenuIcon) -> String {
            match icon {
                MenuIcon::None => "none".into(),
                MenuIcon::Builtin(name) => name.to_string(),
                MenuIcon::App { id, or } => format!("app:{id}|{}", text(or)),
                MenuIcon::Image(_) => "image".into(),
                MenuIcon::Site { host, letter } => format!("site:{host}:{letter}"),
            }
        }
        let cases: Vec<(MenuItem, String)> = serde_json::from_str(include_str!("../tests/fixtures/menu-icons.json")).unwrap();
        for (item, expected) in cases {
            assert_eq!(text(&resolve(&item)), expected, "{item:?}");
        }
    }

    #[test]
    fn rules_name_existing_icons() {
        let auto = &data().auto;
        for name in [&auto.actions, &auto.keys, &auto.values, &auto.presets].into_iter().flat_map(|m| m.values()) {
            assert!(builtin(name).is_some(), "{name}");
        }
        assert!(data().tiles.iter().all(|c| u32::from_str_radix(&c[1..], 16).is_ok()));
    }

    #[test]
    fn items_without_an_action_are_not_usable() {
        let usable = |json: &str| usable(&serde_json::from_str(json).unwrap());
        assert!(!usable(r#"{"type":"key_sequence","keys":""}"#) && usable(r#"{"type":"key_sequence","keys":"^c"}"#) && usable(r#"{"type":"key_sequence","keys":" "}"#));
        assert!(!usable(r#"{"type":"menu","columns":1,"items":[]}"#) && !usable(r#"{"type":"from_the_future"}"#));
        assert!(!usable(r#"{"type":"preset","id":"open.folder"}"#) && usable(r#"{"type":"preset","id":"edit.copy"}"#));
    }
}
