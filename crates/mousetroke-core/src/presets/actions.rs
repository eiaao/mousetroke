//! 动作库：稳定 ID、选择器元数据与平台展开共用此表。
use super::native::{Ask, FloaterOp, FunEffect, LayoutOp, LevelChange, LevelOp, NativeAction, NativePreset, PreparedAction, ReadPanel, SnipSelection, TextMethod};
use crate::caps::Platform;
use crate::i18n::{self, keys as msg, Lang};
use crate::schema::{Action, IfRunning, SendMode, WindowOpKind};
use serde::Serialize;
use serde_json::{Map, Value};

pub type Params = Map<String, Value>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Category { Browser, Edit, Text, Window, Desktop, Capture, Media, Open, Fun, Mousetroke }

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Choice {
    pub value: &'static str,
    pub label_key: &'static str,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PathKind { Folder, File }

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ParamKind {
    Text,
    MultilineText,
    Choice { choices: &'static [Choice] },
    Number { min: u32, max: u32, step: u32 },
    Url,
    Path { kind: PathKind },
    App,
    /// 以管理员身份运行（"true"/"false"）；只有 Windows 支持，界面在 mac 上隐藏。
    Elevate,
    /// 交给大模型的要求。没有改过常用要求（同一动作的 `task` 参数）的文字就不保存，跟随界面语言。
    Prompt,
    /// 只在界面上显示正在用的大模型，不保存：服务商、密钥全局共用。
    Llm,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum ParamDefault {
    Literal(&'static str),
    SearchEngine,
    /// 默认留空，但不是必填（界面不拦，动作自己用内置默认值）。
    Optional,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Param {
    pub name: &'static str,
    pub label_key: &'static str,
    pub kind: ParamKind,
    pub default: ParamDefault,
    pub visible_when: Option<ParamCondition>,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct ParamCondition {
    pub param: &'static str,
    pub equals: &'static str,
}

impl Param {
    pub fn visible(&self, values: &Params) -> bool {
        self.visible_when.is_none_or(|condition| values.get(condition.param).and_then(Value::as_str) == Some(condition.equals))
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum Expansion {
    Native(NativePreset),
    Keys(&'static str),
    Window(WindowOpKind),
    SystemKey(&'static str),
    Launch(&'static str),
    Shell(&'static str),
    Search,
    Translate,
    SelectedUrl,
    Website,
    OpenPath,
    App,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(tag = "status", content = "value", rename_all = "snake_case")]
pub enum Implementation {
    Implemented(Expansion),
    Unsupported { reason_key: &'static str },
    Pending { reason_key: &'static str },
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct AdvancedExpansion {
    pub windows: bool,
    pub macos: bool,
    /// 只供设置界面读取；代码里用 [`LinuxEntry::can_expand`]。
    #[serde(serialize_with = "linux_can_expand")]
    pub linux: LinuxEntry,
    pub reason_key: &'static str,
}

/// Linux 的实现按动作 id 查表（`presets/linux.rs`），序列化时展开成与其他平台相同的形状。
#[derive(Debug, Clone, Copy)]
pub struct LinuxEntry(&'static str);

impl LinuxEntry {
    pub fn implementation(self) -> Implementation { super::linux::implementation(self.0) }
    pub fn can_expand(self) -> bool { can_expand(self.implementation()) }
}

impl Serialize for LinuxEntry {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> { self.implementation().serialize(serializer) }
}

fn linux_can_expand<S: serde::Serializer>(entry: &LinuxEntry, serializer: S) -> Result<S::Ok, S::Error> { serializer.serialize_bool(entry.can_expand()) }

const fn can_expand(implementation: Implementation) -> bool {
    matches!(implementation, Implementation::Implemented(expansion) if !matches!(expansion, Expansion::Native(_)))
}

#[derive(Debug, Clone, Serialize)]
pub struct Preset {
    pub id: &'static str,
    pub category: Category,
    pub name_key: &'static str,
    pub description_key: &'static str,
    /// Linux 上做法不同、说明要另写的动作。
    pub linux_description_key: Option<&'static str>,
    pub platform_notes: PlatformNotes,
    pub aliases_key: &'static str,
    pub params: &'static [Param],
    pub windows: Implementation,
    pub macos: Implementation,
    pub linux: LinuxEntry,
    pub advanced_expansion: AdvancedExpansion,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlatformNotes {
    pub windows: Option<&'static str>,
    pub macos: Option<&'static str>,
    pub linux: Option<&'static str>,
}

const fn linux_description(id: &str) -> Option<&'static str> {
    // Spectacle 截完全屏后打开自己的窗口，不会直接存成文件
    if matches!(id.as_bytes(), b"capture.screen") { Some("preset.action.capture.screen.description_linux") } else { None }
}

const fn platform_notes(id: &str) -> PlatformNotes {
    // 窗口原生能力的权限说明只出现在 Mac；麦克风静音两边做法不同，各有说明。
    let macos = if matches!(id.as_bytes(), b"window.snap_left" | b"window.snap_right" | b"window.center" | b"window.next_monitor" | b"window.prev_monitor" | b"window.maximize" | b"window.restore" | b"window.minimize" | b"window.toggle_maximize" | b"window.close") {
        Some("preset.note.accessibility")
    } else if matches!(id.as_bytes(), b"fun.bomb" | b"fun.black_hole") {
        // Mac 不截屏（免屏幕录制权限），这两个特效退化为不动桌面的版本。
        Some("preset.note.fun_no_capture")
    } else if matches!(id.as_bytes(), b"media.mic_mute") {
        Some("preset.note.mic_mute_mac")
    } else if matches!(id.as_bytes(), b"capture.snip") {
        Some("mac.prefs.screen_recording_why")
    } else if matches!(id.as_bytes(), b"capture.ocr" | b"capture.llm") {
        Some("preset.note.ocr_mac")
    } else { None };
    let windows = if matches!(id.as_bytes(), b"media.mic_mute") {
        Some("preset.note.mic_mute_windows")
    } else if matches!(id.as_bytes(), b"capture.tool") {
        Some("preset.note.record_windows")
    } else { None };
    let linux = if matches!(id.as_bytes(), b"capture.tool") { Some("preset.note.record_linux") } else { None };
    PlatformNotes { windows, macos, linux }
}

impl Preset {
    pub fn implementation(&self, platform: Platform) -> Implementation {
        match platform { Platform::Windows => self.windows, Platform::Macos => self.macos, Platform::Linux => self.linux.implementation() }
    }

    pub fn default_params(&self, ui_lang: Lang) -> Params {
        self.params.iter().map(|p| {
            let value = match p.default {
                ParamDefault::Literal(value) => value,
                ParamDefault::SearchEngine => if ui_lang == Lang::ZhCn { "baidu" } else { "google" },
                ParamDefault::Optional => "",
            };
            (p.name.into(), Value::String(value.into()))
        }).collect()
    }
}

macro_rules! choices {
    ($($value:literal),+ $(,)?) => { &[$(Choice { value: $value, label_key: concat!("preset.choice.", $value) }),+] };
}

const METHOD: Param = Param { name: "method", label_key: "preset.param.method", kind: ParamKind::Choice { choices: choices!["paste", "type"] }, default: ParamDefault::Literal("paste"), visible_when: None };
const PASTE_DELAY: Param = Param { name: "paste_delay_ms", label_key: "preset.param.paste_delay_ms", kind: ParamKind::Number { min: 50, max: 5000, step: 50 }, default: ParamDefault::Literal("150"), visible_when: Some(ParamCondition { param: "method", equals: "paste" }) };
const TYPE_PARAMS: &[Param] = &[
    Param { name: "text", label_key: "preset.param.text", kind: ParamKind::MultilineText, default: ParamDefault::Literal(""), visible_when: None }, METHOD, PASTE_DELAY,
];
const DATE_PARAMS: &[Param] = &[
    Param { name: "format", label_key: "preset.param.format", kind: ParamKind::Choice { choices: choices!["date_iso", "date_local", "date_us", "time", "datetime", "custom"] }, default: ParamDefault::Literal("date_iso"), visible_when: None },
    Param { name: "custom_format", label_key: "preset.param.custom_format", kind: ParamKind::Text, default: ParamDefault::Literal("YYYY-MM-DD"), visible_when: Some(ParamCondition { param: "format", equals: "custom" }) }, METHOD, PASTE_DELAY,
];
const SEARCH_PARAMS: &[Param] = &[
    Param { name: "engine", label_key: "preset.param.engine", kind: ParamKind::Choice { choices: choices!["bing", "google", "baidu", "duckduckgo", "custom"] }, default: ParamDefault::SearchEngine, visible_when: None },
    Param { name: "url", label_key: "preset.param.search_url", kind: ParamKind::Url, default: ParamDefault::Literal("https://www.google.com/search?q=%MS_SELECTED_TEXT%"), visible_when: Some(ParamCondition { param: "engine", equals: "custom" }) },
];
const TRANSLATE_PARAMS: &[Param] = &[
    Param { name: "service", label_key: "preset.param.service", kind: ParamKind::Choice { choices: &[
        Choice { value: "google", label_key: "preset.choice.google_translate" }, Choice { value: "deepl", label_key: "preset.choice.deepl" }, Choice { value: "bing", label_key: "preset.choice.bing_translate" },
    ] }, default: ParamDefault::Literal("google"), visible_when: None },
    Param { name: "target_language", label_key: "preset.param.target_language", kind: ParamKind::Choice { choices: &[
        Choice { value: "ui", label_key: "preset.choice.ui" },
        Choice { value: "zh-CN", label_key: "lang.name.zh_cn" }, Choice { value: "zh-TW", label_key: "lang.name.zh_tw" }, Choice { value: "en-US", label_key: "lang.name.en_us" },
        Choice { value: "es-ES", label_key: "lang.name.es_es" }, Choice { value: "fr-FR", label_key: "lang.name.fr_fr" },
        Choice { value: "de-DE", label_key: "lang.name.de_de" }, Choice { value: "ja-JP", label_key: "lang.name.ja_jp" },
        Choice { value: "pt-BR", label_key: "lang.name.pt_br" }, Choice { value: "ru-RU", label_key: "lang.name.ru_ru" },
        Choice { value: "it-IT", label_key: "lang.name.it_it" }, Choice { value: "ko-KR", label_key: "lang.name.ko_kr" },
    ] }, default: ParamDefault::Literal("ui"), visible_when: None },
];
/// 音量、亮度每次调整的幅度（%，#166）。默认值即原来的固定步进：Windows 音量键每下 2%，亮度 10%。
const VOLUME_PARAMS: &[Param] = &[Param { name: "step", label_key: "preset.param.step", kind: ParamKind::Number { min: 1, max: 50, step: 1 }, default: ParamDefault::Literal("2"), visible_when: None }];
const SET_VOLUME_PARAMS: &[Param] = &[Param { name: "level", label_key: "preset.param.volume_level", kind: ParamKind::Number { min: 0, max: 100, step: 1 }, default: ParamDefault::Literal("50"), visible_when: None }];
const BRIGHTNESS_PARAMS: &[Param] = &[Param { name: "step", label_key: "preset.param.step", kind: ParamKind::Number { min: 1, max: 50, step: 1 }, default: ParamDefault::Literal("10"), visible_when: None }];
const CONTRAST_PARAMS: &[Param] = BRIGHTNESS_PARAMS;
/// 应用音量：调手势作用的程序，或指定的程序。
const APP_TARGET: Param = Param { name: "target", label_key: "preset.param.audio_target", kind: ParamKind::Choice { choices: choices!["current_app", "chosen_app"] }, default: ParamDefault::Literal("current_app"), visible_when: None };
const APP_CHOSEN: Param = Param { name: "app", label_key: "preset.param.app", kind: ParamKind::App, default: ParamDefault::Literal(""), visible_when: Some(ParamCondition { param: "target", equals: "chosen_app" }) };
const LEVEL_STEP: Param = Param { name: "step", label_key: "preset.param.step", kind: ParamKind::Number { min: 1, max: 50, step: 1 }, default: ParamDefault::Literal("10"), visible_when: None };
const LEVEL_SET: Param = Param { name: "level", label_key: "preset.param.volume_level", kind: ParamKind::Number { min: 0, max: 100, step: 1 }, default: ParamDefault::Literal("50"), visible_when: None };
const APP_STEP_PARAMS: &[Param] = &[APP_TARGET, APP_CHOSEN, LEVEL_STEP];
const APP_SET_PARAMS: &[Param] = &[APP_TARGET, APP_CHOSEN, LEVEL_SET];
const APP_MUTE_PARAMS: &[Param] = &[APP_TARGET, APP_CHOSEN];
const MIC_STEP_PARAMS: &[Param] = &[LEVEL_STEP];
const MIC_SET_PARAMS: &[Param] = &[LEVEL_SET];
const MIC_MUTE_PARAMS: &[Param] = &[Param { name: "restore", label_key: "preset.param.mic_restore", kind: ParamKind::Number { min: 1, max: 100, step: 1 }, default: ParamDefault::Literal("50"), visible_when: None }];
const WEBSITE_PARAMS: &[Param] = &[Param { name: "url", label_key: "preset.param.url", kind: ParamKind::Url, default: ParamDefault::Literal("https://mousetroke.com/"), visible_when: None }];
const FOLDER_PARAMS: &[Param] = &[Param { name: "path", label_key: "preset.param.path", kind: ParamKind::Path { kind: PathKind::Folder }, default: ParamDefault::Literal(""), visible_when: None }];
const SNIP_PARAMS: &[Param] = &[
    Param { name: "selection", label_key: "preset.param.snip_selection", kind: ParamKind::Choice { choices: choices!["snip_manual", "snip_gesture"] }, default: ParamDefault::Literal("snip_manual"), visible_when: None },
    Param { name: "result", label_key: "preset.param.snip_result", kind: ParamKind::Choice { choices: choices!["snip_edit", "snip_copy"] }, default: ParamDefault::Literal("snip_edit"), visible_when: None },
    Param { name: "folder", label_key: "preset.param.snip_folder", kind: ParamKind::Path { kind: PathKind::Folder }, default: ParamDefault::Optional, visible_when: Some(ParamCondition { param: "result", equals: "snip_edit" }) },
];
const FILE_PARAMS: &[Param] = &[Param { name: "path", label_key: "preset.param.path", kind: ParamKind::Path { kind: PathKind::File }, default: ParamDefault::Literal(""), visible_when: None }];
const APP_PARAMS: &[Param] = &[
    Param { name: "app", label_key: "preset.param.app", kind: ParamKind::App, default: ParamDefault::Literal(""), visible_when: None },
    Param { name: "elevate", label_key: "ui.action.elevate", kind: ParamKind::Elevate, default: ParamDefault::Literal("false"), visible_when: None },
];

const fn keys(value: &'static str) -> Implementation { Implementation::Implemented(Expansion::Keys(value)) }
const fn window(value: WindowOpKind) -> Implementation { Implementation::Implemented(Expansion::Window(value)) }
const fn system(value: &'static str) -> Implementation { Implementation::Implemented(Expansion::SystemKey(value)) }
const fn launch(value: &'static str) -> Implementation { Implementation::Implemented(Expansion::Launch(value)) }
const fn shell(value: &'static str) -> Implementation { Implementation::Implemented(Expansion::Shell(value)) }
const fn implemented(value: Expansion) -> Implementation { Implementation::Implemented(value) }
const fn native(value: NativePreset) -> Implementation { implemented(Expansion::Native(value)) }
const fn fun(effect: FunEffect) -> Implementation { native(NativePreset::Effect(effect)) }
const PIN_PARAMS: &[Param] = &[
    Param { name: "selection", label_key: "preset.param.snip_selection", kind: ParamKind::Choice { choices: choices!["pin_gesture", "snip_manual"] }, default: ParamDefault::Literal("pin_gesture"), visible_when: None },
];
const IN_PANEL: Option<ParamCondition> = Some(ParamCondition { param: "result", equals: "ocr_panel" });
const OCR_PARAMS: &[Param] = &[
    Param { name: "selection", label_key: "preset.param.ocr_selection", kind: ParamKind::Choice { choices: &[
        Choice { value: "ocr_gesture", label_key: "preset.choice.ocr_gesture" }, Choice { value: "snip_gesture", label_key: "preset.choice.ocr_adjust" }, Choice { value: "snip_manual", label_key: "preset.choice.snip_manual" },
    ] }, default: ParamDefault::Literal("ocr_gesture"), visible_when: None },
    Param { name: "result", label_key: "preset.param.ocr_result", kind: ParamKind::Choice { choices: choices!["ocr_panel", "ocr_copy"] }, default: ParamDefault::Literal("ocr_panel"), visible_when: None },
    Param { name: "engine", label_key: "preset.param.ocr_engine", kind: ParamKind::Choice { choices: choices!["ocr_auto", "ocr_wechat", "ocr_system", "ocr_llm"] }, default: ParamDefault::Literal("ocr_auto"), visible_when: None },
    Param { visible_when: IN_PANEL, ..TRANSLATE_PARAMS[0] },
    Param { visible_when: IN_PANEL, ..TRANSLATE_PARAMS[1] },
    Param { name: "search_engine", label_key: "preset.param.engine", kind: ParamKind::Choice { choices: choices!["bing", "google", "baidu", "duckduckgo"] }, default: ParamDefault::SearchEngine, visible_when: IN_PANEL },
];
const ASK_PARAMS: &[Param] = &[
    Param { name: "task", label_key: "preset.param.llm_task", kind: ParamKind::Choice { choices: choices!["llm_explain", "llm_summarize", "llm_translate", "llm_table", "llm_solve"] }, default: ParamDefault::Literal("llm_explain"), visible_when: None },
    Param { name: "prompt", label_key: "preset.param.llm_prompt", kind: ParamKind::Prompt, default: ParamDefault::Optional, visible_when: None },
    Param { name: "selection", label_key: "preset.param.snip_selection", kind: ParamKind::Choice { choices: choices!["snip_gesture", "snip_manual"] }, default: ParamDefault::Literal("snip_gesture"), visible_when: None },
    Param { name: "result", label_key: "preset.param.llm_result", kind: ParamKind::Choice { choices: choices!["ocr_panel", "ocr_copy"] }, default: ParamDefault::Literal("ocr_panel"), visible_when: None },
    Param { name: "model", label_key: "preset.param.llm_model", kind: ParamKind::Llm, default: ParamDefault::Optional, visible_when: None },
];
const WINDOWS_ONLY: Implementation = Implementation::Unsupported { reason_key: "preset.status.windows_only" };
/// Linux 也支持的动作在 Mac 上不可用的原因，不能写成“仅 Windows”。
const MAC_NO_TOPMOST: Implementation = Implementation::Unsupported { reason_key: "mac.action.topmost_unsupported" };
const MAC_NOT_YET: Implementation = Implementation::Unsupported { reason_key: "preset.status.pending" };
const MAC_ONLY: Implementation = Implementation::Unsupported { reason_key: "preset.status.mac_only" };

macro_rules! preset {
    ($id:literal, $category:ident, $win:expr, $mac:expr $(, $params:expr)?) => {
        Preset {
            id: $id, category: Category::$category,
            name_key: concat!("preset.action.", $id, ".name"),
            description_key: concat!("preset.action.", $id, ".description"),
            linux_description_key: linux_description($id),
            platform_notes: platform_notes($id),
            aliases_key: concat!("preset.action.", $id, ".aliases"),
            windows: $win, macos: $mac, linux: LinuxEntry($id), params: preset!(@params $($params)?),
            advanced_expansion: AdvancedExpansion { windows: can_expand($win), macos: can_expand($mac), linux: LinuxEntry($id), reason_key: "preset.status.native_only" },
        }
    };
    (@params $params:expr) => { $params };
    (@params) => { &[] };
}

/// 表的顺序也是选择器与文档的默认顺序；不要按本地化名称排序。
pub static REGISTRY: &[Preset] = &[
    preset!("browser.back", Browser, keys("%{LEFT}"), keys("#[")),
    preset!("browser.forward", Browser, keys("%{RIGHT}"), keys("#]")),
    preset!("browser.reload", Browser, keys("{F5}"), keys("#r")),
    preset!("browser.hard_reload", Browser, keys("^{F5}"), keys("#+r")),
    preset!("browser.new_tab", Browser, keys("^t"), keys("#t")),
    preset!("browser.close_tab", Browser, keys("^w"), keys("#w")),
    preset!("browser.reopen_tab", Browser, keys("^+t"), keys("#+t")),
    preset!("browser.prev_tab", Browser, keys("^+{TAB}"), keys("^+{TAB}")),
    preset!("browser.next_tab", Browser, keys("^{TAB}"), keys("^{TAB}")),
    preset!("browser.new_window", Browser, keys("^n"), keys("#n")),
    preset!("browser.private_window", Browser, keys("^+n"), keys("#+n")),
    preset!("browser.address_bar", Browser, keys("^l"), keys("#l")),
    preset!("browser.find", Browser, keys("^f"), keys("#f")),
    preset!("browser.bookmark", Browser, keys("^d"), keys("#d")),
    preset!("view.zoom_in", Browser, keys("^="), keys("#=")),
    preset!("view.zoom_out", Browser, keys("^-"), keys("#-")),
    preset!("view.zoom_reset", Browser, keys("^0"), keys("#0")),
    preset!("view.top", Edit, keys("^{HOME}"), keys("#{UP}")),
    preset!("view.bottom", Edit, keys("^{END}"), keys("#{DOWN}")),
    preset!("view.page_up", Edit, keys("{PGUP}"), keys("{PGUP}")),
    preset!("view.page_down", Edit, keys("{PGDN}"), keys("{PGDN}")),
    preset!("edit.copy", Edit, keys("^c"), keys("#c")),
    preset!("edit.cut", Edit, keys("^x"), keys("#x")),
    preset!("edit.paste", Edit, keys("^v"), keys("#v")),
    preset!("edit.paste_enter", Edit, keys("^v{ENTER}"), keys("#v{ENTER}")),
    preset!("edit.paste_plain", Edit, keys("^+v"), keys("#+%v")),
    preset!("edit.select_all", Edit, keys("^a"), keys("#a")),
    preset!("edit.undo", Edit, keys("^z"), keys("#z")),
    preset!("edit.redo", Edit, keys("^y"), keys("#+z")),
    preset!("edit.save", Edit, keys("^s"), keys("#s")),
    preset!("key.enter", Edit, keys("{ENTER}"), keys("{ENTER}")),
    preset!("key.backspace", Edit, keys("{BACKSPACE}"), keys("{BACKSPACE}")),
    preset!("key.delete", Edit, keys("{DELETE}"), keys("{DELETE}")),
    preset!("key.escape", Edit, keys("{ESC}"), keys("{ESC}")),
    preset!("view.fullscreen", Edit, keys("{F11}"), keys("^#f")),
    preset!("text.type", Text, native(NativePreset::TypeText), native(NativePreset::TypeText), TYPE_PARAMS),
    preset!("text.datetime", Text, native(NativePreset::DateTime), native(NativePreset::DateTime), DATE_PARAMS),
    preset!("text.search", Text, implemented(Expansion::Search), implemented(Expansion::Search), SEARCH_PARAMS),
    preset!("text.translate", Text, implemented(Expansion::Translate), implemented(Expansion::Translate), TRANSLATE_PARAMS),
    preset!("text.open_selected_url", Text, implemented(Expansion::SelectedUrl), implemented(Expansion::SelectedUrl)),
    preset!("text.copy_plain", Text, native(NativePreset::CopyPlain), native(NativePreset::CopyPlain)),
    preset!("window.minimize", Window, window(WindowOpKind::Minimize), window(WindowOpKind::Minimize)),
    preset!("window.toggle_maximize", Window, window(WindowOpKind::ToggleMaximize), window(WindowOpKind::ToggleMaximize)),
    preset!("window.maximize", Window, native(NativePreset::Layout(LayoutOp::Maximize)), native(NativePreset::Layout(LayoutOp::Maximize))),
    preset!("window.restore", Window, native(NativePreset::Layout(LayoutOp::Restore)), native(NativePreset::Layout(LayoutOp::Restore))),
    preset!("window.close", Window, window(WindowOpKind::Close), window(WindowOpKind::Close)),
    preset!("app.quit", Window, keys("%{F4}"), keys("#q")),
    preset!("app.kill", Window, shell("taskkill /F /PID %MS_PID%"), shell("/bin/kill -9 %MS_PID%")),
    preset!("window.toggle_topmost", Window, window(WindowOpKind::ToggleTopmost), MAC_NO_TOPMOST),
    preset!("window.snap_left", Window, native(NativePreset::Layout(LayoutOp::SnapLeft)), native(NativePreset::Layout(LayoutOp::SnapLeft))),
    preset!("window.snap_right", Window, native(NativePreset::Layout(LayoutOp::SnapRight)), native(NativePreset::Layout(LayoutOp::SnapRight))),
    preset!("window.center", Window, native(NativePreset::Layout(LayoutOp::Center)), native(NativePreset::Layout(LayoutOp::Center))),
    preset!("window.next_monitor", Window, native(NativePreset::Layout(LayoutOp::NextMonitor)), native(NativePreset::Layout(LayoutOp::NextMonitor))),
    preset!("window.prev_monitor", Window, native(NativePreset::Layout(LayoutOp::PrevMonitor)), native(NativePreset::Layout(LayoutOp::PrevMonitor))),
    preset!("app.hide", Window, MAC_ONLY, keys("#h")),
    preset!("desktop.switch_app", Desktop, keys("%{TAB}"), keys("#{TAB}")),
    preset!("desktop.task_view", Desktop, keys("#{TAB}"), keys("^{UP}")),
    preset!("desktop.show", Desktop, keys("#d"), keys("{F11}")),
    preset!("desktop.prev", Desktop, keys("^#{LEFT}"), keys("^{LEFT}")),
    preset!("desktop.next", Desktop, keys("^#{RIGHT}"), keys("^{RIGHT}")),
    preset!("desktop.launcher", Desktop, keys("^{ESC}"), keys("#{SPACE}")),
    preset!("desktop.files", Desktop, keys("#e"), launch("com.apple.finder")),
    preset!("desktop.clipboard_history", Desktop, keys("#v"), MAC_NOT_YET),
    preset!("desktop.emoji", Desktop, keys("#."), keys("^#{SPACE}")),
    preset!("desktop.notifications", Desktop, keys("#n"), WINDOWS_ONLY),
    preset!("system.lock", Desktop, native(NativePreset::Lock), keys("^#q")),
    preset!("system.task_manager", Desktop, keys("^+{ESC}"), launch("com.apple.ActivityMonitor")),
    preset!("system.force_quit_dialog", Desktop, MAC_ONLY, keys("#%{ESC}")),
    preset!("system.settings", Desktop, keys("#i"), launch("com.apple.systempreferences")),
    preset!("system.calculator", Desktop, launch(r"%SystemRoot%\System32\calc.exe"), launch("com.apple.calculator")),
    preset!("system.display_off", Desktop, native(NativePreset::DisplayOff), native(NativePreset::DisplayOff)),
    preset!("system.sleep", Desktop, native(NativePreset::Sleep), native(NativePreset::Sleep)),
    preset!("capture.snip", Capture, native(NativePreset::Snip), native(NativePreset::Snip), SNIP_PARAMS),
    preset!("capture.pin", Capture, native(NativePreset::SnipPin), WINDOWS_ONLY, PIN_PARAMS),
    preset!("capture.ocr", Capture, native(NativePreset::Ocr), native(NativePreset::Ocr), OCR_PARAMS),
    preset!("capture.llm", Capture, native(NativePreset::Ask), native(NativePreset::Ask), ASK_PARAMS),
    preset!("capture.region", Capture, keys("#+s"), keys("#+4")),
    preset!("capture.screen", Capture, keys("#{PRTSC}"), keys("#+3")),
    preset!("capture.tool", Capture, launch(r"%SystemRoot%\System32\SnippingTool.exe"), keys("#+5")),
    preset!("media.play_pause", Media, system("PLAY_PAUSE"), system("PLAY_PAUSE")),
    preset!("media.previous", Media, system("PREVIOUS"), system("PREVIOUS")),
    preset!("media.next", Media, system("NEXT"), system("NEXT")),
    preset!("media.volume_up", Media, system("VOLUME_UP"), system("VOLUME_UP"), VOLUME_PARAMS),
    preset!("media.volume_down", Media, system("VOLUME_DOWN"), system("VOLUME_DOWN"), VOLUME_PARAMS),
    preset!("media.mute", Media, system("MUTE"), system("MUTE")),
    preset!("media.set_volume", Media, native(NativePreset::SetVolume), native(NativePreset::SetVolume), SET_VOLUME_PARAMS),
    preset!("display.brightness_up", Media, system("BRIGHTNESS_UP"), system("BRIGHTNESS_UP"), BRIGHTNESS_PARAMS),
    preset!("display.brightness_down", Media, system("BRIGHTNESS_DOWN"), system("BRIGHTNESS_DOWN"), BRIGHTNESS_PARAMS),
    preset!("display.contrast_up", Media, native(NativePreset::Contrast(true)), WINDOWS_ONLY, CONTRAST_PARAMS),
    preset!("display.contrast_down", Media, native(NativePreset::Contrast(false)), WINDOWS_ONLY, CONTRAST_PARAMS),
    preset!("media.app_volume_up", Media, native(NativePreset::AppVolume(LevelOp::Up)), MAC_NOT_YET, APP_STEP_PARAMS),
    preset!("media.app_volume_down", Media, native(NativePreset::AppVolume(LevelOp::Down)), MAC_NOT_YET, APP_STEP_PARAMS),
    preset!("media.app_set_volume", Media, native(NativePreset::AppVolume(LevelOp::Set)), MAC_NOT_YET, APP_SET_PARAMS),
    preset!("media.app_mute", Media, native(NativePreset::AppVolume(LevelOp::Mute)), WINDOWS_ONLY, APP_MUTE_PARAMS),
    preset!("media.mic_volume_up", Media, native(NativePreset::MicVolume(LevelOp::Up)), native(NativePreset::MicVolume(LevelOp::Up)), MIC_STEP_PARAMS),
    preset!("media.mic_volume_down", Media, native(NativePreset::MicVolume(LevelOp::Down)), native(NativePreset::MicVolume(LevelOp::Down)), MIC_STEP_PARAMS),
    preset!("media.mic_set_volume", Media, native(NativePreset::MicVolume(LevelOp::Set)), native(NativePreset::MicVolume(LevelOp::Set)), MIC_SET_PARAMS),
    preset!("media.mic_mute", Media, native(NativePreset::MicVolume(LevelOp::Mute)), native(NativePreset::MicVolume(LevelOp::Mute)), MIC_MUTE_PARAMS),
    preset!("open.website", Open, implemented(Expansion::Website), implemented(Expansion::Website), WEBSITE_PARAMS),
    preset!("open.folder", Open, implemented(Expansion::OpenPath), implemented(Expansion::OpenPath), FOLDER_PARAMS),
    preset!("open.file", Open, implemented(Expansion::OpenPath), implemented(Expansion::OpenPath), FILE_PARAMS),
    preset!("open.app", Open, implemented(Expansion::App), implemented(Expansion::App), APP_PARAMS),
    preset!("fun.fireworks", Fun, fun(FunEffect::Fireworks), fun(FunEffect::Fireworks)),
    preset!("fun.confetti", Fun, fun(FunEffect::Confetti), fun(FunEffect::Confetti)),
    preset!("fun.bomb", Fun, fun(FunEffect::Bomb), fun(FunEffect::Bomb)),
    preset!("fun.money_rain", Fun, fun(FunEffect::MoneyRain), fun(FunEffect::MoneyRain)),
    preset!("fun.hearts", Fun, fun(FunEffect::Hearts), fun(FunEffect::Hearts)),
    preset!("fun.black_hole", Fun, fun(FunEffect::BlackHole), fun(FunEffect::BlackHole)),
    preset!("fun.snow", Fun, fun(FunEffect::Snow), fun(FunEffect::Snow)),
    preset!("fun.crack", Fun, fun(FunEffect::Crack), fun(FunEffect::Crack)),
    preset!("fun.meteors", Fun, fun(FunEffect::Meteors), fun(FunEffect::Meteors)),
    preset!("mousetroke.toggle_pause", Mousetroke, native(NativePreset::TogglePause), native(NativePreset::TogglePause)),
    preset!("mousetroke.settings", Mousetroke, native(NativePreset::Settings), native(NativePreset::Settings)),
    preset!("mousetroke.cheatsheet", Mousetroke, native(NativePreset::Cheatsheet), native(NativePreset::Cheatsheet)),
    preset!("mousetroke.disable_here", Mousetroke, native(NativePreset::DisableHere), native(NativePreset::DisableHere)),
    preset!("mousetroke.floater_toggle", Mousetroke, native(NativePreset::Floater(FloaterOp::Toggle)), WINDOWS_ONLY),
    preset!("mousetroke.floater_show", Mousetroke, native(NativePreset::Floater(FloaterOp::Show)), WINDOWS_ONLY),
    preset!("mousetroke.floater_hide", Mousetroke, native(NativePreset::Floater(FloaterOp::Hide)), WINDOWS_ONLY),
];

/// 读取配置时把旧写法换成现在的参数，行为不变：
/// - “识别文字”原来只有直接复制，没写识别后做什么的按直接复制；
/// - “自定义截图”的“按手势画的范围直接复制”拆成了两个参数；
/// - 试用版的“圈出文字”（`capture.read`）并进了“识别文字”，结果显示在小面板里。
pub fn upgrade(action: &mut Value) {
    let Some(action) = action.as_object_mut().filter(|a| a.get("type").and_then(Value::as_str) == Some("preset")) else { return };
    let param = |name: &str| action.get("params").and_then(|p| p.get(name)).and_then(Value::as_str);
    let (id, set) = match action.get("id").and_then(Value::as_str) {
        Some("capture.read") => ("capture.ocr", [("selection", "ocr_gesture"), ("result", "ocr_panel")].as_slice()),
        Some("capture.ocr") if param("result").is_none() => ("capture.ocr", [("result", "ocr_copy")].as_slice()),
        Some("capture.snip") if param("selection") == Some("snip_gesture_copy") => ("capture.snip", [("selection", "snip_gesture"), ("result", "snip_copy")].as_slice()),
        _ => return,
    };
    action.insert("id".into(), id.into());
    let params = action.entry("params").or_insert_with(|| Value::Object(Params::new()));
    if let Some(params) = params.as_object_mut() {
        params.extend(set.iter().map(|(name, value)| (name.to_string(), Value::from(*value))));
    }
}

pub fn find(id: &str) -> Option<&'static Preset> { REGISTRY.iter().find(|entry| entry.id == id) }

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresetError {
    UnknownId,
    Unsupported(&'static str),
    Pending(&'static str),
    NativeOnly,
    InvalidParam { name: &'static str, reason_key: &'static str },
}

impl PresetError {
    pub fn reason_key(&self) -> &'static str {
        match self {
            Self::UnknownId => "preset.status.unknown",
            Self::Unsupported(key) | Self::Pending(key) => key,
            Self::NativeOnly => "preset.status.native_only",
            Self::InvalidParam { reason_key, .. } => reason_key,
        }
    }
}

fn invalid(name: &'static str) -> PresetError { PresetError::InvalidParam { name, reason_key: "preset.status.invalid_param" } }

/// 空文本是表单的合法初始值；真正执行路径、程序等时再检查是否填写。
pub fn validate_params(preset: &Preset, params: &Params) -> Result<(), PresetError> {
    let mut values = preset.default_params(Lang::EnUs);
    values.extend(params.clone());
    for schema in preset.params {
        if !schema.visible(&values) { continue; }
        let Some(value) = params.get(schema.name) else { continue };
        let text = value.as_str().ok_or_else(|| invalid(schema.name))?;
        if let ParamKind::Choice { choices } = schema.kind {
            if !choices.iter().any(|c| c.value == text) { return Err(invalid(schema.name)); }
        }
        if matches!(schema.kind, ParamKind::Elevate) && !matches!(text, "true" | "false") { return Err(invalid(schema.name)); }
    }
    Ok(())
}

fn required<'a>(params: &'a Params, name: &'static str) -> Result<&'a str, PresetError> {
    params.get(name).and_then(Value::as_str).filter(|s| !s.trim().is_empty() && !s.contains('\0')).ok_or_else(|| invalid(name))
}

/// `min..=100` 的百分比参数。
fn percent(params: &Params, name: &'static str, min: u8) -> Result<u8, PresetError> {
    required(params, name)?.trim().parse::<u8>().ok().filter(|v| (min..=100).contains(v)).ok_or_else(|| invalid(name))
}

fn level_change(op: LevelOp, values: &Params) -> Result<LevelChange, PresetError> {
    Ok(match op {
        LevelOp::Up => LevelChange::By(percent(values, "step", 1)?.min(50) as i8),
        LevelOp::Down => LevelChange::By(-(percent(values, "step", 1)?.min(50) as i8)),
        LevelOp::Set => LevelChange::To(percent(values, "level", 0)?),
        // Windows 不用恢复值；旧配置或手写配置缺这一项时按默认 50
        LevelOp::Mute => LevelChange::ToggleMute { restore: if values.contains_key("restore") { percent(values, "restore", 1)? } else { 50 } },
    })
}

fn launch_action(exe: &str, args: Option<String>) -> Action {
    Action::LaunchApp { exe: exe.into(), args, elevate: false, win_class: None, win_title: None, regex: false, if_running: IfRunning::Activate, activate_by_identity: false }
}

fn url_action(url: impl Into<String>) -> Action { Action::OpenUrl { url_template: url.into(), browser: None, search: false } }

/// 不改写配置；语言依赖参数在每次展开时解析，切换界面语言即可生效。
pub fn expand(id: &str, platform: Platform, params: &Params, ui_lang: Lang) -> Result<Action, PresetError> {
    match resolve(id, platform, params, ui_lang)? {
        PreparedAction::Advanced(action) => Ok(action),
        PreparedAction::Native(_) => Err(PresetError::NativeOnly),
    }
}

/// 四个截图动作在 Mac 上要 macOS 14（`supported`）；更早的系统上为什么不能用。
/// 钉图升级系统后也还不能用。
pub fn unavailable_on_this_mac(id: &str, supported: bool) -> Option<&'static str> {
    match id {
        _ if supported => None,
        "capture.snip" | "capture.ocr" | "capture.llm" => Some("preset.status.needs_macos_14"),
        "capture.pin" => Some("preset.status.needs_macos_14_later"),
        _ => None,
    }
}

/// 执行器同时接受高级动作和原生能力；设置中的转换接口只接受前者。
pub fn resolve(id: &str, platform: Platform, params: &Params, ui_lang: Lang) -> Result<PreparedAction, PresetError> {
    let preset = find(id).ok_or(PresetError::UnknownId)?;
    let expansion = match preset.implementation(platform) {
        Implementation::Implemented(expansion) => expansion,
        Implementation::Unsupported { reason_key } => return Err(PresetError::Unsupported(reason_key)),
        Implementation::Pending { reason_key } => return Err(PresetError::Pending(reason_key)),
    };
    validate_params(preset, params)?;
    let mut values = preset.default_params(ui_lang);
    values.extend(params.clone());
    if let Expansion::Native(native) = expansion {
        return resolve_native(native, &values, ui_lang).map(PreparedAction::Native);
    }
    Ok(PreparedAction::Advanced(match expansion {
        Expansion::Native(_) => unreachable!(),
        Expansion::Keys(keys) => Action::KeySequence { keys: keys.into(), mode: SendMode::DownUp, secured: false },
        Expansion::Window(op) => Action::WindowOp { op, allow_child: false },
        Expansion::SystemKey(key) => {
            let step = match values.get("step") {
                None => None,
                Some(v) => Some(v.as_str().and_then(|s| s.trim().parse::<u32>().ok()).filter(|n| (1..=50).contains(n)).ok_or_else(|| invalid("step"))?),
            };
            Action::SystemKey { key: key.into(), step }
        }
        Expansion::Launch(exe) => launch_action(exe, None),
        Expansion::Shell(script) => Action::Shell { script: script.into() },
        Expansion::SelectedUrl => url_action("%MS_SELECTED_TEXT%"),
        Expansion::Website => url_action(required(&values, "url")?),
        Expansion::Search => {
            let url = match required(&values, "engine")? {
                "custom" => {
                    let url = required(&values, "url")?;
                    if !url.contains("%MS_SELECTED_TEXT%") || !(url.starts_with("https://") || url.starts_with("http://")) { return Err(invalid("url")); }
                    url
                }
                engine => search_url(engine).ok_or_else(|| invalid("engine"))?,
            };
            Action::OpenUrl { url_template: url.into(), browser: None, search: true }
        }
        Expansion::Translate => url_action(translation(&values, ui_lang)?.1),
        Expansion::OpenPath => {
            let path = required(&values, "path")?;
            // 现有 LaunchApp 直接运行可执行文件；文件关联交给 Explorer / open。
            match platform {
                Platform::Windows => {
                    if path.contains('"') { return Err(invalid("path")); }
                    let trailing = path.chars().rev().take_while(|c| *c == '\\').count();
                    let mut action = launch_action(r"%SystemRoot%\explorer.exe", Some(format!("\"{path}{}\"", "\\".repeat(trailing))));
                    if let Action::LaunchApp { if_running, .. } = &mut action { *if_running = IfRunning::RunAgain; }
                    action
                }
                Platform::Linux => {
                    // xdg-open 不认 `--`，要求绝对路径就不会被当成选项
                    if !path.starts_with('/') { return Err(invalid("path")); }
                    let mut action = launch_action("xdg-open", Some(format!("'{}'", path.replace('\'', "'\\''"))));
                    if let Action::LaunchApp { if_running, .. } = &mut action { *if_running = IfRunning::RunAgain; }
                    action
                }
                Platform::Macos => {
                    let quoted = path.replace('\'', "'\\''");
                    let mut action = launch_action("/usr/bin/open", Some(format!("-- '{quoted}'")));
                    if let Action::LaunchApp { if_running, .. } = &mut action { *if_running = IfRunning::RunAgain; }
                    action
                }
            }
        }
        Expansion::App => {
            let mut action = launch_action(required(&values, "app")?, None);
            // 管理员启动不按程序身份切换（schema 的 activates_app_identity 也要求 elevate=false）；mac 不支持提权。
            let elevated = platform == Platform::Windows && values.get("elevate").and_then(Value::as_str) == Some("true");
            if let Action::LaunchApp { activate_by_identity, elevate, .. } = &mut action { *elevate = elevated; *activate_by_identity = !elevated; }
            action
        }
    }))
}

/// 搜索引擎的网址模板。
fn search_url(engine: &str) -> Option<&'static str> {
    Some(match engine {
        "bing" => "https://www.bing.com/search?q=%MS_SELECTED_TEXT%",
        "google" => "https://www.google.com/search?q=%MS_SELECTED_TEXT%",
        "baidu" => "https://www.baidu.com/s?wd=%MS_SELECTED_TEXT%",
        "duckduckgo" => "https://duckduckgo.com/?q=%MS_SELECTED_TEXT%",
        _ => return None,
    })
}

/// 翻译成哪种语言，以及翻译网页的网址模板。
fn translation(values: &Params, ui_lang: Lang) -> Result<(Lang, String), PresetError> {
    let target = required(values, "target_language")?;
    let lang = if target == "ui" { ui_lang } else { Lang::from_tag(target).ok_or_else(|| invalid("target_language"))? };
    let lang = if lang == Lang::QpsPloc { Lang::EnUs } else { lang };
    let primary = lang.tag().split('-').next().unwrap_or("en");
    let url = match required(values, "service")? {
        "google" => format!("https://translate.google.com/?sl=auto&tl={}&text=%MS_SELECTED_TEXT%&op=translate", match lang { Lang::ZhCn => "zh-CN", Lang::ZhTw => "zh-TW", _ => primary }),
        "deepl" => format!("https://www.deepl.com/translator#auto/{}/%MS_SELECTED_TEXT%", if lang == Lang::ZhTw { "zh-Hant" } else { primary }),
        "bing" => format!("https://www.bing.com/translator?from=auto-detect&to={}&text=%MS_SELECTED_TEXT%", match lang { Lang::ZhCn => "zh-Hans", Lang::ZhTw => "zh-Hant", _ => primary }),
        _ => return Err(invalid("service")),
    };
    Ok((lang, url))
}

fn resolve_native(native: NativePreset, values: &Params, ui_lang: Lang) -> Result<NativeAction, PresetError> {
    let method = || match required(values, "method")? {
        "paste" => Ok(TextMethod::Paste),
        "type" => Ok(TextMethod::Type),
        _ => Err(invalid("method")),
    };
    let paste_delay = |method: TextMethod| {
        // 直接输入时忽略隐藏的旧值；只有粘贴路径需要等待剪贴板消费。
        if method == TextMethod::Type { return Ok(150); }
        required(values, "paste_delay_ms")?.trim().parse::<u32>().ok().filter(|delay| (50..=5000).contains(delay)).ok_or_else(|| invalid("paste_delay_ms"))
    };
    Ok(match native {
        NativePreset::Layout(op) => NativeAction::Layout(op),
        NativePreset::TypeText => {
            let text = values.get("text").and_then(Value::as_str).filter(|text| !text.is_empty() && !text.contains('\0')).ok_or_else(|| invalid("text"))?;
            let method = method()?;
            NativeAction::TypeText { text: text.into(), method, paste_delay_ms: paste_delay(method)? }
        }
        NativePreset::DateTime => {
            let pattern = match required(values, "format")? {
                "date_iso" => "YYYY-MM-DD",
                "date_local" => "YYYY年MM月DD日", // i18n:allow 日期模式为设计指定的输出内容。
                "date_us" => "MM/DD/YYYY",
                "time" => "HH:mm",
                "datetime" => "YYYY-MM-DD HH:mm",
                "custom" => required(values, "custom_format")?,
                _ => return Err(invalid("format")),
            };
            let sample = crate::action_datetime::LocalDateTime { year: 2000, month: 1, day: 1, hour: 0, minute: 0, second: 0 };
            crate::action_datetime::format_pattern(pattern, sample).map_err(|_| invalid("custom_format"))?;
            let method = method()?;
            NativeAction::DateTime { pattern: pattern.into(), method, paste_delay_ms: paste_delay(method)? }
        }
        NativePreset::CopyPlain => NativeAction::CopyPlain,
        NativePreset::DisplayOff => NativeAction::DisplayOff,
        NativePreset::Lock => NativeAction::Lock,
        NativePreset::Sleep => NativeAction::Sleep,
        NativePreset::TogglePause => NativeAction::TogglePause,
        NativePreset::Settings => NativeAction::Settings,
        NativePreset::Cheatsheet => NativeAction::Cheatsheet,
        NativePreset::DisableHere => NativeAction::DisableHere,
        NativePreset::Floater(op) => NativeAction::Floater(op),
        NativePreset::Effect(effect) => NativeAction::Effect(effect),
        NativePreset::SetVolume => NativeAction::SetVolume(percent(values, "level", 0)?),
        NativePreset::Contrast(up) => {
            let step = percent(values, "step", 1)?.min(50) as i8;
            NativeAction::Contrast(if up { step } else { -step })
        }
        NativePreset::AppVolume(op) => {
            let app = match required(values, "target")? {
                "current_app" => None,
                "chosen_app" => Some(required(values, "app")?.trim().to_string()),
                _ => return Err(invalid("target")),
            };
            NativeAction::AppVolume { app, change: level_change(op, values)? }
        }
        NativePreset::MicVolume(op) => NativeAction::MicVolume(level_change(op, values)?),
        NativePreset::Snip => NativeAction::Snip {
            folder: values.get("folder").and_then(Value::as_str).map(str::trim).filter(|f| !f.is_empty()).map(Into::into),
            selection: match (required(values, "selection")?, required(values, "result")?) {
                ("snip_manual", "snip_edit") => SnipSelection::Manual,
                ("snip_manual", "snip_copy") => SnipSelection::ManualCopy,
                ("snip_gesture", "snip_edit") => SnipSelection::Gesture,
                ("snip_gesture", "snip_copy") => SnipSelection::GestureCopy,
                _ => return Err(invalid("selection")),
            },
        },
        NativePreset::SnipPin => NativeAction::SnipPin {
            selection: match values.get("selection").and_then(Value::as_str).unwrap_or("pin_gesture") {
                "pin_gesture" => SnipSelection::GestureCopy,
                "snip_manual" => SnipSelection::Manual,
                _ => return Err(invalid("selection")),
            },
        },
        NativePreset::Ask => {
            let task = required(values, "task")?;
            let (name, default) = match task {
                "llm_explain" => (msg::PRESET_CHOICE_LLM_EXPLAIN, msg::PRESET_PROMPT_LLM_EXPLAIN),
                "llm_summarize" => (msg::PRESET_CHOICE_LLM_SUMMARIZE, msg::PRESET_PROMPT_LLM_SUMMARIZE),
                "llm_translate" => (msg::PRESET_CHOICE_LLM_TRANSLATE, msg::PRESET_PROMPT_LLM_TRANSLATE),
                "llm_table" => (msg::PRESET_CHOICE_LLM_TABLE, msg::PRESET_PROMPT_LLM_TABLE),
                "llm_solve" => (msg::PRESET_CHOICE_LLM_SOLVE, msg::PRESET_PROMPT_LLM_SOLVE),
                _ => return Err(invalid("task")),
            };
            let own = values.get("prompt").and_then(Value::as_str).map(str::trim).filter(|p| !p.is_empty());
            NativeAction::Ask {
                ask: Ask {
                    prompt: own.unwrap_or_else(|| i18n::t_in(ui_lang, default)).into(),
                    name: i18n::t_in(ui_lang, if own.is_some() { msg::ASK_CUSTOM } else { name }).into(),
                    language: ui_lang,
                },
                selection: match required(values, "selection")? {
                    "snip_gesture" => SnipSelection::GestureCopy,
                    "snip_manual" => SnipSelection::Manual,
                    _ => return Err(invalid("selection")),
                },
                panel: match required(values, "result")? {
                    "ocr_panel" => true,
                    "ocr_copy" => false,
                    _ => return Err(invalid("result")),
                },
            }
        }
        NativePreset::Ocr => NativeAction::Ocr {
            engine: crate::ocr::OcrEngine::from_param(required(values, "engine")?),
            panel: match required(values, "result")? {
                "ocr_panel" => {
                    let (language, translate_url) = translation(values, ui_lang)?;
                    let search_url = search_url(required(values, "search_engine")?).ok_or_else(|| invalid("search_engine"))?.into();
                    Some(ReadPanel { translate_url, search_url, language })
                }
                "ocr_copy" => None,
                _ => return Err(invalid("result")),
            },
            selection: match required(values, "selection")? {
                "ocr_gesture" => SnipSelection::GestureCopy,
                "snip_gesture" => SnipSelection::Gesture,
                "snip_manual" => SnipSelection::Manual,
                _ => return Err(invalid("selection")),
            },
        },
    })
}
