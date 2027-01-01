//! 动作上下文和惰性变量；每轮只推进一件任务。AppKit 留在主线程，AX/进程等待交给工作线程。
use crate::{
    ax,
    desktop::Ticket,
    helpers::{self, Window},
};
use block2::RcBlock;
use mousetroke_core::{
    i18n::{keys, t},
    schema::{Action, IfRunning, MouseButton, WindowOpKind},
    vars::{self, Vars},
};
use mousetroke_engine::Target;
use mousetroke_core::presets::native::{NativeAction, PreparedAction};
use objc2::{rc::Retained, runtime::ProtocolObject, MainThreadMarker};
use objc2_app_kit::{
    NSApplicationActivationOptions, NSEvent, NSEventModifierFlags, NSEventType, NSPasteboard,
    NSPasteboardItem, NSPasteboardTypeString, NSPasteboardWriting, NSRunningApplication,
    NSWorkspace, NSWorkspaceOpenConfiguration,
};
use objc2_core_graphics::{CGEvent, CGEventField, CGEventTapLocation};
use objc2_foundation::{NSArray, NSError, NSPoint, NSString, NSURL};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

#[derive(Clone)]
struct Request {
    action: Action,
    target: Option<Target>,
    vars: Vars,
    pos: (i32, i32),
    window: Option<Window>,
    /// 截图相关动作放进队列时填。
    seen: Option<crate::ocr::Job>,
    /// “按住左键 + 键”：执行前要先补发 `State::held` 里的抬起（#181）。
    release: bool,
    /// 从桌面起笔的手势才有。
    ticket: Option<Ticket>,
}
/// 触发角（`keep_focus`）不在起笔处生效，不要凭据。
fn ticket(target: Option<&Target>, vars: &Vars) -> Option<Ticket> {
    target.filter(|t| t.is_desktop && !t.keep_focus).map(|t| Ticket::new(t.pid, vars))
}
struct AxResult {
    request: Request,
    title: Option<String>,
    selected: Option<String>,
    needs_selected: bool,
}
struct Backup {
    request: Request,
    saved: Vec<Retained<NSPasteboardItem>>,
    todo: VecDeque<(
        Retained<NSPasteboardItem>,
        Retained<NSString>,
        Retained<NSPasteboardItem>,
    )>,
    count: isize,
    bytes: usize,
    deadline: Instant,
}
enum Pending {
    Ax(mpsc::Receiver<AxResult>),
    Window(mpsc::Receiver<()>),
    Backup(Box<Backup>),
    Keys {
        action: Action,
        deadline: Instant,
    },
    /// 等目标窗口提到最前后再发送按键。
    Raise {
        rx: mpsc::Receiver<()>,
        action: Action,
        deadline: Instant,
    },
    Clipboard {
        request: Box<Request>,
        saved: Vec<Retained<NSPasteboardItem>>,
        count: isize,
        deadline: Instant,
    },
}
#[derive(Default)]
struct State {
    queue: VecDeque<Request>,
    pending: Option<Pending>,
    dry_run: bool,
    /// 还没补发的左键抬起：读选中文字、复制超时也不能让目标程序一直以为左键按着。
    held: Option<Held>,
    /// 等着写剪贴板的，见 [`with_clipboard`]。
    writes: VecDeque<Box<dyn FnOnce()>>,
}
#[derive(Clone, Copy)]
struct Held {
    button: MouseButton,
    /// 最晚补发时刻。
    by: Instant,
    /// 复制、剪切：动作执行完（队列和按键都空闲）再补发。
    after_action: bool,
}
thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
    static BUSY: Cell<bool> = const { Cell::new(false) };
}
pub fn initialize(dry_run: bool) {
    STATE.with(|s| {
        *s.borrow_mut() = State {
            dry_run,
            ..State::default()
        }
    });
}
pub fn enqueue(action: Action, target: Option<Target>, vars: Vars, pos: (i32, i32)) {
    let window = target.as_ref().and_then(crate::targeting::window);
    enqueue_request(Request {
        action,
        ticket: ticket(target.as_ref(), &vars),
        target,
        vars,
        pos,
        window,
        seen: None,
        release: false,
    });
}

/// “按住左键 + 键”（#181）：目标程序会把补发的抬起当成单击，动作在单击之后执行才不会被冲掉；
/// 要读选中文字的动作先读（单击可能清掉选区），读完再补发。在 tap 回调里调用，只记录不发事件。
/// 复制、剪切例外：抬起被当成单击会清掉选区，仍先执行、完成后再补发。
pub fn enqueue_after_release(action: Action, target: Option<Target>, vars: Vars, pos: (i32, i32), button: MouseButton) {
    let after_action = vars::copies_selection(&action, mousetroke_core::caps::Platform::Macos, mousetroke_core::i18n::lang());
    let held = Some(Held { button, by: Instant::now() + Duration::from_millis(500), after_action });
    if let Some(earlier) = STATE.with(|s| std::mem::replace(&mut s.borrow_mut().held, held)) {
        crate::host::queue_release(earlier.button);
    }
    let window = target.as_ref().and_then(crate::targeting::window);
    enqueue_request(Request { action, ticket: ticket(target.as_ref(), &vars), target, vars, pos, window, seen: None, release: !after_action });
}

fn release_held() {
    if let Some(held) = STATE.with(|s| s.borrow_mut().held.take()) {
        crate::host::post_release(held.button);
    }
}
fn enqueue_request(mut request: Request) {
    STATE.with(|s| {
        let mut state = s.borrow_mut();
        if state.queue.len() < 64 {
            if matches!(&request.action, Action::Preset { id, .. } if matches!(id.as_str(), "capture.snip" | "capture.pin" | "capture.ocr" | "capture.llm")) {
                request.seen = Some(crate::ocr::accept());
            }
            state.queue.push_back(request);
        } else {
            crate::log!("动作队列已满，跳过动作");
        }
    });
}
/// 等别的动作用完剪贴板（取选中的文字、粘贴后恢复）再执行 `write`：抢在中间写，
/// 写进去的会被当成选中的文字，或者被恢复的旧内容盖掉。
pub(crate) fn with_clipboard(write: impl FnOnce() + 'static) {
    STATE.with(|s| s.borrow_mut().writes.push_back(Box::new(write)));
    crate::app::wake();
}
struct BusyGuard;
impl Drop for BusyGuard {
    fn drop(&mut self) {
        BUSY.with(|b| b.set(false));
    }
}
/// 仍有排队动作或等待中的后台结果时，主循环保持快节奏。
pub fn busy() -> bool {
    STATE.with(|s| {
        let s = s.borrow();
        !s.queue.is_empty() || s.pending.is_some() || !s.writes.is_empty()
    })
}

pub fn tick() {
    if BUSY.with(|b| b.replace(true)) {
        return;
    }
    let _guard = BusyGuard;
    if let Some(held) = STATE.with(|s| s.borrow().held) {
        if Instant::now() >= held.by {
            crate::log!("动作 500 ms 内未完成，先补发抬起");
            release_held();
        } else if held.after_action && !busy() && !crate::input::busy() {
            release_held();
        }
    }
    let pending = STATE.with(|s| s.borrow_mut().pending.take());
    if let Some(pending) = pending {
        poll(pending);
        return;
    }
    if crate::input::busy() {
        return;
    }
    if !crate::input::preset_text::uses_clipboard() {
        if let Some(write) = STATE.with(|s| s.borrow_mut().writes.pop_front()) {
            write();
            return;
        }
    }
    let (request, dry_run) = STATE.with(|s| {
        let mut s = s.borrow_mut();
        (s.queue.pop_front(), s.dry_run)
    });
    let Some(request) = request else {
        return;
    };
    if request.release && !vars::reads_selection(&request.action, mousetroke_core::caps::Platform::Macos, mousetroke_core::i18n::lang()) {
        release_held();
    }
    // 弹出菜单里选中的动作不经过引擎的检查，这里与引擎一样在桌面上跳过
    if request.target.as_ref().is_some_and(|t| t.is_desktop) && mousetroke_core::action_geometry::skipped_on_desktop(&request.action) {
        crate::log!("桌面上跳过窗口操作、退出与结束程序");
        return;
    }
    // 排队时切了桌面、又圈了一次：已经说过了，不用再执行
    if request.seen.as_ref().is_some_and(crate::ocr::Job::cancelled) {
        return;
    }
    // 嵌在菜单里的「显示手势列表」「在当前程序中禁用手势」：选中后交给引擎（直接触发的引擎已处理）
    if mousetroke_engine::is_engine_action(&request.action) {
        crate::app::with_engine(|engine| engine.run_engine_action(&request.action, request.target, request.vars, request.pos));
        return;
    }
    if let Action::Preset { id, .. } = &request.action {
        if let Some(reason) = mousetroke_core::presets::actions::unavailable_on_this_mac(id, crate::ocr::supported()) {
            crate::ocr::toast(t(reason).into(), 3200);
            if let Some(job) = &request.seen {
                job.told();
            }
            return;
        }
    }
    let Some(action) = mousetroke_engine::prepare_action(request.action.clone(), mousetroke_core::caps::Platform::Macos, mousetroke_core::i18n::lang()) else {
        if let Some(job) = &request.seen {
            job.told();
        }
        return;
    };
    let action = match action {
        PreparedAction::Advanced(action) => action,
        PreparedAction::Native(action) => {
            if dry_run { crate::log!("自测原生动作 dry_run：{}", action.id()); }
            else { dispatch_native(action, request); }
            return;
        }
    };
    let request = Request { action, ..request };
    if dry_run {
        if matches!(request.action, Action::KeySequence { .. }) {
            crate::input::enqueue(request.action);
        } else {
            crate::log!(
                "自测动作 dry_run：{}",
                mousetroke_core::matcher::action_kind(&request.action)
            );
        }
        return;
    }
    let template = match &request.action {
        Action::Shell { script } => script.clone(),
        Action::OpenUrl { url_template, .. } => url_template.clone(),
        Action::LaunchApp { exe, args, .. } => {
            format!("{exe} {}", args.as_deref().unwrap_or_default())
        }
        _ => String::new(),
    };
    let mut request = request;
    if template.contains("%MS_CLIPBOARD_TEXT%") && !request.vars.contains_key("MS_CLIPBOARD_TEXT") {
        request
            .vars
            .insert("MS_CLIPBOARD_TEXT".into(), clipboard_text());
    }
    let needs_selected =
        template.contains("%MS_SELECTED_TEXT%") && !request.vars.contains_key("MS_SELECTED_TEXT");
    let needs_title = template.contains("%MS_WIN_NAME%");
    if needs_selected || needs_title {
        let (tx, rx) = mpsc::sync_channel(1);
        STATE.with(|s| s.borrow_mut().pending = Some(Pending::Ax(rx)));
        std::thread::spawn(move || {
            let title = needs_title.then(|| {
                request
                    .target
                    .as_ref()
                    .map(|t| ax::title(t.pid, request.window.as_ref(), request.pos))
                    .unwrap_or_default()
            });
            let selected = needs_selected.then(ax::selected_text).flatten();
            let _ = tx.send(AxResult {
                request,
                title,
                selected,
                needs_selected,
            });
        });
    } else {
        dispatch(request);
    }
}
/// 手势轨迹的外框（全局逻辑点），没有时为 `None`。
fn gesture_rect(vars: &Vars) -> Option<mousetroke_core::snip::Rect> {
    let num = |k: &str| vars.get(k).and_then(|v| v.parse::<i32>().ok());
    Some(mousetroke_core::snip::Rect::from_points((num("MS_GESTURE_LEFT")?, num("MS_GESTURE_TOP")?), (num("MS_GESTURE_RIGHT")?, num("MS_GESTURE_BOTTOM")?)))
}
fn dispatch_native(action: NativeAction, request: Request) {
    let Request { target, window, pos, vars, seen, .. } = request;
    let id = action.id();
    // 识别文字在自己的线程里做：不能让后面的手势等它
    let start = |selection, operation| {
        let job = seen.expect("set when queued");
        if let Err(error) = crate::ocr::start(selection, operation, gesture_rect(&vars), job.clone()) {
            mousetroke_engine::report_action_failure(id, &error);
            job.told();
        }
    };
    match action {
        NativeAction::Snip { selection, folder } => return start(selection, crate::ocr::Operation::Snip(folder)),
        NativeAction::SnipPin { selection } => return start(selection, crate::ocr::Operation::Pin),
        NativeAction::Ocr { selection, engine, panel } => return start(selection, crate::ocr::Operation::read(engine, panel)),
        NativeAction::Ask { selection, ask, panel } => return start(selection, crate::ocr::Operation::Ask { ask, panel }),
        _ => {}
    }
    let monitors = if matches!(action, NativeAction::Layout(_)) {
        let result = MainThreadMarker::new().ok_or_else(|| "Screen snapshot requires the main thread".into())
            .and_then(crate::preset_actions::monitors);
        match result {
            Ok(monitors) => monitors,
            Err(error) => { mousetroke_engine::report_action_failure(id, &error); return; }
        }
    } else { Vec::new() };
    let (tx, rx) = mpsc::sync_channel(1);
    STATE.with(|s| s.borrow_mut().pending = Some(Pending::Window(rx)));
    std::thread::spawn(move || {
        if let Err(error) = crate::preset_actions::execute(action, target, window, pos, monitors) {
            mousetroke_engine::report_action_failure(id, &error);
        }
        let _ = tx.send(());
        crate::app::wake_from_worker();
    });
}

fn poll(pending: Pending) {
    match pending {
        Pending::Keys { action, deadline } => {
            if Instant::now() >= deadline {
                crate::input::enqueue(action);
            } else {
                STATE.with(|s| s.borrow_mut().pending = Some(Pending::Keys { action, deadline }));
            }
        }
        Pending::Raise { rx, action, deadline } => {
            let next = if matches!(rx.try_recv(), Err(mpsc::TryRecvError::Empty)) {
                Pending::Raise { rx, action, deadline }
            } else {
                Pending::Keys { action, deadline }
            };
            STATE.with(|s| s.borrow_mut().pending = Some(next));
        }
        Pending::Backup(backup) => backup_step(backup),
        Pending::Window(rx) => {
            if matches!(rx.try_recv(), Err(mpsc::TryRecvError::Empty)) {
                STATE.with(|s| s.borrow_mut().pending = Some(Pending::Window(rx)));
            }
        }
        Pending::Ax(rx) => match rx.try_recv() {
            Ok(mut result) => {
                if let Some(title) = result.title {
                    if let Some(target) = &result.request.target {
                        crate::targeting::remember_title(target, title.clone());
                    }
                    result.request.vars.insert("MS_WIN_NAME".into(), title);
                }
                if result.needs_selected && result.selected.is_none() {
                    start_copy(result.request);
                } else {
                    if let Some(text) = result.selected {
                        result.request.vars.insert("MS_SELECTED_TEXT".into(), text);
                    }
                    dispatch(result.request);
                }
            }
            Err(mpsc::TryRecvError::Empty) => {
                STATE.with(|s| s.borrow_mut().pending = Some(Pending::Ax(rx)))
            }
            Err(mpsc::TryRecvError::Disconnected) => crate::log!("AX 工作线程提前结束，跳过动作"),
        },
        Pending::Clipboard {
            mut request,
            saved,
            count,
            deadline,
        } => {
            let pasteboard = pasteboard();
            let changed = pasteboard.changeCount() != count;
            if changed || Instant::now() >= deadline {
                let text = if changed {
                    clipboard_text()
                } else {
                    String::new()
                };
                // 未发生复制时剪贴板原封不动；发生复制则恢复所有已保存 item 的所有数据类型。
                if changed {
                    restore(&pasteboard, &saved);
                }
                request.vars.insert("MS_SELECTED_TEXT".into(), text);
                dispatch(*request);
            } else {
                STATE.with(|s| {
                    s.borrow_mut().pending = Some(Pending::Clipboard {
                        request,
                        saved,
                        count,
                        deadline,
                    })
                });
            }
        }
    }
}
#[cfg(not(test))]
pub(crate) fn pasteboard() -> Retained<NSPasteboard> {
    NSPasteboard::generalPasteboard()
}
/// 测试用自己的剪贴板，不碰系统的。
#[cfg(test)]
pub(crate) fn pasteboard() -> Retained<NSPasteboard> {
    thread_local! { static BOARD: Retained<NSPasteboard> = NSPasteboard::pasteboardWithUniqueName(); }
    BOARD.with(Clone::clone)
}
pub(crate) fn clipboard_text() -> String {
    // 安全：系统提供的字符串 pasteboard 类型常量有效；AppKit 仅在主线程调用。
    unsafe { pasteboard().stringForType(NSPasteboardTypeString) }
        .map(|s| s.to_string())
        .unwrap_or_default()
}
/// 把剪贴板换成这段文字；只在 [`with_clipboard`] 里调用。
pub(crate) fn set_clipboard(text: &str) -> Result<(), String> {
    let board = pasteboard();
    board.clearContents();
    // 安全：系统提供的字符串 pasteboard 类型常量有效；AppKit 仅在主线程调用。
    if unsafe { board.setString_forType(&NSString::from_str(text), NSPasteboardTypeString) } { Ok(()) } else { Err("Write clipboard text failed".into()) }
}
fn start_copy(request: Request) {
    let pasteboard = pasteboard();
    let count = pasteboard.changeCount();
    let mut saved = Vec::new();
    let mut complete = true;
    let mut todo = VecDeque::new();
    if let Some(items) = pasteboard.pasteboardItems() {
        if items.len() > 64 {
            empty_selection(request);
            return;
        }
        for item in items.iter() {
            let copy = NSPasteboardItem::new();
            for kind in item.types().iter() {
                // 文件 promise 可能等待原程序兑现；不在主线程请求这类内容。
                if kind.to_string().to_ascii_lowercase().contains("promise") || todo.len() >= 256 {
                    complete = false;
                    break;
                }
                todo.push_back((item.clone(), kind, copy.clone()));
            }
            saved.push(copy);
        }
    } else if pasteboard.types().is_some_and(|types| !types.is_empty()) {
        // 旧式剪贴板有格式但没有可备份 item 时，不能把它当作空剪贴板清除。
        complete = false;
    }
    if !complete || pasteboard.changeCount() != count {
        empty_selection(request);
        return;
    }
    // 每轮仅复制一个格式，限制总大小和总用时，防止大型剪贴板占满一轮 run loop。
    STATE.with(|s| {
        s.borrow_mut().pending = Some(Pending::Backup(Box::new(Backup {
            request,
            saved,
            todo,
            count,
            bytes: 0,
            deadline: Instant::now() + Duration::from_millis(300),
        })))
    });
}
fn empty_selection(mut request: Request) {
    crate::log!("无法安全采集选区，使用空文本");
    request
        .vars
        .insert("MS_SELECTED_TEXT".into(), String::new());
    dispatch(request);
}
fn backup_step(mut backup: Box<Backup>) {
    let pasteboard = pasteboard();
    if pasteboard.changeCount() != backup.count || Instant::now() >= backup.deadline {
        empty_selection(backup.request);
        return;
    }
    if let Some((item, kind, copy)) = backup.todo.pop_front() {
        let Some(data) = item.dataForType(&kind) else {
            empty_selection(backup.request);
            return;
        };
        backup.bytes = backup.bytes.saturating_add(data.length());
        if backup.bytes > 8 * 1024 * 1024 || !copy.setData_forType(&data, &kind) {
            empty_selection(backup.request);
            return;
        }
        STATE.with(|s| s.borrow_mut().pending = Some(Pending::Backup(backup)));
    } else if crate::input::copy_selection() {
        STATE.with(|s| {
            s.borrow_mut().pending = Some(Pending::Clipboard {
                request: Box::new(backup.request),
                saved: backup.saved,
                count: backup.count,
                deadline: Instant::now() + Duration::from_millis(300),
            })
        });
    } else {
        empty_selection(backup.request);
    }
}
pub fn shutdown() {
    if let Some(Pending::Clipboard { saved, count, .. }) =
        STATE.with(|s| s.borrow_mut().pending.take())
    {
        let pasteboard = pasteboard();
        if pasteboard.changeCount() != count {
            restore(&pasteboard, &saved);
        }
    }
}
fn restore(pasteboard: &NSPasteboard, saved: &[Retained<NSPasteboardItem>]) {
    pasteboard.clearContents();
    if saved.is_empty() {
        return;
    }
    let objects: Vec<&ProtocolObject<dyn NSPasteboardWriting>> = saved
        .iter()
        .map(|item| ProtocolObject::from_ref(&**item))
        .collect();
    if !pasteboard.writeObjects(&NSArray::from_slice(&objects)) {
        crate::log!("恢复剪贴板失败");
    }
}
fn dispatch(request: Request) {
    if request.release {
        release_held();
    }
    let Request {
        action,
        target,
        vars,
        pos,
        window,
        ticket: desktop,
        ..
    } = &request;
    match action {
        Action::KeySequence { .. } => {
            if let Some(ticket) = desktop {
                crate::input::enqueue_to_desktop(action.clone(), ticket.clone());
                return;
            }
            // 按键发给手势开始时鼠标下的窗口：先激活其应用并把该窗口提到最前（#159）；
            // 触发角发给当前前台（#166）
            let Some(target) = target.as_ref().filter(|t| !t.keep_focus) else {
                crate::input::enqueue(action.clone());
                return;
            };
            activate(target.pid);
            let deadline = Instant::now() + Duration::from_millis(30);
            let (pid, window, pos) = (target.pid, window.clone(), *pos);
            let (tx, rx) = mpsc::sync_channel(1);
            STATE.with(|s| {
                s.borrow_mut().pending = Some(Pending::Raise {
                    rx,
                    action: action.clone(),
                    deadline,
                })
            });
            std::thread::spawn(move || {
                ax::raise(pid, window.as_ref(), pos);
                let _ = tx.send(());
            });
        }
        Action::WindowOp {
            op: WindowOpKind::ToggleTopmost,
            ..
        } => {
            mousetroke_engine::push_toast(t(keys::MAC_ACTION_TOPMOST_UNSUPPORTED).into(), 1600);
            crate::log!("macOS 没有公开的跨应用置顶 API");
        }
        Action::WindowOp { op, .. } => {
            if let Some(target) = target {
                let (pid, window, pos, op) = (target.pid, window.clone(), *pos, *op);
                let (tx, rx) = mpsc::sync_channel(1);
                STATE.with(|s| s.borrow_mut().pending = Some(Pending::Window(rx)));
                std::thread::spawn(move || {
                    ax::apply(pid, window.as_ref(), pos, op);
                    let _ = tx.send(());
                });
            }
        }
        Action::Shell { script } => {
            run_shell(vars::expand(script, vars));
        }
        Action::LaunchApp {
            exe,
            args,
            if_running,
            ..
        } => {
            if !mousetroke_core::caps::action_supported(action, mousetroke_core::caps::Platform::Macos) {
                // 规则见 core::caps：提权、按窗口查找、SendKeys 均按普通激活处理。
                crate::log!("启动应用含 macOS 不支持的选项，按普通启动/激活处理");
            }
            launch(
                &vars::expand(exe, vars),
                &vars::expand(args.as_deref().unwrap_or_default(), vars),
                *if_running,
            );
        }
        Action::OpenUrl {
            url_template,
            browser,
            search,
        } => open_url(&vars::expand_url(url_template, *search, vars), browser.as_deref()),
        Action::SystemKey { key, step } => system_key(key, *step),
        Action::Menu { items, .. } => {
            if let Some(mtm) = MainThreadMarker::new() {
                if let Some(action) = crate::menu::popup(items, *pos, mtm) {
                    // 在菜单里的点按不算用户接管：凭据从选中这一刻算起
                    enqueue_request(Request { action, release: false, ticket: ticket(target.as_ref(), vars), ..request.clone() });
                }
            }
        }
        Action::Lua { code } => {
            let ctx = mousetroke_lua::LuaCtx::from_vars(
                *pos,
                target.as_ref().map_or(0, |t| t.wid),
                target.as_ref().map_or(0, |t| t.pid),
                vars,
            );
            // AX 标题只在工作线程读取；主线程不会等待 Lua 完成。
            let (code, window) = (code.clone(), window.clone());
            std::thread::spawn(move || {
                let mut ctx = ctx;
                if ctx.pid != 0 { ctx.title = ax::title(ctx.pid, window.as_ref(), ctx.pos); }
                crate::lua::run(code, ctx);
            });
        }
        // 队列消费时已展开；未识别的动作不进入平台执行器。
        Action::Preset { .. } | Action::Unknown(_) => {}
    }
}
#[allow(deprecated)] // macOS 11 起的兼容激活入口；新激活 API 不能覆盖最低系统版本。
pub(crate) fn activate(pid: u32) {
    if !NSRunningApplication::runningApplicationWithProcessIdentifier(pid as i32).is_some_and(
        |app| app.activateWithOptions(NSApplicationActivationOptions::ActivateIgnoringOtherApps),
    ) {
        crate::log!("激活目标应用失败");
    }
}
fn application_url(exe: &str) -> Option<Retained<NSURL>> {
    if exe.starts_with('/') {
        Some(NSURL::fileURLWithPath(&NSString::from_str(
            exe.trim_end_matches('/'),
        )))
    } else {
        NSWorkspace::sharedWorkspace()
            .URLForApplicationWithBundleIdentifier(&NSString::from_str(exe))
    }
}
fn completion() -> RcBlock<dyn Fn(*mut NSRunningApplication, *mut NSError)> {
    // 不读取错误描述，其中可能含命令参数或 URL 查询；仅记录完成状态。
    RcBlock::new(|app: *mut NSRunningApplication, error: *mut NSError| {
        crate::log!(
            "NSWorkspace 动作完成: success={}",
            error.is_null() && !app.is_null()
        );
    })
}
pub(crate) fn launch(exe: &str, args: &str, if_running: IfRunning) {
    let Some(args) = helpers::arguments(args) else {
        crate::log!("应用参数引号不完整，跳过动作");
        return;
    };
    let Some(url) = application_url(exe) else {
        crate::log!("找不到应用 bundle，跳过动作");
        return;
    };
    let config = NSWorkspaceOpenConfiguration::configuration();
    config.setActivates(true);
    config.setCreatesNewApplicationInstance(if_running == IfRunning::RunAgain);
    let strings: Vec<_> = args.iter().map(|a| NSString::from_str(a)).collect();
    config.setArguments(&NSArray::from_retained_slice(&strings));
    // 先统一交给 LaunchServices；无 bundle 的命令行可执行文件可能被拒绝，才在工作线程回退。
    let executable = (exe.starts_with('/') && !exe.trim_end_matches('/').ends_with(".app"))
        .then(|| exe.to_owned());
    let completed = RcBlock::new(move |app: *mut NSRunningApplication, error: *mut NSError| {
        if !error.is_null() {
            if let Some(exe) = &executable {
                let (exe, args) = (exe.clone(), args.clone());
                process(
                    move || {
                        let mut cmd = Command::new(exe);
                        cmd.args(args);
                        cmd
                    },
                    false,
                );
                return;
            }
        }
        let app = if error.is_null() { unsafe { app.as_ref() } } else { None };
        crate::log!("NSWorkspace 启动完成: success={}", app.is_some());
        // 协作式激活下，后台菜单栏程序发起的启动常停在后台；交给 open 再激活一次。
        if let Some(path) = app
            .filter(|app| if_running != IfRunning::RunAgain && !app.isActive())
            .and_then(|app| app.bundleURL())
            .and_then(|url| url.path())
        {
            let path = path.to_string();
            process(
                move || {
                    let mut cmd = Command::new("/usr/bin/open");
                    cmd.arg("-a").arg(path);
                    cmd
                },
                false,
            );
        }
    });
    NSWorkspace::sharedWorkspace().openApplicationAtURL_configuration_completionHandler(
        &url,
        &config,
        Some(&completed),
    );
}
pub(crate) fn open_url(text: &str, browser: Option<&str>) {
    let Some(url) = NSURL::URLWithString(&NSString::from_str(text)) else {
        crate::log!("URL 无效，跳过动作");
        return;
    };
    let workspace = NSWorkspace::sharedWorkspace();
    if let Some(browser) = browser {
        let Some(app) = application_url(browser) else {
            crate::log!("找不到浏览器 bundle，跳过动作");
            return;
        };
        let config = NSWorkspaceOpenConfiguration::configuration();
        workspace.openURLs_withApplicationAtURL_configuration_completionHandler(
            &NSArray::from_slice(&[&*url]),
            &app,
            &config,
            Some(&completion()),
        );
    } else if !workspace.openURL(&url) {
        crate::log!("打开 URL 失败");
    }
}
static PROCESSES: AtomicUsize = AtomicUsize::new(0);
/// 普通 Shell 动作先展开变量；Lua cmd 直接运行传入脚本，与 Windows API 一致。
pub(crate) fn run_shell(script: String) {
    process(move || {
        let mut cmd = Command::new("/bin/zsh");
        cmd.args(["-c", &script]);
        cmd
    }, true);
}
fn process(build: impl FnOnce() -> Command + Send + 'static, shell: bool) {
    if PROCESSES.fetch_add(1, Ordering::Relaxed) >= 16 {
        PROCESSES.fetch_sub(1, Ordering::Relaxed);
        crate::log!("后台进程已达上限，跳过动作");
        return;
    }
    std::thread::spawn(move || {
        use std::os::unix::process::CommandExt;
        let result = build()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .and_then(|mut child| child.wait());
        match result {
            Ok(status) if shell => crate::log!("ran shell action: exit_status={status}"),
            Ok(status) => crate::log!("应用进程结束: exit_status={status}"),
            Err(_) => crate::log!("后台进程启动或等待失败"),
        }
        PROCESSES.fetch_sub(1, Ordering::Relaxed);
    });
}
/// `step`：音量、亮度每次调整的幅度（%）。系统键每下一档（1/16 ≈ 6.25%），
/// 按幅度折算成按几下，向下取整、至少一下（默认的 2%/10% 仍是一下，#166）。
fn system_key(key: &str, step: Option<u32>) {
    let Some(code) = helpers::media_code(key) else {
        crate::log!("未知系统键，跳过动作");
        return;
    };
    if code == 2 || code == 3 {
        crate::log!("亮度键仅支持内建屏幕，外接 DDC 不在本阶段范围");
    }
    let events: Option<Vec<_>> = [true, false].into_iter().map(|down| {
        let event = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(NSEventType::SystemDefined, NSPoint::new(0.0, 0.0), NSEventModifierFlags::empty(), 0.0, 0, None, 8, helpers::media_data1(code, down), 0)?;
        let cg = event.CGEvent()?;
        CGEvent::set_integer_value_field(Some(&cg), CGEventField::EventSourceUserData, crate::events::INJECT_TAG);
        Some(cg)
    }).collect();
    let Some(events) = events else {
        crate::log!("创建系统键事件失败");
        return;
    };
    let presses = if code <= 3 { helpers::media_presses(step) } else { 1 };
    for _ in 0..presses {
        for event in &events {
            CGEvent::post(CGEventTapLocation::HIDEventTap, Some(event));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{desktop::tests::RESULT, events::tests::PRESSED, input::tests::{FRONT, SENT_TO}};

    /// 弹出菜单里选中的动作直接入队，不经过引擎的检查：“退出程序”会向访达发 ⌘Q，“强制结束程序”会结束访达。
    #[test]
    fn desktop_skips_quit_chosen_from_a_menu() {
        initialize(true);
        for (is_desktop, sent) in [(true, false), (false, true)] {
            let target = Target { wid: 1, pid: 1, exe: None, is_desktop, class: String::new(), keep_focus: false };
            let action = Action::Preset { id: "app.quit".into(), params: Default::default() };
            enqueue_request(Request { action, target: Some(target), vars: Vars::new(), pos: (0, 0), window: None, seen: None, release: false, ticket: None });
            tick();
            assert_eq!(crate::input::busy(), sent);
        }
    }

    /// 不存在的进程，激活它没有任何效果。
    const FINDER: u32 = u32::MAX;
    const OTHER: u32 = 1;
    /// 在桌面上画手势发 `keys`；不真的发键。
    fn desktop_keys(keys: &str, front: u32, keep_focus: bool) {
        crate::input::initialize(true);
        FRONT.set(Some(front));
        PRESSED.set(Some(1));
        if RESULT.get().is_none() { RESULT.set(Some(Ok(()))); }
        let vars = Vars::from([("MS_MOUSE_X".into(), "10".into()), ("MS_MOUSE_Y".into(), "20".into())]);
        let target = Target { wid: 1, pid: FINDER, exe: None, is_desktop: true, class: String::new(), keep_focus };
        let action = Action::KeySequence { keys: keys.into(), mode: Default::default(), secured: false };
        dispatch(Request { action, ticket: ticket(Some(&target), &vars), target: Some(target), vars, pos: (0, 0), window: None, seen: None, release: false });
        // 这一拍激活访达
        crate::input::tick();
    }
    /// 过 `ms` 毫秒后，前台换成 `front`，计时器再走一拍。
    fn after(ms: u64, front: u32) {
        std::thread::sleep(Duration::from_millis(ms));
        FRONT.set(Some(front));
        crate::input::tick();
        tick();
    }
    /// 每组按键发出时的前台程序；到这里应已全部结束。
    fn sent() -> Vec<u32> {
        assert!(!busy() && !crate::input::busy());
        SENT_TO.take()
    }

    #[test]
    fn desktop_keys_stop_when_finder_loses_the_front_after_the_check() {
        desktop_keys("#n", FINDER, false);
        after(35, FINDER);
        after(0, OTHER);
        after(0, OTHER);
        assert!(sent().iter().all(|pid| *pid == FINDER));
    }

    #[test]
    fn desktop_keys_stop_when_finder_loses_the_front_while_sleeping() {
        // 等待在中间：余下的丢弃
        desktop_keys("#a{SLEEP 40}#b", FINDER, false);
        after(35, FINDER);
        after(0, FINDER);
        after(45, OTHER);
        after(0, OTHER);
        assert_eq!(sent(), [FINDER]);
        // 访达一直在前台：照常发完
        desktop_keys("#a{SLEEP 40}#b", FINDER, false);
        after(35, FINDER);
        after(0, FINDER);
        after(45, FINDER);
        after(0, FINDER);
        assert_eq!(sent(), [FINDER, FINDER]);
    }

    #[test]
    fn desktop_keys_give_up_after_one_second() {
        // 一直没到前台：等到时限为止
        desktop_keys("#n", OTHER, false);
        after(600, OTHER);
        assert!(crate::input::busy());
        after(410, OTHER);
        assert!(sent().is_empty());
        // 超过时限访达才到前台，计时器也刚好到这时才走
        desktop_keys("#n", OTHER, false);
        after(600, OTHER);
        after(410, FINDER);
        after(0, FINDER);
        assert!(sent().is_empty());
    }

    /// 访达在前台、桌面却拿不到焦点（焦点还在访达窗口里）：一个键都不发。
    #[test]
    fn desktop_keys_are_dropped_without_desktop_focus() {
        RESULT.set(Some(Err("no focus")));
        desktop_keys("#n", FINDER, false);
        after(35, FINDER);
        after(0, FINDER);
        assert!(sent().is_empty());
    }

    /// 走完整的入队流程，但按键只记录不投递。
    fn enqueue_desktop(keys: &str) {
        crate::input::initialize(true);
        STATE.with(|s| s.borrow_mut().dry_run = false);
        FRONT.set(Some(FINDER));
        RESULT.set(Some(Ok(())));
        PRESSED.set(Some(1));
        let vars = Vars::from([("MS_MOUSE_X".into(), "10".into()), ("MS_MOUSE_Y".into(), "20".into())]);
        let target = Target { wid: 1, pid: FINDER, exe: None, is_desktop: true, class: String::new(), keep_focus: false };
        enqueue(Action::KeySequence { keys: keys.into(), mode: Default::default(), secured: false }, Some(target), vars, (0, 0));
    }
    /// 走到全部结束。
    fn finish() -> usize {
        while busy() || crate::input::busy() { after(5, FINDER); }
        sent().len()
    }

    /// 排队时、开头的等待里、两组按键之间，用户又按了鼠标或键盘：整次作废。访达自己一直在前台也一样。
    #[test]
    fn desktop_keys_are_void_once_the_user_presses_anything() {
        enqueue_desktop("{ENTER}");
        assert_eq!(finish(), 1);
        enqueue_desktop("{ENTER}");
        PRESSED.set(Some(2));
        assert_eq!(finish(), 0, "还在排队");
        enqueue_desktop("{SLEEP 80}{ENTER}");
        after(0, FINDER);
        after(35, FINDER);
        PRESSED.set(Some(2));
        assert_eq!(finish(), 0, "开头的等待");
        enqueue_desktop("#a{SLEEP 80}#b");
        after(0, FINDER);
        after(35, FINDER);
        after(35, FINDER);
        PRESSED.set(Some(2));
        assert_eq!(finish(), 1, "两组之间");
    }

    /// 作废后不用等完余下的等待，后面排队的动作才能接着执行。
    #[test]
    fn void_desktop_keys_do_not_hold_up_the_queue() {
        enqueue_desktop("{SLEEP 60000}{ENTER}");
        after(0, FINDER);
        after(0, FINDER);
        assert!(crate::input::busy());
        PRESSED.set(Some(2));
        // 后面排入的动作不用等完 60 秒，且只发新动作的按键
        enqueue(Action::KeySequence { keys: "{ENTER}".into(), mode: Default::default(), secured: false }, None, Vars::new(), (0, 0));
        after(0, OTHER);
        after(0, OTHER);
        assert_eq!(sent(), [OTHER]);
    }

    /// 焦点在第一个键之前才确认，开头的等待期间变了也认得出。
    #[test]
    fn desktop_focus_is_confirmed_right_before_the_first_key() {
        enqueue_desktop("{SLEEP 80}{ENTER}");
        after(0, FINDER);
        after(35, FINDER);
        RESULT.set(Some(Err("no focus")));
        assert_eq!(finish(), 0);
    }

    /// 只有鼠标、滚轮和等待的序列用不着桌面的焦点，不能为它补点。
    #[test]
    fn mouse_only_sequences_do_not_need_the_desktop_focus() {
        for (keys, groups) in [("{MOUSE_WHEEL 120}", 1), ("{MOUSE_LEFT}", 1), ("{SLEEP 20}", 0), ("{MOUSE_LEFT}{ENTER}", 1)] {
            enqueue_desktop(keys);
            RESULT.set(Some(Err("no focus")));
            assert_eq!(finish(), groups, "{keys}");
        }
    }

    /// 触发角的按键照旧发给当前前台，也不去动桌面的焦点。
    #[test]
    fn desktop_edge_keys_go_to_the_front_app() {
        RESULT.set(Some(Err("no focus")));
        desktop_keys("#n", OTHER, true);
        after(0, OTHER);
        assert_eq!(sent(), [OTHER]);
    }

    #[test]
    fn dry_run_discards_side_effects_before_ax_pasteboard_or_appkit() {
        initialize(true);
        for action in [
            Action::WindowOp {
                op: WindowOpKind::Close,
                allow_child: false,
            },
            Action::WindowOp {
                op: WindowOpKind::ToggleTopmost,
                allow_child: false,
            },
            Action::Shell {
                script: "%MS_SELECTED_TEXT% %MS_WIN_NAME%".into(),
            },
            Action::OpenUrl {
                url_template: "%MS_SELECTED_TEXT%".into(),
                browser: None,
                search: false,
            },
            Action::SystemKey { key: "PLAY".into(), step: None },
            Action::Menu {
                columns: 2,
                items: Vec::new(),
            },
            Action::LaunchApp {
                exe: "com.apple.ActivityMonitor".into(),
                args: None,
                elevate: true,
                win_class: None,
                win_title: None,
                regex: false,
                activate_by_identity: false,
                if_running: IfRunning::RunAgain,
            },
            Action::Lua {
                code: "unused".into(),
            },
        ] {
            enqueue(action, None, Vars::new(), (0, 0));
            tick();
            STATE.with(|s| {
                let s = s.borrow();
                assert!(s.queue.is_empty() && s.pending.is_none());
            });
        }
        assert_eq!(PROCESSES.load(Ordering::Relaxed), 0);
    }

    /// 「搜索选中的文字」正等 ⌘C 的结果，这时识别好了要写剪贴板。
    #[test]
    fn recognized_text_never_passes_for_the_selection() {
        let out = std::env::temp_dir().join(format!("mousetroke-selection-{}", std::process::id()));
        let board = pasteboard();
        set_clipboard("原来的内容").unwrap();
        STATE.with(|s| {
            s.borrow_mut().pending = Some(Pending::Clipboard {
                request: Box::new(Request {
                    // 代替打开搜索网址：把要搜的词写进文件
                    action: Action::Shell { script: format!("printf '[%s]' '%MS_SELECTED_TEXT%' > '{}'", out.display()) },
                    target: None,
                    vars: Vars::new(),
                    pos: (0, 0),
                    window: None,
                    seen: None,
                    ticket: None,
                    release: false,
                }),
                saved: vec![],
                count: board.changeCount(),
                deadline: Instant::now() + Duration::from_millis(50),
            })
        });
        with_clipboard(|| set_clipboard("识别出的文字").unwrap());
        let started = Instant::now();
        while (busy() || !std::fs::read_to_string(&out).is_ok_and(|s| s.ends_with(']'))) && started.elapsed() < Duration::from_secs(5) {
            tick();
            std::thread::sleep(Duration::from_millis(5));
        }
        let searched = std::fs::read_to_string(&out).unwrap();
        std::fs::remove_file(&out).unwrap();
        assert_eq!((searched.as_str(), clipboard_text().as_str()), ("[]", "识别出的文字"));
    }

    #[test]
    fn desktop_recognition_keeps_both_the_ticket_and_the_cancellable_job() {
        let target = Target { wid: 1, pid: FINDER, exe: None, is_desktop: true, class: String::new(), keep_focus: false };
        let vars = Vars::from([("MS_MOUSE_X".into(), "10".into()), ("MS_MOUSE_Y".into(), "20".into())]);
        enqueue(Action::Preset { id: "capture.ocr".into(), params: Default::default() }, Some(target), vars, (0, 0));
        let request = STATE.with(|s| s.borrow_mut().queue.pop_front().unwrap());
        assert_eq!(request.ticket.unwrap().finder, FINDER);
        let job = request.seen.unwrap();
        assert!(!job.cancelled());
        crate::ocr::interrupt();
        assert!(job.cancelled());
    }

    #[test]
    fn a_recognition_dropped_while_queued_says_nothing_more() {
        use crate::ocr::tests::{said, OLD_SYSTEM};
        let circle = || {
            let action = Action::Preset { id: "capture.ocr".into(), params: Default::default() };
            enqueue(action, None, Vars::new(), (0, 0));
        };
        OLD_SYSTEM.set(true);
        circle();
        crate::ocr::interrupt();
        tick();
        assert_eq!(said(), [t(keys::OCR_INTERRUPTED)], "不能再说系统太旧");
        circle();
        tick();
        crate::ocr::interrupt();
        assert_eq!(said(), [t(keys::PRESET_STATUS_NEEDS_MACOS_14)]);
    }
}
