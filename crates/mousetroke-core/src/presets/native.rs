//! 原生预设的执行目标；不写入配置，也不冒充高级动作。
use crate::{
    action_datetime::{self, LocalDateTime},
    i18n::Lang,
    ocr::OcrEngine,
    schema::Action,
};
use serde::Serialize;

/// 悬浮按钮的显示、隐藏、切换（#215）；隐藏是临时的，重启后恢复显示。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FloaterOp {
    Show,
    Hide,
    Toggle,
}

/// 应用音量、麦克风音量的调法。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LevelOp {
    Up,
    Down,
    Set,
    Mute,
}

/// 执行时的音量变化。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelChange {
    /// 增减百分点（负数为减小）。
    By(i8),
    /// 设为百分比（0..=100）。
    To(u8),
    /// 静音切换。`restore`：没有系统静音开关的平台（Mac 的麦克风）取消静音时，
    /// 没记住上次的音量就恢复到这个百分比。
    ToggleMute { restore: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutOp {
    SnapLeft,
    SnapRight,
    Center,
    NextMonitor,
    PrevMonitor,
    /// 只最大化（已最大化时不变）。
    Maximize,
    /// 只还原（最大化或最小化时恢复为普通窗口）。
    Restore,
}

/// 趣味特效（全屏动画，不操作任何窗口）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FunEffect {
    Fireworks,
    Confetti,
    Bomb,
    MoneyRain,
    Hearts,
    BlackHole,
    Snow,
    Crack,
    Meteors,
}

impl FunEffect {
    pub const ALL: [FunEffect; 9] = [
        Self::Fireworks, Self::Confetti, Self::Bomb, Self::MoneyRain, Self::Hearts,
        Self::BlackHole, Self::Snow, Self::Crack, Self::Meteors,
    ];

    /// 特效标识，与 `mousetroke-fx` 的名称一致。
    pub fn name(self) -> &'static str {
        match self {
            Self::Fireworks => "fireworks",
            Self::Confetti => "confetti",
            Self::Bomb => "bomb",
            Self::MoneyRain => "money_rain",
            Self::Hearts => "hearts",
            Self::BlackHole => "black_hole",
            Self::Snow => "snow",
            Self::Crack => "crack",
            Self::Meteors => "meteors",
        }
    }

    /// 由预置动作 id 反查。
    pub fn from_preset_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|effect| effect.preset_id() == id)
    }

    /// 对应的预置动作 id。
    pub fn preset_id(self) -> &'static str {
        match self {
            Self::Fireworks => "fun.fireworks",
            Self::Confetti => "fun.confetti",
            Self::Bomb => "fun.bomb",
            Self::MoneyRain => "fun.money_rain",
            Self::Hearts => "fun.hearts",
            Self::BlackHole => "fun.black_hole",
            Self::Snow => "fun.snow",
            Self::Crack => "fun.crack",
            Self::Meteors => "fun.meteors",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum NativePreset {
    Layout(LayoutOp),
    TypeText,
    DateTime,
    CopyPlain,
    DisplayOff,
    /// 锁屏（仅 Windows；其他平台用按键或命令）。
    Lock,
    Sleep,
    TogglePause,
    Settings,
    Cheatsheet,
    /// 在鼠标下的程序里禁用手势（#162）；由引擎改配置，平台层不执行。
    DisableHere,
    Floater(FloaterOp),
    Effect(FunEffect),
    /// 把系统主音量设为指定百分比。
    SetVolume,
    /// 鼠标所在显示器的对比度：`true` 调高。
    Contrast(bool),
    /// 某个程序自己的音量（音量合成器里的那一项）。
    AppVolume(LevelOp),
    /// 默认录音设备的音量。
    MicVolume(LevelOp),
    /// 自定义截图（仅 Windows）。
    Snip,
    /// 截图并钉在屏幕上（仅 Windows）。
    SnipPin,
    /// 识别文字（仅 Windows）。
    Ocr,
    /// 截图并交给大模型（仅 Windows）。
    Ask,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextMethod {
    Paste,
    Type,
}

#[derive(Debug, Clone, PartialEq)]
pub enum NativeAction {
    Layout(LayoutOp),
    TypeText { text: String, method: TextMethod, paste_delay_ms: u32 },
    DateTime { pattern: String, method: TextMethod, paste_delay_ms: u32 },
    CopyPlain,
    DisplayOff,
    /// 锁屏（仅 Windows）。
    Lock,
    Sleep,
    TogglePause,
    Settings,
    /// 引擎打开手势列表面板（见 [`crate::cheatsheet`]、[`crate::panel`]）；
    /// 嵌在菜单里时平台选中后交回引擎打开。
    Cheatsheet,
    /// 引擎在执行前处理（改配置），平台只会在菜单里选中它时收到，忽略即可。
    DisableHere,
    /// 显示、隐藏或切换悬浮按钮（仅 Windows）。
    Floater(FloaterOp),
    /// 在鼠标所在的显示器上播放全屏特效。
    Effect(FunEffect),
    /// 系统主音量百分比（0..=100）。
    SetVolume(u8),
    /// 对比度增减百分点。
    Contrast(i8),
    /// `app`：程序路径或文件名；`None` 为手势作用的程序。
    AppVolume { app: Option<String>, change: LevelChange },
    MicVolume(LevelChange),
    /// 自定义截图：框选、标注、复制或保存。`folder`：快速保存的文件夹，`None` 为“图片\Mousetroke”。
    Snip { folder: Option<String>, selection: SnipSelection },
    /// 把选区直接钉在屏幕上，不显示工具条。`selection` 的 `GestureCopy` 是按手势范围直接钉，不打开截图界面。
    SnipPin { selection: SnipSelection },
    /// 识别选区里的文字，显示在小面板里（`panel`）或直接复制。`selection` 的 `GestureCopy` 是按手势范围直接识别。
    Ocr { engine: OcrEngine, selection: SnipSelection, panel: Option<ReadPanel> },
    /// 把截图和要求发给大模型，结果显示在小面板里，或直接复制（`panel` 为假）。
    Ask { ask: Ask, selection: SnipSelection, panel: bool },
}

/// 交给大模型的要求。
#[derive(Debug, Clone, PartialEq)]
pub struct Ask {
    pub prompt: String,
    /// 要求的名称，显示在面板上。
    pub name: String,
    /// 要求里没写用什么语言时，用这个语言回答。
    pub language: Lang,
}

/// 识别文字的小面板要用的设置。网址模板里的 `%MS_SELECTED_TEXT%` 换成识别出的文字。
#[derive(Debug, Clone, PartialEq)]
pub struct ReadPanel {
    pub translate_url: String,
    pub search_url: String,
    /// 大模型翻译的目标语言。
    pub language: Lang,
}

/// 自定义截图的初始选区。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnipSelection {
    /// 打开后自己框选。
    Manual,
    /// 自己框选，选好就直接复制，不显示工具条。
    ManualCopy,
    /// 以手势轨迹的外框为选区，可继续调整。
    Gesture,
    /// 按手势轨迹的外框直接复制，不显示截图界面。
    GestureCopy,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PreparedAction {
    Advanced(Action),
    Native(NativeAction),
}

impl LevelChange {
    /// 从当前百分比算出新的百分比；静音切换不改音量，原样返回。
    pub fn level_from(self, current: u8) -> u8 {
        match self {
            Self::By(d) => (i16::from(current) + i16::from(d)).clamp(0, 100) as u8,
            Self::To(v) => v.min(100),
            Self::ToggleMute { .. } => current,
        }
    }

    /// 没有静音开关时用音量模拟静音切换：有声就记下音量并调到 0；
    /// 已是 0 就恢复记下的音量，没记下就用 `restore`。返回新的音量。
    pub fn toggle_by_level(current: u8, remembered: &mut Option<u8>, restore: u8) -> u8 {
        if current > 0 {
            *remembered = Some(current);
            0
        } else {
            remembered.take().unwrap_or(restore).min(100)
        }
    }

    fn preset_id(self, up: &'static str, down: &'static str, set: &'static str, mute: &'static str) -> &'static str {
        match self {
            Self::By(d) if d >= 0 => up,
            Self::By(_) => down,
            Self::To(_) => set,
            Self::ToggleMute { .. } => mute,
        }
    }
}

impl NativeAction {
    pub fn id(&self) -> &'static str {
        match self {
            Self::Layout(LayoutOp::SnapLeft) => "window.snap_left",
            Self::Layout(LayoutOp::SnapRight) => "window.snap_right",
            Self::Layout(LayoutOp::Center) => "window.center",
            Self::Layout(LayoutOp::NextMonitor) => "window.next_monitor",
            Self::Layout(LayoutOp::PrevMonitor) => "window.prev_monitor",
            Self::Layout(LayoutOp::Maximize) => "window.maximize",
            Self::Layout(LayoutOp::Restore) => "window.restore",
            Self::SetVolume(_) => "media.set_volume",
            Self::Contrast(d) if *d >= 0 => "display.contrast_up",
            Self::Contrast(_) => "display.contrast_down",
            Self::AppVolume { change, .. } => change.preset_id("media.app_volume_up", "media.app_volume_down", "media.app_set_volume", "media.app_mute"),
            Self::MicVolume(change) => change.preset_id("media.mic_volume_up", "media.mic_volume_down", "media.mic_set_volume", "media.mic_mute"),
            Self::TypeText { .. } => "text.type",
            Self::DateTime { .. } => "text.datetime",
            Self::CopyPlain => "text.copy_plain",
            Self::DisplayOff => "system.display_off",
            Self::Lock => "system.lock",
            Self::Sleep => "system.sleep",
            Self::TogglePause => "mousetroke.toggle_pause",
            Self::Settings => "mousetroke.settings",
            Self::Cheatsheet => "mousetroke.cheatsheet",
            Self::DisableHere => "mousetroke.disable_here",
            Self::Floater(FloaterOp::Show) => "mousetroke.floater_show",
            Self::Floater(FloaterOp::Hide) => "mousetroke.floater_hide",
            Self::Floater(FloaterOp::Toggle) => "mousetroke.floater_toggle",
            Self::Effect(effect) => effect.preset_id(),
            Self::Snip { .. } => "capture.snip",
            Self::SnipPin { .. } => "capture.pin",
            Self::Ocr { .. } => "capture.ocr",
            Self::Ask { .. } => "capture.llm",
        }
    }

    pub fn formatted_text(&self, now: LocalDateTime) -> Result<String, String> {
        match self {
            Self::DateTime { pattern, .. } => action_datetime::format_pattern(pattern, now),
            Self::TypeText { text, .. } => Ok(text.clone()),
            _ => Err("Not a text action".into()),
        }
    }
}
