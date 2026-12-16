//! 同一登录会话内的推送控制；通知 object 是目标 PID，不读写请求文件。
use std::cell::Cell;
use std::collections::VecDeque;
use std::io;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};
use std::panic::{catch_unwind, AssertUnwindSafe};

use objc2::{define_class, msg_send, rc::Retained, sel, MainThreadMarker, MainThreadOnly};
use crate::keycapture::Combo;
use objc2_app_kit::{NSRunningApplication, NSWorkspace};
use objc2_foundation::{
    ns_string, NSDistributedNotificationCenter, NSNotification, NSNotificationSuspensionBehavior,
    NSObject, NSObjectProtocol, NSString,
};

#[derive(Clone, Copy)]
pub(crate) enum Request {
    Accessibility = 1,
    InputMonitoring = 2,
    Restart = 4,
    Quit = 8,
}

impl Request {
    fn name(self) -> &'static NSString {
        match self {
            Self::Accessibility => ns_string!("io.github.eiaao.mousetroke.request.accessibility"),
            Self::InputMonitoring => {
                ns_string!("io.github.eiaao.mousetroke.request.input-monitoring")
            }
            Self::Restart => ns_string!("io.github.eiaao.mousetroke.request.restart"),
            Self::Quit => ns_string!("io.github.eiaao.mousetroke.request.quit"),
        }
    }
}
const REQUESTS: [Request; 4] = [
    Request::Accessibility,
    Request::InputMonitoring,
    Request::Restart,
    Request::Quit,
];
thread_local! {
    static PENDING: Cell<u8> = const { Cell::new(0) };
    /// 设置进程最近一次上报的录制画布（外层 Some 表示有未处理的更新）。
    static CANVAS: Cell<Option<Option<Rect>>> = const { Cell::new(None) };
}

/// 屏幕矩形：左、上、右、下（全局坐标，单位为点，与事件位置一致）。
pub type Rect = (i32, i32, i32, i32);

/// 录制画布通知：object 为 `"<引擎 PID>:<左>,<上>,<右>,<下>"`，矩形为空表示清除。
/// 矩形放在 object 里而不是 userInfo，接收端仍先按 PID 核验。
fn canvas_name() -> &'static NSString {
    ns_string!("io.github.eiaao.mousetroke.canvas")
}

fn encode_canvas(pid: u32, rect: Option<Rect>) -> String {
    match rect {
        Some((l, t, r, b)) => format!("{pid}:{l},{t},{r},{b}"),
        None => format!("{pid}:"),
    }
}

fn decode_canvas(object: &str, pid: u32) -> Option<Option<Rect>> {
    let (owner, rect) = object.split_once(':')?;
    if owner.parse::<u32>().ok()? != pid {
        return None;
    }
    if rect.is_empty() {
        return Some(None);
    }
    let v: Vec<i32> = rect.split(',').map(str::parse).collect::<Result<_, _>>().ok()?;
    let &[l, t, r, b] = v.as_slice() else { return None };
    Some(Some((l, t, r, b)))
}

/// 录制快捷键（#202），设置进程 → 引擎：object 为 `"<引擎 PID>:<设置 PID>:on|off"`。
/// `on` 开始录制，录制期间反复发作“还在录”；`off` 结束。
fn capture_name() -> &'static NSString {
    ns_string!("io.github.eiaao.mousetroke.keys.capture")
}

/// 引擎 → 设置进程：object 为 `"<设置 PID>:"`（确认开始）或 `"<设置 PID>:<组合>"`（见 [`Combo::encode`]）。
fn captured_name() -> &'static NSString {
    ns_string!("io.github.eiaao.mousetroke.keys.captured")
}

fn decode_capture(object: &str, pid: u32) -> Option<(u32, bool)> {
    let mut parts = object.split(':');
    let (owner, settings, on) = (parts.next()?, parts.next()?, parts.next()?);
    if owner.parse::<u32>().ok()? != pid || parts.next().is_some() {
        return None;
    }
    let on = match on {
        "on" => true,
        "off" => false,
        _ => return None,
    };
    Some((settings.parse().ok()?, on))
}

/// 拆出发给 `pid` 的录制结果：Some(None) 为确认开始，Some(Some(组合)) 为录到的一组键。
fn decode_captured(object: &str, pid: u32) -> Option<Option<Combo>> {
    let (owner, rest) = object.split_once(':')?;
    if owner.parse::<u32>().ok()? != pid {
        return None;
    }
    if rest.is_empty() {
        return Some(None);
    }
    Combo::decode(rest).map(Some)
}

fn post(name: &NSString, object: &str) {
    let object = NSString::from_str(object);
    // 安全：无 userInfo；名称和 object 都是字符串，只发给当前登录会话。
    unsafe {
        NSDistributedNotificationCenter::defaultCenter()
            .postNotificationName_object_userInfo_deliverImmediately(name, Some(&object), None, true);
    }
}

/// 引擎：把录到的一组键（或开始确认）推给设置进程。
pub(crate) fn send_captured(settings: u32, combo: Option<&Combo>) {
    post(captured_name(), &format!("{settings}:{}", combo.map(Combo::encode).unwrap_or_default()));
}

/// 设置进程这一侧：收到的确认和按键。通知在主线程交付，命令在工作线程等待。
struct Listen {
    active: bool,
    acked: bool,
    queue: VecDeque<Combo>,
}
static LISTEN: Mutex<Listen> = Mutex::new(Listen { active: false, acked: false, queue: VecDeque::new() });
static ARRIVED: Condvar = Condvar::new();

fn listen() -> std::sync::MutexGuard<'static, Listen> {
    LISTEN.lock().unwrap_or_else(|e| e.into_inner())
}

fn send_capture(pid: u32, on: bool) {
    post(capture_name(), &format!("{pid}:{}:{}", std::process::id(), if on { "on" } else { "off" }));
}

/// 设置进程开始录制：等引擎确认，旧版引擎不认识这个通知、或引擎没运行时返回 false。
pub(crate) fn capture_start(pid: u32, wait: Duration) -> bool {
    let mut l = listen();
    l.active = true;
    l.acked = false;
    l.queue.clear();
    send_capture(pid, true);
    let deadline = Instant::now() + wait;
    while !l.acked {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            l.active = false;
            // 引擎可能已经开始录、只是确认晚到：通知它结束，免得白白拦键直到超时（#207 审查）
            send_capture(pid, false);
            return false;
        }
        l = ARRIVED.wait_timeout(l, left).unwrap_or_else(|e| e.into_inner()).0;
    }
    true
}

pub(crate) fn capture_stop(pid: Option<u32>) {
    let mut l = listen();
    l.active = false;
    l.queue.clear();
    // 引擎重启过就不用通知了：新引擎没在录
    if let Some(pid) = pid {
        send_capture(pid, false);
    }
}

/// 取下一组录到的键，最多等 `wait`；顺带告诉引擎还在录。结束录制后不再发，免得引擎又开始录。
pub(crate) fn capture_next(pid: Option<u32>, wait: Duration) -> Option<Combo> {
    let mut l = listen();
    if !l.active {
        return None;
    }
    if let Some(pid) = pid {
        send_capture(pid, true);
    }
    let deadline = Instant::now() + wait;
    loop {
        if let Some(combo) = l.queue.pop_front() {
            return Some(combo);
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() || !l.active {
            return None;
        }
        l = ARRIVED.wait_timeout(l, left).unwrap_or_else(|e| e.into_inner()).0;
    }
}

define_class!(
    // 安全：无额外 ivar，分布式通知仅在主线程交付，selector 签名与通知中心一致。
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    struct Receiver;
    unsafe impl NSObjectProtocol for Receiver {}
    impl Receiver {
        #[unsafe(method(receive:))]
        fn receive(&self, notification: &NSNotification) {
            let _ = catch_unwind(AssertUnwindSafe(|| {
                let object = notification.object();
                let object = object.as_deref().and_then(|value| value.downcast_ref::<NSString>());
                if &*notification.name() == capture_name() {
                    if let Some((settings, on)) = object.and_then(|o| decode_capture(&o.to_string(), std::process::id())) {
                        let front = NSWorkspace::sharedWorkspace().frontmostApplication().map(|app| {
                            (app.processIdentifier() as u32, app.bundleIdentifier().map(|id| id.to_string()))
                        });
                        let own = NSRunningApplication::currentApplication().bundleIdentifier().map(|id| id.to_string());
                        let front = front.as_ref().map(|(pid, id)| (*pid, id.as_deref()));
                        if on && crate::keycapture::settings_in_front(settings, front, own.as_deref()) {
                            crate::keycapture::keep(settings, Instant::now());
                            send_captured(settings, None);
                        } else {
                            if on {
                                crate::log!("录制快捷键：进程 {settings} 不是前台的设置窗口，不代录");
                            }
                            crate::keycapture::stop(settings, Instant::now());
                        }
                    }
                    return;
                }
                if &*notification.name() == captured_name() {
                    if let Some(item) = object.and_then(|o| decode_captured(&o.to_string(), std::process::id())) {
                        let mut l = listen();
                        if l.active {
                            match item {
                                Some(combo) => l.queue.push_back(combo),
                                None => l.acked = true,
                            }
                            ARRIVED.notify_all();
                        }
                    }
                    return;
                }
                if &*notification.name() == canvas_name() {
                    if let Some(rect) = object.and_then(|o| decode_canvas(&o.to_string(), std::process::id())) {
                        CANVAS.with(|slot| slot.set(Some(rect)));
                        crate::app::wake();
                    }
                    return;
                }
                // 注册时也按 object 过滤；二次核验避免旧 PID 通知影响新实例。
                let pid = NSString::from_str(&std::process::id().to_string());
                if object != Some(&*pid) {
                    return;
                }
                for request in REQUESTS {
                    if &*notification.name() == request.name() {
                        PENDING.with(|pending| pending.set(pending.get() | request as u8));
                        crate::app::wake();
                    }
                }
            }));
        }
    }
);

pub(crate) struct Observer(Retained<Receiver>);
impl Observer {
    pub(crate) fn new(mtm: MainThreadMarker) -> Self {
        // 安全：NSObject 的指定初始化器，接收对象存活到注销完成。
        let receiver: Retained<Receiver> = unsafe { msg_send![Receiver::alloc(mtm), init] };
        let center = NSDistributedNotificationCenter::defaultCenter();
        let pid = NSString::from_str(&std::process::id().to_string());
        for request in REQUESTS {
            unsafe {
                center.addObserver_selector_name_object_suspensionBehavior(
                    &receiver,
                    sel!(receive:),
                    Some(request.name()),
                    Some(&pid),
                    NSNotificationSuspensionBehavior::DeliverImmediately,
                );
            }
        }
        // 画布、录制通知的 object 带其他内容，无法按 PID 精确注册，收到后再核验。
        for name in [canvas_name(), capture_name()] {
            unsafe {
                center.addObserver_selector_name_object_suspensionBehavior(
                    &receiver,
                    sel!(receive:),
                    Some(name),
                    None,
                    NSNotificationSuspensionBehavior::DeliverImmediately,
                );
            }
        }
        Self(receiver)
    }

    /// 设置进程：只收引擎推来的录制结果（主线程注册，通知在主线程交付）。
    pub(crate) fn settings(mtm: MainThreadMarker) -> Self {
        // 安全：同上。
        let receiver: Retained<Receiver> = unsafe { msg_send![Receiver::alloc(mtm), init] };
        unsafe {
            NSDistributedNotificationCenter::defaultCenter().addObserver_selector_name_object_suspensionBehavior(
                &receiver,
                sel!(receive:),
                Some(captured_name()),
                None,
                NSNotificationSuspensionBehavior::DeliverImmediately,
            );
        }
        Self(receiver)
    }
}
impl Drop for Observer {
    fn drop(&mut self) {
        // 安全：先注销本对象全部通知，再释放接收对象。
        unsafe { NSDistributedNotificationCenter::defaultCenter().removeObserver(&self.0) };
    }
}

pub(crate) fn send(pid: u32, request: Request) -> io::Result<()> {
    if crate::instance::engine_pid() != Some(pid) {
        return Err(io::ErrorKind::NotConnected.into());
    }
    let pid = NSString::from_str(&pid.to_string());
    // 安全：无 userInfo；名称和 object 都是可序列化字符串，只发给当前登录会话。
    unsafe {
        NSDistributedNotificationCenter::defaultCenter()
            .postNotificationName_object_userInfo_deliverImmediately(
                request.name(),
                Some(&pid),
                None,
                true,
            );
    }
    Ok(())
}

/// 设置进程调用：把录制画布位置发给当前引擎。
pub(crate) fn send_canvas(pid: u32, rect: Option<Rect>) -> io::Result<()> {
    if crate::instance::engine_pid() != Some(pid) {
        return Err(io::ErrorKind::NotConnected.into());
    }
    let object = NSString::from_str(&encode_canvas(pid, rect));
    // 安全：无 userInfo；名称和 object 都是字符串，只发给当前登录会话。
    unsafe {
        NSDistributedNotificationCenter::defaultCenter()
            .postNotificationName_object_userInfo_deliverImmediately(canvas_name(), Some(&object), None, true);
    }
    Ok(())
}

/// 引擎主循环取走未处理的画布更新。
pub(crate) fn take_canvas() -> Option<Option<Rect>> {
    CANVAS.with(Cell::take)
}

pub(crate) fn take(request: Request) -> bool {
    PENDING.with(|pending| {
        let bits = pending.get();
        pending.set(bits & !(request as u8));
        bits & request as u8 != 0
    })
}

#[cfg(test)]
mod tests {
    use super::{decode_canvas, decode_capture, decode_captured, encode_canvas, Combo};

    #[test]
    fn capture_notifications_check_pid() {
        assert_eq!(decode_capture("42:9:on", 42), Some((9, true)));
        assert_eq!(decode_capture("42:9:off", 42), Some((9, false)));
        assert_eq!(decode_capture("7:9:on", 42), None);
        assert_eq!(decode_capture("42:9:maybe", 42), None);
        assert_eq!(decode_capture("42:9", 42), None);
        assert_eq!(decode_captured("9:", 9), Some(None));
        let tab = Combo { code: "Tab".into(), ctrl: false, alt: false, shift: false, meta: true };
        assert_eq!(decode_captured(&format!("9:{}", tab.encode()), 9), Some(Some(tab)));
        assert_eq!(decode_captured("9:Tab:m", 8), None);
    }

    #[test]
    fn canvas_notification_round_trips_and_checks_pid() {
        for rect in [Some((10, 20, 300, 400)), Some((-1440, -100, -1000, 200)), None] {
            assert_eq!(decode_canvas(&encode_canvas(42, rect), 42), Some(rect));
        }
        assert_eq!(decode_canvas(&encode_canvas(42, Some((1, 2, 3, 4))), 7), None);
        assert_eq!(decode_canvas("42:1,2,3", 42), None);
        assert_eq!(decode_canvas("garbage", 42), None);
    }
}
