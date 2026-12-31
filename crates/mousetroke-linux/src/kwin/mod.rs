//! KWin 脚本桥：光标坐标、窗口和屏幕布局都来自 KWin，坐标为全局逻辑坐标。
//!
//! 平时不推送移动。[`Bridge::begin`] 取回光标与其下的窗口并开始推送，[`Bridge::end`] 停止并取回最后位置；
//! 两者带的序号原样返回，用来分辨是哪一次的答复。
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mousetroke_engine::Target;
use serde::Deserialize;
use zbus::blocking::{Connection, MessageIterator};
use zbus::message::Type;
use zbus::Message;

use crate::identity;

const KWIN: &str = "org.kde.KWin";
const SCRIPTING: &str = "org.kde.kwin.Scripting";
const PLUGIN: &str = "mousetroke";
/// 锁屏由 KWin 自己提供。
const LOCKER: &str = "org.freedesktop.ScreenSaver";
/// 主程序占用的总线名：保证只运行一份，再次运行 `mousetroke` 时据此转交命令。
const APP: &str = "org.mousetroke.Mousetroke";
const APP_PATH: &str = "/app";
/// 挂起的调用在 KWin 那边 25 秒超时，且超时后不再回调，必须提前答复。
const KEEP_ALIVE: Duration = Duration::from_secs(15);
const QUERY_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Window {
    /// KWin 的窗口 UUID。
    pub id: String,
    pub pid: u32,
    pub class: String,
    pub desktop_file: String,
    pub title: String,
    pub desktop: bool,
    /// 任务栏等面板。
    pub panel: bool,
    pub fullscreen: bool,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Window {
    /// UUID 的前 64 位，用作引擎的窗口标识。
    pub fn wid(&self) -> usize {
        window_id(&self.id)
    }

    pub fn target(&self) -> Target {
        Target {
            wid: self.wid(),
            pid: self.pid,
            exe: identity::app_identity(&self.desktop_file, &self.class, identity::exe_of(self.pid).as_deref()),
            is_desktop: self.desktop,
            class: self.class.clone(),
            keep_focus: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Screen {
    pub name: String,
    pub scale: f64,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// 除去面板的工作区 (x, y, w, h)。
    pub work: [f64; 4],
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// 脚本已就绪；KWin 重启后会再次出现。
    Ready,
    /// KWin 退出或脚本失效：应停止独占鼠标，直到再次 [`Event::Ready`]。
    Lost,
    /// 锁屏或解锁；每次 [`Event::Ready`] 之前也会报告一次。
    Locked(bool),
    Screens(Vec<Screen>),
    /// `under` 是光标下的窗口，`active` 是前台窗口。
    Begin { number: u32, x: i32, y: i32, under: Option<Window>, active: Option<Window> },
    Corner { x: i32, y: i32, under: Option<Window>, active: Option<Window> },
    Cursor { x: i32, y: i32 },
    End { number: u32, x: i32, y: i32 },
    /// [`Bridge::activate`]、[`Bridge::activate_app`] 的结果；None = 窗口已不在，或切换不过去。
    Activated { number: u32, switched: Option<bool> },
    /// 设置程序或另一次运行 `mousetroke` 转交的命令。
    Control { command: String, argument: String },
}

/// 物理左右键是否对调（KDE 按每个鼠标保存“左手习惯”，在虚拟鼠标之后才生效）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handedness {
    Right,
    Left,
    /// 几个鼠标设置不同。
    Mixed,
}

/// 主程序是否在运行。
pub fn app_running() -> bool {
    let running = || -> zbus::Result<bool> { bus(&Connection::session()?, "NameHasOwner", APP)?.body().deserialize() };
    running().unwrap_or(false)
}

/// 把命令交给正在运行的主程序；没有在运行时返回 false。
pub fn forward(command: &str, argument: &str) -> zbus::Result<bool> {
    match Connection::session()?.call_method(Some(APP), APP_PATH, Some(APP), command, &(argument,)) {
        Ok(_) => Ok(true),
        Err(zbus::Error::MethodError(name, _, _)) if name.as_str() == "org.freedesktop.DBus.Error.ServiceUnknown" => Ok(false),
        Err(e) => Err(e),
    }
}

fn bus(connection: &Connection, method: &str, argument: &str) -> zbus::Result<Message> {
    connection.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), method, &(argument,))
}

fn scripting<B: serde::Serialize + zbus::zvariant::DynamicType>(connection: &Connection, method: &str, body: &B) -> zbus::Result<Message> {
    connection.call_method(Some(KWIN), "/Scripting", Some(SCRIPTING), method, body)
}

/// 载入并启动脚本；`@SERVICE@` 换成 `service`，脚本据此把结果发回来。
fn load_script(calls: &Connection, plugin: &str, text: &str, service: &Connection) -> Result<(), String> {
    let service = service.unique_name().map(|n| n.to_string()).unwrap_or_default();
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).ok_or("XDG_RUNTIME_DIR is not set")?.join("mousetroke");
    let path = dir.join(format!("{plugin}.js"));
    std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, text.replace("@SERVICE@", &service))).map_err(|e| e.to_string())?;
    // 上次异常退出可能留下旧脚本
    scripting(calls, "unloadScript", &(plugin,)).map_err(|e| e.to_string())?;
    let id: i32 = scripting(calls, "loadScript", &(path.to_string_lossy(), plugin)).and_then(|m| m.body().deserialize()).map_err(|e| e.to_string())?;
    if id < 0 {
        return Err("previous script is still loaded".into());
    }
    // 不能用 /Scripting/Script{id} 的 run：编号取自当前脚本个数，别的脚本卸载过就会重号，运行到别人的脚本上。
    // start 启动所有尚未运行的脚本，已在运行的不受影响
    scripting(calls, "start", &()).map_err(|e| e.to_string())?;
    Ok(())
}

/// 在 KWin 里运行一小段脚本，取得它用 `reply(文字)` 送回的结果。供设置程序使用，不依赖主程序在运行。
pub fn query(script: &str) -> Result<String, String> {
    named_query("mousetroke-query", script)
}

pub(crate) fn named_query(plugin: &str, script: &str) -> Result<String, String> {
    // 脚本按名称加载，同时查询会互相卸载
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let connect = || Connection::session().map_err(|e| e.to_string());
    let (inbox, calls) = (connect()?, connect()?);
    let owner: String = bus(&calls, "GetNameOwner", KWIN).and_then(|m| m.body().deserialize()).map_err(|e| e.to_string())?;
    let messages = MessageIterator::from(&inbox);
    let (tx, rx) = std::sync::mpsc::channel();
    let answers = inbox.clone();
    std::thread::spawn(move || {
        for message in messages.flatten() {
            let header = message.header();
            if header.message_type() == Type::MethodCall && header.sender().is_some_and(|s| s.as_str() == owner) {
                let _ = answers.reply(&header, &());
                let _ = tx.send(message.body().deserialize::<String>().unwrap_or_default());
                return;
            }
        }
    });
    let text = format!("const reply = (text) => callDBus(\"@SERVICE@\", \"/kwin\", \"org.mousetroke.KWin\", \"Reply\", text);\n{script}");
    let result = load_script(&calls, plugin, &text, &inbox).and_then(|()| rx.recv_timeout(QUERY_TIMEOUT).map_err(|e| e.to_string()));
    let _ = scripting(&calls, "unloadScript", &(plugin,));
    let _ = inbox.close(); // 没有答复时让接收线程结束
    result
}

/// 让用户点选一个窗口（KWin 自带的十字光标），返回窗口属性；按 Esc 取消时为 None。
pub fn pick_window() -> zbus::Result<Option<std::collections::HashMap<String, String>>> {
    use zbus::zvariant::OwnedValue;
    let reply = match Connection::session()?.call_method(Some(KWIN), "/KWin", Some("org.kde.KWin"), "queryWindowInfo", &()) {
        Err(zbus::Error::MethodError(name, _, _)) if name.as_str() == "org.kde.KWin.Error.UserCancel" => return Ok(None),
        reply => reply?,
    };
    let info: std::collections::HashMap<String, OwnedValue> = reply.body().deserialize()?;
    let text = |v: &OwnedValue| v.downcast_ref::<String>().or_else(|_| v.downcast_ref::<i32>().map(|n| n.to_string())).ok();
    Ok(Some(info.iter().filter_map(|(k, v)| Some((k.clone(), text(v)?))).collect()))
}

#[derive(Default)]
struct Reverse {
    /// 脚本挂起的 Wait 调用及到达时刻。
    waiting: Option<(Message, Instant)>,
    /// 脚本还没重新挂起时先排队。
    queued: Vec<String>,
}

#[derive(Clone)]
pub struct Bridge {
    /// 只收 KWin 的调用并答复。
    connection: Connection,
    /// 主动发起的调用走另一条连接：接收线程自己也会发起调用，答复若挤进它没空处理的接收队列，会互相等待。
    calls: Connection,
    reverse: Arc<Mutex<Reverse>>,
}

impl Bridge {
    /// 连接会话总线并加载脚本。`notify` 在桥的线程里按到达顺序调用，须快速返回。
    pub fn start(notify: impl FnMut(Event) + Send + 'static) -> zbus::Result<Self> {
        let bridge = Self { connection: Connection::session()?, calls: Connection::session()?, reverse: Default::default() };
        let messages = MessageIterator::from(&bridge.connection);
        let rule = format!("type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='{KWIN}'");
        bridge.connection.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "AddMatch", &(&rule,))?;
        let rule = format!("type='signal',interface='{LOCKER}',member='ActiveChanged'");
        bridge.connection.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "AddMatch", &(&rule,))?;
        // 4 = 不排队；答复 1 = 已取得
        let claim = bridge.connection.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "RequestName", &(APP, 4u32))?;
        if claim.body().deserialize::<u32>()? != 1 {
            return Err(zbus::Error::NameTaken);
        }
        let worker = bridge.clone();
        std::thread::Builder::new().name("kwin".into()).spawn(move || worker.run(messages, notify)).map_err(|e| zbus::Error::InputOutput(e.into()))?;
        Ok(bridge)
    }

    pub fn corners(&self, enabled: bool) {
        self.command(format!("corners:{}:{}", if enabled { mousetroke_core::edge::CORNER_PX } else { 0 }, mousetroke_engine::EDGE_DWELL.as_millis()));
    }

    pub fn begin(&self, number: u32) {
        self.command(format!("begin:{number}"));
    }

    pub fn end(&self, number: u32) {
        self.command(format!("end:{number}"));
    }

    /// 把窗口切到前台，结果由 [`Event::Activated`] 送回。`wid` 见 [`Window::wid`]。
    pub fn activate(&self, number: u32, wid: usize) {
        self.command(format!("activate:{number}:{wid:016x}"));
    }

    /// 把 `identity`（.desktop 文件名或窗口类名）最近用过的窗口切到前台；没有窗口时结果为 None。
    pub fn activate_app(&self, number: u32, identity: &str) {
        self.command(format!("activate_app:{number}:{}", mousetroke_core::vars::url_encode(identity)));
    }

    /// 菜单或手势列表关闭前，把焦点还给原来的窗口；用户已点到别处时不动。
    /// 不还的话 KWin 会自己挑一个，多屏时不一定是原来那个。
    pub fn refocus(&self, wid: usize) {
        self.command(format!("refocus:{}:{wid:016x}", std::process::id()));
    }

    /// 使用和 Plasma 亮度键相同的显示器集合和屏显。
    pub fn brightness(&self, ratio: f64) -> zbus::Result<bool> {
        const SERVICE: &str = "org.kde.ScreenBrightness";
        let proxy = zbus::blocking::Proxy::new(&self.calls, SERVICE, "/org/kde/ScreenBrightness", SERVICE)?;
        let displays: Vec<String> = proxy.get_property("DisplaysDBusNames")?;
        if displays.is_empty() { return Ok(false); }
        proxy.call_method("AdjustBrightnessRatio", &(ratio, 0u32))?;
        Ok(true)
    }

    /// 显示 Plasma 的音量提示。没有 Plasma 时不显示，不算出错。
    pub fn volume_osd(&self, microphone: bool, percent: i32) {
        let method = if microphone { "microphoneVolumeChanged" } else { "volumeChanged" };
        let _ = self.calls.call_method(Some("org.kde.plasmashell"), "/org/kde/osdService", Some("org.kde.osdService"), method, &(percent,));
    }

    /// `operation` 是 kwin.js 里 `operations` 的名称。
    pub fn window(&self, operation: &str, wid: usize) {
        self.command(format!("window:{operation}:{wid:016x}"));
    }

    /// 读取各个鼠标的“左手习惯”。会等 KWin 答复，不要在主循环里调用。
    pub fn handedness(&self) -> zbus::Result<Handedness> {
        use std::collections::HashMap;
        use zbus::zvariant::OwnedValue;
        const MANAGER: &str = "/org/kde/KWin/InputDevice";
        let properties = |path: String, interface: &str| -> zbus::Result<HashMap<String, OwnedValue>> {
            self.calls.call_method(Some(KWIN), path, Some("org.freedesktop.DBus.Properties"), "GetAll", &(interface,))?.body().deserialize()
        };
        let names = properties(MANAGER.into(), "org.kde.KWin.InputDeviceManager")?.remove("devicesSysNames").and_then(|v| Vec::<String>::try_from(v).ok()).unwrap_or_default();
        let (mut left, mut right) = (false, false);
        for name in names {
            // 枚举之后可能刚好拔出
            let Ok(device) = properties(format!("{MANAGER}/{name}"), "org.kde.KWin.InputDevice") else { continue };
            let on = |key: &str| device.get(key).and_then(|v| bool::try_from(v).ok()).unwrap_or(false);
            if on("pointer") && !on("touchpad") && !on("keyboard") && on("supportsLeftHanded") {
                *if on("leftHanded") { &mut left } else { &mut right } = true;
            }
        }
        Ok(match (left, right) {
            (true, true) => Handedness::Mixed,
            (true, false) => Handedness::Left,
            _ => Handedness::Right,
        })
    }

    /// 生效的键盘布局在键盘映射里的序号；取不到时为 0。
    pub fn keyboard_layout(&self) -> u32 {
        let reply = self.calls.call_method(Some("org.kde.keyboard"), "/Layouts", Some("org.kde.KeyboardLayouts"), "getLayout", &());
        reply.ok().and_then(|m| m.body().deserialize().ok()).unwrap_or(0)
    }

    /// 定期调用以维持反向通道；返回下次最迟何时再调用。
    pub fn keep_alive(&self, now: Instant) -> Instant {
        let mut reverse = self.reverse.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((message, since)) = reverse.waiting.take() {
            if now < since + KEEP_ALIVE {
                reverse.waiting = Some((message, since));
                return since + KEEP_ALIVE;
            }
            self.reply(&message, &"keep");
        }
        now + KEEP_ALIVE
    }

    /// 退出前卸载脚本。
    pub fn unload(&self) {
        let _ = scripting(&self.calls, "unloadScript", &(PLUGIN,));
    }

    fn command(&self, name: String) {
        let mut reverse = self.reverse.lock().unwrap_or_else(|e| e.into_inner());
        match reverse.waiting.take() {
            Some((message, _)) => self.reply(&message, &name),
            None => reverse.queued.push(name),
        }
    }

    fn reply<B: serde::Serialize + zbus::zvariant::DynamicType>(&self, call: &Message, body: &B) {
        if let Err(e) = self.connection.reply(&call.header(), body) {
            crate::log!("答复 KWin 失败: {e}");
        }
    }

    fn owner(&self) -> Option<String> {
        bus(&self.calls, "GetNameOwner", KWIN).ok()?.body().deserialize::<String>().ok()
    }

    fn locked(&self) -> bool {
        let reply = self.calls.call_method(Some(KWIN), "/ScreenSaver", Some(LOCKER), "GetActive", &());
        reply.ok().and_then(|m| m.body().deserialize().ok()).unwrap_or(false)
    }

    fn load(&self) -> Result<(), String> {
        load_script(&self.calls, PLUGIN, include_str!("../../assets/kwin.js"), &self.connection)
    }

    /// KWin 刚启动时脚本接口可能还没准备好，短暂重试。
    fn load_with_retry(&self) -> Option<String> {
        *self.reverse.lock().unwrap_or_else(|e| e.into_inner()) = Reverse::default();
        let mut error = String::new();
        for _ in 0..25 {
            let owner = self.owner()?;
            match self.load() {
                Ok(()) => return Some(owner),
                Err(e) => error = e,
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        crate::log!("加载 KWin 脚本失败: {error}");
        None
    }

    fn run(self, messages: MessageIterator, mut notify: impl FnMut(Event)) {
        let mut owner = self.load_with_retry();
        let mut ready = false;
        for message in messages {
            let Ok(message) = message else { break };
            let header = message.header();
            let member = header.member().map(|m| m.to_string()).unwrap_or_default();
            let sender = header.sender().map(|s| s.to_string());
            if header.message_type() == Type::Signal && member == "NameOwnerChanged" && sender.as_deref() == Some("org.freedesktop.DBus") {
                let Ok((name, _, new)) = message.body().deserialize::<(String, String, String)>() else { continue };
                if name == KWIN && owner.as_deref() != Some(&new) {
                    if std::mem::take(&mut ready) {
                        notify(Event::Lost);
                    }
                    owner = if new.is_empty() { None } else { self.load_with_retry() };
                }
                continue;
            }
            if header.message_type() == Type::Signal && member == "ActiveChanged" && sender == owner {
                if let Ok(locked) = message.body().deserialize() {
                    notify(Event::Locked(locked));
                }
                continue;
            }
            if header.message_type() == Type::MethodCall && header.path().is_some_and(|p| p.as_str() == APP_PATH) {
                self.reply(&message, &());
                notify(Event::Control { command: member, argument: message.body().deserialize().unwrap_or_default() });
                continue;
            }
            // 只接受 KWin 自己的调用，避免其他程序伪造光标或窗口
            if header.message_type() != Type::MethodCall || sender != owner {
                continue;
            }
            if member == "Wait" {
                let mut reverse = self.reverse.lock().unwrap_or_else(|e| e.into_inner());
                if reverse.queued.is_empty() {
                    reverse.waiting = Some((message.clone(), Instant::now()));
                } else {
                    let names = std::mem::take(&mut reverse.queued).join(" ");
                    self.reply(&message, &names);
                }
                drop(reverse);
                if !std::mem::replace(&mut ready, true) {
                    notify(Event::Locked(self.locked()));
                    notify(Event::Ready);
                }
                continue;
            }
            // 不答复的话 KWin 会为每个调用保留 25 秒的等待记录
            self.reply(&message, &());
            match parse(&member, &message) {
                Some(event) => notify(event),
                None => crate::log!("无法解析 KWin 消息 {member}"),
            }
        }
        if ready {
            notify(Event::Lost);
        }
    }
}

fn parse(member: &str, message: &Message) -> Option<Event> {
    let body = message.body();
    let point = |text: &str| {
        let (x, y) = text.split_once(' ')?;
        Some((x.parse().ok()?, y.parse().ok()?))
    };
    let numbered = |text: &str| {
        let (number, at) = text.split_once(' ')?;
        let (x, y) = point(at)?;
        Some((number.parse().ok()?, x, y))
    };
    let window = |text: &str| if text.is_empty() { Some(None) } else { serde_json::from_str(text).ok().map(Some) };
    if member == "Begin" || member == "Corner" {
        let (at, under, active) = body.deserialize::<(String, String, String)>().ok()?;
        if member == "Corner" {
            let (x, y) = point(&at)?;
            return Some(Event::Corner { x, y, under: window(&under)?, active: window(&active)? });
        }
        let (number, x, y) = numbered(&at)?;
        return Some(Event::Begin { number, x, y, under: window(&under)?, active: window(&active)? });
    }
    let text = body.deserialize::<String>().ok()?;
    Some(match member {
        "Cursor" => point(&text).map(|(x, y)| Event::Cursor { x, y })?,
        "End" => numbered(&text).map(|(number, x, y)| Event::End { number, x, y })?,
        "Activated" => {
            let (number, result): (_, i32) = text.split_once(' ').and_then(|(n, r)| Some((n.parse().ok()?, r.parse().ok()?)))?;
            Event::Activated { number, switched: (result >= 0).then_some(result == 1) }
        }
        "Screens" => Event::Screens(serde_json::from_str(&text).ok()?),
        _ => return None,
    })
}

/// 只列出普通窗口、对话框和工具窗口，包括最小化的窗口。脚本参数不含来自用户的字符串。
#[derive(Deserialize)]
pub(crate) struct AppWindow {
    pub id: String,
    pub pid: u32,
    pub class: String,
    pub desktop: String,
    pub title: String,
    pub state: String,
}

impl AppWindow {
    pub fn wid(&self) -> usize {
        window_id(&self.id)
    }
}

fn window_id(id: &str) -> usize {
    let hex: String = id.chars().filter(char::is_ascii_hexdigit).take(16).collect();
    usize::from_str_radix(&hex, 16).unwrap_or(0)
}

pub(crate) fn windows(plugin: &str) -> Result<Vec<AppWindow>, String> {
    let data = named_query(plugin, r#"
        reply(JSON.stringify(workspace.stackingOrder.filter(w => w.normalWindow || w.dialog || w.utility).reverse().map(w => ({
            id: String(w.internalId), pid: Math.max(0, w.pid), class: String(w.resourceClass),
            desktop: String(w.desktopFileName), title: w.caption,
            state: w.minimized ? "min" : w.fullScreen ? "fullscreen" : w.maximizeMode === 3 ? "max" : "normal"
        }))));
    "#)?;
    serde_json::from_str(&data).map_err(|e| e.to_string())
}
