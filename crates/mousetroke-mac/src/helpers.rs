//! 可在 Windows 验证的 macOS 纯逻辑，不调用系统 API。
#[cfg(target_os = "macos")]
use crate::overlay::geometry::Rect;
#[cfg(not(target_os = "macos"))]
use crate::overlay_geometry::Rect;
#[cfg(test)]
use mousetroke_core::vars::{self, Vars};

#[derive(Clone, Debug)]
pub struct Window {
    pub pid: u32,
    pub wid: usize,
    pub layer: i32,
    /// Window Server 自己的窗口（菜单栏、光标、桌面背景条），没有所属程序。
    pub server: bool,
    pub bounds: Rect,
}

pub fn hit_test(windows: &[Window], x: f64, y: f64) -> Option<&Window> {
    windows
        .iter()
        .find(|w| w.layer == 0 && w.bounds.contains(x, y))
}

/// 没有普通窗口、也没有系统外壳的一点上是什么。
pub enum Spot<'a> {
    /// 访达的桌面窗口（空白处和图标都在这一扇里）。
    Desktop(&'a Window),
    /// 菜单栏，属于前台程序。
    MenuBar,
    /// 认不清：别的程序的浮动面板或透明窗、小组件，或者找不到访达的桌面窗口。
    Unknown,
}

/// 从前到后只跳过认得的穿透窗，直到遇见访达的桌面；认不清就不当成桌面。
/// `windows` 含桌面元素；`owner` 给出窗口所属程序的 bundle id，查不到时为空。
pub fn spot<'a>(windows: &'a [Window], screens: &[Rect], x: f64, y: f64, owner: impl Fn(&Window) -> Option<String>) -> Spot<'a> {
    /// kCGDesktopIconWindowLevel、kCGMainMenuWindowLevel、kCGScreenSaverWindowLevel。
    const DESKTOP_ICONS: i32 = -2147483603;
    const MENU_BAR: i32 = 24;
    const SCREEN_SAVER: i32 = 1000;
    let fills = |w: &Window| screens.iter().any(|s| s.contains(x, y) && covers(w.bounds, *s));
    for w in windows.iter().filter(|w| w.bounds.contains(x, y)) {
        match owner(w).as_deref() {
            Some("com.apple.finder") if w.layer == DESKTOP_ICONS => return Spot::Desktop(w),
            // 程序坞常驻的透明窗；点墙纸显示桌面时 WindowManager 多出来的一层
            Some("com.apple.dock" | "com.apple.WindowManager") if w.layer > 0 && fills(w) => {}
            // 本程序的轨迹和动画
            _ if w.pid == std::process::id() && w.layer >= SCREEN_SAVER => {}
            _ if w.server && w.layer == MENU_BAR => return Spot::MenuBar,
            // Window Server 的光标，和盖在桌面上的背景条
            _ if w.server && (w.layer < 0 || w.layer >= SCREEN_SAVER) => {}
            _ => return Spot::Unknown,
        }
    }
    Spot::Unknown
}

pub fn covers(window: Rect, screen: Rect) -> bool {
    (window.x - screen.x).abs() <= 2.0
        && (window.y - screen.y).abs() <= 2.0
        && (window.w - screen.w).abs() <= 2.0
        && (window.h - screen.h).abs() <= 2.0
}

/// 作用域身份使用 bundle id；无 bundle 的命令行程序回退到可执行文件路径。
pub fn identity(
    _bundle: Option<String>,
    executable: Option<String>,
    id: String,
) -> (Option<String>, String) {
    (if id.is_empty() { executable } else { Some(id.clone()) }, id)
}

pub fn menu_point(x: f64, y: f64, primary_height: f64) -> (f64, f64) {
    (x, primary_height - y)
}

pub fn media_code(key: &str) -> Option<u16> {
    Some(match key.to_ascii_uppercase().as_str() {
        "PLAY" | "PLAY_PAUSE" | "MEDIA_PLAY" => 16,
        "NEXT" | "MEDIA_NEXT" => 17,
        "PREVIOUS" | "MEDIA_PREVIOUS" | "MEDIA_PREV" => 18,
        "MUTE" | "VOLUME_MUTE" => 7,
        "VOLUME_UP" | "SOUND_UP" => 0,
        "VOLUME_DOWN" | "SOUND_DOWN" => 1,
        "BRIGHTNESS_UP" => 2,
        "BRIGHTNESS_DOWN" => 3,
        _ => return None,
    })
}

/// 音量、亮度键每下一档（1/16）：幅度（%）折算成按几下，向下取整、至少一下。
pub fn media_presses(step: Option<u32>) -> u32 {
    step.map_or(1, |s| s.min(50) * 16 / 100).max(1)
}

pub fn media_data1(code: u16, down: bool) -> isize {
    ((code as isize) << 16) | ((if down { 0xA } else { 0xB }) << 8)
}

/// LaunchApp.args 使用 shell 风格引号分词，但不执行 shell 展开或替换。
pub fn arguments(text: &str) -> Option<Vec<String>> {
    let mut args = Vec::new();
    let mut word = String::new();
    let mut quote = None;
    let mut escape = false;
    let mut started = false;
    for ch in text.chars() {
        if escape {
            word.push(ch);
            escape = false;
        } else if ch == '\\' && quote != Some('\'') {
            escape = true;
            started = true;
        } else if quote == Some(ch) {
            quote = None;
        } else if quote.is_none() && matches!(ch, '\'' | '"') {
            quote = Some(ch);
            started = true;
        } else if quote.is_none() && ch.is_whitespace() {
            if started {
                args.push(std::mem::take(&mut word));
                started = false;
            }
        } else {
            word.push(ch);
            started = true;
        }
    }
    if escape || quote.is_some() {
        return None;
    }
    if started {
        args.push(word);
    }
    Some(args)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn media_presses_round_down_to_whole_steps() {
        for (step, presses) in [(None, 1), (Some(1), 1), (Some(2), 1), (Some(10), 1), (Some(13), 2), (Some(50), 8), (Some(u32::MAX), 8)] {
            assert_eq!(media_presses(step), presses, "{step:?}");
        }
    }
    #[test]
    fn window_selection_is_front_to_back_layer_zero_and_half_open() {
        let bounds = Rect {
            x: -100.0,
            y: 50.0,
            w: 100.0,
            h: 80.0,
        };
        let rows: Vec<_> = [9, 0, 0]
            .into_iter()
            .enumerate()
            .map(|(i, layer)| Window {
                pid: 42,
                wid: i,
                layer,
                server: false,
                bounds,
            })
            .collect();
        assert_eq!(hit_test(&rows, -50.0, 70.0).unwrap().wid, 1);
        assert!(hit_test(&rows, 0.0, 70.0).is_none());
        assert_eq!(hit_test(&rows, -100.0, 50.0).unwrap().pid, 42);
        assert!(covers(bounds, bounds));
        assert!(!covers(Rect { w: 90.0, ..bounds }, bounds));
    }
    #[test]
    fn bundle_identity_matches_existing_scopes() {
        let (exe, class) = identity(
            Some("/Applications/Google Chrome.app".into()),
            Some("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome".into()),
            "com.google.Chrome".into(),
        );
        let exe = exe.unwrap();
        assert_eq!(class, "com.google.Chrome");
        assert_eq!(exe, "com.google.Chrome");
        assert!(mousetroke_core::matcher::exe_matches(
            "com.google.Chrome",
            &exe
        ));
        assert_eq!(
            identity(None, Some("/bin/tool".into()), String::new())
                .0
                .as_deref(),
            Some("/bin/tool")
        );
    }
    #[test]
    fn media_encoding_and_menu_coordinates() {
        assert_eq!(media_data1(16, true), 0x100A00);
        assert_eq!(media_data1(16, false), 0x100B00);
        for (name, code) in [
            ("PLAY", 16),
            ("NEXT", 17),
            ("PREVIOUS", 18),
            ("MUTE", 7),
            ("SOUND_UP", 0),
            ("SOUND_DOWN", 1),
            ("BRIGHTNESS_UP", 2),
            ("BRIGHTNESS_DOWN", 3),
        ] {
            assert_eq!(media_code(name), Some(code));
        }
        assert_eq!(media_code("unknown"), None);
        assert_eq!(menu_point(-200.0, -100.0, 900.0), (-200.0, 1000.0));
        assert_eq!(menu_point(100.0, 1200.0, 900.0), (100.0, -300.0));
    }
    #[test]
    fn variable_expansion_and_launch_arguments() {
        let values = Vars::from([("MS_PID".into(), "42".into())]);
        assert_eq!(
            vars::expand("/bin/kill -9 %MS_PID%", &values),
            "/bin/kill -9 42"
        );
        assert_eq!(
            arguments("one 'two three' \"\""),
            Some(vec!["one".into(), "two three".into(), "".into()])
        );
        assert!(arguments("'unterminated").is_none());
    }
}
