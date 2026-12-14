//! 变量系统：命令文本中的 `%MS_*%` 占位符（旧格式里写作 `%<旧前缀>_*%`，导入时转换）。
//!
//! 旧格式导入时占位符自动转换（[`convert_legacy_placeholders`]）：
//! 例如旧格式的选中文字、目标进程号占位符 → `%MS_SELECTED_TEXT%`、`%MS_PID%` …

use std::collections::BTreeMap;

/// 变量表。
pub type Vars = BTreeMap<String, String>;

/// 旧格式占位符 → 我们的变量名。
const LEGACY_TO_MS: &[(&str, &str)] = &[
    ("WG_TARGET_PID", "MS_PID"),
    ("WG_TARGET_EXE", "MS_EXE"),
    ("WG_TARGET_WID", "MS_WID"),
    ("WG_MOUSE_X", "MS_MOUSE_X"),
    ("WG_MOUSE_Y_FLIP", "MS_MOUSE_Y_FLIP"),
    ("WG_MOUSE_Y", "MS_MOUSE_Y"),
    ("WG_TARGET_APP_NAME", "MS_APP_NAME"),
    ("WG_TARGET_WIN_NAME", "MS_WIN_NAME"),
    ("WG_TARGET_MODE", "MS_TARGET_MODE"),
    ("WG_SELECTED_TEXT", "MS_SELECTED_TEXT"),
    ("WG_CLIPBOARD_TEXT", "MS_CLIPBOARD_TEXT"),
];

/// 把旧格式写法（`{<旧前缀>_X}` 或 `%<旧前缀>_X%`）转换为 `%MS_*%`。
pub fn convert_legacy_placeholders(input: &str) -> String {
    let mut out = input.to_string();
    for (old, ms) in LEGACY_TO_MS {
        out = out.replace(&format!("{{{old}}}"), &format!("%{ms}%"));
        out = out.replace(&format!("%{old}%"), &format!("%{ms}%"));
    }
    out
}

/// 展开 `%KEY%` 占位符（未定义的保留原样，便于发现拼写问题）。
pub fn expand(template: &str, vars: &Vars) -> String {
    let mut out = String::with_capacity(template.len());
    let bytes = template.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if let Some(end) = template[i + 1..].find('%') {
                let name = &template[i + 1..i + 1 + end];
                if let Some(v) = vars.get(name) {
                    out.push_str(v);
                    i += end + 2;
                    continue;
                }
            }
        }
        // 按 UTF-8 字符推进
        let ch = template[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// URL 查询参数编码（非保留字符全部百分号编码，UTF-8 字节）。
pub fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// 选中文字是否是一个网址。
pub fn looks_like_url(s: &str) -> bool {
    let s = s.trim();
    s.starts_with("http://") || s.starts_with("https://") || s.starts_with("www.")
}

/// 选中网址动作直接打开（`www.` 补 https://）；其余模板把选中文字编码后代入。
pub fn expand_url(template: &str, vars: &Vars) -> String {
    if let Some(text) = vars.get("MS_SELECTED_TEXT") {
        if template.trim() == "%MS_SELECTED_TEXT%" && looks_like_url(text) {
            let text = text.trim();
            return if text.starts_with("www.") {
                format!("https://{text}")
            } else {
                text.into()
            };
        }
        return expand(&template.replace("%MS_SELECTED_TEXT%", &url_encode(text)), vars);
    }
    expand(template, vars)
}

/// “按住左键 + 键”松开时，补发左键抬起之前要先读选中文字（#181）：抬起会被目标程序当成单击，
/// 可能清掉选区。只认模板里直接写了 `%MS_SELECTED_TEXT%` 的动作——读选中文字是 Mousetroke 自己做的，
/// 这个判断是确定的。预置动作先展开再看。菜单不往里查：菜单项要等用户选了才执行，那时左键早已松开。
pub fn reads_selection(action: &crate::schema::Action, platform: crate::caps::Platform, lang: crate::i18n::Lang) -> bool {
    use crate::presets::native::PreparedAction;
    use crate::schema::Action;
    let uses = |template: &str| template.contains("%MS_SELECTED_TEXT%");
    match action {
        Action::Preset { id, params } => matches!(
            crate::presets::actions::resolve(id, platform, params, lang),
            Ok(PreparedAction::Advanced(expanded)) if reads_selection(&expanded, platform, lang)
        ),
        Action::OpenUrl { url_template, .. } => uses(url_template),
        Action::Shell { script } => uses(script),
        Action::LaunchApp { exe, args, .. } => uses(exe) || args.as_deref().is_some_and(uses),
        _ => false,
    }
}

/// 动作整串就是复制或剪切（[`clipboard_command`]）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardCommand {
    Copy,
    Cut,
}

/// “按住左键 + 键”的动作整串就是复制或剪切（预置动作展开后判断）：保持先执行、再补发左键抬起。
/// 先补发抬起会被当成在选区里单击，选区没了，编辑器还会改成复制整行（#181）。
pub fn copies_selection(action: &crate::schema::Action, platform: crate::caps::Platform, lang: crate::i18n::Lang) -> bool {
    clipboard_command(action, platform, lang).is_some()
}

/// 动作整串是复制还是剪切；其他动作为 None。见 [`copies_selection`]。
pub fn clipboard_command(action: &crate::schema::Action, platform: crate::caps::Platform, lang: crate::i18n::Lang) -> Option<ClipboardCommand> {
    use crate::presets::native::PreparedAction;
    use crate::schema::Action;
    match action {
        Action::Preset { id, params } => match crate::presets::actions::resolve(id, platform, params, lang) {
            Ok(PreparedAction::Advanced(expanded)) => clipboard_command(&expanded, platform, lang),
            _ => None,
        },
        Action::KeySequence { keys, .. } => {
            let command = if platform == crate::caps::Platform::Macos { '#' } else { '^' };
            // 不去空格：解析时空格就是一次空格键，`^c ` 不是纯复制
            let keys = keys.to_ascii_lowercase();
            if keys == format!("{command}c") {
                Some(ClipboardCommand::Copy)
            } else if keys == format!("{command}x") {
                Some(ClipboardCommand::Cut)
            } else {
                None
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars() -> Vars {
        [("MS_PID".to_string(), "1234".to_string()),
         ("MS_SELECTED_TEXT".to_string(), "mousetroke 手势".to_string())]
            .into_iter()
            .collect()
    }

    #[test]
    fn converts_official_placeholders() {
        assert_eq!(
            convert_legacy_placeholders("https://baidu.com/s?wd={WG_SELECTED_TEXT}"),
            "https://baidu.com/s?wd=%MS_SELECTED_TEXT%"
        );
        assert_eq!(
            convert_legacy_placeholders("taskkill /F /PID %WG_TARGET_PID%"),
            "taskkill /F /PID %MS_PID%"
        );
    }

    #[test]
    fn expands_variables() {
        assert_eq!(expand("kill %MS_PID% now", &vars()), "kill 1234 now");
        // 未定义保留原样
        assert_eq!(expand("%MS_UNKNOWN%", &vars()), "%MS_UNKNOWN%");
        // 中文与孤立的 % 不受影响
        assert_eq!(expand("100% 完成", &vars()), "100% 完成");
    }

    #[test]
    fn url_encodes_utf8() {
        assert_eq!(url_encode("a b"), "a%20b");
        assert_eq!(url_encode("手势"), "%E6%89%8B%E5%8A%BF");
    }

    #[test]
    fn url_actions_encode_queries_and_open_selected_urls() {
        let mut values: Vars = [
            ("MS_SELECTED_TEXT".to_string(), "a b&中文".to_string()),
            ("MS_PID".to_string(), "42".to_string()),
        ]
        .into_iter()
        .collect();
        assert_eq!(
            expand_url("https://example.com?q=%MS_SELECTED_TEXT%&pid=%MS_PID%", &values),
            "https://example.com?q=a%20b%26%E4%B8%AD%E6%96%87&pid=42"
        );
        values.insert("MS_SELECTED_TEXT".into(), " https://example.com/?x=1 ".into());
        assert_eq!(expand_url(" %MS_SELECTED_TEXT% ", &values), "https://example.com/?x=1");
        assert_eq!(expand_url("unused", &values), "unused");
        values.insert("MS_SELECTED_TEXT".into(), "https://example.com".into());
        for template in ["https://search.example/?q=%MS_SELECTED_TEXT%", "https://translate.example/?text=%MS_SELECTED_TEXT%"] {
            assert_eq!(expand_url(template, &values), template.replace("%MS_SELECTED_TEXT%", "https%3A%2F%2Fexample.com"));
        }
        values.insert("MS_SELECTED_TEXT".into(), "www.example.com".into());
        assert_eq!(expand_url("%MS_SELECTED_TEXT%", &values), "https://www.example.com");
    }

    #[test]
    fn detects_urls() {
        assert!(looks_like_url("https://example.com"));
        assert!(looks_like_url("www.example.com"));
        assert!(!looks_like_url("搜索词"));
    }
    #[test]
    fn only_actions_whose_templates_use_the_selection_read_it_first() {
        use crate::{caps::Platform, i18n::Lang, schema::Action};
        let action = |json: serde_json::Value| serde_json::from_value::<Action>(json).unwrap();
        let preset = |id: &str, params: serde_json::Value| action(serde_json::json!({"type": "preset", "id": id, "params": params}));
        let reads = [
            preset("text.search", serde_json::json!({})),
            preset("text.search", serde_json::json!({"engine": "custom", "url": "https://example.org/?q=%MS_SELECTED_TEXT%"})),
            preset("text.translate", serde_json::json!({})),
            preset("text.open_selected_url", serde_json::json!({})),
            action(serde_json::json!({"type": "open_url", "url_template": "https://example.org/?q=%MS_SELECTED_TEXT%"})),
            action(serde_json::json!({"type": "shell", "script": "echo %MS_SELECTED_TEXT%"})),
            action(serde_json::json!({"type": "launch_app", "exe": "notepad.exe", "args": "%MS_SELECTED_TEXT%"})),
        ];
        let others = [
            action(serde_json::json!({"type": "key_sequence", "keys": "^a{SLEEP 100}{F2}"})),
            preset("edit.copy", serde_json::json!({})),
            preset("window.minimize", serde_json::json!({})),
            action(serde_json::json!({"type": "open_url", "url_template": "https://example.org/"})),
            action(serde_json::json!({"type": "lua", "code": "-- %MS_SELECTED_TEXT%"})),
            // 菜单项要等用户选了才执行，那时左键早已松开
            action(serde_json::json!({"type": "menu", "columns": 1, "items": [{"label": "search", "action": {"type": "preset", "id": "text.search", "params": {}}}]})),
        ];
        for platform in [Platform::Windows, Platform::Macos] {
            for a in &reads {
                assert!(reads_selection(a, platform, Lang::ZhCn), "{platform:?} {a:?}");
            }
            for a in &others {
                assert!(!reads_selection(a, platform, Lang::ZhCn), "{platform:?} {a:?}");
            }
        }
    }
    #[test]
    fn whole_copy_or_cut_shortcuts_run_before_the_release() {
        use crate::{caps::Platform, i18n::Lang, schema::Action};
        let action = |json: serde_json::Value| serde_json::from_value::<Action>(json).unwrap();
        let keys = |k: &str| action(serde_json::json!({"type": "key_sequence", "keys": k}));
        let preset = |id: &str| action(serde_json::json!({"type": "preset", "id": id, "params": {}}));
        for platform in [Platform::Windows, Platform::Macos] {
            assert!(copies_selection(&preset("edit.copy"), platform, Lang::ZhCn), "{platform:?}");
            assert!(copies_selection(&preset("edit.cut"), platform, Lang::ZhCn), "{platform:?}");
            assert_eq!(clipboard_command(&preset("edit.copy"), platform, Lang::ZhCn), Some(ClipboardCommand::Copy));
            assert_eq!(clipboard_command(&preset("edit.cut"), platform, Lang::ZhCn), Some(ClipboardCommand::Cut));
            assert!(!copies_selection(&preset("edit.paste"), platform, Lang::ZhCn), "{platform:?}");
            assert!(!copies_selection(&preset("text.search"), platform, Lang::ZhCn), "{platform:?}");
        }
        for k in ["^c", "^C", "^x", "^X"] {
            assert!(copies_selection(&keys(k), Platform::Windows, Lang::ZhCn), "{k}");
        }
        for k in ["#c", "#x"] {
            assert!(copies_selection(&keys(k), Platform::Macos, Lang::ZhCn), "{k}");
        }
        // 只认整串就是复制或剪切；Mac 上 Ctrl+C 不是复制
        for (k, platform) in [("^c{ENTER}", Platform::Windows), ("^c ", Platform::Windows), (" ^x", Platform::Windows), ("^a^c", Platform::Windows), ("^c", Platform::Macos), ("#c", Platform::Windows)] {
            assert!(!copies_selection(&keys(k), platform, Lang::ZhCn), "{k} {platform:?}");
        }
    }
}
