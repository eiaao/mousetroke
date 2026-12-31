//! 屏幕录制权限的引导。第一次用到时由系统弹提示；打开系统设置时旁边显示共用的可拖动小窗口。
//! 权限不影响其他手势，也不用重启：打开开关后重新圈一次就行。
use super::window::{add, board, clear_of, primary_height, rect, screen_of, Input, KeyPanel, LABEL_INSET};
use super::{step, tell, tell_toast, Task};
use crate::helpers::Window;
use crate::permission_helper::{self, Kind};
use crate::permissions::{app_name, open_pane, OpenedPane, RequestOutcome, ScreenRecording};
use mousetroke_core::i18n::{keys, t, tf};
use mousetroke_core::snip::Rect;
use objc2::rc::Retained;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSBox, NSButton, NSColor, NSEventType, NSFloatingWindowLevel, NSFont, NSTextField};
use objc2_core_foundation::CGSize;
use objc2_foundation::NSString;
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

/// 多久看一次系统的提示还在不在；几次之内没见到就当作不会出现；看多少次就不等了（10 分钟）。
const POLL: Duration = Duration::from_millis(500);
const LATE: usize = 6;
const GIVE_UP: usize = 1200;
/// 看到新提示关闭后，同桌面下最多再等几拍确认系统设置被带到前台；
/// 一旦期间发生切桌面，自动延长为跨桌面交接拍数，不在等待前按当时的取消状态定死。
const SETTINGS_HANDOFF_WAIT: usize = 1;
const SPACE_SWITCH_HANDOFF_WAIT: usize = 6;
/// 手动点“打开系统设置”前补申请后的总等待预算（包含探针自身耗时）。
const REGISTER_WAIT_BUDGET: Duration = Duration::from_millis(300);

const OPEN: isize = 1;
const OPEN_PREFS: isize = 2;
const PAD: f64 = 16.0;
const WIDTH: f64 = 340.0;

struct Guide {
    window: Retained<KeyPanel>,
    title: Retained<NSTextField>,
    body: Retained<NSTextField>,
    open: Retained<NSButton>,
    open_prefs: Option<Retained<NSButton>>,
}

thread_local! {
    static GUIDE: RefCell<Option<Guide>> = const { RefCell::new(None) };
    /// 本次运行里已经显示过完整的说明。
    static GUIDED: Cell<bool> = const { Cell::new(false) };
}

/// 一次录屏授权引导的令牌：收到识别请求时就确定先后序号；
/// 看到新系统提示后切桌面不作废，新的权限请求、新识别或退出时作废。
#[derive(Clone)]
pub(crate) struct Guidance(GuidanceInner);

#[derive(Clone)]
enum GuidanceInner {
    Global(u64),
    #[cfg(test)]
    Local(std::sync::Arc<std::sync::atomic::AtomicBool>),
}

impl Guidance {
    pub(crate) fn claim() -> Self {
        Self(GuidanceInner::Global(permission_helper::claim_generation()))
    }

    fn generation(&self) -> Option<u64> {
        match &self.0 {
            GuidanceInner::Global(generation) => Some(*generation),
            #[cfg(test)]
            GuidanceInner::Local(_) => None,
        }
    }

    fn is_current(&self) -> bool {
        match &self.0 {
            GuidanceInner::Global(generation) => permission_helper::is_current_generation(*generation),
            #[cfg(test)]
            GuidanceInner::Local(cancelled) => !cancelled.load(std::sync::atomic::Ordering::Acquire),
        }
    }

    #[cfg(test)]
    fn isolated() -> Self {
        Self(GuidanceInner::Local(std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false))))
    }

    #[cfg(test)]
    fn cancel(&self) {
        if let GuidanceInner::Local(cancelled) = &self.0 {
            cancelled.store(true, std::sync::atomic::Ordering::Release);
        }
    }
}

/// 引导授权用到的系统接口；测试时换成假的。
trait System: Clone + Send + 'static {
    type PendingRequest: Send + 'static;

    /// 在主线程只启动短命申请子进程，绝不在主线程等待其结束。
    fn spawn_request(&self) -> Result<Self::PendingRequest, String>;
    /// 在工作线程限时等待并回收申请子进程。
    fn wait_request(&self, pending: Self::PendingRequest) -> RequestOutcome;
    /// 仅在子进程启动失败时在主线程回退到本进程公开申请接口。
    fn request_in_process(&self);
    /// 申请引出的提示还开着。
    fn asking(&self) -> bool;
    /// 发起首次申请之前就已经开着一个 `universalAccessAuthWarn`（通常是之前未关的辅助功能提示）。
    fn had_existing_prompt(&self) -> bool;
    /// 屏幕上现在还有任意 `universalAccessAuthWarn` 窗口。
    fn any_prompt_open(&self) -> bool;
    /// 系统设置当前位于前台（仅在本次看到新系统提示后用于判断用户是否点了“打开系统设置”）。
    fn settings_frontmost(&self) -> bool;
    fn state(&self) -> Result<ScreenRecording, String>;
    /// 在主线程打开系统设置的录屏目标页，区分目标页与通用隐私页回退。
    fn open_screen_pane(&self) -> Result<OpenedPane, String>;
    /// 显示完整的说明，在主线程调用。
    fn show(&self) -> Result<(), String>;
    /// 之后再次触发且仍未授权时，显示可点击的提醒卡片（引导前往偏好设置→系统权限或直接打开系统设置）。
    fn show_reminder(&self) -> Result<(), String>;
    /// 在系统设置旁边显示共用的可拖动小窗口，在主线程调用。
    fn show_helper(&self, generation: Option<u64>) -> Result<(), String>;
    fn app_name(&self) -> String;
    fn wait(&self);
}

#[derive(Clone)]
struct Mac(Prompts);

impl System for Mac {
    type PendingRequest = std::process::Child;

    fn spawn_request(&self) -> Result<Self::PendingRequest, String> {
        ScreenRecording::spawn_request()
    }
    fn wait_request(&self, pending: Self::PendingRequest) -> RequestOutcome {
        ScreenRecording::wait_request(pending)
    }
    fn request_in_process(&self) {
        ScreenRecording::request_in_process();
    }
    fn asking(&self) -> bool {
        self.0.asking()
    }
    fn had_existing_prompt(&self) -> bool {
        !self.0.before.is_empty()
    }
    fn any_prompt_open(&self) -> bool {
        !crate::targeting::owned_by(&[REQUEST]).is_empty()
    }
    fn settings_frontmost(&self) -> bool {
        permission_helper::settings_frontmost()
    }
    fn state(&self) -> Result<ScreenRecording, String> {
        ScreenRecording::check_fresh()
    }
    fn open_screen_pane(&self) -> Result<OpenedPane, String> {
        open_pane("Privacy_ScreenCapture")
    }
    fn show(&self) -> Result<(), String> {
        show(MainThreadMarker::new().expect("on_main"))
    }
    fn show_reminder(&self) -> Result<(), String> {
        show_reminder(MainThreadMarker::new().expect("on_main"))
    }
    fn show_helper(&self, generation: Option<u64>) -> Result<(), String> {
        let mtm = MainThreadMarker::new().expect("on_main");
        match generation {
            Some(gen) => permission_helper::show_for_generation(mtm, Kind::ScreenRecording, gen),
            None => permission_helper::show(mtm, Kind::ScreenRecording),
        }
    }
    fn app_name(&self) -> String {
        app_name()
    }
    fn wait(&self) {
        std::thread::sleep(POLL);
    }
}

/// 没有权限。会等用户回应系统提示，在工作线程里调用。
/// `guidance` 在收到本次识别请求（`ocr::accept`）时即已确定先后序号，这里不再补领新序号，
/// 避免慢速预检返回后反过来作废用户后发起的辅助功能/输入监控请求。
pub(crate) fn guide(state: ScreenRecording, task: &Task, guidance: &Guidance) -> Result<(), String> {
    if !guidance.is_current() {
        return Ok(());
    }
    guide_with(Mac(Prompts::before_request()), state, task, guidance)
}

#[derive(Debug, PartialEq, Eq)]
enum Answer {
    Cancelled,
    Done { state: ScreenRecording, seen_prompt: bool },
}

fn guide_with(system: impl System, state: ScreenRecording, task: &Task, guidance: &Guidance) -> Result<(), String> {
    let mut seen_prompt = false;
    if state == ScreenRecording::NotAsked {
        let mut remaining_retries = usize::from(system.had_existing_prompt());
        loop {
            // 主线程只核对任务仍有效并启动申请子进程；限时等待和回收留在工作线程，不阻塞输入监听主循环。
            let asker = system.clone();
            let g = guidance.clone();
            let Some(pending) = step(task, move || {
                if !g.is_current() {
                    return Ok(None);
                }
                match asker.spawn_request() {
                    Ok(child) => Ok(Some(Some(child))),
                    Err(error) => {
                        crate::log!("启动录屏权限申请子进程失败，回退到本进程调用: {error}");
                        asker.request_in_process();
                        Ok(Some(None))
                    }
                }
            })? else {
                return Ok(());
            };
            let Some(pending) = pending else {
                return Ok(());
            };
            if let Some(child) = pending {
                let _ = system.wait_request(child);
            }
            let wait = |seen: bool| {
                system.wait();
                guidance.is_current() && (seen || !task.cancelled())
            };
            let asking = || {
                let asking = system.asking();
                if asking {
                    // 看到本次引出的系统提示才算有了交代；之后切桌面到系统设置不再报“被打断”
                    task.tell();
                }
                asking
            };
            match answer(wait, asking, || system.state())? {
                Answer::Cancelled => return Ok(()),
                Answer::Done { state: ScreenRecording::Granted, seen_prompt: seen } => {
                    if seen {
                        let g = guidance.clone();
                        let _ = super::on_main(move || {
                            if g.is_current() {
                                super::toast(t(keys::OCR_ACCESS_READY).into(), 3200);
                            }
                            Ok(())
                        })?;
                        return Ok(());
                    }
                    return tell_toast(task, t(keys::OCR_ACCESS_READY).into(), 3200);
                }
                Answer::Done { state: ScreenRecording::NotAsked, seen_prompt: false }
                    if remaining_retries > 0 && !system.any_prompt_open() =>
                {
                    // 旧的辅助功能提示窗刚刚关掉，之前它按 PID 去重吞掉了录屏申请：用子进程再申请一次让系统写入列表
                    remaining_retries -= 1;
                    continue;
                }
                Answer::Done { seen_prompt: seen, .. } => {
                    seen_prompt = seen;
                    break;
                }
            }
        }
    }

    // 只有看到本次新系统提示且系统设置被带到前台时，才将“打开录屏目标页”与“显示拖动卡片”配对交接。
    // 后台或无关页早已开着的系统设置只用于定位，绝不据此跳过完整说明。
    if seen_prompt {
        let settings_active = wait_for_settings_handoff(&system, task, guidance);
        if !guidance.is_current() {
            return Ok(());
        }
        if settings_active {
            if handoff_to_screen_pane(&system, guidance)? {
                return Ok(());
            }
            // 仅回退到通用隐私总页时不能直接指导开开关：已切桌面时给短提示，未切桌面时回落到完整说明
            if task.cancelled() {
                let g = guidance.clone();
                let app = system.app_name();
                let _ = super::on_main(move || {
                    if g.is_current() {
                        super::toast(tf(keys::OCR_ACCESS_NEEDED, &[("app", &app)]), 4000);
                    }
                    Ok(())
                })?;
                return Ok(());
            }
        } else if task.cancelled() {
            // 切走了桌面但未进入系统设置：不恢复已取消的截图，也不在无关桌面弹说明
            return Ok(());
        }
    }

    let shower = system.clone();
    let g = guidance.clone();
    tell(task, move || {
        if !g.is_current() {
            return Ok(());
        }
        if GUIDED.get() {
            shower.show_reminder()?;
            return Ok(());
        }
        shower.show()?;
        GUIDED.set(true);
        Ok(())
    })?;
    // 用户多半正在系统设置里打开开关：打开了就告诉他可以用了
    while step(task, || Ok(GUIDE.with(|g| g.borrow().is_some())))? == Some(true) {
        std::thread::sleep(Duration::from_secs(2));
        if ScreenRecording::check_fresh()? == ScreenRecording::Granted {
            step(task, || {
                ready();
                Ok(())
            })?;
            break;
        }
    }
    Ok(())
}

/// 已见到本次新系统提示关闭后，继续由同一次授权引导跟踪系统设置前台化：
/// 若等待期间才发生切桌面（`task.cancelled()` 变为 `true`），动态延长为跨桌面交接拍数，
/// 一旦被新引导序号取代则立刻停止，且不恢复已取消的截图。
fn wait_for_settings_handoff(system: &impl System, task: &Task, guidance: &Guidance) -> bool {
    let mut waited = 0usize;
    loop {
        if !guidance.is_current() {
            return false;
        }
        if system.settings_frontmost() {
            return true;
        }
        let limit = if task.cancelled() { SPACE_SWITCH_HANDOFF_WAIT } else { SETTINGS_HANDOFF_WAIT };
        if waited >= limit {
            return false;
        }
        system.wait();
        waited += 1;
    }
}

/// 在主线程核对本轮引导仍有效后，打开 `Privacy_ScreenCapture` 目标页；
/// 仅在确认进入目标页时显示拖动小窗口。返回 `false` 表示回退到通用隐私总页，需由调用方走说明/提示路径。
fn handoff_to_screen_pane(system: &impl System, guidance: &Guidance) -> Result<bool, String> {
    let opener = system.clone();
    let g = guidance.clone();
    super::on_main(move || {
        if !g.is_current() {
            return Ok(true);
        }
        match opener.open_screen_pane() {
            Ok(OpenedPane::Target) => {
                opener.show_helper(g.generation())?;
                GUIDED.set(true);
                Ok(true)
            }
            Ok(OpenedPane::Fallback) => Ok(false),
            Err(error) => {
                super::toast(error, 3200);
                Ok(true)
            }
        }
    })
}

/// 等用户回应系统提示，返回回应后的状态与是否见过本次引出的新提示；引导或任务作废时返回 `Answer::Cancelled`。
/// 等到提示出现又消失，或者已经允许为止（别的应用的提示可能还开着），这期间不显示自己的说明。提示一直没出现（系统没弹、或者早就开着）时不干等。
/// `wait(seen)` 等到下一次查看，作废时返回 `false`；`asking` 是这次引出的提示在不在。
fn answer(
    mut wait: impl FnMut(bool) -> bool,
    mut asking: impl FnMut() -> bool,
    mut state: impl FnMut() -> Result<ScreenRecording, String>,
) -> Result<Answer, String> {
    let mut seen = false;
    for turn in 0..GIVE_UP {
        if !wait(seen) {
            return Ok(Answer::Cancelled);
        }
        if asking() {
            seen = true;
            // 查一次要另起进程，隔两秒查一回
            if turn % 4 == 3 && state()? == ScreenRecording::Granted {
                return Ok(Answer::Done { state: ScreenRecording::Granted, seen_prompt: true });
            }
        } else if seen || turn >= LATE {
            break;
        }
    }
    Ok(Answer::Done { state: state()?, seen_prompt: seen })
}

/// 打开系统设置的录屏页之前：如果状态仍是 `NotAsked` 且没有挂着的系统提示，先补申请一次，
/// 在总耗时预算（300ms，包含探针等待）内等 `universalAccessAuthWarn` 把本应用写进列表，再打开系统设置。
fn register_before_open(
    state: impl FnMut() -> Result<ScreenRecording, String>,
    prompt_open: impl FnOnce() -> bool,
    request: impl FnOnce(),
    sleep: impl Fn(Duration),
    still_current: impl FnMut() -> bool,
) {
    register_before_open_with_clock(state, prompt_open, request, sleep, Instant::now, still_current);
}

fn register_before_open_with_clock(
    mut state: impl FnMut() -> Result<ScreenRecording, String>,
    prompt_open: impl FnOnce() -> bool,
    request: impl FnOnce(),
    sleep: impl Fn(Duration),
    mut now: impl FnMut() -> Instant,
    mut still_current: impl FnMut() -> bool,
) {
    if !still_current() || state().ok() != Some(ScreenRecording::NotAsked) || prompt_open() || !still_current() {
        return;
    }
    request();
    let deadline = now() + REGISTER_WAIT_BUDGET;
    for _ in 0..6 {
        if !still_current() {
            break;
        }
        let Some(remaining) = deadline.checked_duration_since(now()) else {
            break;
        };
        if remaining.is_zero() {
            break;
        }
        sleep(remaining.min(Duration::from_millis(50)));
        if !still_current() || state().ok() != Some(ScreenRecording::NotAsked) {
            break;
        }
    }
}

/// 弹首次授权提示的系统程序，录屏和辅助功能都用它。
const REQUEST: &str = "universalAccessAuthWarn";
/// 授权后，系统在截图时不定期地再确认一次，由它弹出。
const CONFIRM: &str = "replayd";

/// 我们的操作可能引出的系统提示。单看窗口分不出是录屏还是辅助功能的提示，也分不出是哪个应用引出的，
/// 所以只认操作之后新出现的：之前就开着的（例如没人关的辅助功能提示）不算，不能拦住识别。
#[derive(Clone)]
pub struct Prompts {
    owner: &'static str,
    before: Vec<usize>,
}

impl Prompts {
    /// 申请权限之前调用。
    fn before_request() -> Self {
        Self::open_now(REQUEST)
    }

    /// 截图之前调用。
    pub fn before_capture() -> Self {
        Self::open_now(CONFIRM)
    }

    fn open_now(owner: &'static str) -> Self {
        Self { owner, before: crate::targeting::owned_by(&[owner]).iter().map(|w| w.wid).collect() }
    }

    /// 这次操作引出的提示还开着。
    pub fn asking(&self) -> bool {
        self.new_in(&crate::targeting::owned_by(&[self.owner]))
    }

    fn new_in(&self, now: &[Window]) -> bool {
        now.iter().any(|w| !self.before.contains(&w.wid))
    }
}

/// 系统正开着的提示窗的位置，不管是谁引出的：自己的窗口挪开，别压住。
pub fn prompt_areas() -> Vec<Rect> {
    crate::targeting::owned_by(&[REQUEST, CONFIRM, "UserNotificationCenter"]).iter().map(|w| Rect::new(w.bounds.x as i32, w.bounds.y as i32, w.bounds.w as i32, w.bounds.h as i32)).collect()
}

fn show(mtm: MainThreadMarker) -> Result<(), String> {
    let app = app_name();
    show_panel(
        mtm,
        &tf(keys::OCR_ACCESS_TITLE, &[("app", &app)]),
        &tf(keys::OCR_ACCESS_BODY, &[("app", &app)]),
        false,
    )
}

/// 首次未授权后再次触发识别文字：展示可点击的精简提醒，引导前往偏好设置的“系统权限”或直接打开系统设置。
fn show_reminder(mtm: MainThreadMarker) -> Result<(), String> {
    let app = app_name();
    show_panel(
        mtm,
        &tf(keys::OCR_ACCESS_REMINDER_TITLE, &[("app", &app)]),
        t(keys::OCR_ACCESS_REMINDER_BODY),
        true,
    )
}

fn show_panel(mtm: MainThreadMarker, title_text: &str, body_text: &str, with_prefs_button: bool) -> Result<(), String> {
    close();
    let window = KeyPanel::new(mtm, rect(0.0, 0.0, 1.0, 1.0), false, on_input);
    window.setLevel(NSFloatingWindowLevel);
    window.setHasShadow(true);
    window.setMovableByWindowBackground(true);
    let title = NSTextField::wrappingLabelWithString(&NSString::from_str(title_text), mtm);
    title.setFont(Some(&NSFont::boldSystemFontOfSize(13.0)));
    let body = NSTextField::wrappingLabelWithString(&NSString::from_str(body_text), mtm);
    body.setFont(Some(&NSFont::systemFontOfSize(12.0)));
    body.setTextColor(Some(&NSColor::secondaryLabelColor()));
    for label in [&title, &body] {
        label.setSelectable(false);
    }
    let open = window.button(t(keys::OCR_ACCESS_OPEN), OPEN);
    let open_prefs = with_prefs_button.then(|| window.button(t(keys::OCR_ACCESS_OPEN_PREFS), OPEN_PREFS));
    let guide = Guide { window, title, body, open, open_prefs };
    layout(&guide, mtm)?;
    guide.window.orderFrontRegardless();
    GUIDE.with(|g| *g.borrow_mut() = Some(guide));
    Ok(())
}

/// 放在鼠标所在屏幕的右上角：系统的提示和设置窗口都在中间。
fn layout(guide: &Guide, mtm: MainThreadMarker) -> Result<(), String> {
    let board: Retained<NSBox> = board(mtm);
    let close = guide.window.close_button(t(keys::SNIP_CLOSE), 0);
    let close_size = close.frame().size;
    let inner_width = WIDTH - 2.0 * PAD;
    let title_width = inner_width - close_size.width - 8.0 + LABEL_INSET;
    let body_width = inner_width + LABEL_INSET;
    let height = |label: &NSTextField, width: f64| {
        label.setPreferredMaxLayoutWidth(width);
        label.sizeThatFits(CGSize::new(width, f64::MAX)).height.ceil()
    };
    let title = height(&guide.title, title_width).max(close_size.height);
    let body = height(&guide.body, body_width);
    let prefs_btn = guide.open_prefs.as_ref().filter(|b| !b.isHidden());
    let open_visible = !guide.open.isHidden();
    let open_size = guide.open.frame().size;
    let (button_block, side_by_side) = match (prefs_btn, open_visible) {
        (Some(prefs), true) => {
            let ps = prefs.frame().size;
            if ps.width + 8.0 + open_size.width <= inner_width {
                (ps.height.max(open_size.height) + 12.0, true)
            } else {
                (ps.height + 6.0 + open_size.height + 12.0, false)
            }
        }
        (Some(prefs), false) => (prefs.frame().size.height + 12.0, true),
        (None, true) => (open_size.height + 12.0, true),
        (None, false) => (0.0, true),
    };
    let total = 2.0 * PAD + title + 8.0 + body + button_block;
    guide.window.setContentView(Some(&board));
    add(&board, &guide.title, rect(PAD - LABEL_INSET, total - PAD - title, title_width, title));
    add(&board, &guide.body, rect(PAD - LABEL_INSET, PAD + button_block, body_width, body));
    add(&board, &close, rect(WIDTH - PAD - close_size.width, total - PAD - close_size.height, close_size.width, close_size.height));
    match (prefs_btn, open_visible) {
        (Some(prefs), true) if side_by_side => {
            let ps = prefs.frame().size;
            add(&board, prefs, rect(PAD, PAD, ps.width, ps.height));
            add(&board, &guide.open, rect(PAD + ps.width + 8.0, PAD, open_size.width, open_size.height));
        }
        (Some(prefs), true) => {
            let ps = prefs.frame().size;
            add(&board, &guide.open, rect(PAD, PAD, open_size.width, open_size.height));
            add(&board, prefs, rect(PAD, PAD + open_size.height + 6.0, ps.width, ps.height));
        }
        (Some(prefs), false) => {
            let ps = prefs.frame().size;
            add(&board, prefs, rect(PAD, PAD, ps.width, ps.height));
        }
        (None, true) => {
            add(&board, &guide.open, rect(PAD, PAD, open_size.width, open_size.height));
        }
        (None, false) => {}
    }
    if guide.window.isVisible() {
        // 换了说明：顶边不动
        let now = guide.window.frame();
        guide.window.setFrame_display(rect(now.origin.x, now.origin.y + now.size.height - total, WIDTH, total), true);
        guide.window.invalidateShadow();
        return Ok(());
    }
    let mouse = objc2_app_kit::NSEvent::mouseLocation();
    let primary = primary_height(mtm);
    let at = Rect::new(mouse.x as i32, (primary - mouse.y) as i32, 1, 1);
    let screen = screen_of(at, &crate::preset_actions::monitors(mtm)?).ok_or("No screens available")?;
    let corner = Rect::new(screen.right() - WIDTH as i32 - 16, screen.y + 16, WIDTH as i32, total as i32);
    let at = clear_of(corner, screen, &prompt_areas());
    guide.window.setFrame_display(rect(at.x as f64, primary - at.y as f64 - total, WIDTH, total), true);
    Ok(())
}

/// 权限已经打开：说明换成“可以用了”。
fn ready() {
    GUIDE.with(|g| {
        if let Some(guide) = g.borrow().as_ref() {
            guide.title.setStringValue(&NSString::from_str(t(keys::OCR_ACCESS_READY)));
            guide.body.setStringValue(&NSString::from_str(t(keys::OCR_ACCESS_READY_HELP)));
            guide.open.setHidden(true);
            if let Some(prefs) = &guide.open_prefs {
                prefs.setHidden(true);
            }
            if let Err(error) = layout(guide, objc2::MainThreadOnly::mtm(&*guide.window)) {
                crate::log!("权限说明排版失败：{error}");
            }
        }
    });
}

/// 重新圈了一次，说明就不用留着了。
pub fn close() {
    if let Some(guide) = GUIDE.with(|g| g.borrow_mut().take()) {
        KeyPanel::dismiss(guide.window);
    }
}

/// 从偏好设置的“系统权限”发起录屏授权引导，与说明窗里的“打开系统设置”走同一条引导与序号路径。
pub(crate) fn request_from_settings() {
    open_screen_settings();
}

fn open_screen_settings() {
    close();
    let guidance = Guidance::claim();
    let _ = std::thread::Builder::new().name("open-screen-settings".into()).spawn(move || {
        open_screen_settings_with(
            &guidance,
            ScreenRecording::check_fresh,
            || !crate::targeting::owned_by(&[REQUEST]).is_empty(),
            || {
                let _ = ScreenRecording::request_on_worker();
            },
            std::thread::sleep,
            || open_pane("Privacy_ScreenCapture"),
            |generation| {
                let mtm = MainThreadMarker::new().expect("on_main");
                match generation {
                    Some(gen) => permission_helper::show_for_generation(mtm, Kind::ScreenRecording, gen),
                    None => permission_helper::show(mtm, Kind::ScreenRecording),
                }
            },
            app_name,
        );
    });
}

#[allow(clippy::too_many_arguments)]
fn open_screen_settings_with(
    guidance: &Guidance,
    state: impl FnMut() -> Result<ScreenRecording, String>,
    prompt_open: impl FnOnce() -> bool,
    request: impl FnOnce(),
    sleep: impl Fn(Duration),
    open: impl FnOnce() -> Result<OpenedPane, String> + Send + 'static,
    show_helper: impl FnOnce(Option<u64>) -> Result<(), String> + Send + 'static,
    app_name: impl FnOnce() -> String + Send + 'static,
) {
    register_before_open(state, prompt_open, request, sleep, || guidance.is_current());
    if !guidance.is_current() {
        return;
    }
    let g = guidance.clone();
    let _ = super::on_main(move || {
        if !g.is_current() {
            return Ok(());
        }
        match open() {
            Ok(OpenedPane::Target) => {
                if let Err(error) = show_helper(g.generation()) {
                    crate::log!("显示录屏拖动引导失败：{error}");
                }
            }
            Ok(OpenedPane::Fallback) => {
                let app = app_name();
                super::toast(tf(keys::OCR_ACCESS_NEEDED, &[("app", &app)]), 4000);
            }
            Err(error) => super::toast(error, 3200),
        }
        Ok(())
    });
}

fn on_input(input: Input) -> bool {
    match input {
        Input::Command(OPEN) => open_screen_settings(),
        Input::Command(OPEN_PREFS) => {
            close();
            crate::settings::open_permissions();
        }
        Input::Command(_) => close(),
        // 右键不留给窗口：它没有菜单
        Input::Event(event) => return event.r#type() == NSEventType::RightMouseDown,
        Input::LostKey => {}
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ocr::tests::said;
    use std::sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex,
    };
    use ScreenRecording::*;

    /// 每次查看时提示在不在；看完就当作这次识别作废。返回结果和看了几次。
    fn watch(turns: &[bool], after: ScreenRecording) -> (Answer, usize) {
        let turn = Cell::new(0);
        let wait = |_seen: bool| {
            turn.set(turn.get() + 1);
            turn.get() <= turns.len()
        };
        let state = answer(wait, || turns[turn.get() - 1], || Ok(after)).unwrap();
        (state, turn.get())
    }

    #[test]
    fn our_own_window_waits_until_the_system_prompt_is_answered_but_not_forever() {
        // 晚一点才出现，回应后才继续
        assert_eq!(watch(&[false, false, true, true, false], Denied), (Answer::Done { state: Denied, seen_prompt: true }, 5));
        assert_eq!(watch(&[true, false], Granted), (Answer::Done { state: Granted, seen_prompt: true }, 2));
        // 还开着就一直等，直到这次作废
        assert_eq!(watch(&[true; 20], Denied), (Answer::Cancelled, 21));
        // 一直没出现：不管权限说得清说不清，都往下走，不能干等
        for state in [NotAsked, Denied] {
            assert_eq!(watch(&[false; 20], state), (Answer::Done { state, seen_prompt: false }, LATE + 1));
        }
        // 十分钟都没回应也要有个交代
        assert_eq!(watch(&[true; GIVE_UP + 1], NotAsked), (Answer::Done { state: NotAsked, seen_prompt: true }, GIVE_UP));
    }

    /// 试用时遇到的：在设置里点了“授权…”，辅助功能的提示没人关，一直压在设置窗口下面，
    /// 之后每次圈选都被当成“录屏提示还开着”而放弃。
    #[test]
    fn a_leftover_accessibility_prompt_never_blocks_recognition() {
        let prompt = |wid| Window { pid: 9, wid, layer: 0, server: false, bounds: crate::overlay::geometry::Rect { x: 729.0, y: 226.0, w: 461.0, h: 181.0 } };
        let leftover = prompt(41);
        let before = Prompts { owner: REQUEST, before: vec![leftover.wid] };
        assert!(!before.new_in(std::slice::from_ref(&leftover)), "早就开着的提示不拦");
        assert!(before.new_in(&[prompt(42), leftover.clone()]), "这次引出的要避让");
        // 这次引出的没人回应，下一次操作开始时也算早就开着的
        assert!(!Prompts { owner: REQUEST, before: vec![41, 42] }.new_in(&[prompt(42), leftover]));
        assert!(!Prompts { owner: REQUEST, before: vec![] }.new_in(&[]));
    }

    /// 假的系统：可编程模拟旧提示窗、新提示序列、切桌面钩子、系统设置前台与目标页打开结果。
    #[derive(Clone)]
    struct Fake {
        states: Arc<Mutex<Vec<Result<ScreenRecording, String>>>>,
        asking_turns: Arc<Mutex<Vec<bool>>>,
        had_existing: bool,
        any_open: Arc<AtomicBool>,
        settings_frontmost: Arc<AtomicBool>,
        open_result: Arc<Mutex<Result<OpenedPane, String>>>,
        spawn_error: Arc<AtomicBool>,
        wait_outcome: RequestOutcome,
        on_wait: Arc<Mutex<Option<Box<dyn FnMut(usize) + Send>>>>,
        wait_ticks: Arc<AtomicUsize>,
        events: Arc<Mutex<Vec<&'static str>>>,
        requests: Arc<AtomicUsize>,
        waited: Arc<AtomicUsize>,
        fallbacks: Arc<AtomicUsize>,
        opened_panes: Arc<AtomicUsize>,
        shown: Arc<AtomicUsize>,
        reminders: Arc<AtomicUsize>,
        helpers: Arc<AtomicUsize>,
        app: String,
    }
    impl Fake {
        fn new(state: Result<ScreenRecording, String>) -> Self {
            Self {
                states: Arc::new(Mutex::new(vec![state])),
                asking_turns: Arc::new(Mutex::new(vec![false])),
                had_existing: false,
                any_open: Arc::new(AtomicBool::new(false)),
                settings_frontmost: Arc::new(AtomicBool::new(false)),
                open_result: Arc::new(Mutex::new(Ok(OpenedPane::Target))),
                spawn_error: Arc::new(AtomicBool::new(false)),
                wait_outcome: RequestOutcome::Completed,
                on_wait: Arc::new(Mutex::new(None)),
                wait_ticks: Default::default(),
                events: Arc::new(Mutex::new(Vec::new())),
                requests: Default::default(),
                waited: Default::default(),
                fallbacks: Default::default(),
                opened_panes: Default::default(),
                shown: Default::default(),
                reminders: Default::default(),
                helpers: Default::default(),
                app: "MousetrokeCircleDrill".into(),
            }
        }
        fn shown(&self) -> usize {
            self.shown.load(Ordering::Relaxed)
        }
        fn reminders(&self) -> usize {
            self.reminders.load(Ordering::Relaxed)
        }
        fn helpers(&self) -> usize {
            self.helpers.load(Ordering::Relaxed)
        }
        fn requests(&self) -> usize {
            self.requests.load(Ordering::Relaxed)
        }
        fn waited(&self) -> usize {
            self.waited.load(Ordering::Relaxed)
        }
        fn fallbacks(&self) -> usize {
            self.fallbacks.load(Ordering::Relaxed)
        }
        fn opened_panes(&self) -> usize {
            self.opened_panes.load(Ordering::Relaxed)
        }
    }
    impl System for Fake {
        type PendingRequest = ();

        fn spawn_request(&self) -> Result<Self::PendingRequest, String> {
            self.requests.fetch_add(1, Ordering::Relaxed);
            self.events.lock().unwrap().push("spawn");
            if self.spawn_error.load(Ordering::Relaxed) {
                Err("spawn failed".into())
            } else {
                Ok(())
            }
        }
        fn wait_request(&self, _pending: Self::PendingRequest) -> RequestOutcome {
            self.waited.fetch_add(1, Ordering::Relaxed);
            self.events.lock().unwrap().push("wait_request");
            self.wait_outcome
        }
        fn request_in_process(&self) {
            self.fallbacks.fetch_add(1, Ordering::Relaxed);
            self.events.lock().unwrap().push("fallback");
        }
        fn asking(&self) -> bool {
            let mut turns = self.asking_turns.lock().unwrap();
            if turns.len() > 1 { turns.remove(0) } else { turns[0] }
        }
        fn had_existing_prompt(&self) -> bool {
            self.had_existing
        }
        fn any_prompt_open(&self) -> bool {
            self.any_open.load(Ordering::Relaxed)
        }
        fn settings_frontmost(&self) -> bool {
            self.settings_frontmost.load(Ordering::Relaxed)
        }
        fn state(&self) -> Result<ScreenRecording, String> {
            let mut s = self.states.lock().unwrap();
            if s.len() > 1 { s.remove(0) } else { s[0].clone() }
        }
        fn open_screen_pane(&self) -> Result<OpenedPane, String> {
            self.opened_panes.fetch_add(1, Ordering::Relaxed);
            self.open_result.lock().unwrap().clone()
        }
        fn show(&self) -> Result<(), String> {
            self.shown.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }
        fn show_reminder(&self) -> Result<(), String> {
            self.reminders.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }
        fn show_helper(&self, _generation: Option<u64>) -> Result<(), String> {
            self.helpers.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }
        fn app_name(&self) -> String {
            self.app.clone()
        }
        fn wait(&self) {
            let tick = self.wait_ticks.fetch_add(1, Ordering::Relaxed) + 1;
            if let Some(hook) = self.on_wait.lock().unwrap().as_mut() {
                hook(tick);
            }
        }
    }

    #[test]
    fn a_replaced_recognition_does_not_use_up_the_full_explanation() {
        GUIDED.set(false);
        said();
        let system = Fake::new(Ok(Denied));
        let (old, new) = (Task::default(), Task::default());
        old.cancel();
        guide_with(system.clone(), Denied, &old, &Guidance::isolated()).unwrap();
        assert_eq!(system.shown(), 0);
        guide_with(system.clone(), Denied, &new, &Guidance::isolated()).unwrap();
        assert_eq!((system.shown(), system.reminders(), said().len()), (1, 0, 0), "第一次要看到完整的说明");
        guide_with(system.clone(), Denied, &Task::default(), &Guidance::isolated()).unwrap();
        assert_eq!(
            (system.shown(), system.reminders(), said().len()),
            (1, 1, 0),
            "再次触发仍未授权时展示可点击的提醒卡片（引导去偏好设置或直接打开系统设置）"
        );
    }

    #[test]
    fn a_request_that_shows_nothing_and_then_fails_is_still_reported() {
        said();
        let task = Task::default();
        let error = guide_with(Fake::new(Err("probe".into())), NotAsked, &task, &Guidance::isolated()).unwrap_err();
        super::super::failed(&task, &error);
        assert_eq!(said().len(), 1);
    }

    #[test]
    fn granting_ends_the_wait_even_if_another_prompt_stays_open() {
        assert_eq!(watch(&[true; 20], Granted).0, Answer::Done { state: Granted, seen_prompt: true });
    }

    #[test]
    fn retries_once_after_a_leftover_accessibility_prompt_swallows_the_first_request() {
        GUIDED.set(false);
        said();
        let mut system = Fake::new(Ok(NotAsked));
        system.had_existing = true;
        // 第一次申请被旧的辅助功能提示窗吞掉（仍是 NotAsked），旧提示窗关掉后重试一次并写入列表（Denied）
        *system.states.lock().unwrap() = vec![Ok(NotAsked), Ok(Denied)];
        guide_with(system.clone(), NotAsked, &Task::default(), &Guidance::isolated()).unwrap();
        assert_eq!(system.requests(), 2, "旧提示关掉后要自动重试一次");
        assert_eq!(system.shown(), 1);

        // 重试后若仍是 NotAsked，不能死循环
        GUIDED.set(false);
        let mut stuck = Fake::new(Ok(NotAsked));
        stuck.had_existing = true;
        guide_with(stuck.clone(), NotAsked, &Task::default(), &Guidance::isolated()).unwrap();
        assert_eq!(stuck.requests(), 2, "最多重试一次");
    }

    #[test]
    fn new_prompt_opening_settings_pairs_target_pane_with_helper_and_rejects_fallback() {
        // 看到新系统提示并切到系统设置 + 目标页成功：打开 Privacy_ScreenCapture 并贴上拖动卡片
        GUIDED.set(false);
        said();
        let system = Fake::new(Ok(Denied));
        *system.asking_turns.lock().unwrap() = vec![true, false];
        system.settings_frontmost.store(true, Ordering::Relaxed);
        guide_with(system.clone(), NotAsked, &Task::default(), &Guidance::isolated()).unwrap();
        assert_eq!((system.opened_panes(), system.helpers(), system.shown(), system.reminders()), (1, 1, 0, 0));
        // 若用户未打开开关、之后再次触发识别文字：显示可点击的提醒卡片引导前往偏好设置或打开系统设置
        guide_with(system.clone(), Denied, &Task::default(), &Guidance::isolated()).unwrap();
        assert_eq!((system.shown(), system.reminders()), (0, 1));

        // 看到新系统提示但用户点了拒绝（系统设置未到前台）：保留完整说明，不自动开设置也不贴拖动卡片
        GUIDED.set(false);
        said();
        let denied = Fake::new(Ok(Denied));
        *denied.asking_turns.lock().unwrap() = vec![true, false];
        guide_with(denied.clone(), NotAsked, &Task::default(), &Guidance::isolated()).unwrap();
        assert_eq!((denied.opened_panes(), denied.helpers(), denied.shown()), (0, 0, 1));

        // 通用隐私总页回退不能直接指导开开关：不显示拖动卡片，回落到完整说明
        GUIDED.set(false);
        said();
        let fallback = Fake::new(Ok(Denied));
        *fallback.asking_turns.lock().unwrap() = vec![true, false];
        fallback.settings_frontmost.store(true, Ordering::Relaxed);
        *fallback.open_result.lock().unwrap() = Ok(OpenedPane::Fallback);
        guide_with(fallback.clone(), NotAsked, &Task::default(), &Guidance::isolated()).unwrap();
        assert_eq!((fallback.opened_panes(), fallback.helpers(), fallback.shown()), (1, 0, 1));
    }

    #[test]
    fn space_switch_after_new_prompt_hands_off_without_resuming_capture() {
        // 第 1 拍看到新系统提示，第 2 拍切桌面作废识别任务，同时系统设置成为前台：
        // 引导跨桌面完成目标页+拖动小窗口交接，但原识别任务保持 cancelled（不恢复截图）
        GUIDED.set(false);
        said();
        let task = Task::default();
        let guidance = Guidance::isolated();
        let system = Fake::new(Ok(Denied));
        *system.asking_turns.lock().unwrap() = vec![true, false];
        let t_hook = task.clone();
        let s_hook = system.settings_frontmost.clone();
        *system.on_wait.lock().unwrap() = Some(Box::new(move |tick| {
            if tick == 2 {
                // 模拟 ocr::interrupt() 在切桌面时作废识别任务，同时系统设置到前台
                assert!(!t_hook.cancel(), "看到新提示后已 tell，切桌面不应触发“被打断”");
                s_hook.store(true, Ordering::Relaxed);
            }
        }));
        guide_with(system.clone(), NotAsked, &task, &guidance).unwrap();
        assert!(task.cancelled(), "已取消的截图任务不得恢复");
        assert_eq!((system.requests(), system.opened_panes(), system.helpers(), system.shown()), (1, 1, 1, 0));
        assert!(said().is_empty());

        // 切桌面后若有新的权限请求/新识别替换本轮引导：旧引导必须退出，不打开目标页也不弹小窗
        GUIDED.set(false);
        said();
        let task2 = Task::default();
        let guidance2 = Guidance::isolated();
        let replaced = Fake::new(Ok(Denied));
        *replaced.asking_turns.lock().unwrap() = vec![true, false];
        let t2 = task2.clone();
        let g2 = guidance2.clone();
        let s2 = replaced.settings_frontmost.clone();
        *replaced.on_wait.lock().unwrap() = Some(Box::new(move |tick| {
            if tick == 2 {
                t2.cancel();
                g2.cancel();
                s2.store(true, Ordering::Relaxed);
            }
        }));
        guide_with(replaced.clone(), NotAsked, &task2, &guidance2).unwrap();
        assert_eq!((replaced.opened_panes(), replaced.helpers(), replaced.shown()), (0, 0, 0));

        // 看到新提示后自己切走桌面、但系统设置并未成为前台：安静结束，不在无关桌面弹说明
        GUIDED.set(false);
        said();
        let task3 = Task::default();
        let elsewhere = Fake::new(Ok(Denied));
        *elsewhere.asking_turns.lock().unwrap() = vec![true, false];
        let t3 = task3.clone();
        *elsewhere.on_wait.lock().unwrap() = Some(Box::new(move |tick| {
            if tick == 2 {
                t3.cancel();
            }
        }));
        guide_with(elsewhere.clone(), NotAsked, &task3, &Guidance::isolated()).unwrap();
        assert_eq!((elsewhere.opened_panes(), elsewhere.helpers(), elsewhere.shown()), (0, 0, 0));

        // 还没见到新系统提示就切桌面：仍按原行为立即取消
        GUIDED.set(false);
        said();
        let task4 = Task::default();
        let early = Fake::new(Ok(Denied));
        let t4 = task4.clone();
        *early.on_wait.lock().unwrap() = Some(Box::new(move |tick| {
            if tick == 1 {
                t4.cancel();
            }
        }));
        guide_with(early.clone(), NotAsked, &task4, &Guidance::isolated()).unwrap();
        assert_eq!((early.opened_panes(), early.helpers(), early.shown()), (0, 0, 0));
    }

    #[test]
    fn staggered_space_switch_after_prompt_closes_still_hands_off_to_screen_pane() {
        // review-7 反例：第 1 拍看到新提示，第 2 拍提示关闭且尚未切桌面，第 3 拍切桌面作废截图，第 4 拍系统设置才到前台
        GUIDED.set(false);
        said();
        let task = Task::default();
        let guidance = Guidance::isolated();
        let system = Fake::new(Ok(Denied));
        *system.asking_turns.lock().unwrap() = vec![true, false];
        let t_hook = task.clone();
        let s_hook = system.settings_frontmost.clone();
        *system.on_wait.lock().unwrap() = Some(Box::new(move |tick| {
            if tick == 3 {
                assert!(!t_hook.cancel(), "看到新提示后已 tell，第 3 拍切桌面不应报被打断");
            } else if tick == 4 {
                s_hook.store(true, Ordering::Relaxed);
            }
        }));
        guide_with(system.clone(), NotAsked, &task, &guidance).unwrap();
        assert!(task.cancelled(), "已取消的截图任务不得恢复");
        assert_eq!((system.requests(), system.opened_panes(), system.helpers(), system.shown()), (1, 1, 1, 0));

        // 切桌面后错开多拍才到前台期间若被新权限请求替换：必须立刻退出
        GUIDED.set(false);
        said();
        let task2 = Task::default();
        let guidance2 = Guidance::isolated();
        let superseded = Fake::new(Ok(Denied));
        *superseded.asking_turns.lock().unwrap() = vec![true, false];
        let t2 = task2.clone();
        let g2 = guidance2.clone();
        let s2 = superseded.settings_frontmost.clone();
        *superseded.on_wait.lock().unwrap() = Some(Box::new(move |tick| {
            if tick == 3 {
                t2.cancel();
                g2.cancel();
            } else if tick == 4 {
                s2.store(true, Ordering::Relaxed);
            }
        }));
        guide_with(superseded.clone(), NotAsked, &task2, &guidance2).unwrap();
        assert_eq!((superseded.opened_panes(), superseded.helpers(), superseded.shown()), (0, 0, 0));
    }

    #[test]
    fn old_ocr_with_earlier_guidance_cannot_supersede_later_permission_request() {
        // review-7 窄窗口：收到识别（先领序号）→ 用户新发起辅助功能请求（更新序号）→ 旧识别预检完成进入引导
        GUIDED.set(false);
        said();
        let old_guidance = Guidance::isolated();
        old_guidance.cancel();
        let system = Fake::new(Ok(Denied));
        guide_with(system.clone(), NotAsked, &Task::default(), &old_guidance).unwrap();
        assert_eq!((system.requests(), system.opened_panes(), system.helpers(), system.shown()), (0, 0, 0, 0));
    }

    #[test]
    fn late_open_screen_settings_callback_checks_guidance_generation_and_target_pane() {
        // 正常情况：目标页成功 -> 显示拖动卡片
        said();
        let opened = Arc::new(AtomicUsize::new(0));
        let helpers = Arc::new(AtomicUsize::new(0));
        let o = opened.clone();
        let h = helpers.clone();
        open_screen_settings_with(
            &Guidance::isolated(),
            || Ok(Denied),
            || false,
            || {},
            |_| {},
            move || {
                o.fetch_add(1, Ordering::Relaxed);
                Ok(OpenedPane::Target)
            },
            move |_| {
                h.fetch_add(1, Ordering::Relaxed);
                Ok(())
            },
            || "MousetrokeCircleDrill".into(),
        );
        assert_eq!((opened.load(Ordering::Relaxed), helpers.load(Ordering::Relaxed), said().len()), (1, 1, 0));

        // 通用隐私总页回退：不显示拖动卡片，仅给短提示
        said();
        let helpers = Arc::new(AtomicUsize::new(0));
        let h = helpers.clone();
        open_screen_settings_with(
            &Guidance::isolated(),
            || Ok(Denied),
            || false,
            || {},
            |_| {},
            || Ok(OpenedPane::Fallback),
            move |_| {
                h.fetch_add(1, Ordering::Relaxed);
                Ok(())
            },
            || "MousetrokeCircleDrill".into(),
        );
        assert_eq!(helpers.load(Ordering::Relaxed), 0);
        assert_eq!(said(), vec![tf(keys::OCR_ACCESS_NEEDED, &[("app", "MousetrokeCircleDrill")])]);

        // 后台补申请期间用户改点了辅助功能授权（引导序号失效）：迟到回调不得打开录屏页，也不得覆盖辅助功能小窗
        said();
        let guidance = Guidance::isolated();
        let g_cancel = guidance.clone();
        let opened = Arc::new(AtomicUsize::new(0));
        let helpers = Arc::new(AtomicUsize::new(0));
        let o = opened.clone();
        let h = helpers.clone();
        open_screen_settings_with(
            &guidance,
            || Ok(NotAsked),
            || false,
            move || g_cancel.cancel(),
            |_| {},
            move || {
                o.fetch_add(1, Ordering::Relaxed);
                Ok(OpenedPane::Target)
            },
            move |_| {
                h.fetch_add(1, Ordering::Relaxed);
                Ok(())
            },
            || "MousetrokeCircleDrill".into(),
        );
        assert_eq!((opened.load(Ordering::Relaxed), helpers.load(Ordering::Relaxed), said().len()), (0, 0, 0));
    }

    #[test]
    fn request_spawns_on_main_and_waits_on_worker_without_fallback_on_timeout() {
        // 已启动但超时：在工作线程等待，绝不在主线程重复调用父进程回退
        GUIDED.set(false);
        said();
        let mut timed_out = Fake::new(Ok(Denied));
        timed_out.wait_outcome = RequestOutcome::TimedOut;
        guide_with(timed_out.clone(), NotAsked, &Task::default(), &Guidance::isolated()).unwrap();
        assert_eq!((timed_out.requests(), timed_out.waited(), timed_out.fallbacks()), (1, 1, 0));
        assert_eq!(*timed_out.events.lock().unwrap(), vec!["spawn", "wait_request"]);

        // 只有启动子进程失败时才在主线程回退调用一次，不再等待子进程
        GUIDED.set(false);
        said();
        let failed_spawn = Fake::new(Ok(Denied));
        failed_spawn.spawn_error.store(true, Ordering::Relaxed);
        guide_with(failed_spawn.clone(), NotAsked, &Task::default(), &Guidance::isolated()).unwrap();
        assert_eq!((failed_spawn.requests(), failed_spawn.waited(), failed_spawn.fallbacks()), (1, 0, 1));
        assert_eq!(*failed_spawn.events.lock().unwrap(), vec!["spawn", "fallback"]);
    }

    #[test]
    fn register_before_open_requests_only_when_not_asked_and_respects_budget() {
        let called = Cell::new(0);
        let poll = Cell::new(0);
        register_before_open(
            || {
                let n = poll.get();
                poll.set(n + 1);
                Ok(if n < 2 { NotAsked } else { Denied })
            },
            || false,
            || called.set(called.get() + 1),
            |_| {},
            || true,
        );
        assert_eq!((called.get(), poll.get()), (1, 3), "补申请一次并在登记后立即返回");

        // 已经在列表里（Denied）或已有系统提示开着时不再重复申请
        let skipped = Cell::new(0);
        register_before_open(|| Ok(Denied), || false, || skipped.set(skipped.get() + 1), |_| {}, || true);
        register_before_open(|| Ok(NotAsked), || true, || skipped.set(skipped.get() + 1), |_| {}, || true);
        assert_eq!(skipped.get(), 0);

        // 探针本身耗时计入 300ms 预算：每次探针耗时 180ms 时，最多补查 2 次即停，不能拖成 6 次串行等待
        let base = Instant::now();
        let elapsed_ms = Cell::new(0u64);
        let slow_polls = Cell::new(0usize);
        register_before_open_with_clock(
            || {
                slow_polls.set(slow_polls.get() + 1);
                if slow_polls.get() > 1 {
                    elapsed_ms.set(elapsed_ms.get() + 180);
                }
                Ok(NotAsked)
            },
            || false,
            || {},
            |d| elapsed_ms.set(elapsed_ms.get() + d.as_millis() as u64),
            || base + Duration::from_millis(elapsed_ms.get()),
            || true,
        );
        assert_eq!(slow_polls.get(), 3, "初查 1 次 + 300ms 预算内最多再查 2 次");
    }

    #[test]
    fn existing_settings_window_without_new_prompt_never_skips_explanation() {
        GUIDED.set(false);
        said();
        // 已拒绝，且系统设置早已开着（例如上次辅助功能页或在后台）：不能跳过说明直接贴小窗
        let system = Fake::new(Ok(Denied));
        system.settings_frontmost.store(true, Ordering::Relaxed);
        guide_with(system.clone(), Denied, &Task::default(), &Guidance::isolated()).unwrap();
        assert_eq!((system.requests(), system.opened_panes(), system.shown(), system.helpers()), (0, 0, 1, 0));

        // 旧辅助功能提示超时未关，且系统设置早已开着：不能跳过说明直接贴小窗
        GUIDED.set(false);
        let mut stale = Fake::new(Ok(NotAsked));
        stale.had_existing = true;
        stale.any_open.store(true, Ordering::Relaxed);
        stale.settings_frontmost.store(true, Ordering::Relaxed);
        guide_with(stale.clone(), NotAsked, &Task::default(), &Guidance::isolated()).unwrap();
        assert_eq!((stale.requests(), stale.opened_panes(), stale.shown(), stale.helpers()), (1, 0, 1, 0));
    }
}
