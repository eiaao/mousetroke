//! 内置的"建议禁用手势"程序清单：这些程序自己要用右键/中键拖动（远程操作、视图旋转/平移），
//! 手势会和它们抢鼠标键。全屏游戏已由全屏自动暂停覆盖，不在此列。
//!
//! 显示名与类别都是词条：`preset.app.<exe 小写、空格换下划线>` 与 `preset.category.*`。
//! 产品名（ToDesk、Blender…）在两种语言里通常一样，但"远程桌面连接"这类是系统组件的
//! 本地化名称，仍然进词条。

use crate::i18n::keys;

pub mod actions;
mod linux;
pub mod native;

/// 建议禁用的类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresetCategory {
    /// 远程桌面与虚拟机。
    Remote,
    /// 3D 建模与设计。
    Design,
    /// 游戏引擎编辑器。
    GameDev,
}

impl PresetCategory {
    /// 类别显示名的词条键。
    pub fn key(self) -> &'static str {
        match self {
            Self::Remote => keys::PRESET_CATEGORY_REMOTE,
            Self::Design => keys::PRESET_CATEGORY_DESIGN,
            Self::GameDev => keys::PRESET_CATEGORY_GAMEDEV,
        }
    }
}

/// (exe 文件名, 显示名词条键, 类别)
pub const DISABLE_SUGGESTIONS: &[(&str, &str, PresetCategory)] = &[
    ("mstsc.exe", keys::PRESET_APP_MSTSC, PresetCategory::Remote),
    ("ToDesk.exe", keys::PRESET_APP_TODESK, PresetCategory::Remote),
    ("SunloginClient.exe", keys::PRESET_APP_SUNLOGINCLIENT, PresetCategory::Remote),
    ("AnyDesk.exe", keys::PRESET_APP_ANYDESK, PresetCategory::Remote),
    ("TeamViewer.exe", keys::PRESET_APP_TEAMVIEWER, PresetCategory::Remote),
    ("rustdesk.exe", keys::PRESET_APP_RUSTDESK, PresetCategory::Remote),
    ("parsecd.exe", keys::PRESET_APP_PARSECD, PresetCategory::Remote),
    ("vmware.exe", keys::PRESET_APP_VMWARE, PresetCategory::Remote),
    ("vmconnect.exe", keys::PRESET_APP_VMCONNECT, PresetCategory::Remote),
    ("VirtualBoxVM.exe", keys::PRESET_APP_VIRTUALBOXVM, PresetCategory::Remote),
    ("blender.exe", keys::PRESET_APP_BLENDER, PresetCategory::Design),
    ("acad.exe", keys::PRESET_APP_ACAD, PresetCategory::Design),
    ("SLDWORKS.exe", keys::PRESET_APP_SLDWORKS, PresetCategory::Design),
    ("3dsmax.exe", keys::PRESET_APP_3DSMAX, PresetCategory::Design),
    ("maya.exe", keys::PRESET_APP_MAYA, PresetCategory::Design),
    ("SketchUp.exe", keys::PRESET_APP_SKETCHUP, PresetCategory::Design),
    ("Rhino.exe", keys::PRESET_APP_RHINO, PresetCategory::Design),
    ("Cinema 4D.exe", keys::PRESET_APP_CINEMA_4D, PresetCategory::Design),
    ("UnrealEditor.exe", keys::PRESET_APP_UNREALEDITOR, PresetCategory::GameDev),
    ("Unity.exe", keys::PRESET_APP_UNITY, PresetCategory::GameDev),
];

/// macOS 的应用身份均为 bundle id，避免安装位置或语言影响匹配。
pub const MAC_DISABLE_SUGGESTIONS: &[(&str, &str, PresetCategory)] = &[
    ("com.parallels.desktop.console", keys::PRESET_APP_PARALLELS, PresetCategory::Remote),
    ("com.vmware.fusion", keys::PRESET_APP_FUSION, PresetCategory::Remote),
    ("com.microsoft.rdc.macos", keys::PRESET_APP_WINDOWS_APP, PresetCategory::Remote),
    ("com.apple.ScreenSharing", keys::PRESET_APP_SCREEN_SHARING, PresetCategory::Remote),
    ("org.virtualbox.app.VirtualBoxVM", keys::PRESET_APP_VIRTUALBOXVM, PresetCategory::Remote),
    ("org.blenderfoundation.blender", keys::PRESET_APP_BLENDER, PresetCategory::Design),
    ("net.maxon.cinema4d", keys::PRESET_APP_CINEMA_4D, PresetCategory::Design),
    ("com.autodesk.Maya", keys::PRESET_APP_MAYA, PresetCategory::Design),
    ("com.unity3d.UnityEditor", keys::PRESET_APP_UNITY, PresetCategory::GameDev),
    ("com.epicgames.UnrealEditor", keys::PRESET_APP_UNREALEDITOR, PresetCategory::GameDev),
];

/// KWin 报告的程序标识，逐个装上后核对过；拿不准的（如 VMware、VirtualBox 的虚拟机窗口）不列。
pub const LINUX_DISABLE_SUGGESTIONS: &[(&str, &str, PresetCategory)] = &[
    ("org.remmina.Remmina", keys::PRESET_APP_REMMINA, PresetCategory::Remote),
    ("org.kde.krdc", keys::PRESET_APP_KRDC, PresetCategory::Remote),
    ("rustdesk", keys::PRESET_APP_RUSTDESK, PresetCategory::Remote),
    ("com.teamviewer.TeamViewer", keys::PRESET_APP_TEAMVIEWER, PresetCategory::Remote),
    ("virt-manager", keys::PRESET_APP_VIRT_MANAGER, PresetCategory::Remote),
    ("remote-viewer", keys::PRESET_APP_REMOTE_VIEWER, PresetCategory::Remote),
    ("org.gnome.Boxes", keys::PRESET_APP_GNOME_BOXES, PresetCategory::Remote),
    ("blender", keys::PRESET_APP_BLENDER, PresetCategory::Design),
];

/// 内置分组模板（#148）：新用户的默认配置带这 4 个分组；“新建分组”时作为推荐。
pub struct GroupTemplate {
    /// 模板 id，也是默认配置里分组的作用域 id（`group-<id>`）。
    pub id: &'static str,
    /// 分组名词条键（`builtin.group.*`）。
    pub name_key: &'static str,
    /// 内置图标键。
    pub icon: &'static str,
    /// 成员程序身份：Windows 为 exe 文件名，macOS 为 bundle id。
    pub members: &'static [&'static str],
}

pub const GROUP_TEMPLATES: &[GroupTemplate] = &[
    GroupTemplate { id: "browsers", name_key: keys::BUILTIN_GROUP_BROWSERS, icon: "browser", members: &["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe"] },
    GroupTemplate { id: "code", name_key: keys::BUILTIN_GROUP_CODE, icon: "code", members: &["Code.exe", "Cursor.exe", "idea64.exe", "pycharm64.exe", "devenv.exe", "sublime_text.exe", "notepad++.exe"] },
    GroupTemplate { id: "office", name_key: keys::BUILTIN_GROUP_OFFICE, icon: "office", members: &["WINWORD.EXE", "EXCEL.EXE", "POWERPNT.EXE", "wps.exe", "et.exe", "wpp.exe"] },
    GroupTemplate { id: "chat", name_key: keys::BUILTIN_GROUP_CHAT, icon: "chat", members: &["WeChat.exe", "Weixin.exe", "QQ.exe", "Telegram.exe", "slack.exe", "Discord.exe", "ms-teams.exe", "DingTalk.exe", "Feishu.exe"] },
];

pub const MAC_GROUP_TEMPLATES: &[GroupTemplate] = &[
    GroupTemplate { id: "browsers", name_key: keys::BUILTIN_GROUP_BROWSERS, icon: "browser", members: &["com.google.Chrome", "com.microsoft.edgemac", "org.mozilla.firefox", "com.brave.Browser", "com.operasoftware.Opera", "com.vivaldi.Vivaldi", "com.apple.Safari"] },
    GroupTemplate { id: "code", name_key: keys::BUILTIN_GROUP_CODE, icon: "code", members: &["com.microsoft.VSCode", "com.todesktop.230313mzl4w4u92", "com.jetbrains.intellij", "com.jetbrains.intellij.ce", "com.jetbrains.pycharm", "com.jetbrains.pycharm.ce", "com.sublimetext.4", "com.apple.dt.Xcode"] },
    GroupTemplate { id: "office", name_key: keys::BUILTIN_GROUP_OFFICE, icon: "office", members: &["com.microsoft.Word", "com.microsoft.Excel", "com.microsoft.Powerpoint", "com.apple.iWork.Pages", "com.apple.iWork.Numbers", "com.apple.iWork.Keynote"] },
    GroupTemplate { id: "chat", name_key: keys::BUILTIN_GROUP_CHAT, icon: "chat", members: &["com.tencent.xinWeChat", "com.tencent.qq", "ru.keepcoder.Telegram", "com.tdesktop.Telegram", "com.tinyspeck.slackmacgap", "com.hnc.Discord", "com.microsoft.teams2", "com.alibaba.DingTalkMac"] },
];

/// 成员为 .desktop 文件名（不含后缀）；同一程序的 deb、Snap、Flatpak 名称常常不同。
pub const LINUX_GROUP_TEMPLATES: &[GroupTemplate] = &[
    GroupTemplate { id: "browsers", name_key: keys::BUILTIN_GROUP_BROWSERS, icon: "browser", members: &["firefox", "firefox_firefox", "org.mozilla.firefox", "google-chrome", "com.google.Chrome", "chromium", "chromium_chromium", "microsoft-edge", "brave-browser", "opera", "vivaldi-stable", "org.kde.falkon"] },
    GroupTemplate { id: "code", name_key: keys::BUILTIN_GROUP_CODE, icon: "code", members: &["code", "code_code", "com.visualstudio.code", "cursor", "jetbrains-idea", "jetbrains-pycharm", "sublime_text", "org.kde.kate", "org.kde.kwrite", "org.kde.kdevelop"] },
    GroupTemplate { id: "office", name_key: keys::BUILTIN_GROUP_OFFICE, icon: "office", members: &["libreoffice-writer", "libreoffice-calc", "libreoffice-impress", "wps-office-wps", "wps-office-et", "wps-office-wpp", "org.onlyoffice.desktopeditors"] },
    GroupTemplate { id: "chat", name_key: keys::BUILTIN_GROUP_CHAT, icon: "chat", members: &["wechat", "qq", "org.telegram.desktop", "telegram-desktop_telegram-desktop", "slack", "discord", "com.discordapp.Discord"] },
];

/// 指定平台的分组模板。
pub fn group_templates_for(platform: crate::caps::Platform) -> &'static [GroupTemplate] {
    match platform {
        crate::caps::Platform::Macos => MAC_GROUP_TEMPLATES,
        crate::caps::Platform::Linux => LINUX_GROUP_TEMPLATES,
        crate::caps::Platform::Windows => GROUP_TEMPLATES,
    }
}

pub fn disable_suggestions() -> &'static [(&'static str, &'static str, PresetCategory)] {
    if cfg!(target_os = "macos") {
        MAC_DISABLE_SUGGESTIONS
    } else if cfg!(target_os = "linux") {
        LINUX_DISABLE_SUGGESTIONS
    } else {
        DISABLE_SUGGESTIONS
    }
}

/// 程序（exe 名或完整路径）在建议清单里时，返回它显示名的词条键（preset.app.*）。
/// 添加程序时写入作用域的 `name_key`，显示随语言切换。
pub fn name_key(exe: &str) -> Option<&'static str> {
    let file = crate::matcher::file_name(exe).to_ascii_lowercase();
    disable_suggestions()
        .iter()
        .find(|(e, _, _)| e.to_ascii_lowercase() == file)
        .map(|(_, k, _)| *k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_name_keys_match_catalog() {
        // 键名生成规则必须和 build.rs / i18n 词条一致，这里抽查几个
        if cfg!(target_os = "macos") {
            assert_eq!(name_key("com.vmware.fusion"), Some(keys::PRESET_APP_FUSION));
            assert_eq!(name_key("ORG.BLENDERFOUNDATION.BLENDER"), Some(keys::PRESET_APP_BLENDER));
        } else if cfg!(target_os = "linux") {
            assert_eq!(name_key("org.kde.krdc"), Some(keys::PRESET_APP_KRDC));
            assert_eq!(name_key("blender.exe"), None);
        } else {
            assert_eq!(name_key("C:\\Program Files\\Cinema 4D.exe"), Some(keys::PRESET_APP_CINEMA_4D));
            assert_eq!(name_key("MSTSC.EXE"), Some(keys::PRESET_APP_MSTSC));
        }
        assert_eq!(name_key("chrome.exe"), None);
        // 每个键都真实存在于词条库（不断言具体译文：当前语言是进程全局，别的测试会切换它）
        for (_, k, cat) in DISABLE_SUGGESTIONS.iter().chain(MAC_DISABLE_SUGGESTIONS).chain(LINUX_DISABLE_SUGGESTIONS) {
            assert!(crate::i18n::try_t(k).is_some(), "缺少词条 {k}");
            assert!(crate::i18n::try_t(cat.key()).is_some(), "缺少词条 {}", cat.key());
        }
    }
}
