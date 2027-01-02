//! 原生配置 schema —— Mousetroke 自己的 snake_case JSON 格式。
//!
//! 与旧格式解耦：旧格式文件仅作为导入来源（[`crate::legacy`]），
//! 运行时只读写本格式。字段命名遵循本 crate 词汇表（Scope/Binding/Pattern/Action）。

use serde::{Deserialize, Serialize};
use serde::ser::SerializeStruct;

use crate::gradient::Gradient;
use crate::menu_style::MenuSize;

// ================================================================ 配置根

/// config.json 根结构。
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Config {
    /// schema 版本，用于未来迁移。
    pub version: u32,
    /// 手势库：可被多个绑定共享的手势定义（见 [`crate::library`]）。旧版本忽略此字段。
    pub gestures: Vec<Gesture>,
    pub scopes: Vec<Scope>,
    pub settings: Settings,
    /// 加载时因与手势库不一致而解除引用的绑定数（仅运行期诊断，不写盘、不参与比较）。
    #[serde(skip)]
    pub detached_gesture_refs: usize,
}

impl PartialEq for Config {
    fn eq(&self, other: &Self) -> bool {
        self.version == other.version && self.gestures == other.gestures && self.scopes == other.scopes && self.settings == other.settings
    }
}

/// 手势库中的一个手势。绑定通过 [`Binding::gesture`] 引用它，并在 `pattern` 中保存一份相同的副本，
/// 因此引擎与旧版本只读绑定自己的 `pattern` 即可。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Gesture {
    pub id: String,
    /// 用户命名；空 = 界面按画法自动描述。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub pattern: Vec<Step>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: 1,
            gestures: Vec::new(),
            scopes: Vec::new(),
            settings: Settings::default(),
            detached_gesture_refs: 0,
        }
    }
}

// ================================================================ 作用域

/// 手势作用域。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Scope {
    /// 稳定 id（升级时保持绑定关系）。
    pub id: String,
    /// 展示名。
    pub name: String,
    /// 内置名称的词条键（如 "builtin.scope.global"）。存在且用户没改名时按当前语言显示；
    /// 改名即清空。`name` 始终保留一份文字，作为不认识该键时的回落。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_key: Option<String>,
    pub kind: ScopeKind,
    /// `kind == app` 时必填：目标匹配规则。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<AppMatch>,
    /// `kind == special` 时必填：特殊区域。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub special: Option<SpecialArea>,
    /// `kind == group` 时的成员程序（匹配规则与程序作用域相同）。一个程序只应属于一个分组；
    /// 运行时多个分组都命中时按配置顺序取第一个。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<AppMatch>,
    /// 分组图标：内置图标键（如 "browser"），或 "app:<成员程序身份>" 表示用该程序的图标。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// 本作用域未命中时是否回落到通用（global）手势。默认是。
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub inherit_global: bool,
    /// 程序全屏时的暂停策略；缺省跟随全局。
    #[serde(default, skip_serializing_if = "FullscreenPolicy::is_inherit")]
    pub fullscreen_policy: FullscreenPolicy,
    /// 在这个程序里禁用所有手势（含通用手势与屏幕边角）：鼠标键原样交给程序。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub disabled: bool,
    /// 在这里直接交给程序、不触发手势的鼠标键（#290）；程序与分组取并集，见 [`crate::matcher::button_disabled`]。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub disabled_buttons: Vec<MouseButton>,
    /// 侧栏手动排序的序号（分组之间、不在分组里的程序之间）；没排过时按名称排。只影响界面显示。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<u32>,
    pub bindings: Vec<Binding>,
}

impl Scope {
    /// 由内置模板生成分组（成员为模板里的全部程序）。
    pub fn from_template(t: &crate::presets::GroupTemplate) -> Self {
        Self {
            id: format!("group-{}", t.id),
            name: crate::i18n::t(t.name_key).into(),
            name_key: Some(t.name_key.into()),
            kind: ScopeKind::Group,
            app: None,
            special: None,
            members: t.members.iter().map(|m| AppMatch::new(*m)).collect(),
            icon: Some(t.icon.into()),
            inherit_global: true,
            fullscreen_policy: FullscreenPolicy::Inherit,
            disabled: false,
            disabled_buttons: Vec::new(),
            order: None,
            bindings: Vec::new(),
        }
    }
}

fn yes() -> bool {
    true
}

fn is_true(v: &bool) -> bool {
    *v
}

fn default_language() -> String {
    "auto".into()
}

fn is_auto(v: &str) -> bool {
    v == "auto"
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScopeKind {
    Global,
    App,
    Special,
    /// 程序分组（#148）：成员程序共用的手势，优先级在程序与所有程序之间。
    Group,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FullscreenPolicy {
    #[default]
    Inherit,
    Allow,
    Pause,
}

impl FullscreenPolicy {
    fn is_inherit(&self) -> bool {
        *self == Self::Inherit
    }
}

/// 应用匹配规则。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct AppMatch {
    /// 目标 exe 绝对路径（大小写不敏感比较）。
    pub exe: String,
    #[serde(default)]
    pub win_class: Option<String>,
    #[serde(default)]
    pub win_title: Option<String>,
    #[serde(default)]
    pub regex: bool,
    /// 分组成员在侧栏组内的手动排序序号；没排过时按名称排。只影响界面显示。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<u32>,
}

impl AppMatch {
    pub fn new(exe: impl Into<String>) -> Self {
        Self {
            exe: exe.into(),
            win_class: None,
            win_title: None,
            regex: false,
            order: None,
        }
    }
}

/// 特殊区域（桌面/任务栏）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpecialArea {
    Desktop,
    Taskbar,
}

// ================================================================ 绑定

/// 一条手势绑定。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Binding {
    /// 持久标识（使用统计按它累计）。旧配置没有时由 [`Config::migrate`] 按内容补上；复制出的绑定换新 id。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    pub name: String,
    /// 内置名称的词条键（如 "builtin.gesture.close_tab"）。存在且用户没改名时按当前语言
    /// 显示；改名即清空。`name` 始终保留一份当时语言的文字，作为不认识该键时的回落。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_key: Option<String>,
    /// 引用的手势库 id；`None` = 本程序专用（内联）。有引用时 `pattern` 必须与库中一致。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gesture: Option<String>,
    pub pattern: Vec<Step>,
    pub action: Action,
    /// 识别即执行（不等触发键释放）。
    #[serde(default)]
    pub execute_on_match: bool,
    /// 执行时不显示手势名标签。
    #[serde(default)]
    pub hide_label: bool,
    /// 敏感项：UI 中隐藏命令内容。
    #[serde(default)]
    pub secured: bool,
    /// 停用：保留在配置里但不参与识别（其触发键也不再拦截）。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub disabled: bool,
    /// 草稿：尚未完成的绑定，读取时统一停用，完成后由设置界面启用。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub draft: bool,
    /// 添加时间（Unix 秒），设置界面按“最近添加”排序用；内置、导入和旧配置里的没有（#170）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added_at: Option<u64>,
}

// ================================================================ 模式步骤

/// 手势模式的组成步骤（有序）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Step {
    /// 按下一个键并保持到手势结束。
    Press { key: PatternKey },
    /// 笔画：归一化绝对坐标点序列（偶数长度，值域 0~100，50 = 一格），
    /// 匹配时差分为位移段。编码已破解（见 recognizer 模块文档）。
    /// `alias = "dirs"` 兼容旧配置文件。
    Trace {
        #[serde(alias = "dirs")]
        points: Vec<i32>,
    },
    /// 曲线笔画：多个已归一化的 64 点样本，x/y 交替排列，坐标乘 1000 后取整。
    /// 与 Trace 占用相同的会话步骤位置，详见 [`crate::shape`]。
    Shape { templates: Vec<Vec<i32>> },
    /// 鼠标移至屏幕边缘/角落（位标志编码，见 [`crate::edge`]）。
    Edge { edge: u8 },
    /// 滚动滚轮。
    Wheel { horizontal: bool },
    /// 长按：只跟在侧键（可带修饰键）后面、作为最后一步。按住不动达到
    /// [`Settings::long_press_ms`] 再松开才算；没有这一步的 `[侧键]` 就是短按（#209）。
    LongPress,
}

impl Step {
    /// 从原始路径录制形状。忽略无效样本；没有有效样本时返回 `None`。
    pub fn shape_from_samples(samples: &[Vec<(f64, f64)>]) -> Option<Self> {
        let templates: Vec<_> = samples.iter().filter_map(|raw| crate::shape::normalize(raw)).map(|p| crate::shape::encode(&p)).collect();
        (!templates.is_empty()).then_some(Self::Shape { templates })
    }
}

/// 模式中可按下的键。序列化为短字符串标签：
/// `mouse:left|mouse:right|mouse:middle|mouse:x1|mouse:x2`、`kb:<VK 码>`、`wheel:<±格数>`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PatternKey {
    Mouse(MouseButton),
    Keyboard(u16),
    /// 滚轮（正=向下，负=向上，单位：格）。
    Wheel(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    X1,
    X2,
}

impl PatternKey {
    pub fn tag(&self) -> String {
        match self {
            Self::Mouse(b) => format!("mouse:{}", match b {
                MouseButton::Left => "left",
                MouseButton::Right => "right",
                MouseButton::Middle => "middle",
                MouseButton::X1 => "x1",
                MouseButton::X2 => "x2",
            }),
            Self::Keyboard(vk) => format!("kb:{vk}"),
            Self::Wheel(n) => format!("wheel:{n}"),
        }
    }
}

impl Serialize for PatternKey {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.tag())
    }
}

impl<'de> Deserialize<'de> for PatternKey {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let tag = String::deserialize(d)?;
        let (kind, val) = tag
            .split_once(':')
            .ok_or_else(|| serde::de::Error::custom(format!("非法键标签: {tag:?}")))?; // i18n:allow 配置损坏时的诊断信息（serde 原文混排，不进词条）
        // i18n:allow 配置损坏时的诊断信息（serde 原文混排，不进词条）
        Ok(match kind {
            "mouse" => Self::Mouse(match val {
                "left" => MouseButton::Left,
                "right" => MouseButton::Right,
                "middle" => MouseButton::Middle,
                "x1" => MouseButton::X1,
                "x2" => MouseButton::X2,
                _ => return Err(serde::de::Error::custom(format!("非法鼠标键: {val:?}"))), // i18n:allow 配置损坏时的诊断信息（serde 原文混排，不进词条）
            }),
            "kb" => Self::Keyboard(val.parse().map_err(|_| serde::de::Error::custom(format!("非法 VK 码: {val:?}")))?), // i18n:allow 配置损坏时的诊断信息（serde 原文混排，不进词条）
            "wheel" => Self::Wheel(val.parse().map_err(|_| serde::de::Error::custom(format!("非法滚轮格数: {val:?}")))?), // i18n:allow 配置损坏时的诊断信息（serde 原文混排，不进词条）
            _ => return Err(serde::de::Error::custom(format!("非法键类别: {kind:?}"))), // i18n:allow 配置损坏时的诊断信息（serde 原文混排，不进词条）
        })
    }
}

// ================================================================ 动作

/// 手势识别后执行的动作；未知类型保留原始 JSON。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    /// 按键/文字序列（语法见 [`crate::keyseq`]）。
    KeySequence {
        keys: String,
        #[serde(default)]
        mode: SendMode,
        #[serde(default)]
        secured: bool,
    },
    /// Shell 脚本（cmd /C，支持 `%MS_*%` 变量，M4）。
    Shell { script: String },
    /// Lua 脚本，入口 `function ms_action(...)`（M4，mlua）。
    Lua { code: String },
    /// 打开 URL 模板（`{MS_SELECTED_TEXT}` 等占位符，M4）。
    OpenUrl {
        url_template: String,
        #[serde(default)]
        browser: Option<String>,
        /// 搜索选中文字（内置搜索动作、旧格式导入的搜索）：选中的是网址时直接打开（#260）。
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        search: bool,
    },
    /// 弹出自定义菜单（可递归嵌套）。
    Menu {
        columns: u32,
        items: Vec<MenuItem>,
    },
    /// 运行/激活应用程序（M4）。
    LaunchApp {
        exe: String,
        #[serde(default)]
        args: Option<String>,
        #[serde(default)]
        elevate: bool,
        #[serde(default)]
        win_class: Option<String>,
        #[serde(default)]
        win_title: Option<String>,
        #[serde(default)]
        regex: bool,
        #[serde(default)]
        if_running: IfRunning,
        /// 仅预置“打开应用”按程序身份激活；旧动作仍按窗口条件查找。
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        activate_by_identity: bool,
    },
    /// 控制目标窗口。
    WindowOp {
        op: WindowOpKind,
        #[serde(default)]
        allow_child: bool,
    },
    /// 系统功能键（亮度/媒体等）。`step`：音量、亮度每次调整的幅度（%），缺省按系统默认（#166）。
    SystemKey {
        key: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        step: Option<u32>,
    },
    /// 预置动作在执行时按平台和界面语言展开。
    Preset {
        id: String,
        #[serde(default, skip_serializing_if = "serde_json::Map::is_empty")]
        params: serde_json::Map<String, serde_json::Value>,
    },
    /// 较新版本的动作；存盘时不增加包装，也不迁移其内容。
    #[serde(untagged)]
    Unknown(serde_json::Value),
}

// 只反序列化已知标签；新增类型时与 Action 字段、KNOWN_TYPES 一起维护。
#[derive(Deserialize)]
#[serde(remote = "Action", tag = "type", rename_all = "snake_case")]
enum KnownAction {
    KeySequence {
        keys: String,
        #[serde(default)]
        mode: SendMode,
        #[serde(default)]
        secured: bool,
    },
    Shell { script: String },
    Lua { code: String },
    OpenUrl {
        url_template: String,
        #[serde(default)]
        browser: Option<String>,
        #[serde(default)]
        search: bool,
    },
    Menu {
        columns: u32,
        items: Vec<MenuItem>,
    },
    LaunchApp {
        exe: String,
        #[serde(default)]
        args: Option<String>,
        #[serde(default)]
        elevate: bool,
        #[serde(default)]
        win_class: Option<String>,
        #[serde(default)]
        win_title: Option<String>,
        #[serde(default)]
        regex: bool,
        #[serde(default)]
        if_running: IfRunning,
        #[serde(default)]
        activate_by_identity: bool,
    },
    WindowOp {
        op: WindowOpKind,
        #[serde(default)]
        allow_child: bool,
    },
    SystemKey {
        key: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        step: Option<u32>,
    },
    Preset {
        id: String,
        #[serde(default, skip_serializing_if = "serde_json::Map::is_empty")]
        params: serde_json::Map<String, serde_json::Value>,
    },
}

impl<'de> Deserialize<'de> for Action {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let mut raw = serde_json::Value::deserialize(d)?;
        crate::presets::actions::upgrade(&mut raw);
        let tag = raw.get("type").and_then(serde_json::Value::as_str)
            .ok_or_else(|| serde::de::Error::custom("action.type must be a string"))?;
        // 未收录的预置动作也保留完整对象，避免丢失未来版本增加的字段。
        if tag == "preset" && raw.get("id").and_then(serde_json::Value::as_str).is_some_and(|id| crate::presets::actions::find(id).is_none()) {
            return Ok(Self::Unknown(raw));
        }
        if Self::KNOWN_TYPES.contains(&tag) {
            KnownAction::deserialize(raw).map_err(serde::de::Error::custom)
        } else {
            Ok(Self::Unknown(raw))
        }
    }
}

/// 按键输出模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SendMode {
    #[default]
    DownUp,
    /// 触发键释放时同步释放。
    Mapping,
    Toggle,
    Down,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IfRunning {
    #[default]
    Activate,
    SendKeys,
    RunAgain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowOpKind {
    ToggleMaximize,
    Minimize,
    Close,
    ToggleTopmost,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct MenuItem {
    pub label: String,
    pub action: Action,
    /// 图标（#328）：内置图标名、`app:<程序身份>`、PNG 图片数据（格式同分组图标），或 `none` 不显示；
    /// 不写时按动作自动配，见 [`crate::menu_icon`]。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// 这一项上方有分隔线；排在第一项时不画。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub divider: bool,
}

impl MenuItem {
    pub fn new(label: impl Into<String>, action: Action) -> Self {
        Self { label: label.into(), action, icon: None, divider: false }
    }
}

impl Action {
    /// 带参数或提权的启动必须交给程序处理，不能只聚焦已有窗口。
    pub fn activates_app_identity(&self) -> bool {
        matches!(self, Self::LaunchApp { activate_by_identity: true, elevate: false, args, win_class: None, win_title: None, if_running: IfRunning::Activate, .. } if args.is_none())
    }

    pub const KNOWN_TYPES: &'static [&'static str] = &[
        "key_sequence", "shell", "lua", "open_url", "menu", "launch_app", "window_op", "system_key", "preset",
    ];

    /// 深度优先访问本动作及全部嵌套动作（Menu 递归）。
    pub fn visit(&self, f: &mut impl FnMut(&Action)) {
        f(self);
        if let Action::Menu { items, .. } = self {
            for item in items {
                item.action.visit(f);
            }
        }
    }

    /// 可变版本的 [`Action::visit`]。
    pub fn visit_mut(&mut self, f: &mut impl FnMut(&mut Action)) {
        f(self);
        if let Action::Menu { items, .. } = self {
            for item in items {
                item.action.visit_mut(f);
            }
        }
    }
}

// ================================================================ 设置

/// settings（对应旧格式 prefs.json，字段重命名为 snake_case）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "snake_case")]
pub struct Settings {
    #[serde(default, skip_serializing_if = "LabsSettings::is_default")]
    pub labs: LabsSettings,
    /// 界面语言：`auto`（跟随系统）| `zh-CN` | `en-US`。
    /// 用字符串而不是枚举：将来新增的语言写进配置后，旧版本读到不认识的值也不会解析失败。
    #[serde(default = "default_language", skip_serializing_if = "is_auto")]
    pub language: String,
    /// 设置界面主题：system（跟随系统）| light | dark。
    #[serde(default, skip_serializing_if = "UiTheme::is_system")]
    pub theme: UiTheme,
    /// 按下触发键后超此时间(ms)未移动则放行为普通点击。
    pub drag_timeout_ms: u32,
    pub drag_timeout_hint: bool,
    /// 侧键按住不动至少这么久(ms)再松开算长按（#209）。默认值不写出。
    #[serde(skip_serializing_if = "is_default_long_press")]
    pub long_press_ms: u32,
    /// 画出轨迹后停住不动超过此时间(ms)就取消这次手势（#246、#284）。默认值不写出；0 = 关闭，只能手改配置。
    #[serde(skip_serializing_if = "is_default_stall_cancel")]
    pub stall_cancel_ms: u32,
    /// 轨迹最小识别距离(px)。
    pub min_stroke_px: u32,
    /// 暂停/恢复热键（keyseq 语法）。
    pub pause_hotkey: String,
    /// 忽略键（#249）：按住其中任意一个时按下鼠标键不触发手势，直接放行。不分左右的修饰键码：
    /// Shift 0x10、Ctrl 0x11、Alt 0x12、Win/⌘ 0x5B。与手势冲突的不生效，见 [`crate::matcher::active_ignore_keys`]。
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ignore_keys: Vec<u16>,
    /// 反转普通鼠标滚轮的竖直方向（#266），仅 macOS；Windows 只保留这个值。默认关闭，不写出。
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub mac_reverse_wheel: bool,
    /// 前台全屏时暂停鼠标手势和触发角，程序规则可覆盖。
    pub pause_on_fullscreen: bool,
    pub show_tray: bool,
    /// 默认每天检查更新，可在偏好设置关闭；检查记录另存，不混入配置。
    #[serde(default = "yes")]
    pub update_check: bool,
    /// 自动检查首次发现某个新版本时发系统通知（Windows），每个版本一次。
    #[serde(default = "yes")]
    pub update_notify: bool,
    /// 彩蛋：手势乱画到超长被取消时，在光标处扔一颗炸弹（默认开启）。
    #[serde(default = "yes")]
    pub scribble_bomb: bool,
    /// 弹出菜单的样式标识（#328），见 [`crate::menu_style`]；不认识的按默认样式显示，值照样保留。Mac 用系统菜单，只保留值。
    #[serde(skip_serializing_if = "is_default_menu_style")]
    pub menu_style: String,
    /// 弹出菜单的大小（#328），同样不用于 Mac。
    #[serde(skip_serializing_if = "is_default_menu_size")]
    pub menu_size: MenuSize,
    pub trail: Trail,
    pub label: Label,
    /// 默认值不写出：全新配置与旧版本逐字节一致，备份和 diff 也少一段噪音。
    #[serde(default, skip_serializing_if = "WebDav::is_default")]
    pub webdav: WebDav,
}

pub const DEFAULT_LONG_PRESS_MS: u32 = 500;

pub const DEFAULT_STALL_CANCEL_MS: u32 = 10_000;

fn is_default_menu_style(id: &str) -> bool {
    id == crate::menu_style::STYLES[0].id
}

fn is_default_menu_size(size: &MenuSize) -> bool {
    *size == MenuSize::default()
}

fn is_default_stall_cancel(ms: &u32) -> bool {
    *ms == DEFAULT_STALL_CANCEL_MS
}

fn is_default_long_press(ms: &u32) -> bool {
    *ms == DEFAULT_LONG_PRESS_MS
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiTheme {
    #[default]
    System,
    Light,
    Dark,
}

impl UiTheme {
    fn is_system(&self) -> bool {
        *self == Self::System
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "snake_case")]
pub struct Trail {
    pub show: bool,
    pub width: f64,
    pub border: u32,
    /// 轨迹外围的光晕（#269），仅 Windows、Linux；默认开启时不写出。
    #[serde(skip_serializing_if = "is_true")]
    pub glow: bool,
    /// 还没对上手势时轨迹显示为灰色（#274）；默认关闭，不写出。
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub gray_unmatched: bool,
    /// 执行后淡出。
    pub fade_out: bool,
    /// "#RRGGBBAA"（6 位视为不透明）。识别成功不另换颜色，
    /// 两个平台都只用这一种（旧配置里的 `color_matched` 解析时忽略）；未对上时变灰见 `gray_unmatched`。
    pub color_normal: String,
    /// 沿轨迹渐变（#276）；默认纯色，不写出。不透明度始终取自 `color_normal`。
    #[serde(skip_serializing_if = "Gradient::is_solid")]
    pub gradient: Gradient,
    /// 双色渐变的第二种颜色 "#RRGGBB"；没改过时不写出。
    #[serde(skip_serializing_if = "is_default_color_end")]
    pub color_end: String,
}

/// 与设置界面 Feedback.tsx 的 COLOR_END 一致。
const DEFAULT_COLOR_END: &str = "#FF4D8D";

fn is_default_color_end(color: &str) -> bool {
    color == DEFAULT_COLOR_END
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "snake_case")]
pub struct Label {
    /// 显示手势名：对上手势时的名称，以及“未识别”等结束时的提示。
    pub show: bool,
    /// 画的过程中用 → ↓ 显示已识别出的方向（#152），与手势名、轨迹各自独立；旧配置没有这一项时为默认的开。
    pub arrows: bool,
    /// 提示文字大小（逻辑像素；平台渲染端限制在 16..96）。
    pub font_size: u32,
    /// 标签在轨迹上的位置（0..1）。
    pub pos: f64,
    pub border: u32,
    /// 箭头和手势名共用的文字颜色；识别成功时不变色（旧配置中的 `color_matched` 解析时忽略）。
    pub color_normal: String,
    /// 所有文字提示共用的背景 "#RRGGBBAA"（#331）；见 [`crate::label`]。没改过时不写出。
    #[serde(skip_serializing_if = "is_default_label_background")]
    pub background: String,
    /// 背景太淡时给文字描边（#331）；默认开启，不写出。
    #[serde(skip_serializing_if = "is_true")]
    pub outline: bool,
    /// 手势命中、未识别等结束提示停留多久（毫秒，#204）；引擎限制在 300..=3000。
    pub hold_ms: u32,
}

/// 与设置界面 Feedback.tsx 的 BACKGROUND 一致。
const DEFAULT_LABEL_BACKGROUND: &str = "#14181CC8";

fn is_default_label_background(color: &str) -> bool {
    color == DEFAULT_LABEL_BACKGROUND
}

/// WebDAV 同步（默认坚果云）。只由设置界面显式上传/下载，引擎不参与。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "snake_case")]
pub struct WebDav {
    /// 允许在「导入与导出」里上传/下载。
    pub enabled: bool,
    /// 服务器根地址（坚果云为 `https://dav.jianguoyun.com/dav/`）。
    pub url: String,
    /// 账号（坚果云是注册邮箱）。
    pub username: String,
    /// 应用密码（不是登录密码）。诊断信息里不出现。
    pub password: String,
    /// 相对服务器根地址的文件路径。
    pub path: String,
    /// 用户确认过可以用明文 http 连接的公网地址（`主机名:端口`），只记最近一个。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub http_ok: Option<String>,
}

impl WebDav {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

impl Default for WebDav {
    fn default() -> Self {
        Self {
            enabled: false,
            url: "https://dav.jianguoyun.com/dav/".into(),
            username: String::new(),
            password: String::new(),
            // 坚果云根目录不能直接放文件，必须放在同步文件夹里；这是服务器上的实际目录名。
            path: "我的坚果云/mousetroke-config.json".into(), // i18n:allow 坚果云同步文件夹名，不翻译
            http_ok: None,
        }
    }
}

/// Pure configuration. Only materialize the optional section after an edit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LabsSettings {
    pub keyviz: KeyvizSettings,
    pub pet: PetSettings,
    /// 悬浮按钮：在它上面起笔、划出去在全屏画手势，给触屏用（#215）。仅 Windows。
    pub floater: FloaterSettings,
    pub excluded_apps: Vec<String>,
    pub acknowledged: bool,
}

impl LabsSettings {
    fn is_default(&self) -> bool { self == &Self::default() }

    pub fn pet_key_mode(&self) -> KeyvizMode {
        self.pet.key_mode.unwrap_or(self.keyviz.mode)
    }
}

impl Default for LabsSettings {
    fn default() -> Self {
        Self {
            keyviz: KeyvizSettings::default(),
            pet: PetSettings::default(),
            floater: FloaterSettings::default(),
            excluded_apps: [
                "1Password", "Bitwarden", "KeePass", "KeePassXC", "Dashlane", "Enpass",
            ].into_iter().map(String::from).collect(),
            acknowledged: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all="snake_case")]
pub enum KeyvizMode {
    #[default]
    Shortcuts,
    Controls,
    All,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyvizSettings {
    pub enabled: bool,
    pub mode: KeyvizMode,
    pub clicks: bool,
    pub wheel: bool,
    pub collapse: bool,
    pub position: String,
    pub size: u8,
    pub light: bool,
    pub opacity: u8,
    pub hold_ms: u32,
    pub rows: u8,
}

impl Default for KeyvizSettings {
    fn default() -> Self {
        Self { enabled: false, mode: KeyvizMode::Shortcuts, clicks: false, wheel: false,
            collapse: true, position: "bottom_left".into(), size: 1, light: false,
            opacity: 90, hold_ms: 1200, rows: 1 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PetSettings {
    pub enabled: bool,
    /// Older settings used the text overlay's mode for both surfaces.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_mode: Option<KeyvizMode>,
    pub show_keys: bool,
    pub show_mouse: bool,
    pub show_pad: bool,
    pub click_through: bool,
    pub character: String,
    pub mouse: String,
    pub pad: String,
    pub board: String,
    pub layout: String,
    pub enter: String,
    pub legends: String,
    pub size: u8,
    pub position: String,
    pub display: String,
    pub offset: [i32; 2],
}

impl Default for PetSettings {
    fn default() -> Self {
        Self { enabled: false, key_mode: None, show_keys: true, show_mouse: true, show_pad: true, click_through: false,
            character: "niangao-cat".into(), mouse: "milk".into(),
            pad: "ocean".into(), board: "sky".into(), layout: "auto".into(),
            enter: "auto".into(), legends: "auto".into(), size: 1, position: "bottom_right".into(),
            display: String::new(), offset: [0, 0] }
    }
}

/// 悬浮按钮（#215）。尺寸、边距都是逻辑像素。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FloaterSettings {
    pub enabled: bool,
    /// 0 小 / 1 中 / 2 大，见 [`FloaterSettings::SIZES`]。
    pub size: u8,
    /// 空闲时的不透明度（%），20–100。
    pub idle_opacity: u8,
    /// 画手势时的不透明度（%），0–100。
    pub drawing_opacity: u8,
    /// "right"：主屏右侧中下方；"custom"：拖动过，按 `display` + `offset` 放。
    pub position: String,
    pub display: String,
    pub offset: [i32; 2],
    /// 在按钮上起笔相当于按住这个键画手势。
    pub button: MouseButton,
    /// 锁定位置：长按不进入移动，直接弹菜单。
    pub locked: bool,
    /// 自定义图片：设置页裁剪后的 PNG 图片数据（`data:image/png;base64,…`，和分组图标同一套）；空 = 默认图标。
    pub image: String,
}

impl FloaterSettings {
    /// 三档边长。
    pub const SIZES: [u32; 3] = [40, 56, 72];
    /// 外框离左、右、下屏幕边缘至少这么远：再靠边，系统的边缘滑动会先抢走触摸。
    pub const EDGE_GAP: i32 = 24;

    pub fn side(&self) -> u32 {
        Self::SIZES[(self.size as usize).min(Self::SIZES.len() - 1)]
    }
}

impl Default for FloaterSettings {
    fn default() -> Self {
        Self { enabled: false, size: 1, idle_opacity: 60, drawing_opacity: 20, position: "right".into(),
            display: String::new(), offset: [0, 0], button: MouseButton::Right, locked: false, image: String::new() }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            labs: LabsSettings::default(),
            language: default_language(),
            theme: UiTheme::System,
            drag_timeout_ms: 500,
            drag_timeout_hint: true,
            long_press_ms: DEFAULT_LONG_PRESS_MS,
            stall_cancel_ms: DEFAULT_STALL_CANCEL_MS,
            min_stroke_px: 30,
            pause_hotkey: "#({ESC})".into(),
            ignore_keys: Vec::new(),
            mac_reverse_wheel: false,
            pause_on_fullscreen: true,
            show_tray: true,
            update_check: true,
            update_notify: true,
            scribble_bomb: true,
            menu_style: crate::menu_style::STYLES[0].id.into(),
            menu_size: MenuSize::default(),
            trail: Trail {
                show: true,
                width: 2.0,
                border: 1,
                glow: true,
                gray_unmatched: false,
                fade_out: true,
                // #RRGGBBAA：亮青蓝
                color_normal: "#00C2FFE0".into(),
                gradient: Gradient::Solid,
                color_end: DEFAULT_COLOR_END.into(),
            },
            label: Label {
                show: true,
                arrows: true,
                font_size: 24,
                pos: 0.25,
                border: 1,
                color_normal: "#FFFFFFE6".into(),
                background: DEFAULT_LABEL_BACKGROUND.into(),
                outline: true,
                hold_ms: 600,
            },
            webdav: WebDav::default(),
        }
    }
}

impl Default for Trail {
    fn default() -> Self {
        Settings::default().trail
    }
}

impl Default for Label {
    fn default() -> Self {
        Settings::default().label
    }
}

impl Config {
    /// 遍历全部作用域下的所有绑定。
    pub fn all_bindings(&self) -> impl Iterator<Item = &Binding> {
        self.scopes.iter().flat_map(|s| s.bindings.iter())
    }

    /// 从 JSON 文本解析（容忍 UTF-8 BOM），并做幂等迁移。
    pub fn from_json(text: &str) -> Result<Self, String> {
        let mut cfg: Self = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
        cfg.migrate();
        Ok(cfg)
    }

    /// 幂等迁移：早期导入器未转换的旧格式占位符（`{<旧前缀>_SELECTED_TEXT}` 等）→ `%MS_*%`；
    /// 曾被改写进配置的内置中文名 → 补上 `name_key`（`name` 原样不动）；
    /// 与手势库不一致的引用改为内联（保留绑定自己的 pattern，见 [`crate::library::check_gesture_refs`]）。
    pub fn migrate(&mut self) {
        self.detached_gesture_refs += crate::library::check_gesture_refs(self);
        use crate::vars::convert_legacy_placeholders as conv;
        crate::names::attach_name_keys(self);
        self.assign_binding_ids();
        for scope in &mut self.scopes {
            for b in &mut scope.bindings {
                if b.draft {
                    b.disabled = true;
                }
                b.action.visit_mut(&mut |a| match a {
                    Action::Shell { script } => *script = conv(script),
                    Action::OpenUrl { url_template, .. } => *url_template = conv(url_template),
                    Action::LaunchApp { args: Some(args), .. } => *args = conv(args),
                    _ => {}
                });
            }
        }
    }

    /// 缺少或重复的绑定 id 按"作用域 id + 名称 + 画法"确定性生成：设置界面保存之前，
    /// 引擎每次加载得到同一个 id，统计能接上；保存后 id 就固定在配置里。
    pub fn assign_binding_ids(&mut self) {
        // 先占住已有 id（同一 id 只认第一个），再给缺失或重复的生成，生成的不会抢走别人已存的 id
        let mut seen = std::collections::HashSet::new();
        let mut keep = std::collections::HashSet::new();
        for (si, scope) in self.scopes.iter().enumerate() {
            for (bi, b) in scope.bindings.iter().enumerate() {
                if !b.id.is_empty() && seen.insert(b.id.clone()) {
                    keep.insert((si, bi));
                }
            }
        }
        for (si, scope) in self.scopes.iter_mut().enumerate() {
            for (bi, b) in scope.bindings.iter_mut().enumerate() {
                if keep.contains(&(si, bi)) {
                    continue;
                }
                let base = format!("{}\0{}\0{}", scope.id, b.name, serde_json::to_string(&b.pattern).unwrap_or_default());
                let mut n = 0u32;
                b.id = loop {
                    let id = format!("b{:012x}", fnv1a(&format!("{base}\0{n}")) & 0xffff_ffff_ffff);
                    if seen.insert(id.clone()) {
                        break id;
                    }
                    n += 1;
                };
            }
        }
    }

    /// 菜单里的预置动作也要求 v2；保留未来版本号。
    pub fn saved_version(&self) -> u32 {
        let mut version = self.version;
        // 分组（#148）旧版本不认识，写 3 便于识别
        if self.scopes.iter().any(|s| s.kind == ScopeKind::Group) {
            version = version.max(3);
        }
        // 长按（#209）旧版本不认识这种步骤，写 4 便于识别
        if self.all_bindings().any(|b| b.pattern.contains(&Step::LongPress)) || self.gestures.iter().any(|g| g.pattern.contains(&Step::LongPress)) {
            version = version.max(4);
        }
        for binding in self.all_bindings() {
            binding.action.visit(&mut |a| {
                if matches!(a, Action::Preset { .. }) || matches!(a, Action::Unknown(raw) if raw.get("type").and_then(serde_json::Value::as_str) == Some("preset")) {
                    version = version.max(2);
                }
            });
        }
        version
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("Config 序列化不会失败") // i18n:allow 配置损坏时的诊断信息（serde 原文混排，不进词条）
    }

    /// 内置默认配置：首次运行（还没有配置文件）时使用并写盘。
    /// 两平台共用一份手势；名称按当前界面语言本地化。
    pub fn builtin() -> Self {
        Self::builtin_for(crate::caps::Platform::CURRENT)
    }

    /// 指定平台的内置默认配置（设置界面与测试可取另一平台的默认值）。
    pub fn builtin_for(platform: crate::caps::Platform) -> Self {
        let mut cfg = Self::from_json(include_str!("../assets/default-config.json")).expect("内置配置必须能解析"); // i18n:allow 内置资源损坏属于编译期错误，测试覆盖
        if platform == crate::caps::Platform::Macos {
            cfg.scopes.retain(|scope| !matches!(scope.id.as_str(), "explorer" | "cmd" | "desktop"));
            cfg.settings.pause_hotkey = "^%#p".into();
            for binding in cfg.scopes.iter_mut().flat_map(|scope| &mut scope.bindings) {
                match binding.name_key.as_deref() {
                    Some("builtin.gesture.topmost" | "builtin.gesture.task_switcher" | "builtin.gesture.brighter" | "builtin.gesture.darker") => binding.disabled = true,
                    Some("builtin.gesture.switch_app") => {
                        binding.name_key = Some("builtin.gesture.mission_control".into());
                        binding.action = Action::Preset { id: "desktop.task_view".into(), params: Default::default() };
                    }
                    Some("builtin.gesture.start") => binding.name_key = Some("builtin.gesture.spotlight".into()),
                    Some("builtin.gesture.task_manager") => binding.execute_on_match = true,
                    _ => {}
                }
            }
        } else {
            cfg.scopes.retain(|scope| !scope.app.as_ref().is_some_and(|app| crate::presets::MAC_DISABLE_SUGGESTIONS.iter().any(|(identity, _, _)| app.exe == *identity)));
        }
        if platform == crate::caps::Platform::Linux {
            // 只留真正能用的：没有实现的动作、普通键组合和贴边手势都不放
            cfg.scopes.retain(|scope| !matches!(scope.id.as_str(), "explorer" | "cmd" | "desktop"));
            cfg.settings.pause_hotkey = "^%#p".into();
            for scope in &mut cfg.scopes {
                scope.bindings.retain(|b| crate::caps::usable_on(b, platform));
                // KWin 脚本无法判断触摸板是否正在拖动，触发角默认停用。
                for b in &mut scope.bindings {
                    if matches!(b.pattern.as_slice(), [Step::Edge { .. }]) {
                        b.disabled = true;
                    }
                }
            }
        }
        // 新用户自带的程序分组：不放手势、沿用通用手势，行为与没有分组时一致（#148）
        cfg.scopes.extend(crate::presets::group_templates_for(platform).iter().map(Scope::from_template));
        cfg.version = cfg.saved_version();
        crate::names::localize_builtin(&mut cfg);
        // 在按平台裁剪分组之后建库，被裁掉的分组不会留下未使用的手势。
        crate::library::adopt_exact(&mut cfg, crate::library::AdoptSource::Global);
        cfg
    }

    /// 写给这台电脑的默认配置：分组只建本机至少装了一个成员的，建议禁用的程序只建装了的，
    /// 免得侧栏里堆着用不到的分组和程序。分组成员保留完整清单：以后装上的同类程序自动归入。
    /// `installed` 判断程序身份（Windows exe 名、Mac bundle id）在本机是否找得到。
    pub fn builtin_installed(installed: impl Fn(&str) -> bool) -> Self {
        let mut cfg = Self::builtin();
        cfg.scopes.retain(|scope| match scope.kind {
            ScopeKind::Group => scope.members.iter().any(|m| installed(&m.exe)),
            ScopeKind::App if scope.disabled => scope.app.as_ref().is_some_and(|app| installed(&app.exe)),
            _ => true,
        });
        cfg
    }

    /// 读取配置文件；文件不存在时返回 `Ok(None)`（首次运行）。
    pub fn load_existing(path: &std::path::Path) -> Result<Option<Self>, String> {
        if !path.exists() {
            return Ok(None);
        }
        Self::load(path).map(Some)
    }

    /// 读取配置；首次运行（文件不存在）写入这台电脑的默认配置（[`Self::builtin_installed`]），设置界面随后读到的也是这一份。
    /// 读取失败直接返回错误；第二项是解析失败或首次写盘失败的原因，调用方须通知用户并暂停设置写盘。
    pub fn load_or_init(path: &std::path::Path, installed: impl Fn(&str) -> bool) -> Result<(Self, Option<String>), String> {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(format!("读取 {} 失败: {error}", path.display())), // i18n:allow 配置损坏时的诊断信息
        };
        if let Some(bytes) = bytes {
            // 已读到的损坏内容留给用户恢复；只在内存回落，由调用方显示诊断。
            let parsed = std::str::from_utf8(&bytes).map_err(|e| e.to_string()).and_then(Self::from_json);
            return match parsed {
                Ok(cfg) => Ok((cfg, None)),
                Err(error) => Ok((Self::builtin(), Some(format!("解析 {} 失败: {error}", path.display())))), // i18n:allow 配置损坏时的诊断信息
            };
        }
        let cfg = Self::builtin_installed(installed);
        let saved = cfg.save_live(path).err();
        Ok((cfg, saved))
    }

    /// 读取配置文件。
    pub fn load(path: &std::path::Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("读取 {} 失败: {e}", path.display()))?; // i18n:allow 配置损坏时的诊断信息（serde 原文混排，不进词条）
        Self::from_json(&text).map_err(|e| format!("解析 {} 失败: {e}", path.display())) // i18n:allow 配置损坏时的诊断信息（serde 原文混排，不进词条）
    }

    /// 原子写入配置文件（先写临时文件再改名，避免引擎热加载读到半截内容）。
    pub fn save(&self, path: &std::path::Path) -> Result<(), String> {
        self.write_atomic(path)
    }

    /// 引擎与设置的当前配置才需要损坏保护和 v1 备份；导出可覆盖普通文件。
    pub fn save_live(&self, path: &std::path::Path) -> Result<(), String> {
        if path.exists() {
            let original = std::fs::read(path).map_err(|e| e.to_string())?;
            let text = std::str::from_utf8(&original).map_err(|e| e.to_string())?;
            Self::from_json(text)?;
            let raw: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
            // 版本升级（1 → 2 预置动作；2 → 3 程序分组；→ 4 侧键长按）前保留原始字节，旧版本仍能用备份
            let old = raw.get("version").and_then(serde_json::Value::as_u64).unwrap_or(1);
            if old < u64::from(self.saved_version()) {
                backup_version(path, &original, old)?;
            }
        }
        self.write_atomic(path)
    }

    fn write_atomic(&self, path: &std::path::Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("创建目录 {} 失败: {e}", dir.display()))?; // i18n:allow 配置损坏时的诊断信息（serde 原文混排，不进词条）
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, self.to_json()).map_err(|e| format!("写入 {} 失败: {e}", tmp.display()))?; // i18n:allow 配置损坏时的诊断信息（serde 原文混排，不进词条）
        std::fs::rename(&tmp, path).map_err(|e| format!("替换 {} 失败: {e}", path.display())) // i18n:allow 配置损坏时的诊断信息（serde 原文混排，不进词条）
    }

    /// 显式恢复：先完整保留坏文件，再写默认值；失败时恢复原文件。
    pub fn recover_defaults(path: &std::path::Path, installed: impl Fn(&str) -> bool, now: std::time::SystemTime) -> Result<Self, String> {
        Self::recover_to(path, Self::builtin_installed(installed), now)
    }

    /// 显式恢复为指定配置：先完整备份坏文件，写入失败时回滚。
    pub fn recover_to(path: &std::path::Path, mut cfg: Self, now: std::time::SystemTime) -> Result<Self, String> {
        if Self::load(path).is_ok() {
            return Err(crate::i18n::t("config.recovery_readable").into());
        }
        cfg.migrate();
        let backup = path.with_file_name(format!("config.broken-{}.json", backup_timestamp(now)?));
        // 独占创建避免同一秒内的第二次恢复覆盖上次保留的原件。
        let reservation = std::fs::OpenOptions::new().write(true).create_new(true).open(&backup).map_err(|e| e.to_string())?;
        drop(reservation);
        if let Err(error) = std::fs::rename(path, &backup) {
            let _ = std::fs::remove_file(&backup);
            return Err(error.to_string());
        }
        if let Err(error) = cfg.write_atomic(path) {
            let _ = std::fs::rename(&backup, path);
            return Err(error);
        }
        Ok(cfg)
    }
}

/// UTC 时间戳，避免依赖平台时区 API。
fn backup_timestamp(now: std::time::SystemTime) -> Result<String, String> {
    let seconds = now.duration_since(std::time::UNIX_EPOCH).map_err(|e| e.to_string())?.as_secs();
    let (year, month, date) = civil_date(i64::try_from(seconds / 86400).map_err(|e| e.to_string())?);
    Ok(format!("{year:04}{month:02}{date:02}-{:02}{:02}{:02}", seconds / 3600 % 24, seconds / 60 % 60, seconds % 60))
}

/// 1970-01-01 起的天数换成年、月、日；公历换算以 400 年为周期。
pub(crate) fn civil_date(days: i64) -> (i64, i64, i64) {
    let days = days + 719468;
    let era = days / 146097;
    let day = days - era * 146097;
    let year_in_era = (day - day / 1460 + day / 36524 - day / 146096) / 365;
    let day_of_year = day - (365 * year_in_era + year_in_era / 4 - year_in_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let date = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = month_index + if month_index < 10 { 3 } else { -9 };
    (year_in_era + era * 400 + i64::from(month <= 2), month, date)
}

impl Serialize for Config {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("Config", 4)?;
        state.serialize_field("version", &self.saved_version())?;
        // 空手势库不写出：未使用手势库的配置与旧版本逐字节一致。
        if self.gestures.is_empty() {
            state.skip_field("gestures")?;
        } else {
            state.serialize_field("gestures", &self.gestures)?;
        }
        state.serialize_field("scopes", &self.scopes)?;
        state.serialize_field("settings", &self.settings)?;
        state.end()
    }
}

/// 使用独占创建，已有备份绝不覆盖；保留原文件的字节（含 BOM 和格式）。
fn backup_version(path: &std::path::Path, original: &[u8], version: u64) -> Result<(), String> {
    use std::io::Write;
    let backup = path.with_file_name(format!("config.v{version}.bak.json"));
    let file = std::fs::OpenOptions::new().write(true).create_new(true).open(&backup);
    let mut file = match file {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && backup.is_file() => return Ok(()),
        Err(e) => return Err(e.to_string()),
    };
    if let Err(e) = file.write_all(original).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = std::fs::remove_file(&backup);
        return Err(e.to_string());
    }
    Ok(())
}

/// 默认配置文件路径：Windows 使用 APPDATA；macOS 使用 Library/Application Support。
/// FNV-1a 64 位：跨版本、跨平台结果固定（标准库的哈希不保证）。
fn fnv1a(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// 便携版标记文件，放在 exe 旁边。
pub const PORTABLE_INI: &str = "mousetroke.ini";
/// 便携版 zip 附带的模板。zip 不直接带 `mousetroke.ini`，解压覆盖升级时就不会冲掉用户改过的 `data=`（#143）。
pub const PORTABLE_INI_SAMPLE: &str = "mousetroke.ini.sample";

/// 便携版的两个目录。`data` 放配置（适合多台电脑同步）；`local` 放本机运行数据
/// （统计、日志、更新状态、设置窗口的 WebView2 缓存），未设置时与配置同目录。
#[derive(Debug, PartialEq)]
struct PortableDirs {
    data: std::path::PathBuf,
    local: Option<std::path::PathBuf>,
}

fn portable_dirs() -> Option<&'static PortableDirs> {
    static DIRS: std::sync::OnceLock<Option<PortableDirs>> = std::sync::OnceLock::new();
    DIRS.get_or_init(|| {
        if !cfg!(windows) {
            return None;
        }
        let exe = std::env::current_exe().ok()?;
        let dir = exe.parent()?;
        let text = portable_ini_text(dir)?;
        parse_portable_ini(&text, dir, |name| std::env::var(name).ok())
    })
    .as_ref()
}

/// 便携版数据目录（仅 Windows）：exe 旁的 `mousetroke.ini` 写有 `edition=portable` 时启用，
/// 默认是 exe 旁的 `data` 文件夹，`data=` 可改为相对 exe 目录或绝对的路径。进程内只读一次。
/// 只有模板、没有 `mousetroke.ini` 时（首次解压），先由模板生成 `mousetroke.ini`。
pub fn portable_data_dir() -> Option<&'static std::path::Path> {
    portable_dirs().map(|d| d.data.as_path())
}

/// 便携版本机运行数据目录：ini 里写了 `local=` 时才有值。
/// 例如 `local=%LOCALAPPDATA%\mousetroke`：exe、ini 与配置放在同步文件夹里，每台电脑的运行数据留在本机。
pub fn portable_local_dir() -> Option<&'static std::path::Path> {
    portable_dirs().and_then(|d| d.local.as_deref())
}

/// 本机运行数据文件的路径：设置了 `local=` 时放在该目录，否则与配置文件同目录（原有行为）。
pub fn local_file(config: &std::path::Path, name: &str) -> std::path::PathBuf {
    match portable_local_dir() {
        Some(dir) => dir.join(name),
        None => config.with_file_name(name),
    }
}

/// 读取 exe 目录下的便携版配置。`mousetroke.ini` 存在就只认它；
/// 否则有模板时复制一份成为 `mousetroke.ini`，目录不可写时直接按模板运行。
fn portable_ini_text(dir: &std::path::Path) -> Option<String> {
    let ini = dir.join(PORTABLE_INI);
    if ini.exists() {
        return decode_ini(&std::fs::read(ini).ok()?);
    }
    let bytes = std::fs::read(dir.join(PORTABLE_INI_SAMPLE)).ok()?;
    // 先写临时文件再改名：中途失败不会留下空的或写了一半的 mousetroke.ini（下次启动会把它当成用户配置）
    let tmp = dir.join(format!("{PORTABLE_INI}.{}.tmp", std::process::id()));
    if std::fs::write(&tmp, &bytes).is_ok() && !ini.exists() {
        let _ = std::fs::rename(&tmp, &ini);
    }
    let _ = std::fs::remove_file(&tmp);
    decode_ini(&bytes)
}

/// UTF-8（可带 BOM）照常解码；否则按系统 ANSI 代码页解码（记事本另存为 ANSI，`data=` 里可能有中文路径）。
/// 两种都解不了时返回 None，不猜测路径。
fn decode_ini(bytes: &[u8]) -> Option<String> {
    match std::str::from_utf8(bytes) {
        Ok(text) => Some(text.to_owned()),
        Err(_) => decode_ansi(bytes),
    }
}

#[cfg(windows)]
fn decode_ansi(bytes: &[u8]) -> Option<String> {
    #[link(name = "kernel32")]
    extern "system" {
        fn MultiByteToWideChar(code_page: u32, flags: u32, src: *const u8, src_len: i32, dst: *mut u16, dst_len: i32) -> i32;
    }
    const CP_ACP: u32 = 0;
    const MB_ERR_INVALID_CHARS: u32 = 8;
    let len = i32::try_from(bytes.len()).ok()?;
    // SAFETY: 输入输出缓冲区长度与传入的长度一致；第一次调用只取所需长度。
    unsafe {
        let n = MultiByteToWideChar(CP_ACP, MB_ERR_INVALID_CHARS, bytes.as_ptr(), len, std::ptr::null_mut(), 0);
        if n <= 0 {
            return None;
        }
        let mut wide = vec![0u16; n as usize];
        let n = MultiByteToWideChar(CP_ACP, MB_ERR_INVALID_CHARS, bytes.as_ptr(), len, wide.as_mut_ptr(), n);
        (n > 0).then(|| String::from_utf16_lossy(&wide[..n as usize]))
    }
}

#[cfg(not(windows))]
fn decode_ansi(_bytes: &[u8]) -> Option<String> {
    None
}

/// 解析便携版标记：忽略节名、注释和未知键；键名不区分大小写，值可加引号。
/// `local=` 可含 `%变量%`（`env` 取值）；有变量取不到时忽略 `local=`，运行数据仍与配置同目录。
fn parse_portable_ini(text: &str, exe_dir: &std::path::Path, env: impl Fn(&str) -> Option<String>) -> Option<PortableDirs> {
    let mut portable = false;
    let mut data = None;
    let mut local = None;
    for line in text.lines() {
        let line = line.trim_start_matches('\u{feff}').trim();
        let Some((key, value)) = line.split_once('=') else { continue };
        if line.starts_with([';', '#', '[']) {
            continue;
        }
        let (key, value) = (key.trim(), value.trim().trim_matches('"').trim());
        if key.eq_ignore_ascii_case("edition") {
            portable = value.eq_ignore_ascii_case("portable");
        } else if key.eq_ignore_ascii_case("data") && !value.is_empty() {
            data = Some(std::path::PathBuf::from(value));
        } else if key.eq_ignore_ascii_case("local") {
            local = expand_env_vars(value, &env).filter(|v| !v.is_empty()).map(std::path::PathBuf::from);
        }
    }
    portable.then(|| PortableDirs {
        data: exe_dir.join(data.unwrap_or_else(|| "data".into())),
        local: local.map(|l| exe_dir.join(l)),
    })
}

/// 展开 `%名称%`；`%%` 为字面 `%`。变量不存在或 `%` 不成对时返回 None，不猜测路径。
fn expand_env_vars(value: &str, env: impl Fn(&str) -> Option<String>) -> Option<String> {
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let end = after.find('%')?;
        match &after[..end] {
            "" => out.push('%'),
            name => out.push_str(&env(name)?),
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Some(out)
}

pub fn default_config_path() -> std::path::PathBuf {
    if let Some(dir) = portable_data_dir() {
        return dir.join("config.json");
    }
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| ".".into());
    #[cfg(target_os = "macos")]
    let base = std::env::var_os("HOME")
        .map(|h| std::path::PathBuf::from(h).join("Library/Application Support"))
        .unwrap_or_else(|| ".".into());
    #[cfg(not(any(windows, target_os = "macos")))]
    let base = std::env::var_os("HOME")
        .map(|h| std::path::PathBuf::from(h).join(".config"))
        .unwrap_or_else(|| ".".into());
    base.join("mousetroke").join("config.json")
}

#[cfg(test)]
mod builtin_tests {
    use super::*;

    #[test]
    fn both_platforms_share_defaults_and_keep_platform_preferences() {
        use crate::caps::Platform;
        use crate::presets::actions::{expand, find, Params};
        for platform in [Platform::Windows, Platform::Macos] {
            let cfg = Config::builtin_for(platform);
            assert_eq!(cfg.version, 3);
            assert_eq!(cfg.scopes.len(), if platform == Platform::Macos { 1 + crate::presets::MAC_DISABLE_SUGGESTIONS.len() } else { 4 } + 4);
            // 新用户自带 4 个分组：不放手势、沿用通用手势；成员按平台
            let groups: Vec<_> = cfg.scopes.iter().filter(|s| s.kind == ScopeKind::Group).collect();
            assert_eq!(groups.iter().map(|g| g.id.as_str()).collect::<Vec<_>>(), ["group-browsers", "group-code", "group-office", "group-chat"]);
            for g in &groups {
                assert!(g.bindings.is_empty() && g.inherit_global && !g.disabled && g.icon.is_some() && !g.members.is_empty());
                assert!(g.members.iter().all(|m| m.exe.to_ascii_lowercase().ends_with(".exe") == (platform == Platform::Windows)));
            }
            assert_eq!(cfg.saved_version(), 3);
            // 只有 Windows 内置桌面作用域，Mac 由用户自己添加；默认沿用通用手势与触发角。
            let desktop = cfg.scopes.iter().find(|s| s.kind == ScopeKind::Special && s.special == Some(SpecialArea::Desktop));
            assert_eq!(desktop.is_some(), platform == Platform::Windows);
            if let Some(desktop) = desktop {
                assert!(desktop.inherit_global && !desktop.disabled);
                assert!(desktop.bindings.iter().all(|b| matches!(&b.action, Action::KeySequence { .. })));
            }
            if platform == Platform::Macos {
                for (identity, _, _) in crate::presets::MAC_DISABLE_SUGGESTIONS {
                    assert!(cfg.scopes.iter().any(|scope| scope.disabled && scope.app.as_ref().is_some_and(|app| app.exe == *identity)));
                }
                assert!(cfg.scopes.iter().all(|scope| !matches!(scope.id.as_str(), "explorer" | "cmd" | "desktop")));
            }
            for binding in cfg.all_bindings() {
                binding.action.visit(&mut |action| {
                    if let Action::Preset { id, params } = action {
                        assert!(find(id).is_some(), "{id}");
                        let expanded = expand(id, platform, params, crate::i18n::Lang::EnUs);
                        if let Ok(Action::KeySequence { keys, .. }) = expanded {
                            let seq = crate::keyseq::parse(&keys, false).unwrap();
                            assert!(crate::caps::keys_supported(&seq, platform));
                        }
                    }
                });
            }
            let close = expand("browser.close_tab", platform, &Params::new(), crate::i18n::Lang::EnUs).unwrap();
            assert!(matches!(close, Action::KeySequence { keys, .. } if keys == if platform == Platform::Macos { "#w" } else { "^w" }));
            let rubbing = cfg.all_bindings().find(|b| b.name_key.as_deref() == Some("builtin.gesture.task_manager")).unwrap();
            assert!(!rubbing.disabled);
            assert_eq!(rubbing.execute_on_match, platform == Platform::Macos);
            assert_eq!(rubbing.pattern, [Step::Edge { edge: crate::edge::RIGHT }, Step::Trace { points: vec![50,50,50,0,50,50,50,0,50,50] }]);
            let corner = |edge| cfg.all_bindings().find(|b| b.pattern == [Step::Edge { edge }]).unwrap();
            assert_eq!(corner(crate::edge::RIGHT_TOP).disabled, platform == Platform::Macos);
            assert_eq!(cfg.settings.pause_hotkey, if platform == Platform::Macos { "^%#p" } else { "#({ESC})" });
            let expected = if platform == Platform::Macos { "desktop.task_view" } else { "desktop.switch_app" };
            assert!(matches!(&corner(crate::edge::LEFT_TOP).action, Action::Preset { id, .. } if id == expected));
        }
    }

    #[cfg(windows)]
    #[test]
    fn portable_ini_selects_the_data_folder() {
        let exe = std::path::Path::new(r"D:\Tools\Mousetroke");
        let parse = |text: &str| parse_portable_ini(text, exe, |_| None).map(|d| d.data);
        assert_eq!(parse("[mousetroke]\nedition=portable\n"), Some(exe.join("data")));
        assert_eq!(parse("\u{feff}[mousetroke]\r\nEdition = Portable\r\n; data=ignored\r\n"), Some(exe.join("data")));
        assert_eq!(parse("edition=portable\ndata=\"..\\shared\""), Some(exe.join(r"..\shared")));
        assert_eq!(parse("edition=portable\ndata=E:\\Sync\\mousetroke"), Some(std::path::PathBuf::from(r"E:\Sync\mousetroke")));
        assert_eq!(parse("edition=portable\ndata="), Some(exe.join("data")));
        assert_eq!(parse("edition=standard\ndata=x"), None);
        assert_eq!(parse("; edition=portable"), None);
        assert_eq!(parse(""), None);
    }

    #[cfg(windows)]
    #[test]
    fn portable_ini_selects_a_local_runtime_folder() {
        use std::path::PathBuf;
        let exe = std::path::Path::new(r"D:\Sync\Mousetroke");
        let env = |name: &str| (name == "LOCALAPPDATA").then(|| r"C:\Users\me\AppData\Local".to_owned());
        let local = |text: &str| parse_portable_ini(text, exe, env).and_then(|d| d.local);
        // 不写 local=：运行数据跟随配置（原有行为）
        assert_eq!(local("edition=portable\ndata=data"), None);
        assert_eq!(local("edition=portable\nlocal="), None);
        // 变量展开、绝对路径、相对 exe 目录
        assert_eq!(local("edition=portable\nlocal=%LOCALAPPDATA%\\mousetroke"), Some(PathBuf::from(r"C:\Users\me\AppData\Local\mousetroke")));
        assert_eq!(local("edition=portable\nLOCAL = \"%LOCALAPPDATA%\\mousetroke\""), Some(PathBuf::from(r"C:\Users\me\AppData\Local\mousetroke")));
        assert_eq!(local("edition=portable\nlocal=E:\\Mousetroke"), Some(PathBuf::from(r"E:\Mousetroke")));
        assert_eq!(local("edition=portable\nlocal=runtime"), Some(exe.join("runtime")));
        // 取不到的变量、不成对的 % → 忽略 local=，不会在 exe 旁建出名为 %X% 的文件夹
        assert_eq!(local("edition=portable\nlocal=%NOPE%\\mousetroke"), None);
        assert_eq!(local("edition=portable\nlocal=%LOCALAPPDATA\\mousetroke"), None);
        // 不是便携版时 local= 无效
        assert_eq!(parse_portable_ini("edition=standard\nlocal=E:\\x", exe, env), None);
        // data= 与 local= 互不影响
        let dirs = parse_portable_ini("edition=portable\ndata=data\nlocal=%LOCALAPPDATA%\\mt", exe, env).unwrap();
        assert_eq!(dirs, PortableDirs { data: exe.join("data"), local: Some(PathBuf::from(r"C:\Users\me\AppData\Local\mt")) });
    }

    #[test]
    fn env_vars_expand_strictly() {
        let env = |name: &str| match name { "A" => Some("x".to_owned()), "EMPTY" => Some(String::new()), _ => None };
        assert_eq!(expand_env_vars("plain", env).as_deref(), Some("plain"));
        assert_eq!(expand_env_vars("%A%\\%A%", env).as_deref(), Some("x\\x"));
        assert_eq!(expand_env_vars("100%%", env).as_deref(), Some("100%"));
        assert_eq!(expand_env_vars("%EMPTY%", env).as_deref(), Some(""));
        assert_eq!(expand_env_vars("%B%", env), None);
        assert_eq!(expand_env_vars("50%", env), None);
    }

    #[cfg(windows)]
    #[test]
    fn portable_sample_becomes_the_ini_once() {
        let dir = std::env::temp_dir().join(format!("mousetroke-portable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(portable_ini_text(&dir), None);
        // 首次解压：只有模板 → 生成 mousetroke.ini
        std::fs::write(dir.join(PORTABLE_INI_SAMPLE), "edition=portable\ndata=data\n").unwrap();
        assert_eq!(portable_ini_text(&dir).as_deref(), Some("edition=portable\ndata=data\n"));
        assert_eq!(std::fs::read_to_string(dir.join(PORTABLE_INI)).unwrap(), "edition=portable\ndata=data\n");
        // 用户改了 data=，再解压覆盖模板：仍按用户的 mousetroke.ini
        std::fs::write(dir.join(PORTABLE_INI), "edition=portable\ndata=E:\\Sync\n").unwrap();
        std::fs::write(dir.join(PORTABLE_INI_SAMPLE), "edition=portable\ndata=data\n").unwrap();
        assert_eq!(portable_ini_text(&dir).as_deref(), Some("edition=portable\ndata=E:\\Sync\n"));
        // 另存为 ANSI：非 ASCII 的 data= 路径按系统代码页还原（é 在 1252 与 936 里都有）
        std::fs::write(dir.join(PORTABLE_INI), ansi("edition=portable\r\ndata=D:\\Café\\同步\r\n").unwrap_or_else(|| ansi("edition=portable\r\ndata=D:\\Café\r\n").unwrap())).unwrap();
        let path = parse_portable_ini(&portable_ini_text(&dir).unwrap(), &dir, |_| None).unwrap().data;
        assert!(path.starts_with(r"D:\Café"), "{path:?}");
        assert!(!dir.read_dir().unwrap().any(|e| e.unwrap().file_name().to_string_lossy().ends_with(".tmp")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// 按系统 ANSI 代码页编码（模拟记事本另存为 ANSI）；有字符编码不了时返回 None。
    #[cfg(windows)]
    fn ansi(text: &str) -> Option<Vec<u8>> {
        #[link(name = "kernel32")]
        extern "system" {
            fn WideCharToMultiByte(cp: u32, flags: u32, src: *const u16, src_len: i32, dst: *mut u8, dst_len: i32, default: *const u8, used_default: *mut i32) -> i32;
        }
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut used = 0;
        unsafe {
            let n = WideCharToMultiByte(0, 0, wide.as_ptr(), wide.len() as i32, std::ptr::null_mut(), 0, std::ptr::null(), &mut used);
            let mut out = vec![0u8; n as usize];
            WideCharToMultiByte(0, 0, wide.as_ptr(), wide.len() as i32, out.as_mut_ptr(), n, std::ptr::null(), &mut used);
            (used == 0).then_some(out)
        }
    }

    #[test]
    fn config_path_uses_the_platform_directory() {
        use std::path::PathBuf;
        #[cfg(windows)]
        let base = std::env::var_os("APPDATA").map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| ".".into());
        #[cfg(target_os = "macos")]
        let base = std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
            .unwrap_or_else(|| ".".into());
        #[cfg(not(any(windows, target_os = "macos")))]
        let base = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config"))
            .unwrap_or_else(|| ".".into());
        assert_eq!(default_config_path(), base.join("mousetroke/config.json"));
    }

    #[test]
    fn binding_added_at_round_trips_and_stays_optional() {
        let mut cfg = Config::builtin();
        assert!(cfg.all_bindings().all(|b| b.added_at.is_none()), "内置手势没有添加时间");
        assert!(!cfg.to_json().contains("added_at"), "没有时间时不写这个字段");
        cfg.scopes[0].bindings[0].added_at = Some(1_765_500_000);
        let back = Config::from_json(&cfg.to_json()).unwrap();
        assert_eq!(back.scopes[0].bindings[0].added_at, Some(1_765_500_000));
    }

    #[test]
    fn sidebar_order_round_trips_and_stays_optional() {
        // 侧栏手动排序的序号（#193）：只给界面用，没排过时不写
        let mut cfg = Config::builtin();
        assert!(!cfg.to_json().contains("\"order\""), "没排过时不写这个字段");
        let g = cfg.scopes.iter().position(|s| s.kind == ScopeKind::Group && !s.members.is_empty()).unwrap();
        cfg.scopes[g].order = Some(2);
        cfg.scopes[g].members[0].order = Some(5);
        let back = Config::from_json(&cfg.to_json()).unwrap();
        assert_eq!(back.scopes[g].order, Some(2));
        assert_eq!(back.scopes[g].members[0].order, Some(5));
    }

    #[test]
    fn binding_ids_are_stable_unique_and_kept() {
        let text = include_str!("../assets/default-config.json");
        let a = Config::from_json(text).unwrap();
        let b = Config::from_json(text).unwrap();
        let ids: Vec<_> = a.all_bindings().map(|x| x.id.clone()).collect();
        assert!(ids.iter().all(|id| !id.is_empty()));
        assert_eq!(ids, b.all_bindings().map(|x| x.id.clone()).collect::<Vec<_>>(), "同一内容每次得到同一 id");
        assert_eq!(ids.iter().collect::<std::collections::HashSet<_>>().len(), ids.len());
        // 已有 id 保留；重复的第二个换新
        let mut c = a.clone();
        c.scopes[0].bindings[0].id = "keep".into();
        c.scopes[0].bindings[1].id = "keep".into();
        let c = Config::from_json(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(c.scopes[0].bindings[0].id, "keep");
        assert_ne!(c.scopes[0].bindings[1].id, "keep");
        // 没有 id 的排在前面，也不会抢走后面已存的 id（哪怕生成结果恰好相同）
        let mut d = a.clone();
        let derived = d.scopes[0].bindings[0].id.clone();
        d.scopes[0].bindings[0].id.clear();
        d.scopes[0].bindings[1].id = derived.clone();
        let d = Config::from_json(&serde_json::to_string(&d).unwrap()).unwrap();
        assert_eq!(d.scopes[0].bindings[1].id, derived);
        assert_ne!(d.scopes[0].bindings[0].id, derived);
    }

    #[test]
    fn builtin_config_is_complete_and_valid() {
        let cfg = Config::builtin();
        let bindings: Vec<&Binding> = cfg.all_bindings().collect();
        // Linux 只放已实现的动作，没有贴边手势和普通键组合
        assert!(bindings.len() >= if cfg!(target_os = "linux") { 30 } else { 40 }, "内置手势太少：{}", bindings.len());
        for b in &bindings {
            let key = b.name_key.as_deref().unwrap_or_else(|| panic!("{} 缺少 name_key", b.name));
            assert!(crate::i18n::try_t(key).is_some(), "缺少词条 {key}");
            assert!(!b.pattern.is_empty(), "{} 没有手势", b.name);
            b.action.visit(&mut |a| {
                if let Action::KeySequence { keys, .. } = a {
                    crate::keyseq::parse(keys, false).unwrap_or_else(|e| panic!("{} 的按键序列 {keys:?} 无效：{e:?}", b.name));
                }
            });
        }
        // 同一作用域里不能有两条一模一样的手势（后一条永远不会触发）
        for scope in &cfg.scopes {
            for (i, a) in scope.bindings.iter().enumerate() {
                for b in &scope.bindings[i + 1..] {
                    assert!(a.pattern != b.pattern, "{} 与 {} 手势重复", a.name, b.name);
                }
            }
        }
    }

    #[test]
    fn elevated_launch_cannot_activate_by_identity() {
        let mut action: Action = serde_json::from_str(r#"{"type":"launch_app","exe":"editor.exe","activate_by_identity":true,"elevate":false}"#).unwrap();
        assert!(action.activates_app_identity());
        if let Action::LaunchApp { elevate, .. } = &mut action { *elevate = true; }
        assert!(!action.activates_app_identity());
        if let Action::LaunchApp { elevate, .. } = &mut action { *elevate = false; }
        assert!(action.activates_app_identity());
    }

    #[test]
    fn missing_file_is_first_run() {
        let p = std::env::temp_dir().join("mousetroke-no-such-config.json");
        assert_eq!(Config::load_existing(&p), Ok(None));
    }
}

#[cfg(test)]
mod update_schema_tests {
    use super::*;
    #[test]
    fn ui_theme_defaults_to_system_and_nondefault_round_trips() {
        let mut cfg: Config = serde_json::from_str(r#"{"settings":{}}"#).unwrap();
        assert_eq!(cfg.settings.theme, UiTheme::System);
        assert!(!serde_json::to_string(&cfg).unwrap().contains("\"theme\""));
        cfg.settings.theme = UiTheme::Dark;
        let copy: Config = serde_json::from_str(&serde_json::to_string(&cfg).unwrap()).unwrap();
        assert_eq!(copy.settings.theme, UiTheme::Dark);
    }

    #[test]
    fn menu_style_defaults_and_keeps_unknown_ids() {
        let mut cfg = Config::from_json(r#"{"version":1,"scopes":[],"settings":{}}"#).unwrap();
        assert!(cfg.settings.menu_style == "system" && !cfg.to_json().contains("menu_"));
        cfg.settings.menu_style = "from_the_future".into();
        cfg.settings.menu_size = MenuSize::Large;
        assert_eq!(Config::from_json(&cfg.to_json()).unwrap().settings, cfg.settings);
    }

    #[test]
    fn label_font_size_defaults_for_existing_configs_and_round_trips() {
        let old: Config = serde_json::from_str(r#"{"settings":{"label":{"show":false}}}"#).unwrap();
        assert_eq!(old.settings.label.font_size, 24);
        assert!(!old.settings.label.show);
        assert!(old.settings.label.arrows, "旧配置没有箭头开关时按默认显示（#152）");

        let mut changed = old;
        changed.settings.label.font_size = 96;
        let copy: Config = serde_json::from_str(&serde_json::to_string(&changed).unwrap()).unwrap();
        assert_eq!(copy.settings.label.font_size, 96);
    }

    #[test]
    fn trail_glow_defaults_on_unwritten_and_round_trips() {
        let mut cfg = Config::default();
        assert!(cfg.settings.trail.glow);
        let json = cfg.to_json();
        assert!(!json.contains("glow"), "默认开启时不写出");
        let old = Config::from_json(r#"{"settings":{"trail":{"width":4}}}"#).unwrap();
        assert!(old.settings.trail.glow, "旧配置没有这一项时为开启");
        assert_eq!(old.settings.trail.width, 4.0);
        cfg.settings.trail.glow = false;
        assert!(!Config::from_json(&cfg.to_json()).unwrap().settings.trail.glow);
    }

    #[test]
    fn trail_gray_unmatched_defaults_off_unwritten_and_round_trips() {
        let mut cfg = Config::default();
        assert!(!cfg.settings.trail.gray_unmatched);
        assert!(!cfg.to_json().contains("gray_unmatched"), "默认关闭时不写出");
        let old = Config::from_json(r#"{"settings":{"trail":{"width":4}}}"#).unwrap();
        assert!(!old.settings.trail.gray_unmatched, "旧配置没有这一项时为关闭");
        cfg.settings.trail.gray_unmatched = true;
        assert!(Config::from_json(&cfg.to_json()).unwrap().settings.trail.gray_unmatched);
    }

    #[test]
    fn trail_gradient_defaults_solid_unwritten_and_round_trips() {
        let mut cfg = Config::default();
        assert!(!cfg.to_json().contains("gradient") && !cfg.to_json().contains("color_end"), "默认纯色时不写出");
        // 以后版本的新样式不能让整份配置打不开
        for value in [r#""plasma""#, r#"{"colors":[]}"#] {
            let newer = Config::from_json(&format!(r#"{{"settings":{{"trail":{{"width":4,"gradient":{value}}}}}}}"#)).unwrap();
            assert_eq!((newer.settings.trail.gradient, newer.settings.trail.width), (Gradient::Solid, 4.0));
        }
        cfg.settings.trail.gradient = Gradient::Duo;
        cfg.settings.trail.color_end = "#112233".into();
        assert_eq!(Config::from_json(&cfg.to_json()).unwrap().settings.trail, cfg.settings.trail);
    }

    #[test]
    fn label_background_defaults_unwritten_and_round_trips() {
        let mut cfg = Config::default();
        assert!(!cfg.to_json().contains("\"background\"") && !cfg.to_json().contains("\"outline\""), "没改过时不写出");
        let old = Config::from_json(r#"{"settings":{"label":{"font_size":32}}}"#).unwrap();
        assert_eq!((old.settings.label.background.as_str(), old.settings.label.outline), ("#14181CC8", true), "旧配置没有这两项时为原来的深灰底、开启描边");
        cfg.settings.label.background = "#14181C00".into();
        cfg.settings.label.outline = false;
        assert_eq!(Config::from_json(&cfg.to_json()).unwrap().settings.label, cfg.settings.label);
    }

    #[test]
    fn mac_reverse_wheel_defaults_off_unwritten_and_round_trips() {
        let mut cfg = Config::default();
        assert!(!cfg.settings.mac_reverse_wheel);
        let json = cfg.to_json();
        assert!(!json.contains("mac_reverse_wheel"), "默认关闭时不写出");
        assert!(!Config::from_json(&json).unwrap().settings.mac_reverse_wheel, "旧配置没有这一项时为关闭");
        cfg.settings.mac_reverse_wheel = true;
        assert!(Config::from_json(&cfg.to_json()).unwrap().settings.mac_reverse_wheel);
    }

    #[test]
    fn stall_cancel_default_is_unwritten_and_other_values_round_trip() {
        let mut cfg = Config::default();
        let json = cfg.to_json();
        assert!(!json.contains("stall_cancel_ms"), "默认值不写出");
        assert_eq!(Config::from_json(&json).unwrap().settings.stall_cancel_ms, 10_000, "旧配置没有这一项时为 10 秒");
        for ms in [0, 2000] {
            cfg.settings.stall_cancel_ms = ms;
            assert_eq!(Config::from_json(&cfg.to_json()).unwrap().settings.stall_cancel_ms, ms);
        }
    }

    #[test]
    fn update_check_defaults_on_and_explicit_false_round_trips() {
        let mut cfg: Config = serde_json::from_str("{}").unwrap();
        assert!(cfg.settings.update_check);
        assert!(Config::builtin().settings.update_check);
        assert!(serde_json::from_str::<Config>(r#"{"settings":{}}"#).unwrap().settings.update_check);
        cfg.settings.update_check = false;
        let copy: Config = serde_json::from_str(&serde_json::to_string(&cfg).unwrap()).unwrap();
        assert!(!copy.settings.update_check);
        assert!(!serde_json::from_str::<Config>(r#"{"settings":{"update_check":false}}"#).unwrap().settings.update_check);
        assert!(serde_json::from_str::<Config>(r#"{"settings":{}}"#).unwrap().settings.update_notify, "旧配置默认开启通知");
        assert!(!serde_json::from_str::<Config>(r#"{"settings":{"update_notify":false}}"#).unwrap().settings.update_notify);
    }
}

#[cfg(test)]
mod long_press_tests {
    use super::*;

    #[test]
    fn long_press_round_trips_and_bumps_the_saved_version() {
        let mut cfg = Config::builtin();
        assert!(!cfg.to_json().contains("long_press_ms"), "默认长按时长不写出");
        let global = cfg.scopes.iter_mut().find(|s| s.kind == ScopeKind::Global).unwrap();
        let mut b = global.bindings[0].clone();
        b.id = "x1-long".into();
        b.gesture = None;
        b.pattern = vec![Step::Press { key: PatternKey::Mouse(MouseButton::X1) }, Step::LongPress];
        global.bindings.push(b);
        cfg.settings.long_press_ms = 800;
        let json = cfg.to_json();
        assert!(json.contains(r#""type": "long_press""#), "{json}");
        let back = Config::from_json(&json).unwrap();
        assert_eq!(back.settings.long_press_ms, 800);
        assert_eq!(back.saved_version(), 4, "旧版本不认识长按，写 4");
        assert!(back.all_bindings().any(|b| b.pattern.last() == Some(&Step::LongPress)));
    }
}
