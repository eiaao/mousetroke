//! 主进程：守护、KWin 桥、Wayland 与各工作线程的结果都汇到一个主循环，引擎只在这里运行。
use std::cell::{Cell, RefCell};
use std::os::fd::RawFd;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mousetroke_core::i18n::{keys, t};
use mousetroke_core::keymap::evdev_to_vk;
use mousetroke_core::matcher;
use mousetroke_core::menu::{Menu, Node, Outcome};
use mousetroke_core::panel::{Panel, MARGIN};
use mousetroke_core::schema::{Action, Config, MouseButton};
use mousetroke_core::vars::Vars;
use mousetroke_engine::{push_toast, Canvas, Engine, Host, InputEvent, Reload, Target, Verdict};

use crate::actions::{Job, Request, Runner};
use crate::guard::{Button, Client, FromGuard, Inject, Notice};
use crate::kwin::{self, Bridge, Event, Handedness, Screen, Window};
use crate::overlay::{Handle, Input, Overlay};
use crate::popup::{self, Look, View};
use crate::session::{Guarded, Port, Session};
use crate::text::{self, Mask};
use crate::tray::{self, State};
use crate::{log, presence, setup, system, update};

/// 标签中心在工作区高度的位置，与 Windows 相同。
const LABEL_Y: f64 = 0.8;
/// 有手势或提示时提示计时的节奏；空闲时只有每秒一次的配置检查。
const TOAST_TICK: Duration = Duration::from_millis(250);
const CONFIG_TICK: Duration = Duration::from_secs(1);
/// 最近一次活动后保持提示计时这么久（引擎在空闲 3 秒后归还内存）。
const ACTIVE: Duration = Duration::from_secs(5);
/// 插上鼠标后等 KWin 载入它的设置再读。
const HANDEDNESS_DELAY: Duration = Duration::from_secs(1);
/// 菜单关闭后等 KWin 把焦点还给原窗口的上限，之后才销毁浮层窗口。
const REFOCUS_TIMEOUT: Duration = Duration::from_millis(250);

enum Message {
    Kwin(Event),
    Label(Mask),
    Handedness(Handedness),
    Request(Request),
    /// 托盘菜单。
    Command(&'static str),
    /// 用户切走或切回，见 [`presence::watch`]。
    Present(bool),
    /// 动作线程做完一件事，可能有提示要显示。
    Done,
    /// 浮层绘制线程的结果，编号见 [`Popup::session`] 和 [`Popup::waiting`]。
    Popup(u32, popup::Reply),
}

fn menu_look(engine: &Engine) -> Look {
    let s = &engine.config().settings;
    Look { style: mousetroke_core::menu_style::style(&s.menu_style), metrics: s.menu_size.metrics() }
}

/// 弹出菜单，以及选中的动作要用的目标和变量。
struct OpenMenu {
    menu: Menu,
    context: Context,
}

struct Context {
    target: Option<Target>,
    vars: Vars,
    pos: (i32, i32),
}

/// 菜单和手势列表共用的浮层；同一时间只有一个打开着。
struct Popup {
    painter: Sender<(u32, popup::Request)>,
    /// 每次关闭加一，丢弃关闭后才画好的内容。
    session: u32,
    open: bool,
    screen: Option<Screen>,
    /// 内容变了，要重画。
    changed: bool,
    pointer: (f64, f64),
    /// 按着的键。
    keys: Vec<u16>,
    repeat: Option<(u16, Instant)>,
    /// 已关闭，正等 KWin 收回焦点；最迟到这时销毁窗口。
    closing: Option<Instant>,
    /// 等文字宽度量好就打开的菜单与它的编号；编号不符的结果属于已作废的请求。
    waiting: Option<(u32, Context)>,
    requests: u32,
}

/// 从工作线程唤醒主循环。
#[derive(Clone)]
struct Mailbox {
    sender: Sender<Message>,
    wake: RawFd,
}

impl Mailbox {
    fn send(&self, message: Message) {
        let _ = self.sender.send(message);
        // 安全：eventfd 在进程存续期间一直打开；写入 8 字节的计数。
        unsafe { libc::write(self.wake, (&1u64 as *const u64).cast(), 8) };
    }
}

/// 引擎查询的环境，由主循环更新。
struct Shared {
    overlay: Rc<RefCell<Overlay>>,
    /// 最近一次按下时光标下的窗口与前台窗口。
    under: RefCell<Option<Window>>,
    active: RefCell<Option<Window>>,
    /// 引擎取作目标的窗口的标题；组合手势途中 `under` 会换成别的窗口。
    title: RefCell<String>,
    cursor: Cell<(i32, i32)>,
    /// 引擎要求补发的键；true = 单击，false = 只按下。
    replays: RefCell<Vec<(MouseButton, bool)>>,
    /// 打开着的手势列表面板，以及它有没有变化。
    panel: RefCell<Option<Panel>>,
    panel_changed: Cell<bool>,
    jobs: Sender<Job>,
    scripts: RefCell<crate::lua::Ticket>,
}

struct LinuxHost(Rc<Shared>);

impl Host for LinuxHost {
    fn screens(&self) -> Vec<mousetroke_core::edge::ScreenRect> {
        self.0.overlay.borrow().screens().iter().map(|s| (s.x as i32, s.y as i32, s.width as i32, s.height as i32)).collect()
    }
    fn external_corners(&self) -> bool {
        true
    }
    fn held_modifiers(&self) -> Vec<u16> {
        self.0.overlay.borrow().held_modifiers()
    }
    fn target_at(&self, _x: i32, _y: i32) -> Target {
        let none = Target { wid: 0, pid: 0, exe: None, is_desktop: false, class: String::new(), keep_focus: false };
        let under = self.0.under.borrow();
        self.0.title.replace(under.as_ref().map(|w| w.title.clone()).unwrap_or_default());
        under.as_ref().map_or(none, Window::target)
    }
    fn ignore_target(&self, target: &Target) -> bool {
        // 面板、托盘弹窗等都属于 plasmashell；各程序打开的菜单也放行，与 Windows 一致；光标下没有窗口时也不拦
        target.wid == 0 || (!target.is_desktop && target.class == "plasmashell") || self.0.under.borrow().as_ref().is_some_and(|w| w.panel)
    }
    fn is_settings_target(&self, target: &Target) -> bool {
        target.exe.as_deref() == Some("mousetroke-settings")
    }
    fn window_title(&self, _wid: usize) -> String {
        self.0.title.borrow().clone()
    }
    fn fullscreen_target(&self) -> Option<Target> {
        self.0.active.borrow().as_ref().filter(|w| w.fullscreen && !w.desktop && w.class != "plasmashell").map(Window::target)
    }
    fn replay(&self, btn: MouseButton, click: bool) {
        self.0.replays.borrow_mut().push((btn, click));
    }
    fn execute(&self, action: Action, target: Option<Target>, vars: Vars, pos: (i32, i32)) {
        let _ = self.0.jobs.send(Job { action, target, vars, pos, ticket: self.0.scripts.borrow().clone() });
    }
    fn release_then_execute(&self, action: Option<Action>, target: Option<Target>, vars: Vars, pos: (i32, i32), _btn: MouseButton) {
        // 守护已经转发了抬起
        if let Some(action) = action {
            self.execute(action, target, vars, pos);
        }
    }
    fn label_anchor(&self, x: i32, y: i32) -> (i32, i32) {
        self.0.overlay.borrow().screen_at(x, y).map_or((x, y - 40), |s| {
            let [left, top, width, height] = s.work;
            ((left + width / 2.0) as i32, (top + height * LABEL_Y) as i32)
        })
    }
    fn panel_area(&self, x: i32, y: i32) -> mousetroke_core::panel::Area {
        let overlay = self.0.overlay.borrow();
        let ([x, y, w, h], scale) = overlay.screen_at(x, y).map_or(([0.0, 0.0, 1.0, 1.0], 1.0), |s| (s.work, s.scale));
        mousetroke_core::panel::Area { work: (x as i32, y as i32, w as i32, h as i32), unit: 1.0, scale: scale as f32 }
    }
    fn show_panel(&self, panel: &Panel) {
        self.0.panel.replace(Some(panel.clone()));
        self.0.panel_changed.set(true);
    }
    fn hide_panel(&self) {
        self.0.panel.replace(None);
    }
    fn new_canvas(&self, color: &str, width: f64) -> Option<Box<dyn Canvas>> {
        Some(Box::new(Handle::new(self.0.overlay.clone(), color, width)))
    }
    fn shape_sample(&self, encoded: Vec<i32>) {
        mousetroke_engine::log::shape_sample(encoded);
    }
    fn local_now(&self) -> Option<mousetroke_core::action_datetime::LocalDateTime> {
        Some(system::local_now())
    }
    fn cursor_pos(&self) -> (i32, i32) {
        self.0.cursor.get()
    }
    fn system_langs(&self) -> Vec<String> {
        system::languages()
    }
    fn refresh_texts(&self) {}
    fn trim_memory(&self) {
        // 安全：只归还分配器里空闲的内存。
        unsafe { libc::malloc_trim(0) };
    }
}

/// 物理键与引擎看到的键互换：左手习惯的鼠标，物理右键才是主键。
fn swap(button: MouseButton, handedness: Handedness) -> MouseButton {
    match (handedness, button) {
        (Handedness::Left, MouseButton::Left) => MouseButton::Right,
        (Handedness::Left, MouseButton::Right) => MouseButton::Left,
        _ => button,
    }
}

/// 哪些物理键按下时需要守护报告。`popup` 表示菜单或手势列表打开着，点别处要关闭它。
fn watch_mask(config: &Config, paused: bool, handedness: Handedness, popup: bool) -> u32 {
    if paused {
        return 0;
    }
    // 从其他平台带来的、无法完成的组合不能拦下鼠标键
    let mut config = config.clone();
    for scope in &mut config.scopes {
        scope.bindings.retain(|b| mousetroke_core::caps::linux_pattern(&b.pattern));
    }
    let mut buttons = matcher::trigger_buttons(&config);
    if popup || matcher::left_key_bindings(&config) {
        buttons.push(MouseButton::Left);
    }
    if handedness == Handedness::Mixed {
        // 分不清是哪个鼠标按的：两个主键都不能拦
        buttons.retain(|b| !matches!(b, MouseButton::Left | MouseButton::Right));
    }
    buttons.into_iter().fold(0, |mask, b| mask | Button::from_engine(swap(b, handedness)).bit())
}

/// 会话的出口：守护、桥与引擎。
struct Outlet<'a> {
    guard: &'a mut Client,
    bridge: &'a Bridge,
    engine: &'a mut Engine,
    shared: &'a Shared,
    menu: &'a mut Option<OpenMenu>,
    waiting: &'a mut Option<(u32, Context)>,
}

impl Port for Outlet<'_> {
    fn begin(&mut self, number: u32) {
        self.bridge.begin(number);
    }
    fn end(&mut self, number: u32) {
        self.bridge.end(number);
    }
    fn verdict(&mut self, seq: u32, swallow: bool) {
        self.guard.verdict(seq, swallow);
    }
    fn engine(&mut self, event: InputEvent) -> Verdict {
        if let InputEvent::MouseDown { x, y, .. } = event {
            let on_panel = self.shared.panel.borrow().as_ref().is_some_and(|p| p.contains(x, y));
            if on_panel || self.menu.as_ref().is_some_and(|m| m.menu.contains((x as f64, y as f64))) {
                return Verdict::Pass; // 浮层窗口自己会收到
            }
            *self.menu = None;
            *self.waiting = None;
        }
        self.engine.handle(event)
    }
    fn cancel(&mut self) {
        self.engine.cancel_capture();
        // 取消不清“按住左键”的记录；引擎在左键按下时会先清掉它，光标下没有窗口就不会重新开始
        self.shared.under.replace(None);
        self.engine.handle(InputEvent::MouseDown { btn: MouseButton::Left, x: 0, y: 0 });
    }
}

struct App {
    config_path: PathBuf,
    guard: Client,
    bridge: Bridge,
    engine: Engine,
    session: Session,
    shared: Rc<Shared>,
    mailbox: Mailbox,
    activated: Sender<(u32, Option<bool>)>,
    handedness: Handedness,
    read_handedness_at: Option<Instant>,
    active_until: Instant,
    next_toast: Instant,
    next_config: Instant,
    menu: Option<OpenMenu>,
    popup: Popup,
    capture: Option<Arc<AtomicBool>>,
    /// 设置程序上报的录制画布。
    canvas: Option<[f64; 6]>,
    tray: Sender<(State, Option<String>)>,
    /// 托盘菜单里提示的新版本。
    update: Option<String>,
    needs_permission: bool,
    /// 紧急释放或守护放弃之后，要用户恢复。
    released: bool,
    buttons_held: bool,
    /// KWin 脚本已就绪。
    ready: bool,
    locked: bool,
    /// 前台是别的用户或登录界面。
    away: bool,
    /// 见 [`Runner`]。
    input_allowed: Arc<AtomicBool>,
    quit: bool,
}

/// 运行主程序，直到收到退出命令或信号；已在运行时只打开设置。`guard_args` 是启动输入守护的参数。
pub fn run(config_path: PathBuf, guard_args: &[&str]) -> Result<(), String> {
    let text_error = |e: &dyn std::fmt::Display| e.to_string();
    let signals = signal_fd().map_err(|e| text_error(&e))?; // 先于任何线程，连接 D-Bus 也会开线程
    if forward("Settings", "")? {
        return Ok(());
    }
    // 安全：创建新的描述符，保持到进程结束。
    let wake = unsafe { libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK) };
    if wake < 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let (sender, inbox) = channel();
    let mailbox = Mailbox { sender, wake };
    let to_main = mailbox.clone();
    let bridge = Bridge::start(move |event| to_main.send(Message::Kwin(event))).map_err(|e| text_error(&e))?;
    if let Err(e) = mousetroke_engine::log::init(system::log_path(), system::timestamp) {
        eprintln!("mousetroke: {e}");
    }
    let (config, problem) = Config::load_or_init(&config_path, system::installed)?;
    if let Some(problem) = &problem {
        log!("{problem}");
    }
    let to_main = mailbox.clone();
    let text = text::spawn(move |mask| to_main.send(Message::Label(mask))).map_err(|e| text_error(&e))?;
    let keymap = Arc::new(Mutex::new(String::new()));
    let (activated, results) = channel();
    let (to_main, after) = (mailbox.clone(), mailbox.clone());
    let input_allowed = Arc::new(AtomicBool::new(true));
    let modifiers = Arc::default();
    let jobs = Runner::new(bridge.clone(), keymap.clone(), results, input_allowed.clone(), Arc::clone(&modifiers))
        .spawn(move |r| to_main.send(Message::Request(r)), move || after.send(Message::Done))
        .map_err(|e| text_error(&e))?;
    let to_main = mailbox.clone();
    let painter = popup::spawn(move |session, reply| to_main.send(Message::Popup(session, reply))).map_err(|e| text_error(&e))?;
    let shared = Rc::new(Shared {
        overlay: Rc::new(RefCell::new(Overlay::new(text, keymap, modifiers))),
        under: RefCell::default(),
        active: RefCell::default(),
        title: RefCell::default(),
        cursor: Cell::default(),
        replays: RefCell::default(),
        panel: RefCell::default(),
        panel_changed: Cell::default(),
        jobs,
        scripts: RefCell::default(),
    });
    let engine = Engine::new(config, Some(config_path.clone()), Box::new(LinuxHost(shared.clone()))).ok_or("engine failed to start")?;
    if problem.is_some() {
        push_toast(t(keys::TRAY_RELOAD_FAILED).into(), 3000);
    }
    let settings = &engine.config().settings;
    update::start_automatic(config_path.clone(), settings.update_check, settings.update_notify);
    let needs_permission = setup::missing();
    let to_main = mailbox.clone();
    let state = if needs_permission { State::NeedsPermission } else { State::Running };
    let tray = tray::spawn(state, move |c| to_main.send(Message::Command(c))).map_err(|e| text_error(&e))?;
    if needs_permission {
        setup::notify();
    }
    let to_main = mailbox.clone();
    presence::watch(move |present| to_main.send(Message::Present(present))).map_err(|e| text_error(&e))?;
    let program = std::env::current_exe().map_err(|e| text_error(&e))?;
    let now = Instant::now();
    let mut app = App {
        config_path,
        guard: Client::new(program, guard_args),
        bridge,
        engine,
        session: Session::default(),
        shared,
        mailbox,
        activated,
        handedness: Handedness::Right,
        read_handedness_at: None,
        active_until: now + ACTIVE,
        next_toast: now,
        next_config: now + CONFIG_TICK,
        menu: None,
        capture: None,
        popup: Popup { painter, session: 0, open: false, screen: None, changed: false, pointer: (0.0, 0.0), keys: Vec::new(), repeat: None, closing: None, waiting: None, requests: 0 },
        canvas: None,
        tray,
        update: None,
        needs_permission,
        released: false,
        buttons_held: false,
        ready: false,
        locked: false,
        away: false,
        input_allowed,
        quit: false,
    };
    app.update_watch();
    log!("Mousetroke 已启动");
    app.run(&inbox, signals);
    app.shared.scripts.borrow().shutdown();
    log!("Mousetroke 退出");
    app.bridge.unload();
    drop(app);
    setup::dismiss();
    mousetroke_engine::log::shutdown();
    Ok(())
}

impl App {
    fn run(&mut self, inbox: &Receiver<Message>, signals: RawFd) {
        let mut wayland = false;
        while !self.quit {
            let mut now = Instant::now();
            while let Ok(message) = inbox.try_recv() {
                self.message(message, now);
            }
            let mut notices = Vec::new();
            let guard = self.guard.poll(now, &mut notices);
            for notice in notices {
                self.notice(notice, now);
            }
            self.session_step(|s, port| s.tick(now, port));
            now = Instant::now();
            let timers = self.timers(now);
            let mut overlay = self.shared.overlay.borrow_mut().pump(wayland, now);
            if self.popup_step(now) {
                overlay = self.shared.overlay.borrow_mut().pump(false, now);
            }
            let keep_alive = self.bridge.keep_alive(now);
            let next = [guard, self.session.deadline(), overlay, Some(keep_alive), Some(timers), self.read_handedness_at, self.popup_deadline()].into_iter().flatten().min().unwrap_or(timers);
            let overlay_fd = self.shared.overlay.borrow().fd();
            let ready = wait([Some(self.mailbox.wake), self.guard.fd(), overlay_fd, Some(signals)], next.saturating_duration_since(Instant::now()));
            if ready[0] {
                let mut count = [0u8; 8];
                // 安全：eventfd 每次读出 8 字节。
                unsafe { libc::read(self.mailbox.wake, count.as_mut_ptr().cast(), 8) };
            }
            wayland = ready[2];
            self.quit |= ready[3];
        }
    }

    /// 到期的定时工作；返回下次的时刻。
    fn timers(&mut self, now: Instant) -> Instant {
        if self.shared.overlay.borrow().fade_due(now) {
            self.engine.overlay_tick();
        }
        // 停住几秒后提示计时已放慢，取消手势要另外按时叫醒
        if now >= self.next_toast || self.engine.stall_deadline().is_some_and(|at| now >= at) {
            self.engine.toast_tick();
            self.next_toast = now + if now < self.active_until { TOAST_TICK } else { CONFIG_TICK };
        }
        if now >= self.next_config {
            self.next_config = now + CONFIG_TICK;
            self.poll_config();
            self.poll_update();
        }
        if self.read_handedness_at.take_if(|at| now >= *at).is_some() {
            let (bridge, mailbox) = (self.bridge.clone(), self.mailbox.clone());
            std::thread::spawn(move || match bridge.handedness() {
                Ok(h) => mailbox.send(Message::Handedness(h)),
                Err(e) => log!("读取鼠标左手习惯失败: {e}"),
            });
        }
        let next = self.next_toast.min(self.next_config);
        self.engine.stall_deadline().map_or(next, |at| next.min(at))
    }

    /// 有手势或提示：立即并在随后几秒里保持提示计时。
    fn wake_toasts(&mut self, now: Instant) {
        self.active_until = now + ACTIVE;
        self.next_toast = self.next_toast.min(now + TOAST_TICK);
    }

    fn poll_config(&mut self) {
        match self.engine.poll_config() {
            Some(Reload::Applied { scopes, bindings, quiet, .. }) => {
                log!("配置已更新: scopes={scopes}, bindings={bindings}");
                self.update_watch();
                self.update_tray(); // 界面语言可能变了
                let settings = &self.engine.config().settings;
                update::set_automatic(settings.update_check, settings.update_notify);
                if !quiet {
                    self.toast(t(keys::TOAST_CONFIG_UPDATED), 1200);
                }
            }
            Some(Reload::Failed(e)) => {
                log!("配置更新失败: {e}");
                self.toast(t(keys::TRAY_RELOAD_FAILED), 3000);
            }
            None => {}
        }
    }

    /// 更新线程的结果：发通知、更新托盘菜单。
    fn poll_update(&mut self) {
        if let Some((version, ack)) = update::take_notice() {
            let mailbox = self.mailbox.clone();
            update::notify(self.config_path.clone(), version, ack, move || mailbox.send(Message::Command("Update")));
        }
        let pending = update::pending();
        if pending != self.update {
            self.update = pending;
            self.update_tray();
        }
    }

    fn toast(&mut self, text: &str, duration_ms: u64) {
        push_toast(text.into(), duration_ms);
        self.engine.toast_tick();
        self.wake_toasts(Instant::now());
    }

    fn update_watch(&mut self) {
        if self.ready {
            self.bridge.corners(!self.engine.is_paused() && !self.popup.open && !matcher::edge_triggers(self.engine.config()).is_empty());
        }
        self.guard.set_watch(watch_mask(self.engine.config(), self.engine.is_paused(), self.handedness, self.popup.open));
    }

    /// 锁屏时手势不能执行动作，与 KWin 不在时一样把鼠标交还给桌面。
    fn update_grab(&mut self) {
        let on = self.ready && !self.locked;
        self.guard.set_grab(on);
        self.update_input();
        if !on {
            self.close_popup();
            self.session_step(|s, port| s.reset(port));
        }
    }

    fn capturing(&self) -> bool {
        self.capture.as_ref().is_some_and(|live| live.load(Ordering::Acquire))
    }

    fn update_input(&self) {
        let allowed = self.ready && !self.locked && !self.away && !self.released;
        if !allowed {
            if let Some(live) = &self.capture { live.store(false, Ordering::Release); }
        }
        self.input_allowed.store(allowed, Ordering::Release);
        self.shared.scripts.borrow_mut().update(allowed);
    }

    fn update_tray(&self) {
        let state = match (self.needs_permission, self.released || self.engine.is_paused()) {
            (true, _) => State::NeedsPermission,
            (_, true) => State::Paused,
            _ => State::Running,
        };
        let _ = self.tray.send((state, self.update.clone()));
    }

    /// 让会话处理一件事，再把引擎要求补发的键交给守护。
    fn session_step(&mut self, step: impl FnOnce(&mut Session, &mut Outlet)) {
        let mut outlet = Outlet { guard: &mut self.guard, bridge: &self.bridge, engine: &mut self.engine, shared: &self.shared, menu: &mut self.menu, waiting: &mut self.popup.waiting };
        step(&mut self.session, &mut outlet);
        for (button, click) in self.shared.replays.take() {
            outlet.guard.inject(Button::from_engine(swap(button, self.handedness)), if click { Inject::Click } else { Inject::Down });
            if !click {
                self.session.handed_back(&mut outlet);
            }
        }
        self.shared.cursor.set(self.session.cursor());
    }

    /// 处理浮层收到的输入，再让浮层窗口与内容一致。返回是否可能有要提交给 Wayland 的变化。
    fn popup_step(&mut self, now: Instant) -> bool {
        let inputs = self.shared.overlay.borrow_mut().popup().map(|d| d.take_inputs()).unwrap_or_default();
        let active = !inputs.is_empty() || self.popup.open || self.popup.closing.is_some();
        for input in inputs {
            self.popup_input(input, now);
        }
        if let Some((vk, _)) = self.popup.repeat.filter(|(_, at)| now >= *at) {
            let rate = self.shared.overlay.borrow_mut().popup().map_or(0, |d| d.repeat().1).max(1);
            self.popup.repeat = Some((vk, now + Duration::from_millis(1000 / rate as u64)));
            self.popup_key(vk);
        }
        if let Some(open) = &mut self.menu {
            let outcome = open.menu.tick(now);
            self.menu_outcome(outcome);
        }
        self.sync_popup(now);
        active || self.popup.open
    }

    fn popup_deadline(&self) -> Option<Instant> {
        let hover = self.menu.as_ref().and_then(|m| m.menu.deadline());
        [hover, self.popup.repeat.map(|r| r.1), self.popup.closing].into_iter().flatten().min()
    }

    fn popup_input(&mut self, input: Input, now: Instant) {
        match input {
            Input::Move(x, y) => self.popup.pointer = (x, y),
            // 正在关闭的窗口失焦是意料之中的，不能取消随后要打开的菜单
            Input::Leave if self.popup.closing.is_some() => return,
            Input::Leave => return self.close_popup(),
            Input::Key(code, down) => {
                let Some(vk) = evdev_to_vk(code) else { return };
                self.popup.keys.retain(|k| *k != vk);
                self.popup.repeat = None;
                if down && self.popup.open {
                    self.popup.keys.push(vk);
                    let (delay, rate) = self.shared.overlay.borrow_mut().popup().map_or((0, 0), |d| d.repeat());
                    // 回车和空格是确认，按住也只算一次
                    let repeats = rate > 0 && !matches!(vk, 0x0D | 0x20) && matcher::modifier_class(vk).is_none();
                    self.popup.repeat = repeats.then(|| (vk, now + Duration::from_millis(delay.into())));
                    self.popup_key(vk);
                } else if !down {
                    self.engine.handle(InputEvent::KeyUp(vk));
                }
                return;
            }
            _ => {}
        }
        let at = self.popup.pointer;
        let (x, y) = (at.0 as i32, at.1 as i32);
        if let Some(OpenMenu { menu, .. }) = &mut self.menu {
            let outcome = match input {
                Input::Move(..) => menu.moved(at, now),
                Input::Out => menu.moved((f64::MIN, f64::MIN), now),
                Input::Button(MouseButton::Left | MouseButton::Right, down) => menu.button(at, down),
                Input::Wheel(rows) => menu.wheel(at, rows, now),
                _ => Outcome::None,
            };
            self.menu_outcome(outcome);
        } else if self.shared.panel.borrow().is_some() {
            let event = match input {
                Input::Move(..) => InputEvent::MouseMove { x, y },
                Input::Button(btn, true) => InputEvent::MouseDown { btn, x, y },
                Input::Button(btn, false) => InputEvent::MouseUp { btn, x, y },
                Input::Wheel(rows) => InputEvent::Wheel(rows),
                _ => return,
            };
            self.shared.cursor.set((x, y));
            self.engine.handle(event);
        }
    }

    fn popup_key(&mut self, vk: u16) {
        if let Some(open) = &mut self.menu {
            let outcome = open.menu.key(vk);
            self.menu_outcome(outcome);
        } else if self.shared.panel.borrow().is_some() {
            self.engine.handle(InputEvent::KeyDown(vk));
        }
    }

    fn menu_outcome(&mut self, outcome: Outcome) {
        match outcome {
            Outcome::None => {}
            Outcome::Redraw => self.popup.changed = true,
            Outcome::Close => self.menu = None,
            Outcome::Pick(action) => {
                let Some(OpenMenu { context: Context { target, vars, pos }, .. }) = self.menu.take() else { return };
                self.popup.repeat = None; // 可能换成手势列表，按着的键不能接着作用于它
                // 与引擎触发手势时一样：引擎自己处理的动作交给它，桌面上跳过窗口操作
                if mousetroke_engine::is_engine_action(&action) {
                    self.shared.cursor.set((self.popup.pointer.0 as i32, self.popup.pointer.1 as i32));
                    self.engine.run_engine_action(&action, target, vars, pos);
                } else if target.as_ref().is_some_and(|t| t.is_desktop) && mousetroke_core::action_geometry::skipped_on_desktop(&action) {
                    log!("桌面上跳过窗口操作、退出与结束程序");
                } else {
                    let _ = self.shared.jobs.send(Job { action, target, vars, pos, ticket: self.shared.scripts.borrow().clone() });
                }
            }
        }
    }

    fn close_popup(&mut self) {
        self.menu = None;
        self.popup.waiting = None;
        self.engine.close_panel();
    }

    /// 内容变了就重画；内容没了就先把焦点还给原窗口，再销毁浮层窗口。
    fn sync_popup(&mut self, now: Instant) {
        let open = self.menu.is_some() || self.shared.panel.borrow().is_some();
        let mut overlay = self.shared.overlay.borrow_mut();
        if open && (std::mem::take(&mut self.popup.changed) | self.shared.panel_changed.take()) {
            let (view, (x, y)) = match (&self.menu, &*self.shared.panel.borrow()) {
                (Some(OpenMenu { menu, .. }), _) => {
                    let cards = menu.cards();
                    let at = (cards[0].x as i32, cards[0].y as i32);
                    (View::Menu(cards, menu_look(&self.engine)), at)
                }
                (None, Some(panel)) => (View::Panel(Box::new(panel.clone())), (panel.origin.0 + MARGIN as i32, panel.origin.1 + MARGIN as i32)),
                (None, None) => return,
            };
            self.popup.screen = overlay.screen_at(x, y).cloned();
            let scale = self.popup.screen.as_ref().map_or(1.0, |s| s.scale);
            let _ = self.popup.painter.send((self.popup.session, popup::Request::Draw { view, scale, fresh: !self.popup.open }));
        }
        let was_open = std::mem::replace(&mut self.popup.open, open);
        if let Some(display) = overlay.popup() {
            if was_open && !open {
                self.popup.session = self.popup.session.wrapping_add(1);
                if let (true, Some(screen)) = (display.popup_focused(), &self.popup.screen) {
                    display.show_popup(screen, Vec::new());
                    if let Some(window) = &*self.shared.active.borrow() {
                        self.bridge.refocus(window.wid());
                    }
                }
                self.popup.closing = Some(now + REFOCUS_TIMEOUT);
            }
            // 关闭途中又打开新的：用新窗口，旧窗口的焦点变化与它无关
            if self.popup.closing.take_if(|at| open || now >= *at || !display.popup_focused()).is_some() {
                display.drop_popup();
            }
        }
        drop(overlay);
        if was_open != open {
            if !open {
                self.popup.repeat = None;
                for vk in std::mem::take(&mut self.popup.keys) {
                    self.engine.handle(InputEvent::KeyUp(vk));
                }
                // 选中的动作可能有提示要显示
                self.engine.toast_tick();
                self.wake_toasts(now);
            }
            self.update_watch();
        }
    }

    fn notice(&mut self, notice: Notice, now: Instant) {
        let engine_button = |button: Button| button.to_engine().map(|b| swap(b, self.handedness));
        let event = match notice {
            Notice::Guard(FromGuard::Down { seq, button }) => engine_button(button).map(|button| Guarded::Down { seq, button }),
            Notice::Guard(FromGuard::Up(button)) => engine_button(button).map(Guarded::Up),
            Notice::Guard(FromGuard::Wheel { seq, horizontal, delta }) => Some(Guarded::Wheel { seq, horizontal, delta }),
            Notice::Guard(FromGuard::ButtonsHeld(held)) => {
                self.buttons_held = held;
                None
            }
            Notice::Guard(FromGuard::Reset) => {
                self.buttons_held = false;
                self.shared.scripts.borrow_mut().update(false);
                self.update_input();
                if !self.session.idle() {
                    log!("守护已放行（KWin 答复超时，或鼠标、守护有变化），取消进行中的手势");
                }
                self.session_step(|s, port| s.reset(port));
                None
            }
            Notice::Guard(FromGuard::Mice(n)) => {
                log!("已接管 {n} 个鼠标");
                self.check_permission();
                self.read_handedness_at = Some(now + HANDEDNESS_DELAY);
                None
            }
            Notice::Guard(FromGuard::Exiting(_) | FromGuard::Pong) => None,
            Notice::Emergency => {
                log!("同时按住左右键，已释放鼠标");
                self.released = true;
                self.update_input();
                self.close_popup();
                self.update_tray();
                self.toast(t(keys::OVERLAY_MOUSE_RELEASED), 6000);
                None
            }
            Notice::GaveUp => {
                log!("输入守护多次异常退出，手势已停用");
                self.released = true;
                self.update_input();
                self.close_popup();
                self.update_tray();
                if !self.needs_permission {
                    self.toast(t(keys::OVERLAY_MOUSE_UNAVAILABLE), 6000);
                }
                None
            }
        };
        // 框选、滚动和右键取消只交给浮层，不能再触发另一条手势。
        if self.capturing() && self.session.idle() {
            if let Some(Guarded::Down { seq, .. } | Guarded::Wheel { seq, .. }) = event {
                self.guard.verdict(seq, false);
            }
            return;
        }
        if self.handedness == Handedness::Mixed {
            // 组合手势进行中，守护对所有键都会询问；主键照样不能拦
            match event {
                Some(Guarded::Down { seq, button: MouseButton::Left | MouseButton::Right }) => return self.guard.verdict(seq, false),
                Some(Guarded::Up(MouseButton::Left | MouseButton::Right)) => return,
                _ => {}
            }
        }
        if let Some(event) = event {
            self.wake_toasts(now);
            self.session_step(|s, port| s.guarded(event, now, port));
        }
    }

    fn message(&mut self, message: Message, now: Instant) {
        match message {
            Message::Kwin(event) => self.kwin(event, now),
            Message::Label(mask) => self.shared.overlay.borrow_mut().label_ready(mask),
            Message::Handedness(handedness) => {
                if handedness != self.handedness {
                    log!("鼠标左手习惯: {handedness:?}");
                    self.session_step(|s, port| s.reset(port));
                    self.handedness = handedness;
                    self.update_watch();
                }
            }
            Message::Request(request) => self.request(request),
            Message::Command(command) => self.command(command, ""),
            Message::Present(present) => {
                if present == self.away {
                    log!("{}", if present { "用户已切回" } else { "用户已切走，停止读取鼠标" });
                    self.away = !present;
                    self.update_input();
                    self.guard.set_present(present);
                    self.session_step(|s, port| s.reset(port));
                }
            }
            Message::Popup(number, popup::Reply::Measured(node)) => {
                let Some((_, context)) = self.popup.waiting.take_if(|w| w.0 == number) else { return };
                let Some(work) = self.shared.overlay.borrow().screen_at(context.pos.0, context.pos.1).map(|s| s.work) else { return };
                self.popup.pointer = (context.pos.0 as f64, context.pos.1 as f64); // 指针可能一直不进菜单
                self.menu = Some(OpenMenu { menu: Menu::new(node, menu_look(&self.engine).metrics, (context.pos.0 as f64, context.pos.1 as f64), work), context });
                self.popup.changed = true;
            }
            Message::Popup(session, popup::Reply::Drawn(cards)) => {
                if let (true, Some(screen)) = (session == self.popup.session && self.popup.open, &self.popup.screen) {
                    if let Some(display) = self.shared.overlay.borrow_mut().popup() {
                        display.show_popup(screen, cards);
                    }
                }
            }
            Message::Done => {
                self.engine.toast_tick();
                self.wake_toasts(now);
            }
        }
    }

    fn request(&mut self, request: Request) {
        match request {
            Request::Script(ticket, request) => {
                if ticket.valid() { self.request(*request); }
            }
            Request::SetPaused(value) => {
                if self.engine.is_paused() != value { self.request(Request::TogglePause); }
            }
            Request::TogglePause => {
                if !self.engine.is_paused() {
                    // 暂停后引擎不再处理松开，先清掉进行中的手势和“按住左键”的记录
                    self.session_step(|session, port| session.reset(port));
                }
                self.engine.toggle_paused();
                log!("手势暂停状态: {}", self.engine.is_paused());
                self.update_watch();
                self.update_tray();
            }
            Request::Capture(action, vars, pos) => {
                if !self.input_allowed.load(Ordering::Acquire) || self.capturing() { return; }
                self.close_popup();
                let mut overlay = self.shared.overlay.borrow_mut();
                let Some(screen) = overlay.screen_at(pos.0, pos.1).cloned() else { return };
                overlay.clear();
                overlay.pump(false, Instant::now());
                let live = Arc::new(AtomicBool::new(true));
                self.capture = Some(live.clone());
                let desk = overlay.virtual_rect();
                let mailbox = self.mailbox.clone();
                std::thread::spawn(move || {
                    crate::ocr::run(action, vars, screen, desk, live.clone());
                    live.store(false, Ordering::Release);
                    mailbox.send(Message::Done);
                });
            }
            Request::Settings => self.open_settings(false),
            Request::Menu { items, target, vars, pos } => {
                if self.input_allowed.load(Ordering::Relaxed) && !items.is_empty() {
                    self.close_popup();
                    self.popup.requests = self.popup.requests.wrapping_add(1);
                    self.popup.waiting = Some((self.popup.requests, Context { target, vars, pos }));
                    let _ = self.popup.painter.send((self.popup.requests, popup::Request::Measure(Node::new(items), menu_look(&self.engine).metrics)));
                }
            }
        }
    }

    fn open_settings(&mut self, about: bool) {
        if !system::open_settings(&self.config_path, about) {
            self.toast(t(keys::OVERLAY_SETTINGS_MISSING), 4000);
        }
    }

    fn kwin(&mut self, event: Event, now: Instant) {
        match event {
            Event::Ready => {
                log!("KWin 已就绪");
                self.shared.overlay.borrow_mut().connect();
                self.ready = true;
                self.update_watch();
                self.update_grab();
                self.read_handedness_at = Some(now);
            }
            Event::Lost => {
                log!("KWin 已退出，停止接管鼠标");
                self.ready = false;
                self.update_grab();
                self.shared.overlay.borrow_mut().disconnect();
            }
            Event::Locked(locked) => {
                if locked != self.locked {
                    log!("{}", if locked { "已锁屏，停止接管鼠标" } else { "已解锁" });
                    self.locked = locked;
                    self.update_grab();
                }
            }
            Event::Screens(screens) => {
                if self.shared.overlay.borrow().screens() != screens {
                    self.close_popup();
                    self.shared.overlay.borrow_mut().set_screens(screens);
                    self.engine.on_display_change();
                }
            }
            Event::Corner { x, y, under, active } => {
                if !self.input_allowed.load(Ordering::Acquire) || self.capturing() || self.buttons_held || !self.session.idle() || self.popup.open { return; }
                self.shared.under.replace(under);
                self.shared.active.replace(active);
                self.shared.cursor.set((x, y));
                self.engine.settled_corner(x, y);
                self.wake_toasts(now);
            }
            Event::Begin { number, x, y, under, active } => {
                let canvas = self.canvas.zip(under.as_ref()).map(|(canvas, window)| canvas_on_screen(canvas, window));
                self.engine.set_settings_canvas(canvas);
                self.shared.under.replace(under);
                // 点着浮层时前台是浮层自己，仍记着原来的窗口
                if active.as_ref().is_none_or(|w| w.pid != std::process::id()) {
                    self.shared.active.replace(active);
                }
                let hold = Duration::from_millis(self.engine.config().settings.drag_timeout_ms as u64);
                self.session_step(|s, port| s.begun(number, (x, y), hold, now, port));
            }
            Event::Cursor { x, y } => self.session_step(|s, port| s.moved((x, y), port)),
            Event::End { number, x, y } => self.session_step(|s, port| s.ended(number, (x, y), now, port)),
            Event::Activated { number, switched } => drop(self.activated.send((number, switched))),
            Event::Control { command, argument } => self.command(&command, &argument),
        }
    }

    /// 托盘、设置程序或另一次运行 `mousetroke` 发来的命令。
    fn command(&mut self, command: &str, argument: &str) {
        match command {
            "Resume" => {
                self.guard.resume();
                self.guard.set_present(!self.away); // 切走时收到的，等切回再启动
                self.released = false;
                self.update_input();
                self.check_permission();
                if self.engine.is_paused() {
                    self.request(Request::TogglePause);
                }
                self.update_tray();
            }
            "Pause" => self.request(Request::TogglePause),
            "Settings" => self.open_settings(false),
            "Update" => self.open_settings(true),
            "Permission" => setup::notify(),
            "Canvas" => self.canvas = parse_canvas(argument),
            "Quit" => self.quit = true,
            _ => log!("未知命令 {command}"),
        }
    }

    /// 权限有变化时更新托盘；刚发现缺权限（例如插上另一个鼠标）时提示一次。
    fn check_permission(&mut self) {
        if self.away {
            return; // 权限跟着前台用户走，切走后没有是正常的
        }
        let missing = setup::missing();
        if missing != self.needs_permission {
            self.needs_permission = missing;
            self.update_tray();
            if missing {
                setup::notify();
            } else {
                std::thread::spawn(setup::dismiss);
            }
        }
    }
}

/// 把命令交给正在运行的主程序；没有在运行时返回 false。
pub fn forward(command: &str, argument: &str) -> Result<bool, String> {
    kwin::forward(command, argument).map_err(|e| e.to_string())
}

/// 画布在页面里的位置与页面大小：`x y 宽 高 页面宽 页面高`；空文本表示没有画布。
fn parse_canvas(text: &str) -> Option<[f64; 6]> {
    let values: Vec<f64> = text.split(' ').filter_map(|v| v.parse().ok()).collect();
    values.try_into().ok()
}

/// Wayland 程序不知道自己在屏幕上的位置，由 KWin 的窗口外框推算：页面占满外框的底部，上方是标题栏。
fn canvas_on_screen([x, y, width, height, page_width, page_height]: [f64; 6], window: &Window) -> (i32, i32, i32, i32) {
    let left = window.x + (window.width - page_width) / 2.0 + x;
    let top = window.y + window.height - page_height + y;
    (left as i32, top as i32, (left + width) as i32, (top + height) as i32)
}

/// 退出信号改由主循环读取，退出前能卸载 KWin 脚本。
fn signal_fd() -> std::io::Result<RawFd> {
    // 安全：信号集由 sigemptyset 初始化；描述符保持到进程结束。
    let fd = unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        for signal in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
            libc::sigaddset(&mut set, signal);
        }
        libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
        libc::signalfd(-1, &set, libc::SFD_CLOEXEC | libc::SFD_NONBLOCK)
    };
    if fd < 0 { Err(std::io::Error::last_os_error()) } else { Ok(fd) }
}

/// 等到任一描述符可读或超时；返回各自是否可读（含断开）。
fn wait<const N: usize>(fds: [Option<RawFd>; N], timeout: Duration) -> [bool; N] {
    let mut polled = fds.map(|fd| libc::pollfd { fd: fd.unwrap_or(-1), events: libc::POLLIN, revents: 0 });
    let timeout = libc::timespec { tv_sec: timeout.as_secs() as _, tv_nsec: timeout.subsec_nanos() as _ };
    // 安全：数组与长度一致；负的描述符会被忽略。被信号打断时按超时处理，下一轮重新等待。
    let n = unsafe { libc::ppoll(polled.as_mut_ptr(), N as _, &timeout, std::ptr::null()) };
    polled.map(|p| n > 0 && p.revents != 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mousetroke_core::caps::Platform;
    use mousetroke_core::schema::{PatternKey, Step};

    /// 主键按下永远不能等裁决，左手习惯的鼠标也一样。
    #[test]
    fn primary_button_is_never_watched_by_default() {
        let config = Config::builtin_for(Platform::Linux);
        let bit = |b: MouseButton| Button::from_engine(b).bit();
        let (left, right) = (bit(MouseButton::Left), bit(MouseButton::Right));
        let mask = |h| watch_mask(&config, false, h, false) & (left | right);
        assert_eq!(mask(Handedness::Right), right);
        assert_eq!(mask(Handedness::Left), left);
        assert_eq!(mask(Handedness::Mixed), 0);
        assert_eq!(watch_mask(&config, true, Handedness::Right, false), 0);
        // 从 Windows 带来的“中键 + 键盘”完成不了，中键要留给程序
        let mut config = config;
        let mut binding = config.scopes[0].bindings[0].clone();
        binding.pattern = vec![Step::Press { key: PatternKey::Mouse(MouseButton::Middle) }, Step::Press { key: PatternKey::Keyboard(0x41) }];
        config.scopes.iter_mut().for_each(|s| s.bindings.clear());
        config.scopes[0].bindings.push(binding);
        assert_eq!(watch_mask(&config, false, Handedness::Right, false), 0);
        config.scopes[0].bindings[0].pattern[1] = Step::Press { key: PatternKey::Keyboard(0x11) };
        assert_eq!(watch_mask(&config, false, Handedness::Right, false), bit(MouseButton::Middle));
    }
}
