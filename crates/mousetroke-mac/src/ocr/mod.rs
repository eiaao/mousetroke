//! 截图标注、钉图、识别文字和交给大模型（`capture.snip`、`capture.pin`、`capture.ocr`、`capture.llm`，macOS 14 起）：圈一下就识别圈内的文字，显示在小面板里，或直接复制。
//!
//! 截图识别，要有屏幕录制权限；没有时不截图，直接引导授权（[`access`]）。
//! 自动、系统和从 Windows 带来的微信识别用本机 Vision；只有明确选用大模型才发送选区。
//! 截图和识别都在自己的线程里，不占用手势。图和文字不写日志，只有用户主动保存才落盘。
pub(crate) mod access;
mod capture;
mod coords;
mod markdown;
#[cfg(test)]
mod model_test;
mod output;
mod panel;
pub(crate) mod pin;
mod select;
pub(crate) mod vision;
pub(crate) mod window;

use access::Prompts;
use crate::permissions::ScreenRecording;
use block2::RcBlock;
use capture::{Error, Image};
use mousetroke_core::i18n::{keys, t, tf};
use mousetroke_core::ocr::OcrEngine;
use mousetroke_core::presets::native::{Ask, ReadPanel, SnipSelection};
use mousetroke_core::schema::{Action, Config};
use mousetroke_core::snip::Rect;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSWorkspace, NSWorkspaceActiveSpaceDidChangeNotification};
use std::cell::RefCell;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{mpsc, Arc, Mutex, Once};
use std::time::{Duration, Instant};

/// R 恢复上次确认的选区。只记位置，不保留画面。
static LAST_AREA: Mutex<Option<Rect>> = Mutex::new(None);

/// 手势范围的最小边长（逻辑点），更小的不像是在圈文字，改为自己框选。
const MIN_SIZE: i32 = 10;
/// 这么久还没出结果才显示“正在识别”，免得闪一下。
const BUSY_AFTER: Duration = Duration::from_millis(300);
/// 这么久还没出结果、又没有识别过，多半是系统在编译模型。
const PREPARING_AFTER: Duration = Duration::from_secs(2);

/// 一次识别的标记，从收到手势一直管到有了交代：结果、说明、出错、被打断都算，只交代一次。
/// 作废后不再显示、截图，子进程一并结束。
#[derive(Clone, Default)]
pub struct Task(Arc<AtomicU8>);

/// 用户还在等，什么都还没告诉他。
const WAITING: u8 = 0;
const TOLD: u8 = 1;
const VOID: u8 = 2;

impl Task {
    /// 已经给了交代。之前交代过或者已经作废时返回 `false`。
    pub fn tell(&self) -> bool {
        self.0.compare_exchange(WAITING, TOLD, Ordering::Relaxed, Ordering::Relaxed).is_ok()
    }
    /// 作废；返回用户是不是还在等。
    pub fn cancel(&self) -> bool {
        self.0.swap(VOID, Ordering::Relaxed) == WAITING
    }
    pub fn cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed) == VOID
    }
    /// 截图、传图之前都先看一眼。
    pub fn live(&self) -> Result<(), String> {
        if self.cancelled() { Err("Cancelled".into()) } else { Ok(()) }
    }
}

/// 收到的一次请求，携带收到时即确定的权限引导序号，避免旧识别预检慢返回反过来作废后发的权限请求。
#[derive(Clone)]
pub(crate) struct Job(Task, access::Guidance);

impl Job {
    /// 排队时已经作废，不用再执行。
    pub(crate) fn cancelled(&self) -> bool {
        self.0.cancelled()
    }
    /// 这个动作没有执行，原因已经说过了。
    pub(crate) fn told(&self) {
        self.0.tell();
    }
}

thread_local! {
    /// 最近一次识别，可能还排着队；没有识别过时为空。只在主线程用。
    static CURRENT: RefCell<Option<Task>> = const { RefCell::new(None) };
}

/// 截图接口要 macOS 14。
pub fn supported() -> bool {
    #[cfg(test)]
    if tests::OLD_SYSTEM.get() {
        return false;
    }
    objc2::available!(macos = 14.0)
}

/// 截图标注和钉图都能直接识别文字，和本机识别动作共用后台预热。
pub(crate) fn prepare(config: &Config) {
    watch_spaces();
    if supported() && uses(config) {
        vision::warm();
    }
}

fn uses(config: &Config) -> bool {
    let mut found = false;
    for binding in config.all_bindings().filter(|b| !b.disabled && !b.draft) {
        binding.action.visit(&mut |action| {
            if let Action::Preset { id, params } = action {
                found |= matches!(id.as_str(), "capture.snip" | "capture.pin") || (id == "capture.ocr" && params.get("engine").and_then(|e| e.as_str()) != Some("ocr_llm"));
            }
        });
    }
    found
}

/// 收到识别文字的请求，还没轮到执行。之前的那次作废。在 tap 回调里调用，不查询也不关窗口。
pub(crate) fn accept() -> Job {
    let task = Task::default();
    if let Some(earlier) = CURRENT.replace(Some(task.clone())) {
        earlier.cancel();
    }
    // 收到请求时即确定本轮引导的先后序号，同时作废更早尚未落地的录屏引导。
    let guidance = access::Guidance::claim();
    Job(task, guidance)
}

/// 切换桌面、屏幕变化时作废，排着队的也算。用户还在等的话告诉他。
pub(crate) fn interrupt() {
    if let Some(task) = CURRENT.take() {
        abandon(&task);
    }
    close_windows();
}

/// 这次识别被打断了；用户还在等的话告诉他。
fn abandon(task: &Task) {
    if task.cancel() {
        toast(t(keys::OCR_INTERRUPTED).into(), 3200);
    }
}

/// 退出时用：作废正在进行的识别，关掉它的窗口。
pub(crate) fn dismiss() {
    if let Some(task) = CURRENT.take() {
        task.cancel();
    }
    crate::permission_helper::invalidate_pending();
    close_windows();
}

/// 识别文字的提示都从这里出去。
pub(crate) fn toast(text: String, ms: u64) {
    #[cfg(test)]
    tests::SAID.with_borrow_mut(|said| said.push(text.clone()));
    mousetroke_engine::push_toast(text, ms);
}

#[cfg(not(test))]
use crate::preset_actions::on_main;
/// 测试里没有主循环，就地执行。
#[cfg(test)]
fn on_main<R>(f: impl FnOnce() -> Result<R, String>) -> Result<R, String> {
    f()
}

fn close_windows() {
    panel::close();
    select::close();
    access::close();
}

/// 正在框选：鼠标和键盘这时归框选界面，不识别手势。
pub(crate) fn selecting() -> bool {
    select::is_open()
}

pub(crate) enum Operation {
    Snip(Option<String>),
    Pin,
    System(Option<ReadPanel>),
    Model(Option<ReadPanel>),
    Ask { ask: Ask, panel: bool },
}

impl Operation {
    pub fn read(engine: OcrEngine, panel: Option<ReadPanel>) -> Self {
        match engine {
            OcrEngine::Llm => Self::Model(panel),
            OcrEngine::Auto | OcrEngine::System | OcrEngine::WeChat => Self::System(panel),
        }
    }
}

/// 开始一次识别，立即返回；只在主线程调用。`stroke` 是手势画的范围。
pub(crate) fn start(selection: SnipSelection, operation: Operation, stroke: Option<Rect>, job: Job) -> Result<(), String> {
    let Job(task, guidance) = job;
    close_windows();
    let screens = crate::preset_actions::monitors(main_thread())?;
    let screens: Vec<Rect> = screens.iter().map(|m| Rect::new(m.bounds.x as i32, m.bounds.y as i32, m.bounds.width as i32, m.bounds.height as i32)).collect();
    let run = move || {
        let failure = if matches!(operation, Operation::Snip(_) | Operation::Pin) { output::failed } else { failed };
        if let Err(error) = run(selection, operation, stroke, &screens, &task, &guidance) {
            failure(&task, &error);
        }
    };
    std::thread::Builder::new().name("read-text".into()).spawn(run).map(|_| ()).map_err(|e| e.to_string())
}

/// 出错了；已经作废或者交代过的只记日志。
fn failed(task: &Task, error: &str) {
    if task.cancelled() {
        return;
    }
    crate::log!("识别文字失败：{error}");
    // 直接放进提示队列：出错可能正是因为主线程没有回应
    if task.tell() {
        toast(tf(keys::OCR_FAILED, &[("error", error)]), 3200);
    }
}

fn main_thread() -> MainThreadMarker {
    MainThreadMarker::new().expect("runs on the main thread")
}

/// 在主线程做这次识别的一步：开窗、提示、写剪贴板、申请权限都从这里走。
/// 作废也只发生在主线程，所以查过没有作废就一定还有效；已经作废的不做，返回 `None`。
fn step<R: Send + 'static>(task: &Task, f: impl FnOnce() -> Result<R, String> + Send + 'static) -> Result<Option<R>, String> {
    let task = task.clone();
    on_main(move || if task.cancelled() { Ok(None) } else { f().map(Some) })
}

/// 在主线程显示这次的结果或说明，显示出来才算有了交代。
fn tell(task: &Task, show: impl FnOnce() -> Result<(), String> + Send + 'static) -> Result<(), String> {
    let told = task.clone();
    step(task, move || {
        show()?;
        told.tell();
        Ok(())
    })
    .map(|_| ())
}

fn tell_toast(task: &Task, text: String, ms: u64) -> Result<(), String> {
    tell(task, move || {
        toast(text, ms);
        Ok(())
    })
}

fn run(selection: SnipSelection, mut operation: Operation, stroke: Option<Rect>, screens: &[Rect], task: &Task, guidance: &access::Guidance) -> Result<(), String> {
    let started = Instant::now();
    let stroke = stroke.and_then(|area| usable(area, screens));
    let mut access = ScreenRecording::check_fresh()?;
    let circled = stroke.filter(|_| selection == SnipSelection::GestureCopy);

    let (area, image, marked, output) = if let Some(area) = circled {
        let Some(image) = allowed(&mut access, task, || capture::region(area, task))? else { return access::guide(access, task, guidance) };
        (area, image, None, None)
    } else {
        let before = Prompts::before_capture();
        let Some(frozen) = allowed(&mut access, task, || capture::freeze(task))? else { return access::guide(access, task, guidance) };
        let stroke = stroke.filter(|_| selection == SnipSelection::Gesture);
        let (label, folder) = match &operation {
            Operation::Snip(folder) => (None, folder.clone()),
            Operation::Pin => (None, None),
            Operation::System(_) => (Some(t(keys::PIN_OCR).to_string()), None),
            Operation::Model(_) => (Some(t(keys::READ_SOURCE_LLM).to_string()), None),
            Operation::Ask { ask, .. } => (Some(ask.name.clone()), None),
        };
        let instant = match operation {
            Operation::Pin => Some(select::Quick::Pin),
            _ if selection == SnipSelection::ManualCopy => Some(select::Quick::Copy),
            _ => None,
        };
        let options = select::Options { label, folder, instant };
        let Some(select::Selection { area, marked, output }) = choose(&frozen, screens, stroke, &before, task, options)? else { return Ok(()) };
        // 钉图保留原图以供本机识别。复制、保存和明确选用的大模型只取标注后的画面。
        let crop = || frozen.crop(area).map_err(|e| format!("{e:?}"));
        match output {
            select::Finish::Pin => {
                operation = Operation::Pin;
                (area, crop()?, marked, None)
            }
            select::Finish::Read if matches!(operation, Operation::System(_) | Operation::Snip(_)) => (area, crop()?, None, None),
            select::Finish::Read => (area, marked.map_or_else(crop, Ok)?, None, None),
            select::Finish::Export(out) => (area, marked.map_or_else(crop, Ok)?, None, Some(out)),
        }
    };
    task.live()?;
    *LAST_AREA.lock().unwrap() = Some(area);
    crate::log!("截图 {}×{}，{} ms", image.w, image.h, started.elapsed().as_millis());
    if let Some(output) = output {
        return output::send(&image, output, task);
    }
    match operation {
        Operation::Pin => tell(task, move || pin::show(area, image, marked)),
        Operation::Snip(_) if circled.is_some() => output::send(&image, output::Output::Copy, task),
        Operation::Snip(_) => recognize(image, None, area, task),
        Operation::System(links) => recognize(image, links, area, task),
        Operation::Model(links) => model(image, area, task, None, links.is_some(), links),
        Operation::Ask { ask, panel } => model(image, area, task, Some(ask), panel, None),
    }
}

/// 有权限才截图。被系统拒绝（刚关掉权限，或者拒绝了再次确认）时按没有权限处理，不当成出错。
fn allowed<T>(access: &mut ScreenRecording, task: &Task, shoot: impl FnOnce() -> Result<T, Error>) -> Result<Option<T>, String> {
    if *access != ScreenRecording::Granted {
        return Ok(None);
    }
    task.live()?;
    match shoot() {
        Ok(value) => Ok(Some(value)),
        Err(Error::Denied) => {
            *access = ScreenRecording::Denied;
            Ok(None)
        }
        Err(Error::Failed(error)) => Err(error),
    }
}

/// 手势范围在屏幕内的部分；太小的不能用。
fn usable(area: Rect, screens: &[Rect]) -> Option<Rect> {
    let bounds = screens.iter().fold(Rect::default(), |all, s| all.union(s));
    area.intersect(&bounds).filter(|a| a.w >= MIN_SIZE && a.h >= MIN_SIZE)
}

/// 让用户框选，取消时返回 `None`。
fn choose(frozen: &capture::Frozen, screens: &[Rect], stroke: Option<Rect>, before: &Prompts, task: &Task, options: select::Options) -> Result<Option<select::Selection>, String> {
    let pictures = frozen.clone();
    let windows = crate::targeting::on_screen()
        .iter()
        .map(|w| (w.layer, Rect::new(w.bounds.x as i32, w.bounds.y as i32, w.bounds.w as i32, w.bounds.h as i32)))
        // 铺满整屏的非普通层窗口是透明的壳，点不到
        .filter(|(layer, r)| *layer == 0 || !screens.contains(r))
        .map(|(_, r)| r)
        .collect();
    if before.asking() {
        return selection_closed(task, true).map(|()| None);
    }
    let (tx, rx) = mpsc::channel();
    if step(task, {
        let task = task.clone();
        move || select::open(main_thread(), pictures, windows, stroke, options, task, tx)
    })?.is_none() {
        return Ok(None);
    }
    loop {
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(Some(area)) => return Ok(Some(area)),
            Ok(None) => {
                // 系统的提示窗、切换桌面的通知可能比失焦晚一点到
                std::thread::sleep(Duration::from_millis(500));
                return selection_closed(task, before.asking()).map(|()| None);
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err("The selection window is gone".into()),
            // 截图时系统要用户再确认一次，来得晚：框选铺满全屏会盖住它，让出屏幕
            Err(mpsc::RecvTimeoutError::Timeout) if before.asking() => {
                step(task, || {
                    select::close();
                    Ok(())
                })?;
                return selection_closed(task, true).map(|()| None);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
}

/// 框选没有选出范围就关了：是系统在等用户回应就说一声，否则当作用户自己取消。
fn selection_closed(task: &Task, asking: bool) -> Result<(), String> {
    if asking {
        return tell_toast(task, t(keys::OCR_ANSWER_PROMPT).into(), 4000);
    }
    task.cancel();
    Ok(())
}

/// 只有在圈选或框选确认后，才会把裁好的选区交给已设置的服务商。
fn model(image: Image, area: Rect, task: &Task, ask: Option<Ask>, panel: bool, links: Option<ReadPanel>) -> Result<(), String> {
    if panel {
        let busy = task.clone();
        step(task, move || panel::wait(main_thread(), area, links, busy))?;
    } else {
        let note = t(if ask.is_some() { keys::ASK_GENERATING } else { keys::READ_RECOGNIZING });
        step(task, move || {
            toast(note.into(), 1600);
            Ok(())
        })?;
    }
    task.live()?;
    let result = objc2::rc::autoreleasepool(|_| {
        let store = crate::llm::load().map_err(|e| tf(keys::ERROR_READ_FILE, &[("path", "Keychain"), ("err", &e)]))?;
        let settings = store.settings().map_err(|e| e.message())?;
        let image = crate::labs::image(&image.px, image.w, image.h).ok_or("Create image")?;
        let bytes = crate::llm::encode(&image).map_err(|e| e.message())?;
        match &ask {
            Some(ask) => {
                let answer = crate::llm::ask(&settings, &bytes, ask, task).map_err(|e| e.message())?;
                let title = tf(keys::ASK_TITLE, &[("name", &ask.name)]);
                let note = if answer.cut { format!("{title} · {}", t(keys::ASK_CUT)) } else { title };
                Ok((answer.raw.unwrap_or(answer.text), note, None))
            }
            None => {
                let text = crate::llm::recognize(&settings, &bytes, task).map_err(|e| e.message())?;
                Ok((text, t(keys::READ_SOURCE_LLM).into(), (!settings.ocr_only).then_some(settings)))
            }
        }
    });
    let (text, note, translator) = match result {
        Ok((text, _, _)) if text.trim().is_empty() => (String::new(), t(if ask.is_some() { keys::ASK_EMPTY } else { keys::OCR_EMPTY }).into(), None),
        Ok(answer) => answer,
        Err(error) => (String::new(), error, None),
    };
    if panel {
        return tell(task, move || {
            panel::finish_model(&note, text, translator);
            Ok(())
        });
    }
    if text.is_empty() {
        return tell_toast(task, note, 3200);
    }
    deliver(None, area, "", text, task)
}

/// 识别截图；久了就先显示“正在识别”。
fn recognize(image: Image, links: Option<ReadPanel>, area: Rect, task: &Task) -> Result<(), String> {
    let started = Instant::now();
    let (tx, rx) = mpsc::channel();
    let worker = task.clone();
    std::thread::spawn(move || tx.send(vision::recognize(&image, &worker)));
    let mut result = rx.recv_timeout(BUSY_AFTER).ok();
    let mut waiting = false;
    if result.is_none() {
        if let Some(links) = links.clone() {
            waiting = true;
            let busy = task.clone();
            step(task, move || panel::wait(main_thread(), area, Some(links), busy))?;
        }
        if !vision::ready() {
            result = rx.recv_timeout(PREPARING_AFTER - BUSY_AFTER).ok();
            if result.is_none() {
                crate::log!("识别文字：等系统准备模型");
                step(task, move || {
                    if waiting { panel::set_note(t(keys::OCR_PREPARING)) } else { toast(t(keys::OCR_PREPARING).into(), 5000) }
                    Ok(())
                })?;
            }
        }
    }
    let result = match result {
        Some(result) => result,
        None => rx.recv().map_err(|e| e.to_string())?,
    };
    crate::log!("识别文字：{}，{} ms", if result.is_ok() { "成功" } else { "失败" }, started.elapsed().as_millis());
    let source = t(keys::READ_SOURCE_SYSTEM_MAC);
    if waiting {
        let show = move || {
            match result {
                Ok(text) if text.is_empty() => panel::finish(t(keys::OCR_EMPTY), ""),
                Ok(text) => panel::finish(source, &text),
                Err(error) => panel::finish(&tf(keys::OCR_FAILED, &[("error", &error)]), ""),
            }
            Ok(())
        };
        return tell(task, show);
    }
    deliver(links, area, source, result?, task)
}

/// 显示在面板里，或直接复制并提示。
fn deliver(links: Option<ReadPanel>, area: Rect, source: &'static str, text: String, task: &Task) -> Result<(), String> {
    match links {
        Some(links) => tell(task, move || panel::show(main_thread(), area, links, if text.is_empty() { t(keys::OCR_EMPTY) } else { source }, &text)),
        None if text.is_empty() => tell_toast(task, t(keys::OCR_EMPTY).into(), 2400),
        None => {
            let copying = task.clone();
            step(task, move || {
                copy(text, copying);
                Ok(())
            })
            .map(|_| ())
        }
    }
}

/// 轮到时把文字写进剪贴板，写好才提示。提示里不带文字：切换桌面后它还会留一会儿。
fn copy(text: String, task: Task) {
    crate::actions::with_clipboard(move || {
        if task.cancelled() {
            return;
        }
        match crate::actions::set_clipboard(&text) {
            Ok(()) => toast(t(keys::READ_COPIED).into(), 1600),
            Err(error) => toast(tf(keys::OCR_FAILED, &[("error", &error)]), 3200),
        }
        task.tell();
    });
}

/// 切换桌面时作废。只登记一次，一直有效。
fn watch_spaces() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let block = RcBlock::new(|_: std::ptr::NonNull<objc2_foundation::NSNotification>| interrupt());
        // 安全：系统通知名有效；通知在主线程发出，回调只碰主线程的状态。
        let token = unsafe {
            NSWorkspace::sharedWorkspace().notificationCenter().addObserverForName_object_queue_usingBlock(Some(NSWorkspaceActiveSpaceDidChangeNotification), None, None, &block)
        };
        std::mem::forget(token);
    });
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::cell::Cell;

    thread_local! {
        /// 本测试里给出的提示。
        pub(crate) static SAID: RefCell<Vec<String>> = const { RefCell::new(vec![]) };
        /// 当作 macOS 14 以前的系统。
        pub(crate) static OLD_SYSTEM: Cell<bool> = const { Cell::new(false) };
    }
    pub(crate) fn said() -> Vec<String> {
        SAID.take()
    }

    #[test]
    fn enabled_snip_and_pin_request_vision_warmup() {
        for id in ["capture.snip", "capture.pin"] {
            let mut config = Config::from_json(&serde_json::json!({"scopes":[{"id":"global","name":"","kind":"global","bindings":[
                {"name":"snip","pattern":[],"action":{"type":"preset","id":id}}
            ]}]}).to_string()).unwrap();
            assert!(uses(&config));
            config.scopes[0].bindings[0].disabled = true;
            assert!(!uses(&config));
        }
    }

    #[test]
    fn tiny_or_offscreen_strokes_are_not_a_circle() {
        let screens = [Rect::new(0, 0, 1440, 900), Rect::new(-1000, 0, 1000, 800)];
        assert_eq!(usable(Rect::new(100, 100, 9, 50), &screens), None);
        assert_eq!(usable(Rect::new(100, 100, 10, 10), &screens), Some(Rect::new(100, 100, 10, 10)));
        assert_eq!(usable(Rect::new(-1010, 100, 40, 40), &screens), Some(Rect::new(-1000, 100, 30, 40)));
        assert_eq!(usable(Rect::new(1435, 100, 40, 40), &screens), None);
    }

    #[test]
    fn every_recognition_is_accounted_for_exactly_once() {
        // 出了结果或说明之后再切桌面：不能再说“被打断”
        let task = Task::default();
        assert!(task.tell());
        assert!(!task.tell() && !task.cancel(), "只交代一次");
        // 还在等时切桌面：要说一次，之后迟到的结果和出错都不再说
        let task = Task::default();
        assert!(task.cancel());
        assert!(!task.cancel() && !task.tell() && task.live().is_err());
        // 新的一次开始，前一次还排着队：作废，不会显示出来
        let first = accept();
        let second = accept();
        assert!(first.0.cancelled() && !second.0.cancelled());
        interrupt();
        assert!(second.cancelled(), "还没轮到执行就切了桌面");
        interrupt();
        failed(&second.0, "晚到的错误");
        assert_eq!(said(), [t(keys::OCR_INTERRUPTED)], "只说一次");
    }

    #[test]
    fn nothing_is_interrupted_before_the_first_recognition() {
        interrupt();
        interrupt();
        assert_eq!(said(), [""; 0]);
    }

    #[test]
    fn losing_an_old_panel_leaves_the_new_recognition_alone() {
        // 前一次的“正在识别”面板还开着，后一次已经排上队，这时面板失焦
        let (old, new) = (accept(), accept());
        abandon(&old.0);
        assert!(!new.cancelled() && said().is_empty());
        // 还在等的面板失焦要说一声
        abandon(&new.0);
        interrupt();
        assert_eq!(said(), [t(keys::OCR_INTERRUPTED)]);
    }

    #[test]
    fn a_selection_that_just_loses_focus_ends_quietly() {
        let task = accept().0;
        selection_closed(&task, false).unwrap();
        interrupt();
        assert_eq!(said(), [""; 0], "当作用户自己取消");
        let task = accept().0;
        selection_closed(&task, true).unwrap();
        interrupt();
        assert_eq!(said(), [t(keys::OCR_ANSWER_PROMPT)]);
    }

    #[test]
    fn without_access_nothing_is_captured_and_a_refusal_means_no_access() {
        let task = Task::default();
        for state in [ScreenRecording::Denied, ScreenRecording::NotAsked] {
            let mut access = state;
            assert_eq!(allowed::<()>(&mut access, &task, || panic!("没有权限时一碰截图接口就可能弹窗")), Ok(None));
            assert_eq!(access, state);
        }
        // 查到有权限，列出屏幕内容时却被拒绝：这时硬截会得到一整块纯色，不能拿去识别
        let mut access = ScreenRecording::Granted;
        let area = Rect::new(0, 0, 10, 10);
        assert!(allowed(&mut access, &task, || capture::region_from(&capture::tests::Refused, area, &task)).unwrap().is_none());
        assert_eq!(access, ScreenRecording::Denied);
        // 权限查好之前就切走了桌面
        task.cancel();
        assert!(allowed::<()>(&mut ScreenRecording::Granted, &task, || panic!("已经作废还去截图")).is_err());
        let task = Task::default();
        assert!(allowed::<()>(&mut ScreenRecording::Granted, &task, || Err(Error::Failed("x".into()))).is_err());
    }

    #[test]
    fn only_explicit_model_recognition_sends_a_screenshot() {
        for engine in [OcrEngine::Auto, OcrEngine::System, OcrEngine::WeChat] {
            assert!(matches!(Operation::read(engine, None), Operation::System(None)));
        }
        assert!(matches!(Operation::read(OcrEngine::Llm, None), Operation::Model(None)));
        for source in [include_str!("vision.rs"), include_str!("capture.rs")] {
            for word in ["crate::http", "crate::llm", "core::llm", "curl", "NSURL", "TcpStream"] {
                assert!(!source.split("#[cfg(test)]").next().unwrap().contains(word), "{word}");
            }
        }
    }
}
