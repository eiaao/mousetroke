//! 动作执行：单独的线程，按触发顺序逐个执行。
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mousetroke_core::action_geometry::layout_target_allowed;
use mousetroke_core::caps::{action_supported, Platform};
use mousetroke_core::i18n::{self, keys, t};
use mousetroke_core::keyseq;
use mousetroke_core::matcher::file_name;
use mousetroke_core::presets::native::{LayoutOp, LevelChange, NativeAction, PreparedAction};
use mousetroke_core::schema::{Action, IfRunning, MenuItem, WindowOpKind};
use mousetroke_core::vars::{self, Vars};
use mousetroke_engine::{prepare_action, push_toast, report_action_failure, Target};

use crate::audio::{self, Device};
use crate::keyboard::{Keyboard, Layout};
use crate::kwin::Bridge;
use crate::{clipboard, launch, system, typing};

/// 等 KWin 把窗口切到前台的上限。
const ACTIVATE_TIMEOUT: Duration = Duration::from_millis(500);
/// 刚切换过来的程序准备好接收按键的时间，与 Windows 相同。
const ACTIVATE_SETTLE: Duration = Duration::from_millis(30);

/// 粘贴后等目标程序取走内容的时间，与动作参数的默认值相同。
const PASTE_DELAY_MS: u32 = 150;

pub struct Job {
    pub ticket: crate::lua::Ticket,
    pub action: Action,
    pub target: Option<Target>,
    pub vars: Vars,
    pub pos: (i32, i32),
}

/// 需要主循环做的动作。
pub enum Request {
    Script(crate::lua::Ticket, Box<Request>),
    Capture(NativeAction, Vars, (i32, i32)),
    TogglePause,
    SetPaused(bool),
    Settings,
    /// 弹出菜单；选中的动作带着同样的目标和变量执行。
    Menu { items: Vec<MenuItem>, target: Option<Target>, vars: Vars, pos: (i32, i32) },
}

pub struct Runner {
    pub bridge: Bridge,
    pub keymap: Arc<Mutex<String>>,
    /// [`crate::kwin::Event::Activated`] 的内容。
    pub activated: Receiver<(u32, Option<bool>)>,
    /// 桌面归当前用户使用。锁屏或切走用户后为 false：延时的按键不能落到锁屏界面或别的用户那里。
    input_allowed: Arc<AtomicBool>,
    modifiers: Arc<AtomicU8>,
    keyboard: Option<Keyboard>,
    lua: Option<std::sync::mpsc::SyncSender<crate::lua::Script>>,
    number: u32,
}

impl Runner {
    pub fn new(bridge: Bridge, keymap: Arc<Mutex<String>>, activated: Receiver<(u32, Option<bool>)>, input_allowed: Arc<AtomicBool>, modifiers: Arc<AtomicU8>) -> Self {
        Self { bridge, keymap, activated, input_allowed, modifiers, keyboard: None, lua: None, number: 0 }
    }

    /// 启动执行线程。`request` 在该线程里调用；每个动作之后调用一次 `done`，好让提示及时显示。
    pub fn spawn(mut self, request: impl Fn(Request) + Send + Clone + 'static, done: impl Fn() + Send + Clone + 'static) -> std::io::Result<Sender<Job>> {
        let (tx, rx) = channel::<Job>();
        // 提前建好：KWin 认出新键盘要一点时间，第一次动作才建会丢掉按键
        self.open_keyboard();
        self.lua = Some(crate::lua::spawn(request.clone(), done.clone())?);
        std::thread::Builder::new().name("actions".into()).spawn(move || {
            // 上次用的键盘映射；内容没变就不重新解析
            let mut layout = (String::new(), Layout::new("", 0));
            for job in rx {
                self.run(job, &mut layout, &request);
                done();
            }
        })?;
        Ok(tx)
    }

    fn open_keyboard(&mut self) {
        match Keyboard::open() {
            Ok(keyboard) => self.keyboard = Some(keyboard),
            Err(e) => crate::log!("创建虚拟键盘失败（检查 udev 规则）: {e}"),
        }
    }

    // Wayland 不能替用户释放物理修饰键。超时跳过，避免发出另一个快捷键。
    fn wait_for_modifiers(&self) -> bool {
        let until = Instant::now() + Duration::from_secs(1);
        while self.modifiers.load(Ordering::Relaxed) != 0 {
            if !self.input_allowed.load(Ordering::Relaxed) { return false; }
            if Instant::now() >= until {
                push_toast(t(keys::LINUX_MODIFIER_HELD).into(), 1500);
                return false;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        true
    }

    fn run(&mut self, job: Job, layout: &mut (String, Layout), request: &impl Fn(Request)) {
        let Some(action) = prepare_action(job.action, Platform::Linux, i18n::lang()) else { return };
        if matches!(&action, PreparedAction::Advanced(Action::KeySequence { .. } | Action::Lua { .. })
            | PreparedAction::Native(NativeAction::TypeText { .. } | NativeAction::DateTime { .. }))
            && !self.wait_for_modifiers()
        {
            return;
        }
        let (name, result) = match action {
            PreparedAction::Native(action @ (NativeAction::Snip { .. } | NativeAction::Ocr { .. } | NativeAction::Ask { .. })) => {
                request(Request::Capture(action, job.vars, job.pos));
                return;
            }
            PreparedAction::Native(action) => (action.id(), self.native(action, job.target, layout, request)),
            PreparedAction::Advanced(action) => self.advanced(Job { action, ..job }, layout, request),
        };
        if let Err(e) = result {
            report_action_failure(name, &e);
        }
    }

    fn native(&mut self, action: NativeAction, target: Option<Target>, layout: &mut (String, Layout), request: &impl Fn(Request)) -> Result<(), String> {
        match &action {
            NativeAction::TogglePause => request(Request::TogglePause),
            NativeAction::Settings => request(Request::Settings),
            NativeAction::Layout(op) => self.window(target, match op {
                LayoutOp::SnapLeft => "snap_left",
                LayoutOp::SnapRight => "snap_right",
                LayoutOp::Center => "center",
                LayoutOp::NextMonitor => "next_monitor",
                LayoutOp::PrevMonitor => "prev_monitor",
                LayoutOp::Maximize => "maximize",
                LayoutOp::Restore => "restore",
            }),
            NativeAction::TypeText { paste_delay_ms, .. } | NativeAction::DateTime { paste_delay_ms, .. } => {
                let text = action.formatted_text(system::local_now())?;
                if self.focus(target) && self.input_allowed.load(Ordering::Relaxed) {
                    self.insert_text(&text, *paste_delay_ms, layout)?;
                }
            }
            NativeAction::CopyPlain => match clipboard::selected_text() {
                Some(text) => clipboard::set_text(&text).map_err(|e| e.to_string())?,
                None => no_selection(),
            },
            NativeAction::AppVolume { app, change } => audio::app(app.as_deref(), *change, target.as_ref())?,
            NativeAction::SetVolume(level) => audio::change(&self.bridge, Device::Speaker, LevelChange::To(*level))?,
            NativeAction::MicVolume(change) => audio::change(&self.bridge, Device::Microphone, *change)?,
            NativeAction::DisplayOff => drop(launch::output("kscreen-doctor", &["--dpms", "off"])?),
            NativeAction::Sleep => drop(launch::output("systemctl", &["suspend"])?),
            _ => push_toast(t(keys::PRESET_STATUS_PENDING).into(), 1600),
        }
        Ok(())
    }

    fn advanced(&mut self, job: Job, layout: &mut (String, Layout), request: &impl Fn(Request)) -> (&'static str, Result<(), String>) {
        let Job { action, target, mut vars, pos, ticket } = job;
        if !action_supported(&action, Platform::Linux) {
            push_toast(t(keys::PRESET_STATUS_PENDING).into(), 1600);
            return ("", Ok(()));
        }
        match action {
            Action::WindowOp { op, .. } => {
                self.window(target, match op {
                    WindowOpKind::Minimize => "minimize",
                    WindowOpKind::ToggleMaximize => "toggle_maximize",
                    WindowOpKind::Close => "close",
                    WindowOpKind::ToggleTopmost => "toggle_topmost",
                });
                ("window_op", Ok(()))
            }
            Action::Menu { items, .. } => {
                request(Request::Menu { items, target, vars, pos });
                ("menu", Ok(()))
            }
            Action::KeySequence { keys, .. } => ("key_sequence", self.keys(&keys, target, layout)),
            Action::SystemKey { key, step } => ("system_key", self.system_key(&key, step, layout)),
            Action::Lua { code } => {
                let keymap = self.keymap.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let script = crate::lua::Script {
                    code, pos, vars, keymap, ticket,
                    wid: target.as_ref().map_or(0, |t| t.wid),
                    pid: target.as_ref().map_or(0, |t| t.pid),
                    layout: self.bridge.keyboard_layout(),
                    paused: mousetroke_engine::PAUSED.load(Ordering::Relaxed),
                };
                if self.lua.as_ref().is_none_or(|tx| tx.try_send(script).is_err()) {
                    push_toast(t(keys::LINUX_LUA_BUSY).into(), 1500);
                }
                ("lua", Ok(()))
            }
            Action::Shell { script } => {
                read_lazy_vars(&script, &mut vars);
                ("shell", launch::shell(&script, &vars).map_err(|e| e.to_string()))
            }
            Action::OpenUrl { url_template, browser, search } => {
                if !read_lazy_vars(&url_template, &mut vars) {
                    no_selection();
                    return ("", Ok(()));
                }
                ("open_url", launch::open_url(&vars::expand_url(&url_template, search, &vars), browser.as_deref()).map_err(|e| e.to_string()))
            }
            Action::LaunchApp { exe, args, if_running, .. } => {
                let args = args.unwrap_or_default();
                read_lazy_vars(&exe, &mut vars);
                read_lazy_vars(&args, &mut vars);
                let exe = vars::expand(&exe, &vars);
                // 带参数的要交给程序处理，与 Windows 一致
                if if_running == IfRunning::Activate && args.is_empty() && self.activate_app(&exe) {
                    return ("", Ok(()));
                }
                ("launch_app", launch::program(&exe, &args, &vars).map_err(|e| format!("{exe}: {e}")))
            }
            _ => ("", Ok(())),
        }
    }

    fn system_key(&mut self, key: &str, step: Option<u32>, layout: &mut (String, Layout)) -> Result<(), String> {
        let volume = step.map_or(audio::DEFAULT_STEP, |s| s.min(100) as i8);
        let press = match key.to_ascii_uppercase().as_str() {
            "VOLUME_UP" => return audio::change(&self.bridge, Device::Speaker, LevelChange::By(volume)),
            "VOLUME_DOWN" => return audio::change(&self.bridge, Device::Speaker, LevelChange::By(-volume)),
            direction @ ("BRIGHTNESS_UP" | "BRIGHTNESS_DOWN") => {
                let ratio = f64::from(step.unwrap_or(10).min(50)) / 100.0;
                if !self.bridge.brightness(if direction == "BRIGHTNESS_UP" { ratio } else { -ratio }).unwrap_or(false) {
                    push_toast(t(keys::OVERLAY_BRIGHTNESS_UNSUPPORTED).into(), 1500);
                }
                return Ok(());
            }
            "MUTE" | "VOLUME_MUTE" => return audio::change(&self.bridge, Device::Speaker, LevelChange::ToggleMute { restore: 0 }),
            "PLAY" | "PLAY_PAUSE" | "MEDIA_PLAY" | "MEDIA_PLAY_PAUSE" => "{MEDIA_PLAY_PAUSE}",
            "NEXT" | "MEDIA_NEXT" => "{MEDIA_NEXT}",
            "PREVIOUS" | "MEDIA_PREVIOUS" | "MEDIA_PREV" => "{MEDIA_PREV}",
            "STOP" | "MEDIA_STOP" => "{MEDIA_STOP}",
            _ => return Err(t(keys::PRESET_STATUS_PENDING).into()),
        };
        if !self.wait_for_modifiers() { return Ok(()); }
        self.keys(press, None, layout)
    }

    /// 逐字输入；KWin 不允许时改用剪贴板粘贴，剪贴板里的内容还原不了就不动它。
    fn insert_text(&mut self, text: &str, paste_delay_ms: u32, layout: &mut (String, Layout)) -> Result<(), String> {
        let Err(error) = typing::type_text(text, &self.input_allowed) else { return Ok(()) };
        crate::log!("不能逐字输入，改用粘贴: {error}");
        let mut pasted = Ok(());
        let borrowed = clipboard::borrow(text, || {
            pasted = self.keys("+{INSERT}", None, layout);
            // 等目标程序取走内容再还原
            std::thread::sleep(Duration::from_millis(paste_delay_ms.into()));
        });
        match borrowed {
            Ok(true) => pasted,
            Ok(false) => Err(t(keys::OVERLAY_CLIPBOARD_KEPT).into()),
            Err(e) => Err(e.to_string()),
        }
    }

    fn window(&self, target: Option<Target>, operation: &str) {
        if let Some(t) = target.filter(|t| t.wid != 0 && layout_target_allowed(Platform::Linux, t.is_desktop, &t.class, 0)) {
            self.bridge.window(operation, t.wid);
        }
    }

    fn keys(&mut self, text: &str, target: Option<Target>, layout: &mut (String, Layout)) -> Result<(), String> {
        let sequence = keyseq::parse(text, false).map_err(|e| i18n::try_t(e.key).unwrap_or(e.key).to_owned())?;
        if !self.focus(target) {
            return Ok(());
        }
        for part in sequence.actions.chunk_by(|a, b| !matches!(a, keyseq::Action::Text(_)) && !matches!(b, keyseq::Action::Text(_))) {
            if !self.input_allowed.load(Ordering::Relaxed) {
                return Ok(());
            }
            match part {
                [keyseq::Action::Text(text)] => {
                    // 逐字输入与虚拟键盘走不同的路径，先让 KWin 处理完前面的按键
                    std::thread::sleep(ACTIVATE_SETTLE);
                    self.insert_text(text, PASTE_DELAY_MS, layout)?;
                }
                keys => self.press(keys, layout)?,
            }
        }
        Ok(())
    }

    fn press(&mut self, keys: &[keyseq::Action], layout: &mut (String, Layout)) -> Result<(), String> {
        self.update_layout(layout);
        if self.keyboard.is_none() {
            self.open_keyboard();
            if self.keyboard.is_some() {
                std::thread::sleep(ACTIVATE_TIMEOUT); // 等 KWin 认出新键盘
            }
        }
        let Some(keyboard) = &mut self.keyboard else { return Err("/dev/uinput is not accessible".into()) };
        keyboard.play(keys, &layout.1, &self.input_allowed).map_err(|e| e.to_string())
    }

    /// 与 Windows 一致：按键和文字发给手势起点下的窗口。返回 false 表示窗口已关闭或切换不过去，不能再发。
    fn focus(&mut self, target: Option<Target>) -> bool {
        let Some(target) = target.filter(|t| t.wid != 0 && !t.keep_focus) else { return true };
        let focused = self.activated(|bridge, number| bridge.activate(number, target.wid));
        if !focused {
            crate::log!("目标窗口已关闭或切换不过去，不发送按键");
        }
        focused
    }

    /// 程序已有窗口时切换过去。`program` 与 [`launch::program`] 相同。
    fn activate_app(&mut self, program: &str) -> bool {
        let name = file_name(program).to_owned();
        self.activated(|bridge, number| bridge.activate_app(number, crate::desktop::identity(&name)))
    }

    fn activated(&mut self, ask: impl FnOnce(&Bridge, u32)) -> bool {
        self.number = self.number.wrapping_add(1);
        ask(&self.bridge, self.number);
        let deadline = Instant::now() + ACTIVATE_TIMEOUT;
        loop {
            match self.activated.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok((number, _)) if number != self.number => {} // 上次超时后才到的
                Ok((_, Some(switched))) => {
                    if switched {
                        std::thread::sleep(ACTIVATE_SETTLE);
                    }
                    return true;
                }
                Ok((_, None)) | Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return false,
            }
        }
    }

    fn update_layout(&self, layout: &mut (String, Layout)) {
        let active = self.bridge.keyboard_layout();
        let keymap = self.keymap.lock().unwrap_or_else(|e| e.into_inner());
        if layout.0 != *keymap {
            *layout = (keymap.clone(), Layout::new(&keymap, active));
        }
        layout.1.active = active;
    }
}

fn no_selection() {
    push_toast(t(keys::OVERLAY_NO_SELECTION).into(), 1600);
}

/// 用到时才读选中的文字与剪贴板。返回 false 表示模板要用选中的文字而没有选中。
fn read_lazy_vars(template: &str, vars: &mut Vars) -> bool {
    let mut lazy = |name: &str, read: fn() -> Option<String>| {
        !template.contains(&format!("%{name}%")) || !vars.entry(name.into()).or_insert_with(|| read().unwrap_or_default()).is_empty()
    };
    lazy("MS_CLIPBOARD_TEXT", clipboard::text);
    lazy("MS_SELECTED_TEXT", clipboard::selected_text)
}
