//! 手势引擎状态机：输入事件 → 捕获会话 → 模式构建 → 匹配 → 执行。
//!
//! 支持两类触发源：
//! - **按键触发**：按住鼠标键（右/中/X1/X2）划线，释放时匹配
//! - **边缘触发**：鼠标撞向屏幕边/角（触发角/摩擦边）。纯边角绑定到达即执行；
//!   否则进入边缘捕获，等待后续按键/滚轮/沿边摩擦，离开边缘即取消
//!
//! 交互原则：
//! - 不属于任何手势前缀的输入一律放行（例如在屏幕上沿点浏览器标签页不会被吞）
//! - 滚轮步骤可连续触发（按住右键连续滚动切标签、上边缘连续滚动调音量）
//! - 执行过动作的捕获结束时不补发点击（不会弹出多余的右键菜单）
//! - 边角触发一次后需离开边缘才会再次触发（不会停在角落反复弹开始菜单）
//! - 按住触发键超时未移动 → 补发按下并放行，保留原生拖拽（一旦开始移动就不再超时）
//! - 没形成笔画（不足最小识别距离）都算点击，照常补发；不足最小识别距离一半的手滑不画轨迹。
//!   画出了笔画但没识别 → 不补发（不会弹出意料之外的右键菜单），屏幕提示「未识别」
//! - 在屏幕边缘附近按下触发键，既可匹配边缘组合手势，也可回落为普通按键手势
//! - 任务栏/托盘/系统菜单上不做手势
//! - 捕获中按 Esc 取消手势
//! - 「显示手势列表」面板不抢焦点：悬停、点击、滚轮和按键都由钩子转到这里处理，
//!   面板上的点击被吞下，面板外的点击关闭面板并照常交给程序；面板打开时打字喂给搜索框，
//!   前台程序收不到这些键（Ctrl/Alt/Cmd 组合键照常放行）
//!
//! 匹配逻辑本身在 [`mousetroke_core::matcher`]（纯逻辑、可测）。

use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use mousetroke_core::edge::{self, ScreenRect};
use mousetroke_core::gradient;
use mousetroke_core::matcher::{self, Trigger};
use mousetroke_core::panel::{Panel, Row};
use mousetroke_core::presets::native::FunEffect;
use mousetroke_core::recognizer::{self, PathTracker, Segment};
use mousetroke_core::schema::{Action, Binding, Config, MouseButton, PatternKey, Scope, Step};
use mousetroke_core::shape;
use mousetroke_core::vars::Vars;

use crate::{Canvas, Host, Target};

/// 暂停状态的全局镜像（Lua 等跨线程读取）。
pub static PAUSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Toast 队列（Lua show_toast → 引擎线程显示）。
static TOASTS: std::sync::Mutex<VecDeque<(String, Duration)>> = std::sync::Mutex::new(VecDeque::new());

/// 投递一条屏幕提示（任意线程）。
pub fn push_toast(msg: String, duration_ms: u64) {
    if let Ok(mut q) = TOASTS.lock() {
        q.push_back((msg, Duration::from_millis(duration_ms)));
    }
}

/// 由引擎自己处理、不交给平台执行的动作：「显示手势列表」「在当前程序中禁用手势」。
/// 嵌在菜单里的由平台选中后交回 [`Engine::run_engine_action`]。
pub fn is_engine_action(action: &Action) -> bool {
    mousetroke_core::cheatsheet::is_cheatsheet(action) || matches!(action, Action::Preset { id, .. } if id == "mousetroke.disable_here")
}

/// 动作是否就是按音量加 / 减键（不含静音）：预设、系统功能键，或只有音量键的按键序列（如 `{VOLUME_UP 2}`）。
/// 提示要不要带音量、执行时要不要读音量都看这里（#315）。
pub fn adjusts_volume(action: &Action) -> bool {
    volume_delta(action).is_some()
}

/// Windows 音量键每下 2%：幅度折算成按几下，至少一下。
pub fn volume_presses(step: Option<u32>) -> u32 {
    step.map_or(1, |s| s.min(50).div_ceil(2)).max(1)
}

/// [`adjusts_volume`] 的动作一共调多少（%，负数为减），按每个音量键 2% 算；别的动作为 None。
fn volume_delta(action: &Action) -> Option<i32> {
    use mousetroke_core::keyseq::{parse, Action as KeyAction, Key};
    let presses = |up: bool, n: u32| n.min(100) as i32 * if up { 2 } else { -2 };
    match action {
        Action::Preset { id, params } => {
            let up = match id.as_str() {
                "media.volume_up" => true,
                "media.volume_down" => false,
                _ => return None,
            };
            Some(presses(up, volume_presses(params.get("step").and_then(|v| v.as_str()?.trim().parse().ok()))))
        }
        Action::SystemKey { key, step } => {
            let is = |names: [&str; 2]| names.iter().any(|k| key.eq_ignore_ascii_case(k));
            let up = is(["VOLUME_UP", "SOUND_UP"]);
            (up || is(["VOLUME_DOWN", "SOUND_DOWN"])).then(|| presses(up, volume_presses(*step)))
        }
        Action::KeySequence { keys, .. } => {
            let seq = parse(keys, false).ok().filter(|seq| !seq.actions.is_empty())?;
            seq.actions.iter().map(|a| match a {
                KeyAction::Key { key: Key::Vk(vk @ (0xAE | 0xAF)), mods, repeat } if mods.is_empty() => Some(presses(*vk == 0xAF, *repeat)),
                _ => None,
            }).sum()
        }
        _ => None,
    }
}

/// 副屏的音量提示（#315）。带一个彩蛋：已经到 100 还继续加，数字接着往 200 走；到 0 还继续减，往 -100 走；
/// 走满时提示烧成灰或冻住摔碎，手势随之结束。只是显示，不影响真实音量。提示消失时整个清掉。
#[derive(Clone, Copy, Default)]
struct VolumeHint {
    /// 真实音量；还没读到时为 None。
    level: Option<u8>,
    /// `level` 是最近一次调整之后读到的。音量是异步读的，没读到新的之前不知道是否真的到头。
    settled: bool,
    /// 到头后又多调了多少（-100..=100）。
    extra: i32,
}

/// 彩蛋动画的时长（见 `mousetroke-fx` 的 `volume`）；贴边滚触发的，这段时间里滚轮不起作用。
const VOLUME_EGG_TIME: Duration = Duration::from_millis(2500);

impl VolumeHint {
    /// 又调了 `delta`；返回彩蛋是否刚好走满。
    fn press(&mut self, delta: i32) -> bool {
        if !self.settled || !matches!((self.level, delta), (Some(100), 1..) | (Some(0), ..=-1)) {
            (self.settled, self.extra) = (false, 0);
            return false;
        }
        self.extra = (self.extra + delta).clamp(-100, 100);
        self.extra.abs() == 100
    }

    /// 读到了真实音量。
    fn read(&mut self, level: u8) {
        if self.level != Some(level) {
            self.extra = 0;
        }
        (self.level, self.settled) = (Some(level), true);
    }

    /// 要显示的数字。
    fn shown(&self) -> Option<i32> {
        self.level.map(|l| i32::from(l) + self.extra)
    }
}

/// 边缘驻留时间：进入热区停留这么久才触发（防甩过角落误触）。
pub const EDGE_DWELL: Duration = Duration::from_millis(30);
/// 边缘手势的第一步是按键/滚轮时，光标须贴在边上（px）。往边上一推光标就停在第 0 行；
/// 不贴边的点击照常交给程序——最大化窗口的标题栏、浏览器标签栏都紧挨着屏幕上沿，
/// 宽松判定会让右键标签误触「上边+右键」、中键关标签误触「上边+中键」。
const EDGE_PRESS_PX: i32 = 1;
/// 边缘捕获中、尚无附加按键时，离开边缘超过此距离(px) → 取消。
const EDGE_LEAVE_PX: i32 = 32;
/// 手势结束后空闲多久归还工作集。
const TRIM_AFTER: Duration = Duration::from_secs(3);
/// 补发点击的回声窗口：其他鼠标工具（uTools 长按右键等）会截下我们补发的点击再重发，
/// 重发后我们的标记丢失、只剩系统的"注入"标志。窗口内匹配的注入事件视为回声，直接放行。
const ECHO_WINDOW: Duration = Duration::from_millis(500);
/// 超长取消提示停留时间，松键不打断。
const TOO_LONG_LABEL: Duration = Duration::from_millis(1500);
/// 点击容差下限(px)：位移不超过 max(此值, 最小识别距离/3) 不算开始移动（仍可回落为原生拖拽）；
/// 轨迹要到最小识别距离的一半才开始画，点击时手滑不会闪出一小段线。
const CLICK_SLOP_MIN: i32 = 6;
/// 原始路径复用固定容量；满时原地隔点抽稀，钩子内不扩容。
const SHAPE_PATH_CAP: usize = 2048;
/// 分段没变时，光标每移动这么多像素刷新一次实时名称（拐点分段依赖原始轨迹）。
const LIVE_REFRESH_PX: i32 = 10;
/// 内置手势最长仅 4 段；放宽到 50 段容纳复杂笔画，超过就当作乱画截断（并可能触发涂鸦彩蛋）。
const MAX_STROKE_SEGMENTS: usize = 50;
/// 涂鸦彩蛋的冷却时间。
const SCRIBBLE_BOMB_COOLDOWN: Duration = Duration::from_secs(30);

/// 还没对上手势时的轨迹颜色（#274）；不透明度沿用用户设的。
const UNMATCHED_RGB: &str = "#8C8C8C";

/// 钩子回调送入的输入事件（坐标为屏幕坐标）。
#[derive(Debug, Clone, Copy)]
pub enum InputEvent {
    MouseDown { btn: MouseButton, x: i32, y: i32 },
    MouseUp { btn: MouseButton, x: i32, y: i32 },
    MouseMove { x: i32, y: i32 },
    /// 滚轮（旧格式约定：正=向下，单位格）。
    Wheel(i32),
    KeyDown(u16),
    KeyUp(u16),
}

/// 事件处理裁决：吞下或放行。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Swallow,
    Pass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CaptureState {
    /// 正在识别。
    Active,
    /// 拖拽超时，down 已补发，之后的事件全部放行。
    Passthrough,
    /// 已执行（识别即执行）或已取消（Esc），等待按键释放，释放被吞且不补发。
    Done,
    /// 笔画过长，或音量彩蛋已走满：等待按键释放；停止追踪与绘制，释放被吞且不补发。
    Cancelled,
}

struct Capture {
    trigger: Trigger,
    /// 边缘捕获所在的屏幕；离边与贴边判断都用它。
    edge_screen: Option<ScreenRect>,
    /// 触发之外的附加按键（按时间序）。
    presses: Vec<PatternKey>,
    /// 轨迹开始时已有的附加键数（轨迹在步骤序列中的位置）。
    trace_at: Option<usize>,
    /// 捕获中被吞下、尚未释放的附加鼠标键（其抬起也要吞；捕获前按下的键则放行）。
    held: Vec<MouseButton>,
    /// 触发键按下时刻（拖拽超时从这里算）。
    started: Instant,
    /// 触发键按下位置（点击容差从这里算）。
    origin: (i32, i32),
    /// 已移动超过点击容差。
    moved: bool,
    /// 已移动到足以显示轨迹（最小识别距离的一半）。
    show_trail: bool,
    /// 停住不动从何时、何处算起（停顿取消用，#246）：离开该处超过点击容差，或有按键、滚轮时重新计时。
    still: (Instant, (i32, i32)),
    state: CaptureState,
    /// 捕获期间执行过动作（连续滚轮等）→ 结束时不补发点击。
    consumed: bool,
    /// 边缘捕获中第一个附加键是触发键 → 也可回落为该键的普通手势。
    as_button: Option<MouseButton>,
    /// 按下触发键时已按住的修饰键（Ctrl/Shift/Alt，不分左右）：优先匹配“触发键 + 修饰键”开头的手势，
    /// 没有这样的手势时照旧按不带修饰键匹配（#72）。
    mods: Vec<PatternKey>,
    /// 从悬浮按钮起笔（#215）：作用在前台程序；没画出手势时不补发点击，按住不动也不交还原生拖拽。
    floater: bool,
    /// 贴着边滚出了音量彩蛋：到这时为止，贴边的滚轮只吞掉、不执行。
    wheel_off_until: Option<Instant>,
}

type Steps = Vec<mousetroke_core::schema::Step>;

/// 打开着的「显示手势列表」面板（#210）。
struct PanelSession {
    view: Panel,
    /// 打开列表的手势锁定的目标与变量：选中的手势作用在它上面，不管光标此刻在哪个窗口上。
    target: Option<Target>,
    vars: Vars,
    pos: (i32, i32),
    /// 面板上按下、尚未抬起的鼠标键和按下时所在的行；抬起时还在同一行才算点击。
    pressed: Option<(MouseButton, Option<Row>)>,
    /// 最近的光标位置（滚轮事件不带坐标）。
    cursor: (i32, i32),
    /// 打开时已被吞下、还按着的键（如打开列表的手势里的键）：其自动重复不当输入，抬起后才算新的按键。
    held_before: Vec<u16>,
}

/// 按住左键超过这么久还没按下第一个匹配的键，本次按住不再拦截任何键（#163）。
const LEFT_KEYS_TIMEOUT: Duration = Duration::from_secs(3);

/// “按住左键 + 键盘键”的跟踪状态（#163）。左键本身从不拦截。
struct LeftHold {
    target: Target,
    pos: (i32, i32),
    started: Instant,
    /// 已拦下、构成某个左键手势前缀的键。
    presses: Vec<PatternKey>,
    /// 超时未按键：本次按住不再拦截。
    expired: bool,
    /// 离开按下点超过点击容差：在拖选或拖动，滚轮交给程序（#217）。
    moved: bool,
    /// 这次按住已有滚轮交给了程序：之后的滚轮也交给程序，不一半翻页一半执行。
    wheel_passed: bool,
    /// 这次按住执行过“左键 + 滚轮”：之后按的键交给程序，松开时结束显示。
    wheel_ran: bool,
    /// 这次按住滚出了音量彩蛋：松开之前的滚轮只吞掉、不执行。
    wheel_off: bool,
}

impl Capture {
    /// 当前输入可构成的候选步骤序列（优先级从高到低）：
    /// 边缘捕获在 [`Self::as_button`] 存在时，额外给出"去掉边缘、以该键触发"的序列。
    fn candidates(&self, extra: Option<PatternKey>, with_trace_now: bool) -> Vec<Steps> {
        let mut presses = self.presses.clone();
        presses.extend(extra);
        let trace_at = self.trace_at.or(with_trace_now.then_some(self.presses.len()));
        let mut out = Vec::with_capacity(2);
        if !self.mods.is_empty() {
            let with_mods: Vec<_> = self.mods.iter().chain(&presses).copied().collect();
            out.push(matcher::build_steps(self.trigger, &with_mods, trace_at.map(|t| t + self.mods.len())));
        }
        out.push(matcher::build_steps(self.trigger, &presses, trace_at));
        if let (Trigger::Edge(_), Some(b)) = (self.trigger, self.as_button) {
            if trace_at.is_none_or(|t| t >= 1) {
                out.push(matcher::build_steps(Trigger::Button(b), &presses[1..], trace_at.map(|t| t - 1)));
            }
        }
        out
    }

    /// 作为普通按键手势时的触发键。
    fn button(&self) -> Option<MouseButton> {
        match self.trigger {
            Trigger::Button(b) => Some(b),
            Trigger::Edge(_) => self.as_button,
        }
    }

    /// 只是按了一下触发键：没形成笔画、没附加步骤。
    /// 不要求完全没移动——边移动边点、手一滑都很常见，点击不能因此丢掉。
    fn is_plain_click(&self) -> bool {
        self.trace_at.is_none()
            && match self.trigger {
                Trigger::Button(_) => self.presses.is_empty(),
                Trigger::Edge(_) => self.as_button.is_some() && self.presses.len() == 1,
            }
    }
}

/// 热加载结果（托盘据此提示/重注册热键）。
pub enum Reload {
    /// `quiet`：引擎自己写的改动（如“在当前程序中禁用手势”），已有专门提示，不再提示“配置已更新”。
    Applied { scopes: usize, bindings: usize, hotkey_changed: Option<String>, quiet: bool },
    Failed(String),
}

/// 配置文件监视：mtime + 长度作为指纹。
struct ConfigWatch {
    path: PathBuf,
    stamp: Option<(SystemTime, u64)>,
    /// 捕获进行中读到的新配置，等手势结束再换；bool = 引擎自己写的。
    pending: Option<(Config, bool)>,
    /// 引擎自己写盘后的指纹。
    own: std::cell::Cell<Option<(SystemTime, u64)>>,
}

impl ConfigWatch {
    fn new(path: PathBuf) -> Self {
        let stamp = Self::stamp_of(&path);
        Self { path, stamp, pending: None, own: Default::default() }
    }

    fn stamp_of(path: &std::path::Path) -> Option<(SystemTime, u64)> {
        let m = std::fs::metadata(path).ok()?;
        Some((m.modified().ok()?, m.len()))
    }
}

/// 手势引擎。仅在引擎线程（安装钩子的线程）上使用。
pub struct Engine {
    cfg: Config,
    overlay: Box<dyn Canvas>,
    host: Box<dyn Host>,
    tracker: PathTracker,
    path: Vec<(f64, f64)>,
    /// 启动时读取一次；测试直接注入，不修改进程环境。
    shape_samples: bool,
    capture: Option<Capture>,
    target: Option<Target>,
    trigger_buttons: Vec<MouseButton>,
    /// 绑了长按的侧键（#209）。
    /// 配置中有启用的“左键 + 键”手势；false 时完全不跟踪左键。
    left_keys: bool,
    /// 生效中的忽略键（#249）；与手势冲突的已去掉。
    ignore_keys: Vec<u16>,
    left_hold: Option<LeftHold>,
    /// 被吞下按下、尚未抬起的键（抬起也要吞；按着不放的自动重复也吞）。
    swallowed_keys: Vec<u16>,
    /// 按住左键时被吞下按下、尚未抬起的鼠标键（#190）：左键先松开，它的抬起也要吞，免得弹出右键菜单。
    swallowed_buttons: Vec<MouseButton>,
    /// 配置中出现的边缘/角落值。
    edge_triggers: Vec<u8>,
    paused: bool,
    live_label: Option<String>,
    /// 当前提示显示音量而不是手势名（#315）。
    volume: Option<VolumeHint>,
    /// 本次轨迹当前显示为灰色（#274）。
    trail_gray: bool,
    /// 上次刷新实时名称时的光标位置。
    live_checked_at: (i32, i32),
    /// 当前/最近一次手势的变量上下文。
    vars: Vars,
    last_pos: (i32, i32),
    label_deadline: Option<Instant>,
    /// 本次手势的标签位置（手势开始时按所在显示器确定；显示音量时改按调音量时所在的显示器）。
    label_at: (i32, i32),
    /// 最近一次手势开始的时刻；None = 已归还工作集。
    active_at: Option<Instant>,
    /// 等待回来的补发事件：(键, 是否按下, 截止时刻)。
    echoes: Vec<(MouseButton, bool, Instant)>,
    /// 最近几次补发单击的时刻（回声识别失效时的熔断）。
    recent_replays: VecDeque<Instant>,
    /// 上次涂鸦彩蛋扔炸弹的时刻（冷却用）。
    last_scribble_bomb: Option<Instant>,
    /// 驻留中的边角：(边角, 开始时刻, 所在屏幕)。
    edge_pending: Option<(u8, Instant, ScreenRect)>,
    /// 显示器矩形缓存（启动与布局变化时刷新）。
    screens: Vec<ScreenRect>,
    /// 边角触发/取消后需先离开所有边缘才重新武装。
    edge_disarmed: bool,
    /// 边缘按键手势刚结束：指针还贴着这条边时，再按键或滚轮可直接接着触发（#253）。
    edge_resume: Option<(u8, ScreenRect)>,
    /// 设置窗口里录制画布的屏幕矩形（左、上、右、下）；按键在其中按下时放行，供画布自己画轨迹。
    settings_canvas: Option<(i32, i32, i32, i32)>,
    watch: Option<ConfigWatch>,
    /// 使用统计（有配置文件时才记）。
    stats: Option<crate::stats::Recorder>,
    panel: Option<PanelSession>,
}

/// 日志用：带格数的箭头，如 `←6 ↙2 →9`。
fn described(segs: &[Segment]) -> String {
    segs.iter().map(|s| format!("{}{}", recognizer::arrows(&[*s]), s.x.abs().max(s.y.abs()))).collect::<Vec<_>>().join(" ")
}

/// 诊断开关：`MOUSETROKE_TRACE_LOG=1` 时把每次手势的原始轨迹坐标写进日志。
fn trace_log() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("MOUSETROKE_TRACE_LOG").as_deref() == Some(std::ffi::OsStr::new("1")))
}

impl Engine {
    /// 在引擎线程初始化；创建绘制面与固定路径缓冲后才能接收输入。
    pub fn new(cfg: Config, cfg_path: Option<PathBuf>, host: Box<dyn Host>) -> Option<Self> {
        let overlay = host.new_canvas(&cfg.settings.trail.color_normal, cfg.settings.trail.width)?;
        let shape_samples = std::env::var_os("MOUSETROKE_SHAPE_SAMPLES").as_deref() == Some(std::ffi::OsStr::new("1"));
        let stats = cfg_path.as_deref().and_then(|p| crate::stats::Recorder::spawn(mousetroke_core::stats::path_for(p)));
        let mut engine = Self::with_parts(cfg, cfg_path, overlay, host, shape_samples);
        engine.stats = stats;
        Some(engine)
    }

    fn with_parts(cfg: Config, cfg_path: Option<PathBuf>, overlay: Box<dyn Canvas>, host: Box<dyn Host>, shape_samples: bool) -> Self {
        let mut engine = Self {
            host,
            tracker: PathTracker::new(cfg.settings.min_stroke_px as f64),
            path: Vec::with_capacity(SHAPE_PATH_CAP),
            shape_samples,
            overlay,
            cfg: Config::default(),
            capture: None,
            target: None,
            trigger_buttons: Vec::new(),
            left_keys: false,
            ignore_keys: Vec::new(),
            left_hold: None,
            swallowed_keys: Vec::new(),
            swallowed_buttons: Vec::new(),
            edge_triggers: Vec::new(),
            paused: false,
            live_label: None,
            volume: None,
            trail_gray: false,
            live_checked_at: (0, 0),
            vars: Vars::new(),
            last_pos: (0, 0),
            label_deadline: None,
            label_at: (0, 0),
            active_at: None,
            echoes: Vec::new(),
            recent_replays: VecDeque::new(),
            last_scribble_bomb: None,
            edge_pending: None,
            screens: Vec::new(),
            edge_disarmed: false,
            edge_resume: None,
            settings_canvas: None,
            watch: cfg_path.map(ConfigWatch::new),
            stats: None,
            panel: None,
        };
        engine.refresh_screens();
        engine.apply_config(cfg);
        engine
    }

    /// 替换配置并重算派生状态。须在无捕获时调用。
    fn apply_config(&mut self, cfg: Config) {
        self.close_panel();
        // 语言设置也随配置走：启动与热加载都在这里切换（托盘/屏幕提示 ≤1s 跟着换）
        let lang = mousetroke_core::i18n::resolve(&cfg.settings.language, &self.host.system_langs());
        let lang_changed = lang != mousetroke_core::i18n::lang();
        mousetroke_core::i18n::set_lang(lang);
        if lang_changed {
            self.host.refresh_texts();
        }
        self.trigger_buttons = matcher::trigger_buttons(&cfg);
        self.left_keys = matcher::left_key_bindings(&cfg);
        self.ignore_keys = matcher::active_ignore_keys(&cfg);
        if !self.left_keys {
            self.left_hold = None;
        }
        if !self.host.external_corners() { self.edge_triggers = matcher::edge_triggers(&cfg); }
        self.tracker = PathTracker::new(cfg.settings.min_stroke_px as f64);
        self.overlay.set_color(&cfg.settings.trail.color_normal);
        self.overlay.set_width(cfg.settings.trail.width);
        self.overlay.set_glow(cfg.settings.trail.glow);
        self.overlay.set_gradient(gradient::palette(&cfg.settings.trail), cfg.settings.trail.gray_unmatched);
        self.overlay.set_label_font_size(cfg.settings.label.font_size);
        self.overlay.set_label_background(&cfg.settings.label.background, cfg.settings.label.outline);
        self.cfg = cfg;
    }

    /// 配置热加载轮询（托盘 WM_TIMER 驱动，约每秒一次）。只在文件变化时读盘。
    pub fn poll_config(&mut self) -> Option<Reload> {
        let watch = self.watch.as_mut()?;
        let stamp = ConfigWatch::stamp_of(&watch.path);
        if stamp.is_some() && stamp != watch.stamp {
            watch.stamp = stamp;
            let own = watch.own.take() == stamp;
            match Config::load(&watch.path) {
                Ok(cfg) => watch.pending = Some((cfg, own)),
                Err(e) => return Some(Reload::Failed(e)),
            }
        }
        if self.capture.is_some() {
            return None; // 捕获中不换配置
        }
        let (cfg, quiet) = self.watch.as_mut()?.pending.take()?;
        let hotkey_changed =
            (cfg.settings.pause_hotkey != self.cfg.settings.pause_hotkey).then(|| cfg.settings.pause_hotkey.clone());
        let (scopes, bindings) = (cfg.scopes.len(), cfg.all_bindings().count());
        self.apply_config(cfg);
        Some(Reload::Applied { scopes, bindings, hotkey_changed, quiet })
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// 桌面已确认驻留，只执行单独的角落动作，不进入后续组合。
    pub fn settled_corner(&mut self, x: i32, y: i32) {
        if self.paused || self.capture.is_some() || self.fullscreen_paused() { return; }
        if let Some((e, screen)) = edge::edge_at_screens(x, y, &self.screens) {
            if edge::is_corner(e) {
                self.start_edge_capture(e, screen, x, y);
            }
        }
    }

    /// 平台在光标停稳后补一次驻留/摩擦识别；不追加轨迹点，不影响按键捕获。
    pub fn settle_edges(&mut self, x: i32, y: i32) {
        if self.paused || self.last_pos != (x, y) { return; }
        match &self.capture {
            None => self.detect_edge(x, y),
            Some(cap) if cap.state == CaptureState::Active && matches!(cap.trigger, Trigger::Edge(_))
                && cap.held.is_empty() && cap.presses.is_empty() && cap.trace_at.is_some() => {
                // 分段数未变时末段仍可能从去噪短钩长成有效笔画；停稳后重新识别完整摩擦。
                self.after_input();
            }
            _ => {}
        }
    }

    /// 淡出动画一帧（overlay 窗口 WM_TIMER 驱动）。
    pub fn overlay_tick(&mut self) {
        self.overlay.tick_fade();
    }

    /// 设置进程上报录制画布的位置；None 表示没有画布。
    pub fn set_settings_canvas(&mut self, rect: Option<(i32, i32, i32, i32)>) {
        self.settings_canvas = rect.filter(|&(l, t, r, b)| r > l && b > t);
    }

    pub fn set_paused(&mut self, on: bool) {
        if on != self.paused {
            self.paused = on;
            PAUSED.store(on, std::sync::atomic::Ordering::Relaxed);
        }
        if self.paused {
            self.abort_capture();
            self.close_panel();
        }
    }

    pub fn toggle_paused(&mut self) {
        self.set_paused(!self.paused);
    }

    /// 当前生效的配置；平台在启动与热加载成功后据此同步自身设置（菜单、热键、自动更新等）。
    pub fn config(&self) -> &Config {
        &self.cfg
    }

    /// 取消进行中的捕获（例如权限被撤销），不改变暂停状态。
    pub fn cancel_capture(&mut self) {
        self.abort_capture();
        // “按住左键 + 键”也作废：已吞下的键抬起照样吞
        self.left_hold = None;
    }

    /// 覆盖层当前覆盖的虚拟屏 (x, y, w, h)。
    pub fn virtual_rect(&self) -> (i32, i32, i32, i32) {
        self.overlay.virtual_rect()
    }

    /// 显示器布局变化（WM_DISPLAYCHANGE）：重建覆盖层以匹配新的虚拟屏。
    pub fn on_display_change(&mut self) {
        self.abort_capture();
        self.close_panel();
        let s = &self.cfg.settings.trail;
        crate::log!("显示器布局变化，重建覆盖层");
        if let Some(mut o) = self.host.new_canvas(&s.color_normal, s.width) {
            o.set_glow(s.glow);
            o.set_gradient(gradient::palette(s), s.gray_unmatched);
            o.set_label_font_size(self.cfg.settings.label.font_size);
            o.set_label_background(&self.cfg.settings.label.background, self.cfg.settings.label.outline);
            self.overlay = o;
        }
        self.refresh_screens();
        self.edge_pending = None;
        self.edge_disarmed = false;
        self.edge_resume = None;
    }

    /// 重新读取显示器布局；取不到时退回覆盖层的虚拟屏整体。
    fn refresh_screens(&mut self) {
        self.screens = self.host.screens();
        if self.screens.is_empty() {
            self.screens.push(self.overlay.virtual_rect());
        }
    }

    /// 边缘捕获的参照屏幕。
    fn edge_screen(&self) -> ScreenRect {
        self.capture.as_ref().and_then(|c| c.edge_screen).unwrap_or_else(|| self.overlay.virtual_rect())
    }

    /// Toast/标签到期轮询（托盘 WM_TIMER 驱动，250ms）。
    pub fn toast_tick(&mut self) {
        self.cancel_if_stalled();
        let now = Instant::now();
        if self.capture.is_some() {
            self.active_at = Some(now);
        } else if self.active_at.is_some_and(|t| now.duration_since(t) > TRIM_AFTER) && self.label_deadline.is_none() {
            self.active_at = None;
            crate::log!("空闲，归还工作集");
            self.host.trim_memory();
        }
        // 只显示最新的一条：连续滚轮调亮度时每格一条，逐条排队会越积越久、跟不上（#166）
        let next = TOASTS.lock().ok().and_then(|mut q| q.drain(..).next_back());
        if let Some((msg, dur)) = next {
            self.label_deadline = Some(now + dur);
            self.volume = None; // 晚到的音量不能盖掉这条提示
            let (x, y) = self.host.cursor_pos();
            let (lx, ly) = self.host.label_anchor(x, y);
            self.overlay.draw_label(&msg, lx, ly, &self.cfg.settings.label.color_normal);
        } else if self.label_deadline.is_some_and(|d| now >= d) {
            self.label_deadline = None;
            // 边缘捕获执行后还留着，好接着滚动；提示照样到时间就清掉
            let ended = self.capture.as_ref().is_none_or(|c| c.state == CaptureState::Cancelled || matches!(c.trigger, Trigger::Edge(_)));
            if ended || self.live_label.is_none() {
                self.overlay.clear_label();
                self.live_label = None;
                self.volume = None;
            }
        }
    }

    /// 钩子回调入口。返回 [`Verdict::Swallow`] 表示拦截该事件。
    pub fn handle(&mut self, ev: InputEvent) -> Verdict {
        self.handle_input(ev, false)
    }

    /// 同 [`Self::handle`]，`injected` = 系统标记的注入事件（非本程序标记的那种）。
    pub fn handle_input(&mut self, ev: InputEvent, injected: bool) -> Verdict {
        if injected {
            let (btn, down) = match ev {
                InputEvent::MouseDown { btn, .. } => (Some(btn), true),
                InputEvent::MouseUp { btn, .. } => (Some(btn), false),
                _ => (None, false),
            };
            if let Some(btn) = btn {
                let now = Instant::now();
                self.echoes.retain(|e| e.2 > now);
                if let Some(i) = self.echoes.iter().position(|e| e.0 == btn && e.1 == down) {
                    self.echoes.remove(i);
                    return Verdict::Pass; // 我们补发的点击被别的工具重发回来
                }
            }
        }
        if let Some(verdict) = self.panel_input(ev) {
            return verdict;
        }
        if self.paused {
            return Verdict::Pass;
        }
        if matches!(ev, InputEvent::MouseDown { .. } | InputEvent::Wheel(_) | InputEvent::KeyDown(_)) {
            if let Some(cap) = &mut self.capture {
                cap.still.0 = Instant::now();
            }
            self.resume_edge();
        }
        match ev {
            InputEvent::MouseDown { btn, x, y } => self.on_mouse_down(btn, x, y),
            InputEvent::MouseUp { btn, .. } => self.on_mouse_up(btn),
            InputEvent::MouseMove { x, y } => self.on_mouse_move(x, y),
            InputEvent::Wheel(delta) => self.on_wheel(delta),
            InputEvent::KeyDown(vk) => self.on_key_down(vk),
            InputEvent::KeyUp(vk) => self.on_key_up(vk),
        }
    }

    // ------------------------------------------------------------ 输入事件

    fn fullscreen_paused(&self) -> bool {
        self.host.fullscreen_target().is_some_and(|target| matcher::pause_in_fullscreen(&self.cfg, target.exe.as_deref()))
    }

    /// 无捕获时按下鼠标键：是触发键就开始按键手势。
    fn try_start_button(&mut self, btn: MouseButton, x: i32, y: i32) -> Verdict {
        if btn == MouseButton::Left && self.left_keys {
            self.begin_left_hold(x, y);
            return Verdict::Pass;
        }
        if !self.trigger_buttons.contains(&btn) || self.fullscreen_paused() {
            return Verdict::Pass;
        }
        let target = self.host.target_at(x, y);
        // 设置程序的录制画布要用右键画手势；任务栏/托盘的右键菜单交给系统
        if self.host.ignore_target(&target) {
            return Verdict::Pass;
        }
        // 设置窗口的录制画布要用触发键画手势：只放行画布区域，设置窗口其余位置照常识别
        if self.settings_canvas.is_some_and(|(l, t, r, b)| (l..r).contains(&x) && (t..b).contains(&y)) && self.host.is_settings_target(&target) {
            return Verdict::Pass;
        }
        // 这个程序里没有这个键的手势（含用户禁用了手势或这个键）：完全不拦截，也不画轨迹（#283）
        if !matcher::has_button_gesture(&self.cfg, target.is_desktop, target.exe.as_deref(), btn) {
            return Verdict::Pass;
        }
        crate::log!("{btn:?} 按下 ({x},{y})，开始捕获：{}", target.exe.as_deref().map(matcher::file_name).unwrap_or(&target.class));
        self.start_capture_at(Trigger::Button(btn), x, y, target);
        Verdict::Swallow
    }

    fn on_mouse_down(&mut self, btn: MouseButton, x: i32, y: i32) -> Verdict {
        // 按住忽略键：不开始手势（含贴着边缘按下），交给系统和其他软件；已开始的捕获不取消
        let edge_idle = self.capture.as_ref().is_some_and(|c| matches!(c.trigger, Trigger::Edge(_)) && c.held.is_empty());
        if (self.capture.is_none() || edge_idle) && self.ignore_keys.iter().any(|k| self.host.modifier_down(*k)) {
            if edge_idle {
                self.end_edge_capture();
            }
            return Verdict::Pass;
        }
        let Some(cap) = &mut self.capture else {
            if btn != MouseButton::Left && self.left_hold_button(btn) {
                return Verdict::Swallow;
            }
            return self.try_start_button(btn, x, y);
        };
        if cap.trigger == Trigger::Button(btn) {
            // 触发键还没抬起就又按下 → 上次的抬起丢了（安全桌面、其他钩子吞掉等）。
            // 丢弃卡住的会话重新开始，而不是把它当成附加键让手势一直失灵
            crate::log!("{btn:?} 未抬起又按下（上次抬起丢失），重置捕获");
            self.abort_capture();
            return self.try_start_button(btn, x, y);
        }
        match (cap.state, cap.trigger) {
            (CaptureState::Passthrough, _) => Verdict::Pass,
            (CaptureState::Done | CaptureState::Cancelled, Trigger::Button(_)) => {
                cap.held.push(btn);
                Verdict::Swallow
            }
            (CaptureState::Done | CaptureState::Cancelled, Trigger::Edge(_)) => {
                if cap.held.is_empty() {
                    self.end_edge_capture();
                    self.try_start_button(btn, x, y)
                } else {
                    cap.held.push(btn);
                    Verdict::Swallow
                }
            }
            (CaptureState::Active, Trigger::Button(_)) => {
                cap.presses.push(PatternKey::Mouse(btn));
                cap.held.push(btn);
                self.after_input();
                Verdict::Swallow
            }
            (CaptureState::Active, Trigger::Edge(_)) => {
                // 边缘捕获只吞"能延续某个边缘手势"的按键；否则结束边缘捕获，
                // 按普通方式处理这次按下（贴着屏幕上沿右键划线照样是普通手势）
                let first = cap.presses.is_empty() && cap.trace_at.is_none();
                let idle = cap.held.is_empty();
                let steps = cap.candidates(Some(PatternKey::Mouse(btn)), false);
                // 鼠标下的程序禁用了的键贴着边按下也交给它（#290）；沿边可能已移到别的窗口，按此刻的窗口算
                let blocked = idle && {
                    let t = self.host.target_at(x, y);
                    // 桌面手势在起笔处生效（Mac）：停住后又沿边移开的，目标和起笔点以按下时为准；
                    // 按下处是认不清的桌面或系统外壳时同样放行，不能因为先贴着边就当成手势
                    let retarget = self.host.retarget_desktop_on_edge_press()
                        && (t.is_desktop || self.target.as_ref().is_some_and(|dwelt| dwelt.is_desktop));
                    let blocked = (retarget && self.host.ignore_target(&t))
                        || matcher::button_disabled(&matcher::resolve_scopes(&self.cfg, t.is_desktop, t.exe.as_deref()), btn);
                    if first && retarget && !blocked {
                        self.target = Some(t);
                        self.vars = self.build_vars(x, y);
                    }
                    blocked
                };
                if blocked || (first && !self.pressed_at_edge(x, y)) || !self.feasible(&steps[..1]) {
                    self.end_edge_capture();
                    return self.try_start_button(btn, x, y);
                }
                let as_button = (first && self.trigger_buttons.contains(&btn)).then_some(btn);
                let cap = self.capture.as_mut().unwrap();
                if first {
                    // 从这次按下起算轨迹、点击容差和拖拽超时
                    cap.origin = (x, y);
                    cap.moved = false;
                    cap.show_trail = false;
                    cap.started = Instant::now();
                    cap.as_button = as_button;
                    cap.consumed = false; // 之前滚轮执行过的不算在这次按键里（#253）
                    self.start_path(x, y);
                    self.overlay.start_session(x, y);
                }
                let cap = self.capture.as_mut().unwrap();
                cap.presses.push(PatternKey::Mouse(btn));
                cap.held.push(btn);
                self.after_input();
                Verdict::Swallow
            }
        }
    }

    fn on_mouse_up(&mut self, btn: MouseButton) -> Verdict {
        self.cancel_if_stalled(); // 轮询有间隔：到时后、轮询前就松开的也算取消
        if let Some(i) = self.swallowed_buttons.iter().position(|b| *b == btn) {
            self.swallowed_buttons.remove(i);
            return Verdict::Swallow;
        }
        if btn == MouseButton::Left {
            if let Some(hold) = self.left_hold.take() {
                return self.finish_left_hold(hold);
            }
        }
        let Some(cap) = &mut self.capture else {
            return Verdict::Pass;
        };
        if cap.state == CaptureState::Passthrough {
            if cap.button() == Some(btn) {
                self.capture = None;
                self.overlay.finish();
            }
            return Verdict::Pass;
        }
        match cap.trigger {
            Trigger::Button(b) => {
                if b != btn {
                    // 附加键释放：按下时已记录；捕获前就按着的键照常放行
                    return match cap.held.iter().position(|h| *h == btn) {
                        Some(i) => {
                            cap.held.remove(i);
                            Verdict::Swallow
                        }
                        None => Verdict::Pass,
                    };
                }
                let cap = self.capture.take().unwrap();
                if cap.state == CaptureState::Active {
                    self.finish_gesture(cap);
                } else if cap.state == CaptureState::Done {
                    self.log_shape_sample(&cap);
                    self.end_visuals(true);
                }
                Verdict::Swallow
            }
            Trigger::Edge(e) => {
                let Some(i) = cap.held.iter().position(|h| *h == btn) else {
                    return Verdict::Pass; // 不是我们吞下的键
                };
                cap.held.remove(i);
                if cap.held.is_empty() {
                    let cap = self.capture.take().unwrap();
                    self.edge_resume = cap.edge_screen.map(|screen| (e, screen));
                    if cap.state == CaptureState::Active {
                        self.finish_gesture(cap);
                    } else if cap.state == CaptureState::Done {
                        self.log_shape_sample(&cap);
                        self.end_visuals(true);
                    }
                    self.edge_disarmed = true;
                }
                Verdict::Swallow
            }
        }
    }

    fn on_mouse_move(&mut self, x: i32, y: i32) -> Verdict {
        self.last_pos = (x, y);
        if self.capture.as_ref().is_some_and(|c| c.state == CaptureState::Cancelled) {
            return Verdict::Pass;
        }
        let slop = self.click_slop();
        let trail_slop = (self.cfg.settings.min_stroke_px as i32 / 2).max(slop);
        let drag_timeout = Duration::from_millis(self.cfg.settings.drag_timeout_ms as u64);
        // 按下前就按住了修饰键、且有带这些修饰键的手势：在等后续的滚轮或按键（伸手去拨滚轮常超过超时），
        // 不按“按住不动”交还原生拖拽（#72）
        let awaiting_mods = self.capture.as_ref().is_some_and(|c| {
            c.state == CaptureState::Active && !c.mods.is_empty() && !c.moved && c.is_plain_click() && c.started.elapsed() > drag_timeout
                && self.feasible(&c.candidates(None, false)[..1])
        });
        let awaiting_long = self.capture.as_ref().is_some_and(|c| {
            c.state == CaptureState::Active && !c.moved && c.is_plain_click() && c.started.elapsed() > drag_timeout && self.awaiting_long_press(c)
        });
        let Some(cap) = &mut self.capture else {
            if let Some(hold) = &mut self.left_hold {
                hold.moved |= (x - hold.pos.0).abs().max((y - hold.pos.1).abs()) > slop;
            }
            self.detect_edge(x, y);
            return Verdict::Pass;
        };
        match cap.state {
            CaptureState::Passthrough | CaptureState::Cancelled => return Verdict::Pass,
            CaptureState::Done => {
                // 已执行：轨迹继续画（视觉连贯），不再识别
                if self.cfg.settings.trail.show && cap.trace_at.is_some() {
                    self.overlay.line_to(x, y);
                }
                return Verdict::Pass;
            }
            CaptureState::Active => {}
        }

        // 按住触发键不动超时 → 补发按下，此后放行（保留原生拖拽）。已开始移动则不再超时；
        // 这次按住已执行过滚轮等手势也不再超时：按住右键来回滚动调缩放时手一抖就失效（#199）
        // 当前程序有接得上的侧键长按也不交还：按住等长按时手一抖，长按就没了（#209）
        if !cap.floater && !cap.moved && !cap.consumed && cap.is_plain_click() && cap.started.elapsed() > drag_timeout && !awaiting_mods && !awaiting_long {
            let b = cap.button().unwrap();
            crate::log!("{b:?} 按住不动超过 {}ms，交还原生拖拽", drag_timeout.as_millis());
            cap.state = CaptureState::Passthrough;
            if let Trigger::Edge(_) = cap.trigger {
                cap.held.clear();
                self.edge_disarmed = true;
            }
            self.overlay.finish();
            self.target = None;
            self.replay(b, false);
            return Verdict::Pass;
        }
        let (dx, dy) = ((x - cap.origin.0).abs(), (y - cap.origin.1).abs());
        cap.moved |= dx > slop || dy > slop;
        cap.show_trail |= dx.max(dy) > trail_slop;
        let (_, at) = cap.still;
        if (x - at.0).abs().max((y - at.1).abs()) > slop {
            cap.still = (Instant::now(), (x, y));
        }

        match cap.trigger {
            Trigger::Button(_) => self.track(x, y, true),
            Trigger::Edge(e) => {
                let screen = cap.edge_screen.unwrap_or_else(|| self.overlay.virtual_rect());
                // 移到另一块屏幕也算离开：起始屏幕的距离在那里没有意义
                let away = edge::distance_from(e, x, y, screen) > EDGE_LEAVE_PX
                    || edge::screen_at(x, y, &self.screens).is_some_and(|s| s != screen);
                if cap.held.is_empty() && cap.presses.is_empty() && away {
                    self.end_edge_capture();
                    return Verdict::Pass;
                }
                // 只有存在"边缘 + 轨迹"类绑定时才记录轨迹（沿边摩擦等）
                let (draw, tracing, cands) = (!cap.presses.is_empty(), cap.trace_at.is_some(), cap.candidates(None, true));
                if tracing || self.feasible(&cands) {
                    self.track(x, y, draw);
                }
            }
        }
        Verdict::Pass
    }

    fn on_wheel(&mut self, delta: i32) -> Verdict {
        let Some(cap) = &self.capture else {
            return self.left_hold_wheel(delta);
        };
        match cap.state {
            CaptureState::Passthrough => return Verdict::Pass,
            CaptureState::Done | CaptureState::Cancelled => return Verdict::Swallow,
            CaptureState::Active => {}
        }
        // 边缘手势的第一步是滚轮：须贴边（离开一点就是普通滚动）
        if matches!(cap.trigger, Trigger::Edge(_)) && cap.presses.is_empty() && cap.trace_at.is_none() {
            let (x, y) = self.last_pos;
            if !self.pressed_at_edge(x, y) {
                self.end_edge_capture();
                return Verdict::Pass;
            }
            if cap.wheel_off_until.is_some_and(|t| Instant::now() < t) {
                return Verdict::Swallow;
            }
        }
        let Some(cap) = &self.capture else { return Verdict::Pass };
        let key = PatternKey::Wheel(delta.signum());
        // 滚轮完成某个手势 → 立即执行且不记入序列，可连续滚动反复触发
        let steps = cap.candidates(Some(key), false);
        let path = cap.trace_at.is_some().then_some(self.path.as_slice());
        // 含 Shape 的滚轮组合也必须等释放，避免绕过 after_input 的提前执行保护。
        if let Some(b) = self.match_steps(&steps, &self.tracker.strokes(), path)
            .filter(|b| !b.pattern.iter().any(|s| matches!(s, Step::Shape { .. }))) {
            if let Some(cap) = &mut self.capture {
                cap.consumed = true;
            }
            self.set_trail_gray(false);
            self.show_label(&b, true);
            self.run_binding(&b);
            return Verdict::Swallow;
        }
        if self.feasible(&steps) {
            self.capture.as_mut().unwrap().presses.push(key);
            self.after_input();
            return Verdict::Swallow;
        }
        match cap.trigger {
            Trigger::Button(_) => Verdict::Swallow,
            Trigger::Edge(_) => {
                self.end_edge_capture();
                Verdict::Pass
            }
        }
    }

    fn on_key_down(&mut self, vk: u16) -> Verdict {
        // 按着不放的自动重复：首次按下已被吞，重复也吞
        if self.swallowed_keys.contains(&vk) {
            return Verdict::Swallow;
        }
        let Some(cap) = &mut self.capture else {
            return self.left_hold_key(vk);
        };
        if cap.state != CaptureState::Active || vk >= 0xFF {
            return Verdict::Pass;
        }
        // 捕获中按 Esc：取消手势（不执行、不补发）
        if vk == 0x1B {
            if matches!(cap.trigger, Trigger::Edge(_)) && cap.held.is_empty() {
                self.end_edge_capture();
                return Verdict::Pass;
            }
            self.discard_stroke();
            return Verdict::Swallow;
        }
        // 按下触发键前就按住的修饰键：按着不放的自动重复不算新的附加键
        if matcher::modifier_class(vk).is_some_and(|c| cap.mods.contains(&PatternKey::Keyboard(c))) {
            return Verdict::Pass;
        }
        let key = PatternKey::Keyboard(vk);
        let (is_edge, steps) = (matches!(cap.trigger, Trigger::Edge(_)), cap.candidates(Some(key), false));
        let feasible = self.feasible(&steps);
        if is_edge && !feasible {
            return Verdict::Pass;
        }
        self.capture.as_mut().unwrap().presses.push(key);
        self.after_input();
        // 接得上某个手势的键不交给程序：否则在编辑器里会输入进去、替换选中的文字。修饰键照常放行
        if feasible && !matcher::is_modifier_vk(vk) {
            self.swallowed_keys.push(vk);
            return Verdict::Swallow;
        }
        Verdict::Pass
    }

    fn on_key_up(&mut self, vk: u16) -> Verdict {
        match self.swallowed_keys.iter().position(|k| *k == vk) {
            Some(i) => {
                self.swallowed_keys.remove(i);
                Verdict::Swallow
            }
            None => Verdict::Pass,
        }
    }

    // ------------------------------------------------------------ 按住左键 + 键（#163）

    /// 左键按下（无捕获）：与按键手势同样的排除条件，通过才开始跟踪。左键本身一律放行。
    fn begin_left_hold(&mut self, x: i32, y: i32) {
        self.left_hold = None;
        if self.fullscreen_paused() {
            return;
        }
        let target = self.host.target_at(x, y);
        // 设置窗口里也不拦：避免配置这些键时被自己拦下
        if self.host.ignore_target(&target) || self.host.is_settings_target(&target) || matcher::gestures_off(&self.cfg, target.is_desktop, target.exe.as_deref()) {
            return;
        }
        self.left_hold = Some(LeftHold { target, pos: (x, y), started: Instant::now(), presses: Vec::new(), expired: false, moved: false, wheel_passed: false, wheel_ran: false, wheel_off: false });
    }

    /// 按住左键时按下一个键：能接上某个左键手势才吞下，否则放行。
    fn left_hold_key(&mut self, vk: u16) -> Verdict {
        let Some(hold) = &mut self.left_hold else {
            return Verdict::Pass;
        };
        if hold.expired || hold.wheel_ran || matcher::is_modifier_vk(vk) || vk >= 0xFF {
            return Verdict::Pass;
        }
        if hold.presses.is_empty() && hold.started.elapsed() > LEFT_KEYS_TIMEOUT {
            crate::log!("按住左键超过 {}s 未按键，本次不再拦截", LEFT_KEYS_TIMEOUT.as_secs());
            hold.expired = true;
            return Verdict::Pass;
        }
        let mut presses = hold.presses.clone();
        presses.push(PatternKey::Keyboard(vk));
        if !self.left_hold_feasible(&presses) {
            if presses.len() > 1 {
                // 已按了键又按到接不上的键：这次作废，松开左键不执行已按的前缀（#204）
                crate::log!("左键 + 键：按到接不上的键，本次作废");
                if let Some(hold) = &mut self.left_hold {
                    hold.presses.clear();
                    hold.expired = true;
                }
                self.overlay.clear_label();
                self.live_label = None;
            }
            return Verdict::Pass;
        }
        let Some(hold) = &mut self.left_hold else {
            return Verdict::Pass;
        };
        hold.presses = presses;
        self.swallowed_keys.push(vk);
        self.show_left_hold_live();
        Verdict::Swallow
    }

    /// 按住左键时按下别的鼠标键（#190，如“选中文字时点右键复制”）：能接上某个左键手势才吞下按下和抬起。
    /// 不受 [`LEFT_KEYS_TIMEOUT`] 限制：拖选长文字常超过 3 秒，而超时只为不误拦打字。
    fn left_hold_button(&mut self, btn: MouseButton) -> bool {
        let Some(hold) = self.left_hold.as_mut().filter(|h| !h.wheel_ran) else {
            return false;
        };
        let mut presses = hold.presses.clone();
        presses.push(PatternKey::Mouse(btn));
        if !self.left_hold_feasible(&presses) {
            if presses.len() > 1 {
                // 已按了键又点了接不上的鼠标键：这次作废，松开左键不执行已按的前缀（#204）
                self.left_hold = None;
                self.overlay.clear_label();
                self.live_label = None;
            }
            return false;
        }
        let Some(hold) = &mut self.left_hold else {
            return false;
        };
        hold.presses = presses;
        self.swallowed_buttons.push(btn);
        self.show_left_hold_live();
        true
    }

    /// 按住左键滚滚轮（#217）：按下后没移动、还没按别的键时，命中“左键 + 滚轮”就立即执行，每格一次。
    /// 左键的按下和松开照常交给程序；没命中的滚轮交给程序，这次按住之后的滚轮也不再拦。
    fn left_hold_wheel(&mut self, delta: i32) -> Verdict {
        let Some(hold) = &mut self.left_hold else {
            return Verdict::Pass;
        };
        if hold.wheel_off {
            return Verdict::Swallow;
        }
        if hold.moved || hold.wheel_passed || !hold.presses.is_empty() {
            hold.wheel_passed = true;
            return Verdict::Pass;
        }
        let (target, (x, y)) = (hold.target.clone(), hold.pos);
        let steps = matcher::build_steps(Trigger::Button(MouseButton::Left), &[PatternKey::Wheel(delta.signum())], None);
        self.target = Some(target);
        let Some(b) = self.match_steps(&[steps], &[], None) else {
            if let Some(hold) = &mut self.left_hold {
                hold.wheel_passed = true;
            }
            return Verdict::Pass;
        };
        if let Some(hold) = &mut self.left_hold {
            hold.wheel_ran = true;
        }
        crate::log!("手势命中: {}（左键 + 滚轮，作用域 {}）", b.name, self.scope_name());
        self.vars = self.build_vars(x, y);
        self.last_pos = (x, y);
        self.active_at = Some(Instant::now());
        if self.live_label.is_none() {
            self.label_at = self.host.label_anchor(x, y);
            self.overlay.start_session(x, y);
        }
        self.show_label(&b, true);
        self.run_binding(&b);
        Verdict::Swallow
    }

    /// 按住左键后依次按下 `presses`，能否接上某个有效的“左键 + 键”手势。
    /// 混了轨迹等步骤的永远不会触发，不能为它吞键。
    fn left_hold_feasible(&self, presses: &[PatternKey]) -> bool {
        let Some(hold) = &self.left_hold else {
            return false;
        };
        let steps = matcher::build_steps(Trigger::Button(MouseButton::Left), presses, None);
        let scopes = matcher::resolve_scopes(&self.cfg, hold.target.is_desktop, hold.target.exe.as_deref());
        scopes.iter().flat_map(|s| &s.bindings).any(|b| {
            !b.disabled && matcher::is_left_keys_pattern(&b.pattern) && b.pattern.len() >= steps.len() && b.pattern.iter().zip(&steps).all(|(p, q)| p == q)
        })
    }

    /// 松开左键：整串命中则吞下抬起，交给平台补发抬起并执行动作；否则放行。
    fn finish_left_hold(&mut self, hold: LeftHold) -> Verdict {
        if hold.presses.is_empty() {
            if hold.wheel_ran {
                self.end_visuals(true);
            }
            return Verdict::Pass;
        }
        let steps = matcher::build_steps(Trigger::Button(MouseButton::Left), &hold.presses, None);
        let (x, y) = hold.pos;
        self.target = Some(hold.target);
        let Some(b) = self.match_steps(&[steps], &[], None) else {
            crate::log!("左键 + {} 个键未匹配，放行", hold.presses.len());
            self.end_visuals(false);
            return Verdict::Pass;
        };
        crate::log!("手势命中: {}（左键 + 键，作用域 {}）", b.name, self.scope_name());
        self.vars = self.build_vars(x, y);
        self.last_pos = (x, y);
        self.active_at = Some(Instant::now());
        if self.live_label.is_none() {
            self.label_at = self.host.label_anchor(x, y);
            self.overlay.start_session(x, y);
        }
        self.show_label(&b, true);
        self.record_trigger(&b);
        let action = self.prepare_action(b.action.clone(), self.target.clone(), self.vars.clone(), self.last_pos);
        self.echoes.push((MouseButton::Left, false, Instant::now() + ECHO_WINDOW));
        self.host.release_then_execute(action, self.target.clone(), self.vars.clone(), self.last_pos, MouseButton::Left);
        self.end_visuals(true);
        Verdict::Swallow
    }

    /// 无捕获时的屏幕边/角检测（驻留防误触；触发后离开边缘才重新武装）。
    fn detect_edge(&mut self, x: i32, y: i32) {
        if self.edge_triggers.is_empty() {
            return;
        }
        let at = edge::edge_at_screens(x, y, &self.screens);
        if self.edge_disarmed {
            if at.is_none() {
                self.edge_disarmed = false;
                self.edge_resume = None;
            }
            return;
        }
        let now = Instant::now();
        match (at.filter(|(e, _)| self.edge_triggers.contains(e)), self.edge_pending) {
            (Some((e, screen)), Some((pending, since, pending_screen))) if pending == e && pending_screen == screen => {
                if now.duration_since(since) >= EDGE_DWELL && !self.fullscreen_paused() {
                    self.edge_pending = None;
                    self.start_edge_capture(e, screen, x, y);
                }
            }
            (Some((e, screen)), _) => self.edge_pending = Some((e, now, screen)),
            (None, _) => self.edge_pending = None,
        }
    }

    // ------------------------------------------------------------ 捕获生命周期

    fn start_capture(&mut self, trigger: Trigger, x: i32, y: i32) {
        self.start_capture_at(trigger, x, y, self.host.target_at(x, y));
    }

    fn start_capture_at(&mut self, trigger: Trigger, x: i32, y: i32, target: Target) {
        let mods = match trigger {
            Trigger::Button(_) => self.host.held_modifiers().into_iter().map(PatternKey::Keyboard).collect(),
            Trigger::Edge(_) => Vec::new(),
        };
        // 开始别的手势：左键跟踪作废（已吞下的键抬起照样吞）
        self.left_hold = None;
        self.start_path(x, y);
        self.target = Some(target);
        self.vars = self.build_vars(x, y);
        self.last_pos = (x, y);
        self.label_at = self.host.label_anchor(x, y);
        self.active_at = Some(Instant::now());
        self.overlay.set_color(&self.cfg.settings.trail.color_normal);
        self.trail_gray = false;
        self.overlay.start_session(x, y);
        self.live_label = None;
        self.capture = Some(Capture {
            trigger,
            edge_screen: None,
            presses: Vec::new(),
            trace_at: None,
            held: Vec::new(),
            started: Instant::now(),
            origin: (x, y),
            moved: false,
            show_trail: false,
            still: (Instant::now(), (x, y)),
            state: CaptureState::Active,
            consumed: false,
            as_button: None,
            mods,
            floater: false,
            wheel_off_until: None,
        });
    }

    /// 边缘触发开始：纯边角绑定立即执行（如 左下角=开始菜单）；
    /// 否则若存在以该边角开头的组合手势，进入边缘捕获。
    fn start_edge_capture(&mut self, e: u8, screen: ScreenRect, x: i32, y: i32) {
        self.start_capture(Trigger::Edge(e), x, y);
        if let Some(cap) = &mut self.capture {
            cap.edge_screen = Some(screen);
        }
        let steps = vec![matcher::build_steps(Trigger::Edge(e), &[], None)];
        if let Some(b) = self.match_steps(&steps, &[], None) {
            crate::log!("手势命中: {}（{}）", b.name, edge::name(e));
            self.show_label(&b, true);
            self.run_binding(&b);
            self.end_edge_capture();
        } else if self.host.external_corners() || !self.feasible(&steps) {
            self.end_edge_capture(); // 该作用域没有这个边角的手势
        }
    }

    /// 边缘按键手势结束后指针没离开这条边：重新进入边缘捕获，接着处理这次按键或滚轮。
    /// 等到有输入才恢复，刚显示的手势名不会被提前清掉，目标窗口也按此刻重新取。
    fn resume_edge(&mut self) {
        if self.capture.is_some() || self.left_hold.is_some() {
            return;
        }
        let Some((e, screen)) = self.edge_resume.take() else { return };
        let (x, y) = self.last_pos;
        let still = edge::edge_at_screens(x, y, &self.screens).is_some_and(|(at, s)| at & e == e && s == screen);
        if still && !self.fullscreen_paused() {
            self.start_edge_capture(e, screen, x, y);
        }
    }

    /// 结束边缘捕获（取消/完成），离开边缘前不再触发。
    fn end_edge_capture(&mut self) {
        self.capture = None;
        self.overlay.finish();
        if self.keeps_hit_label() {
            self.redraw_hit_label(); // 边角直接执行的手势名（#204）
        }
        self.target = None;
        self.edge_disarmed = true;
        self.edge_pending = None;
    }

    /// 终止进行中的捕获（不执行、不补发）。
    fn abort_capture(&mut self) {
        self.overlay.finish();
        self.overlay.clear_label();
        self.capture = None;
        self.left_hold = None;
        self.live_label = None;
        self.volume = None;
        self.target = None;
    }

    /// 悬浮按钮起笔（#215）：按 `btn` 触发的手势开始捕获，作用在前台程序。
    /// 已在捕获、暂停、全屏暂停、前台是本程序或禁用了手势的程序时不开始，返回 `false`。
    pub fn floater_begin(&mut self, btn: MouseButton, x: i32, y: i32) -> bool {
        if self.paused || self.capture.is_some() || self.fullscreen_paused() {
            return false;
        }
        let Some(target) = self.host.foreground_target() else {
            return false;
        };
        if self.host.ignore_target(&target) || matcher::gestures_off(&self.cfg, target.is_desktop, target.exe.as_deref()) {
            return false;
        }
        crate::log!("悬浮按钮起笔 ({x},{y})，按 {btn:?} 手势捕获：{}", target.exe.as_deref().map(matcher::file_name).unwrap_or(&target.class));
        self.start_capture_at(Trigger::Button(btn), x, y, target);
        if let Some(cap) = &mut self.capture {
            cap.floater = true;
        }
        true
    }

    /// 悬浮按钮起笔后的新点；捕获已被打断（暂停、显示器变化等）时返回 `false`。
    pub fn floater_move(&mut self, x: i32, y: i32) -> bool {
        if !self.capture.as_ref().is_some_and(|c| c.floater) {
            return false;
        }
        self.on_mouse_move(x, y);
        true
    }

    /// 悬浮按钮上起笔的手指抬起：识别并执行。
    pub fn floater_end(&mut self) {
        if let Some(Trigger::Button(btn)) = self.capture.as_ref().filter(|c| c.floater).map(|c| c.trigger) {
            self.on_mouse_up(btn);
        }
    }

    /// 悬浮按钮的这一笔被系统打断：不识别、不执行。
    pub fn floater_cancel(&mut self) {
        if self.capture.as_ref().is_some_and(|c| c.floater) {
            crate::log!("悬浮按钮的笔画被打断，取消");
            self.abort_capture();
        }
    }

    /// 放弃画到一半的手势（Esc、停顿超时）：清掉轨迹和提示，不执行；触发键的抬起仍吞掉，不补发点击。
    fn discard_stroke(&mut self) {
        let Some(cap) = &mut self.capture else { return };
        cap.state = CaptureState::Done;
        cap.consumed = true;
        self.overlay.finish();
        self.overlay.clear_label();
        self.live_label = None;
        self.volume = None;
    }

    /// 画出轨迹后停住不动超过设定时间：取消这次手势（#246、#284）；0 = 关闭。
    /// 这些按住不算停顿：滚轮已执行过动作（还可能接着滚）、侧键在等长按、贴着边缘但没按键。
    fn cancel_if_stalled(&mut self) {
        if self.stall_deadline().is_none_or(|at| Instant::now() < at) {
            return;
        }
        crate::log!("画手势途中停住超过 {}ms，已取消", self.cfg.settings.stall_cancel_ms);
        self.discard_stroke();
    }

    /// 一直停住的话，何时取消这次手势；现在不计时则为 None。提示计时较慢的平台到点主动调用 [`Self::toast_tick`]。
    pub fn stall_deadline(&self) -> Option<Instant> {
        let ms = self.cfg.settings.stall_cancel_ms;
        let cap = self.capture.as_ref().filter(|_| ms > 0)?;
        let drawing = cap.state == CaptureState::Active && cap.show_trail && !cap.consumed
            && (matches!(cap.trigger, Trigger::Button(_)) || !cap.held.is_empty());
        (drawing && (cap.trace_at.is_some() || !self.awaiting_long_press(cap))).then(|| cap.still.0 + Duration::from_millis(ms as u64))
    }

    /// 超长笔画立即清除；已吞下的按键仍等到释放，避免把孤立的抬起交给应用。
    fn cancel_long_stroke(&mut self, x: i32, y: i32) {
        let Some(cap) = &mut self.capture else { return };
        cap.state = CaptureState::Cancelled;
        // 不按键贴着屏幕边缘来回蹭也会超长，那多半不是有意乱画，不扔炸弹
        let rubbing = matches!(cap.trigger, Trigger::Edge(_)) && cap.held.is_empty();
        if rubbing {
            self.end_edge_capture();
        } else {
            self.overlay.finish();
            self.target = None;
        }
        self.overlay.clear_label();
        self.live_label = None;
        self.label_deadline = None;
        if self.cfg.settings.label.show {
            let text = mousetroke_core::i18n::t(mousetroke_core::i18n::keys::OVERLAY_GESTURE_TOO_LONG);
            let color = self.cfg.settings.label.color_normal.clone();
            self.show_text(text, &color, Some(TOO_LONG_LABEL));
        }
        let bomb = !rubbing && self.scribble_bomb(x, y);
        crate::log!("手势过长（超过 {MAX_STROKE_SEGMENTS} 段），已取消{}", if bomb { "，触发涂鸦彩蛋" } else { "" });
    }

    /// 涂鸦彩蛋：乱画到超长时在光标处扔一颗炸弹。偏好可关；冷却期内或前台全屏时不扔。
    fn scribble_bomb(&mut self, x: i32, y: i32) -> bool {
        if !self.cfg.settings.scribble_bomb || self.last_scribble_bomb.is_some_and(|at| at.elapsed() < SCRIBBLE_BOMB_COOLDOWN) {
            return false;
        }
        if self.host.fullscreen_target().is_some() {
            return false;
        }
        self.last_scribble_bomb = Some(Instant::now());
        self.host.play_effect(FunEffect::Bomb, x, y);
        true
    }

    /// 与量化追踪器同时起笔，包括边缘捕获首次按键时的重置。
    fn start_path(&mut self, x: i32, y: i32) {
        self.tracker.start(x as f64, y as f64);
        self.path.clear();
        self.path.push((x as f64, y as f64));
    }

    fn record_point(&mut self, x: i32, y: i32) {
        let point = (x as f64, y as f64);
        if self.path.last().is_some_and(|&(px, py)| (point.0 - px).powi(2) + (point.1 - py).powi(2) < 4.0) {
            return;
        }
        if self.path.len() == SHAPE_PATH_CAP {
            for i in 0..SHAPE_PATH_CAP / 2 {
                self.path[i] = self.path[i * 2];
            }
            self.path.truncate(SHAPE_PATH_CAP / 2);
        }
        self.path.push(point);
    }

    /// 轨迹追踪；分段变化时重新匹配。
    fn track(&mut self, x: i32, y: i32, draw: bool) {
        let before = self.tracker.segments().len();
        let last_before = self.tracker.segments().last().copied();
        self.tracker.add_point(x as f64, y as f64);
        let after = self.tracker.segments().len();
        // 最后一段变长也要重新匹配（#151）：去噪会丢掉 1 格的收笔段、轨迹按比例比较，
        // 只在段数变化时匹配会让提示停在上一个手势或箭头上，直到松开才对。
        let grew = after == before && self.tracker.segments().last().copied() != last_before;
        if after > MAX_STROKE_SEGMENTS {
            self.cancel_long_stroke(x, y);
            return;
        }
        self.record_point(x, y);
        // 手抖不画轨迹：超过点击容差后才开始画（第一笔从按下点连过来）
        let shown = self.capture.as_ref().is_some_and(|c| c.show_trail);
        if draw && shown && self.cfg.settings.trail.show {
            self.overlay.line_to(x, y);
        }
        if after != before {
            if let Some(cap) = &mut self.capture {
                cap.trace_at.get_or_insert(cap.presses.len());
            }
            self.live_checked_at = (x, y);
            self.after_input();
        } else if grew {
            self.live_checked_at = (x, y);
            self.after_input();
        } else if (x - self.live_checked_at.0).abs().max((y - self.live_checked_at.1).abs()) >= LIVE_REFRESH_PX {
            // 分段没变也可能拐了个小弯：拐点分段的结果会变，名称要跟上
            self.live_checked_at = (x, y);
            self.refresh_live_label();
        }
    }

    /// 捕获序列变化后：更新实时标签；命中"识别即执行"的绑定则立刻执行。
    fn after_input(&mut self) {
        let Some(cap) = &self.capture else { return };
        let steps = cap.candidates(None, false);
        let segs = self.tracker.strokes();
        let path = cap.trace_at.is_some().then_some(self.path.as_slice());
        let hit = self.match_steps(&steps, &segs, path);
        if let Some(b) = &hit {
            // Shape 必须等到释放：尚未画完的 G 可能像 C，忽略其「识别即执行」设置。
            if b.execute_on_match && !b.pattern.iter().any(|s| matches!(s, Step::Shape { .. })) {
                crate::log!("手势命中: {}（识别即执行）", b.name);
                let cap = self.capture.as_mut().unwrap();
                cap.state = CaptureState::Done;
                let edge_idle = matches!(cap.trigger, Trigger::Edge(_)) && cap.held.is_empty();
                self.set_trail_gray(false);
                self.show_label(b, true);
                self.run_binding(b);
                if edge_idle {
                    // 沿边摩擦类：没有按住的键，直接结束
                    if let Some(cap) = &self.capture {
                        self.log_shape_sample(cap);
                    }
                    self.capture = None;
                    self.end_visuals(true);
                    self.edge_disarmed = true;
                }
                return;
            }
        }
        // 拐点分段只用来及时显示名称，不提前执行
        let hit = hit.or_else(|| self.match_corners(cap, &steps, &segs).1);
        self.show_live(self.prefer_loop(cap, &steps, hit), &segs);
    }

    /// 分段没变、但原始轨迹又走了一段时：只刷新实时名称（拐点分段和 Shape 依赖原始轨迹）。
    /// 常规折线结果不变，「识别即执行」已在 [`Self::after_input`] 处理过，这里不执行。
    fn refresh_live_label(&mut self) {
        let Some(cap) = &self.capture else { return };
        if cap.state != CaptureState::Active || cap.trace_at.is_none() {
            return;
        }
        let steps = cap.candidates(None, false);
        let segs = self.tracker.strokes();
        let hit = self.match_steps(&steps, &segs, Some(self.path.as_slice()))
            .or_else(|| self.match_corners(cap, &steps, &segs).1);
        self.show_live(self.prefer_loop(cap, &steps, hit), &segs);
    }

    /// 轨迹变灰或恢复原色（#274）；没开这个选项时什么都不做。
    fn set_trail_gray(&mut self, gray: bool) {
        let s = &self.cfg.settings.trail;
        if !s.show || !s.gray_unmatched || self.trail_gray == gray {
            return;
        }
        self.trail_gray = gray;
        if gray {
            // 手改的配置里颜色可以不带 #
            let alpha = s.color_normal.trim_start_matches('#').get(6..8).unwrap_or("FF");
            self.overlay.recolor(&format!("{UNMATCHED_RGB}{alpha}"), false);
        } else {
            self.overlay.recolor(&s.color_normal, true);
        }
    }

    /// 实时标签：对上了显示名称，否则显示已识别出的方向。轨迹颜色跟着同一个结果走。
    fn show_live(&mut self, hit: Option<Binding>, segs: &[Segment]) {
        let Some(cap) = &self.capture else { return };
        // 第一个方向还没认出来时不变灰，否则每次起笔都会闪一下灰；
        // 这次按住已执行过滚轮等手势的，松手也不算“未识别”
        let gray = hit.is_none() && !segs.is_empty() && !cap.consumed;
        let drawing = cap.moved && (matches!(cap.trigger, Trigger::Button(_)) || !cap.presses.is_empty());
        self.set_trail_gray(gray);
        let (names, arrows) = (self.cfg.settings.label.show, self.cfg.settings.label.arrows);
        match hit {
            // 对上了且显示手势名：显示名称
            Some(b) if names && !b.hide_label => self.show_label(&b, false),
            // 否则显示已识别出的方向（→ ↓ →），让人知道引擎"看到"了什么；
            // 边缘捕获在按下附加键之前只是沿边移动，不提示
            _ if drawing && !segs.is_empty() && arrows => {
                let text = recognizer::arrows(segs);
                if self.live_label.as_deref() != Some(text.as_str()) {
                    let color = self.cfg.settings.label.color_normal.clone();
                    self.show_text(&text, &color, None);
                }
            }
            _ if self.live_label.is_some() => {
                self.overlay.clear_label();
                self.live_label = None;
            }
            _ => {}
        }
    }

    /// 在光标上方显示一段文字；`hold` = 保留多久后自动清除（None = 跟随捕获）。
    fn show_text(&mut self, text: &str, color: &str, hold: Option<Duration>) {
        let (x, y) = self.label_at;
        self.overlay.draw_label(text, x, y, color);
        self.live_label = Some(text.to_string());
        self.volume = None;
        // 截止时间只跟当前这段文字走：实时文字没有截止时间，不能沿用上一个手势命中名称的（#205 审查）
        self.label_deadline = hold.map(|d| Instant::now() + d);
    }

    /// 结束提示（命中、未识别）停留多久：偏好设置里可调（#204）。
    fn hit_label(&self) -> Duration {
        Duration::from_millis(self.cfg.settings.label.hold_ms.clamp(300, 3000) as u64)
    }

    /// 按住左键时按下了能接上手势的键（#204）：立即显示提示，不必等松开左键。
    /// 只剩一个手势且已按完 → 显示手势名；否则显示已按的键，如「左键 C」。
    fn show_left_hold_live(&mut self) {
        let Some(hold) = &self.left_hold else { return };
        if !self.cfg.settings.label.show {
            return;
        }
        let steps = matcher::build_steps(Trigger::Button(MouseButton::Left), &hold.presses, None);
        let scopes = matcher::resolve_scopes(&self.cfg, hold.target.is_desktop, hold.target.exe.as_deref());
        let mut candidates = scopes.iter().flat_map(|s| &s.bindings).filter(|b| {
            !b.disabled && matcher::is_left_keys_pattern(&b.pattern) && b.pattern.len() >= steps.len() && b.pattern.iter().zip(&steps).all(|(p, q)| p == q)
        });
        let only = match (candidates.next(), candidates.next()) {
            (Some(b), None) if b.pattern.len() == steps.len() => Some(b.clone()),
            _ => None,
        };
        if hold.presses.len() == 1 {
            // 第一个键：新的一次提示。上一次的手势名可能还在停留，同名时不能当成已显示而跳过（#204）
            let (x, y) = self.last_pos;
            self.label_deadline = None;
            self.live_label = None;
            self.label_at = self.host.label_anchor(x, y);
            self.overlay.start_session(x, y);
        }
        match only {
            Some(b) if !b.hide_label => self.show_label(&b, false),
            _ => {
                if let Some(text) = mousetroke_core::cheatsheet::pattern_text(&steps) {
                    if self.live_label.as_deref() != Some(text.as_str()) {
                        let color = self.cfg.settings.label.color_normal.clone();
                        self.show_text(&text, &color, None);
                    }
                }
            }
        }
    }

    /// 显示手势名标签。`matched` = 已执行（定时消失）。
    /// 内置名称（有 name_key 且未被改名）按当前语言显示。
    fn show_label(&mut self, b: &Binding, matched: bool) {
        use mousetroke_core::i18n::display_name;
        if !self.cfg.settings.label.show || b.hide_label {
            self.volume = None; // 这次的音量不能更新到上一条提示上
            return;
        }
        let name = display_name(&b.name, &b.name_key);
        if !matched && self.live_label.as_deref() == Some(name) {
            return;
        }
        let (x, y) = self.last_pos;
        let delta = volume_delta(&b.action).filter(|_| matched && self.host.volume_bar_hidden_at(x, y));
        if delta.is_some() {
            self.label_at = self.host.label_anchor(x, y); // 可能是从别的屏画过来的
        }
        // 连续调时（包括换方向）保留上一个音量，等新的来了再换，提示不闪
        let showing = self.live_label.is_some() || self.label_deadline.is_some();
        let mut hint = self.volume.filter(|_| showing).unwrap_or_default();
        let full = delta.is_some_and(|d| hint.press(d));
        self.volume = delta.map(|_| hint);
        self.live_label = Some(name.to_string());
        self.label_deadline = matched.then(|| Instant::now() + self.hit_label());
        self.redraw_hit_label();
        if full {
            self.end_with_egg();
        }
    }

    /// 音量彩蛋走满：放动画（和涂鸦彩蛋一样，前台全屏时不放），提示和轨迹清掉，这次手势到此为止。
    /// 还按着的键松开之前，滚轮都吞掉；没按键、贴着边滚的，动画放完再恢复。
    fn end_with_egg(&mut self) {
        if self.host.fullscreen_target().is_none() {
            self.overlay.end_volume();
        } else {
            self.overlay.finish();
            self.overlay.clear_label();
        }
        (self.live_label, self.label_deadline, self.volume) = (None, None, None);
        if let Some(cap) = &mut self.capture {
            if matches!(cap.trigger, Trigger::Edge(_)) && cap.held.is_empty() {
                cap.wheel_off_until = Some(Instant::now() + VOLUME_EGG_TIME);
            } else {
                cap.state = CaptureState::Cancelled;
            }
        } else if let Some(hold) = &mut self.left_hold {
            hold.wheel_off = true;
        }
    }

    /// 刚调音量的提示还在停留期内时，显示调整后的音量（#315）；宿主读到新音量后在引擎线程调用，
    /// 读不到（None）就改为显示手势名。
    pub fn show_volume(&mut self, level: Option<u8>) {
        if !self.keeps_hit_label() {
            return;
        }
        let Some(hint) = &mut self.volume else { return };
        match level {
            Some(level) => hint.read(level.min(100)),
            None => self.volume = None,
        }
        self.label_deadline = Some(Instant::now() + self.hit_label());
        self.redraw_hit_label();
    }

    /// 结束一次捕获的视觉：命中 → 命中色淡出；否则淡出/清除并清掉标签。
    fn end_visuals(&mut self, matched: bool) {
        if matched && self.keeps_hit_label() {
            // 覆盖层淡出会连标签一起淡掉（一闪而过，#204）：轨迹直接清掉，手势名重画并按停留时长保留
            self.overlay.finish();
            self.redraw_hit_label();
        } else {
            if self.cfg.settings.trail.fade_out {
                self.overlay.fade_out();
            } else {
                self.overlay.finish();
            }
            self.overlay.clear_label();
            self.live_label = None;
        }
        self.target = None;
    }

    /// 刚执行的手势名还在停留期内。
    fn keeps_hit_label(&self) -> bool {
        self.label_deadline.is_some() && self.live_label.is_some()
    }

    /// 画当前手势名，调音量时改画音量；结束轨迹会清掉标签，之后也用它重画。
    fn redraw_hit_label(&mut self) {
        if let Some(text) = self.live_label.clone() {
            let (x, y) = self.label_at;
            let color = self.cfg.settings.label.color_normal.clone();
            match self.volume.map(|v| v.shown()) {
                Some(Some(level)) => self.overlay.draw_volume(level, x, y),
                // 音量马上读到：先空着，免得手势名在别的位置闪一下
                Some(None) => self.overlay.clear_label(),
                None => self.overlay.draw_label(&text, x, y, &color),
            }
        }
    }

    fn finish_gesture(&mut self, cap: Capture) {
        self.log_shape_sample(&cap);
        let segs = self.tracker.strokes();
        let mut steps = cap.candidates(None, false);
        if self.is_long_press(&cap) {
            // 长按先找“侧键 + 长按”，没有再按短按找（没绑长按时，按久了也算短按）
            let long: Vec<Steps> = steps.iter().map(|s| s.iter().cloned().chain([Step::LongPress]).collect()).collect();
            steps = long.into_iter().chain(steps).collect();
        }
        let path = cap.trace_at.is_some().then_some(self.path.as_slice());
        if trace_log() {
            let raw: Vec<String> = self.path.iter().map(|(x, y)| format!("{x:.0},{y:.0}")).collect();
            crate::log!("轨迹坐标: {}", raw.join(" "));
        }
        let mut hit = self.match_steps(&steps, &segs, path);
        let mut corners = Vec::new();
        if hit.is_none() {
            let (c, h) = self.match_corners(&cap, &steps, &segs);
            if h.is_some() {
                crate::log!("按拐点重新分段后命中（原分段 {} → {}）", described(&segs), described(&c));
            }
            (corners, hit) = (c, h);
        }
        let hit = self.prefer_loop(&cap, &steps, hit);
        match hit {
            // 连续滚轮执行过后松开：只剩触发本身，不再匹配一次
            Some(b) if !(cap.consumed && segs.is_empty() && cap.presses.len() <= cap.as_button.is_some() as usize) => {
                crate::log!("手势命中: {}（作用域 {}）", b.name, self.scope_name());
                self.set_trail_gray(false);
                self.show_label(&b, true);
                self.run_binding(&b);
                self.end_visuals(true);
            }
            _ => {
                if cap.consumed {
                    // 期间执行过动作（连续滚轮等）：静默结束
                } else if cap.floater && cap.is_plain_click() {
                    // 悬浮按钮上没画出笔画：没有可补发的点击
                    self.end_visuals(false);
                } else if cap.is_plain_click() {
                    // 纯点击 → 工作线程补发，保留右键菜单等正常语义
                    let b = cap.button().unwrap();
                    crate::log!("{b:?} 单击，补发（按下 {}ms）", cap.started.elapsed().as_millis());
                    self.replay(b, true);
                } else {
                    // 画了但没识别：不补发（否则会弹出意料之外的右键菜单），屏幕上提示一下
                    crate::log!("手势未识别（分段 {}；按拐点 {}；{} 个附加键）", described(&segs), described(&corners), cap.presses.len());
                    self.set_trail_gray(true);
                    self.end_visuals(false);
                    if self.cfg.settings.label.show {
                        let arrows = if self.cfg.settings.label.arrows { recognizer::arrows(&segs) } else { String::new() };
                        let text = match arrows {
                            a if a.is_empty() => mousetroke_core::i18n::t(mousetroke_core::i18n::keys::OVERLAY_UNRECOGNIZED).to_string(),
                            a => mousetroke_core::i18n::tf(mousetroke_core::i18n::keys::OVERLAY_UNRECOGNIZED_ARROWS, &[("arrows", &a)]),
                        };
                        let color = self.cfg.settings.label.color_normal.clone();
                        let hold = self.hit_label();
                        self.show_text(&text, &color, Some(hold));
                    }
                    return;
                }
                self.end_visuals(cap.consumed);
            }
        }
    }

    // ------------------------------------------------------------ 匹配辅助

    fn log_shape_sample(&self, cap: &Capture) {
        if self.shape_samples && cap.trace_at.is_some() {
            if let Some(normalized) = shape::normalize(&self.path) {
                self.host.shape_sample(shape::encode(&normalized));
            }
        }
    }

    /// #173：常规匹配失败后按原始轨迹的拐点重新分段再认一次。只用于按键画线，
    /// 不参与连续滚轮、沿边摩擦，也不触发「识别即执行」（调用方负责）。
    fn match_corners(&self, cap: &Capture, steps: &[Steps], segs: &[Segment]) -> (Vec<Segment>, Option<Binding>) {
        let eligible = cap.trace_at.is_some() && !cap.consumed && matches!(cap.trigger, Trigger::Button(_));
        if !eligible {
            return (Vec::new(), None);
        }
        let corners = recognizer::segment_by_corners(&self.path, self.cfg.settings.min_stroke_px as f64);
        let scopes = self.active_scopes();
        let hit = matcher::match_chain_corners(&scopes, steps, segs, &corners).cloned();
        (corners, hit)
    }

    /// 常规匹配和按拐点匹配之后，画成一圈的改认作录过的圈（见 [`matcher::prefer_loop`]）。
    fn prefer_loop(&self, cap: &Capture, steps: &[Steps], found: Option<Binding>) -> Option<Binding> {
        if cap.trace_at.is_none() || cap.consumed || !matches!(cap.trigger, Trigger::Button(_)) {
            return found;
        }
        matcher::prefer_loop(&self.active_scopes(), steps, &self.path, found.as_ref()).cloned()
    }

    /// 按候选顺序匹配，返回第一个命中。
    /// 侧键按住不动达到长按时长再松开：没画轨迹、没按别的键（#209）。
    /// 当前程序里，按住的侧键（连同已按的修饰键）接上长按能对上某个手势。只看当前程序：
    /// 别的程序绑了长按，不能让这里按住侧键（如按住说话）不交还系统。
    fn awaiting_long_press(&self, cap: &Capture) -> bool {
        if !matches!(cap.trigger, Trigger::Button(MouseButton::X1 | MouseButton::X2)) {
            return false;
        }
        let long: Vec<Steps> = cap.candidates(None, false).into_iter().map(|s| s.into_iter().chain([Step::LongPress]).collect()).collect();
        self.feasible(&long)
    }

    /// 侧键按住不动到时长才松开。按下侧键后才按的修饰键不算附加步骤，与先按住修饰键一样。
    fn is_long_press(&self, cap: &Capture) -> bool {
        matches!(cap.trigger, Trigger::Button(MouseButton::X1 | MouseButton::X2))
            && cap.trace_at.is_none()
            && cap.presses.iter().all(|k| matches!(k, PatternKey::Keyboard(vk) if matcher::is_modifier_vk(*vk)))
            && cap.started.elapsed() >= Duration::from_millis(self.cfg.settings.long_press_ms as u64)
    }

    fn match_steps(&self, candidates: &[Steps], segs: &[Segment], path: Option<&[(f64, f64)]>) -> Option<Binding> {
        let scopes = self.active_scopes();
        candidates.iter().find_map(|steps| matcher::match_chain_path(&scopes, steps, segs, path).map(|(b, _)| b.clone()))
    }

    /// 任一候选能延续某个手势。
    fn feasible(&self, candidates: &[Steps]) -> bool {
        let scopes = self.active_scopes();
        candidates.iter().any(|steps| scopes.iter().any(|s| matcher::is_feasible_prefix(s, steps)))
    }

    /// 边缘捕获中，(x, y) 是否贴着该边/角（边缘手势的第一步按键/滚轮要求）。
    fn pressed_at_edge(&self, x: i32, y: i32) -> bool {
        match self.capture.as_ref().map(|c| c.trigger) {
            // 还要求当前位置仍是外边界：沿边移到交界或另一块屏时不算贴边
            Some(Trigger::Edge(e)) => {
                edge::distance_from(e, x, y, self.edge_screen()) <= EDGE_PRESS_PX
                    && edge::edge_at_screens(x, y, &self.screens).is_some_and(|(at, _)| at & e == e)
            }
            _ => false,
        }
    }

    fn click_slop(&self) -> i32 {
        (self.cfg.settings.min_stroke_px as i32 / 3).max(CLICK_SLOP_MIN)
    }

    /// 补发触发键并登记回声。熔断：1 秒内补发单击超过 6 次（人手做不到）
    /// 说明回声识别失效、正在和别的鼠标工具互相重发 → 停止补发，打断循环。
    fn replay(&mut self, btn: MouseButton, click: bool) {
        let now = Instant::now();
        if click {
            self.recent_replays.retain(|t| now.duration_since(*t) < Duration::from_secs(1));
            if self.recent_replays.len() >= 6 {
                crate::log!("{btn:?} 补发过于频繁（疑似与其他鼠标工具互相重发），本次不补发");
                return;
            }
            self.recent_replays.push_back(now);
        }
        self.echoes.push((btn, true, now + ECHO_WINDOW));
        if click {
            self.echoes.push((btn, false, now + ECHO_WINDOW));
        }
        self.host.replay(btn, click);
    }

    /// 一次触发：记入使用统计，再执行动作。
    fn run_binding(&mut self, b: &Binding) {
        // 执行前松开还按着的修饰键，否则发出的按键会叠上它们（按着 Ctrl 落到普通手势，F5 成了 Ctrl+F5）；
        // 之后的物理抬起和自动重复都吞掉，程序不会收到孤立的抬起
        for vk in self.host.release_held_modifiers() {
            if !self.swallowed_keys.contains(&vk) {
                self.swallowed_keys.push(vk);
            }
        }
        self.record_trigger(b);
        // 触发角的按键发给当前前台窗口，不先激活角落下的窗口（#166）；
        // 边缘捕获回落到的普通手势照常先激活鼠标下的窗口（#159）。
        let edge = matches!(b.pattern.first(), Some(Step::Edge { .. }));
        let target = self.target.clone().map(|t| Target { keep_focus: edge, ..t });
        let (mut vars, pos) = (self.vars.clone(), self.last_pos);
        // 只有画出来的手势才有范围；按住左键加滚轮、屏幕边缘等触发时，path 还是上一个手势的
        if b.pattern.iter().any(|s| matches!(s, Step::Trace { .. } | Step::Shape { .. })) {
            insert_path_bounds(&mut vars, &self.path);
        }
        if let Some(action) = self.prepare_action(b.action.clone(), target.clone(), vars.clone(), pos) {
            self.host.execute(action, target, vars, pos);
        }
    }

    /// 把鼠标下的程序设为“禁用手势”（#162）：改配置文件，引擎约 1 秒内热加载，
    /// 设置窗口回到前台时重新载入。桌面、设置窗口和认不出程序的窗口不处理。
    fn disable_here(&self, target: Option<&Target>) {
        use mousetroke_core::i18n::{keys, t, tf};
        use mousetroke_core::schema::{AppMatch, ScopeKind};
        let unavailable = || push_toast(t(keys::OVERLAY_DISABLE_HERE_UNAVAILABLE).into(), 1500);
        let exe = target.filter(|t| !t.is_desktop && !self.host.is_settings_target(t)).and_then(|t| t.exe.as_deref());
        let (Some(exe), Some(path)) = (exe, self.watch.as_ref().map(|w| w.path.as_path())) else {
            return unavailable();
        };
        // 以磁盘上的为准：设置窗口刚保存、引擎还没热加载的改动也保留
        let mut cfg = match Config::load(path) {
            Ok(cfg) => cfg,
            Err(e) => {
                crate::log!("禁用当前程序：读取配置失败 {e}");
                return unavailable();
            }
        };
        let name = matcher::file_name(exe).to_string();
        match cfg.scopes.iter_mut().find(|s| s.kind == ScopeKind::App && s.app.as_ref().is_some_and(|m| matcher::exe_matches(&m.exe, exe))) {
            Some(scope) => scope.disabled = true,
            None => {
                let stamp = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or_default();
                // Windows 按文件名匹配（与设置界面添加程序一致），Mac 用程序身份
                let rule = if cfg!(target_os = "windows") { name.clone() } else { exe.to_string() };
                cfg.scopes.push(Scope {
                    id: format!("app-{stamp}"),
                    name: name.clone(),
                    name_key: None,
                    kind: ScopeKind::App,
                    app: Some(AppMatch::new(rule)),
                    special: None,
                    members: Vec::new(),
                    icon: None,
                    inherit_global: true,
                    fullscreen_policy: Default::default(),
                    disabled: true,
                    disabled_buttons: Vec::new(),
                    order: None,
                    bindings: Vec::new(),
                });
            }
        }
        match cfg.save_live(path) {
            Ok(()) => {
                if let Some(w) = &self.watch {
                    w.own.set(ConfigWatch::stamp_of(path));
                }
                crate::log!("已在 {name} 中禁用手势");
                push_toast(tf(keys::OVERLAY_DISABLED_HERE, &[("app", &name)]), 2500);
            }
            Err(e) => {
                crate::log!("禁用当前程序：写入配置失败 {e}");
                unavailable();
            }
        }
    }

    /// 只发送事件，计数与写盘在统计线程。
    fn record_trigger(&self, b: &Binding) {
        let (Some(stats), Some(now)) = (&self.stats, self.host.local_now()) else { return };
        if b.id.is_empty() {
            return;
        }
        let scope = self.cfg.scopes.iter().find(|s| s.bindings.iter().any(|x| x.id == b.id)).map(|s| s.id.clone()).unwrap_or_default();
        stats.record(mousetroke_core::stats::Event {
            date: format!("{:04}-{:02}-{:02}", now.year, now.month, now.day),
            hour: now.hour,
            binding: b.id.clone(),
            seen: mousetroke_core::stats::Seen { name: b.name.clone(), name_key: b.name_key.clone(), scope },
            app: self.target.as_ref().and_then(|t| t.exe.clone()),
        });
    }

    /// 跳过桌面上不适用的动作；None = 不执行。
    /// “在当前程序中禁用手势”和“显示手势列表”在这里由引擎自己处理（所有触发方式都经过这里）。
    fn prepare_action(&mut self, action: Action, target: Option<Target>, vars: Vars, pos: (i32, i32)) -> Option<Action> {
        if is_engine_action(&action) {
            self.run_engine_action(&action, target, vars, pos);
            return None;
        }
        if target.as_ref().is_some_and(|t| t.is_desktop) && mousetroke_core::action_geometry::skipped_on_desktop(&action) {
            crate::log!("桌面上跳过窗口操作、退出与结束程序");
            return None;
        }
        Some(action)
    }

    /// 执行 [`is_engine_action`] 的动作。嵌在菜单里的由平台选中后在引擎线程调用这里。
    pub fn run_engine_action(&mut self, action: &Action, target: Option<Target>, vars: Vars, pos: (i32, i32)) {
        if mousetroke_core::cheatsheet::is_cheatsheet(action) {
            self.show_cheatsheet(target, vars, pos);
        } else {
            self.disable_here(target.as_ref());
        }
    }

    /// 关闭面板（暂停、配置重新载入、显示器变化时：面板上的内容和位置都可能已失效）。
    pub fn close_panel(&mut self) {
        if self.panel.take().is_some() {
            self.host.hide_panel();
        }
    }

    /// 打开「显示手势列表」面板，列出 `target` 可用的手势；选中的手势带着 `target`、`vars`、`pos` 执行。
    /// 没有可列出的手势时提示，不打开。
    fn show_cheatsheet(&mut self, target: Option<Target>, vars: Vars, pos: (i32, i32)) {
        use mousetroke_core::i18n::{display_name, t};
        let t_ref = target.as_ref();
        let scopes = matcher::resolve_scopes(&self.cfg, t_ref.is_some_and(|t| t.is_desktop), t_ref.and_then(|t| t.exe.as_deref()));
        let sheet = mousetroke_core::cheatsheet::sheet(&scopes, mousetroke_core::caps::Platform::CURRENT);
        if sheet.is_empty() {
            push_toast(t("preset.cheatsheet.empty").into(), 1600);
            return;
        }
        // 标题：程序（或桌面）有自己的设置时用它的名称；否则用文件名，平台取到系统显示名时换成显示名
        let app = t_ref.filter(|t| !t.is_desktop).and_then(|t| t.exe.clone());
        let own_scope = scopes.first().filter(|s| matches!(s.kind, mousetroke_core::schema::ScopeKind::App | mousetroke_core::schema::ScopeKind::Special));
        let own_name = own_scope.map(|s| display_name(&s.name, &s.name_key)).filter(|n| !n.is_empty());
        let (title, named) = match (own_name, app.as_deref()) {
            (Some(name), _) => (name.to_string(), true),
            (None, Some(exe)) => (matcher::file_name(exe).to_string(), false),
            (None, None) => (t("preset.action.mousetroke.cheatsheet.name").to_string(), false),
        };
        let cursor = self.host.cursor_pos();
        let mut view = Panel::new(title, sheet, cursor, self.host.panel_area(cursor.0, cursor.1));
        view.named = named;
        view.app = app;
        view.hover(cursor.0, cursor.1);
        crate::log!("显示手势列表：{} 组，每组 {:?} 个", view.sheet.groups.len(), view.sheet.groups.iter().map(|g| g.entries.len()).collect::<Vec<_>>());
        self.host.show_panel(&view);
        self.panel = Some(PanelSession { view, target, vars, pos, pressed: None, cursor, held_before: self.swallowed_keys.clone() });
    }

    /// 面板打开时先处理输入：面板上的点击、滚轮和 Esc 吞下，面板外的按下关闭面板后照常处理。
    /// 返回 None 表示交给后面的正常流程。
    fn panel_input(&mut self, ev: InputEvent) -> Option<Verdict> {
        let mut s = self.panel.take()?;
        let (keep, verdict) = match ev {
            InputEvent::MouseMove { x, y } => {
                s.cursor = (x, y);
                if s.view.hover(x, y) {
                    self.host.show_panel(&s.view);
                }
                (true, None)
            }
            InputEvent::MouseDown { btn, x, y } if s.view.contains(x, y) => {
                s.pressed = Some((btn, s.view.hit(x, y)));
                (true, Some(Verdict::Swallow))
            }
            InputEvent::MouseDown { .. } => (false, None),
            InputEvent::MouseUp { btn, x, y } if s.pressed.is_some_and(|(b, _)| b == btn) => {
                if let Some(row) = s.pressed.take().and_then(|(_, row)| row).filter(|row| s.view.hit(x, y) == Some(*row)) {
                    if let Row::Entry(i) = row {
                        self.host.hide_panel();
                        self.pick(s, i);
                        return Some(Verdict::Swallow);
                    }
                    s.view.selected = Some(row);
                    Self::open_row(&mut s.view, row);
                    self.host.show_panel(&s.view);
                }
                (true, Some(Verdict::Swallow))
            }
            InputEvent::Wheel(delta) if s.view.contains(s.cursor.0, s.cursor.1) => {
                if s.view.scroll_by(delta) {
                    s.view.hover(s.cursor.0, s.cursor.1);
                    self.host.show_panel(&s.view);
                }
                (true, Some(Verdict::Swallow))
            }
            InputEvent::KeyDown(vk) if s.held_before.contains(&vk) => (true, Some(Verdict::Swallow)),
            // 按下 Ctrl、Alt、Win/Cmd，或按着它们按键：多半是切程序、回桌面等系统快捷键（Alt+Tab、Cmd+Tab、Win+D），
            // 关闭面板，键照常交给系统；Shift 是输入的一部分，不关闭
            InputEvent::KeyDown(vk)
                if matches!(matcher::modifier_class(vk), Some(0x11 | 0x12 | 0x5B)) || self.host.held_modifiers().iter().any(|m| *m != 0x10) =>
            {
                (false, None)
            }
            InputEvent::KeyDown(vk) => {
                let mut picked = None;
                let keep = match (vk, mousetroke_core::panel::typed_char(vk)) {
                    // Esc：有输入时先清空，再按才关闭
                    (0x1B, _) => s.view.clear_query(),
                    (0x08, _) => {
                        s.view.backspace();
                        true
                    }
                    (0x26 | 0x28, _) => {
                        s.view.move_selection(if vk == 0x26 { -1 } else { 1 });
                        true
                    }
                    (0x0D, _) => match s.view.selected {
                        Some(Row::Entry(i)) => {
                            picked = Some(i);
                            false
                        }
                        Some(row) => {
                            Self::open_row(&mut s.view, row);
                            true
                        }
                        None => true,
                    },
                    (_, Some(c)) => {
                        s.view.push_char(c);
                        true
                    }
                    _ => {
                        self.panel = Some(s);
                        return None;
                    }
                };
                // 接住的键，抬起和按着不放的自动重复也吞掉
                if !self.swallowed_keys.contains(&vk) {
                    self.swallowed_keys.push(vk);
                }
                if let Some(i) = picked {
                    self.host.hide_panel();
                    self.pick(s, i);
                    return Some(Verdict::Swallow);
                }
                if keep {
                    self.host.show_panel(&s.view);
                }
                (keep, Some(Verdict::Swallow))
            }
            InputEvent::KeyUp(vk) => {
                s.held_before.retain(|k| *k != vk);
                (true, None)
            }
            _ => (true, None),
        };
        if keep {
            self.panel = Some(s);
        } else {
            self.host.hide_panel();
        }
        verdict
    }

    /// 点击或 Enter 组标题、“还有 N 个”：展开或收起整组。
    fn open_row(view: &mut Panel, row: Row) {
        match row {
            Row::Header(g) => view.toggle_group(g),
            Row::More(g) => view.expand_group(g),
            Row::Entry(_) | Row::Empty => {}
        }
    }

    /// 点中面板上的第 i 个手势：在打开列表时的目标上执行它的动作。
    fn pick(&mut self, s: PanelSession, i: usize) {
        let entry = s.view.entry(i);
        crate::log!("手势列表选中: {}", entry.name);
        if let Some(action) = self.prepare_action(entry.action.clone(), s.target.clone(), s.vars.clone(), s.pos) {
            self.host.execute(action, s.target, s.vars, s.pos);
        }
    }

    fn active_scopes(&self) -> Vec<&Scope> {
        let t = self.target.as_ref();
        matcher::resolve_scopes(&self.cfg, t.is_some_and(|t| t.is_desktop), t.and_then(|t| t.exe.as_deref()))
    }

    fn scope_name(&self) -> String {
        self.active_scopes().first().map(|s| s.name.clone()).unwrap_or_default()
    }
}

// ---------------------------------------------------------------- 变量与执行

/// 手势轨迹的外框（屏幕坐标，含右下边界），供“自定义截图”按手势范围选区，也可在命令里用。
fn insert_path_bounds(vars: &mut Vars, path: &[(f64, f64)]) {
    let Some(&(x, y)) = path.first() else { return };
    let (l, t, r, b) = path.iter().fold((x, y, x, y), |(l, t, r, b), &(x, y)| (l.min(x), t.min(y), r.max(x), b.max(y)));
    for (name, v) in [("MS_GESTURE_LEFT", l), ("MS_GESTURE_TOP", t), ("MS_GESTURE_RIGHT", r), ("MS_GESTURE_BOTTOM", b)] {
        vars.insert(name.into(), (v.round() as i64).to_string());
    }
}

impl Engine {
    /// 手势开始时构建变量上下文（惰性变量在执行时再取）。
    fn build_vars(&self, x: i32, y: i32) -> Vars {
        let mut v = Vars::new();
        if let Some(t) = &self.target {
            v.insert("MS_PID".into(), t.pid.to_string());
            if let Some(exe) = &t.exe {
                v.insert("MS_EXE".into(), exe.clone());
                v.insert("MS_APP_NAME".into(), matcher::file_name(exe).to_string());
            }
            v.insert("MS_WID".into(), t.wid.to_string());
            v.insert("MS_WIN_NAME".into(), self.host.window_title(t.wid));
        }
        v.insert("MS_MOUSE_X".into(), x.to_string());
        v.insert("MS_MOUSE_Y".into(), y.to_string());
        let (_, _, _, vh) = self.overlay.virtual_rect();
        v.insert("MS_MOUSE_Y_FLIP".into(), (vh - y).to_string());
        // 手势始终作用于鼠标下的窗口；保留变量供旧脚本读取。
        v.insert("MS_TARGET_MODE".into(), "UnderCursor".into());
        v
    }
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
