//! 设置窗口的界面线程看门狗：界面线程超过 2 秒没响应时写运行日志，记下卡了多久、正在执行哪个命令。
//! 同步命令在界面线程上执行，卡住时整个窗口无响应；有这条日志才知道下次卡在哪里。

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const PING_EVERY: Duration = Duration::from_millis(500);
const HUNG_AFTER: Duration = Duration::from_secs(2);
const REPEAT_EVERY: Duration = Duration::from_secs(10);

static START: OnceLock<Instant> = OnceLock::new();
/// 界面线程最近一次处理看门狗消息的时刻（相对 START 的毫秒数）。
static ACK: AtomicU64 = AtomicU64::new(0);
/// 正在执行的命令及开始时刻。
static CURRENT: Mutex<Option<(String, Instant)>> = Mutex::new(None);

/// 直接追加一行到运行日志，写完即关闭。设置进程不持有日志文件、也不参与轮转：
/// 轮转只由引擎进程负责，否则两个进程各自轮转会删掉 `.log.old` 里的历史。
macro_rules! log {
    ($($arg:tt)*) => { append(format_args!($($arg)*)) };
}

#[cfg(any(windows, target_os = "macos"))]
fn append(line: std::fmt::Arguments) {
    use std::io::Write;
    #[cfg(windows)]
    use mousetroke_win::log::{path, timestamp};
    #[cfg(target_os = "macos")]
    use mousetroke_mac::log::{path, timestamp};
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path()) {
        let _ = writeln!(file, "{} {line}", timestamp());
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn append(_line: std::fmt::Arguments) {}

fn now_ms() -> u64 {
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// 命令执行期间持有：记下命令名，结束时清除。异步命令只在派发时短暂持有。
pub struct CommandGuard;

pub fn command(name: &str) -> CommandGuard {
    if let Ok(mut slot) = CURRENT.lock() {
        *slot = Some((name.to_owned(), Instant::now()));
    }
    CommandGuard
}

impl Drop for CommandGuard {
    fn drop(&mut self) {
        if let Ok(mut slot) = CURRENT.lock() {
            *slot = None;
        }
    }
}

fn current() -> String {
    match CURRENT.lock().ok().and_then(|slot| slot.clone()) {
        Some((name, since)) => format!("命令 {name}（已执行 {:.1}s）", since.elapsed().as_secs_f32()), // i18n:allow 运行日志
        None => "没有在执行命令（界面或系统调用）".into(), // i18n:allow 运行日志
    }
}

/// 启动看门狗线程。
pub fn start(app: tauri::AppHandle) {
    ACK.store(now_ms(), Ordering::Relaxed);
    let _ = std::thread::Builder::new().name("settings-watchdog".into()).spawn(move || {
        let mut hung_since: Option<u64> = None;
        let mut reported = 0;
        loop {
            std::thread::sleep(PING_EVERY);
            let sent = now_ms();
            if app.run_on_main_thread(|| ACK.store(now_ms(), Ordering::Relaxed)).is_err() {
                return; // 窗口已退出
            }
            let ack = ACK.load(Ordering::Relaxed);
            if sent.saturating_sub(ack) >= HUNG_AFTER.as_millis() as u64 {
                match hung_since {
                    None => {
                        hung_since = Some(ack);
                        reported = sent;
                        log!("设置窗口无响应超过 {}s，正在：{}", HUNG_AFTER.as_secs(), current());
                    }
                    Some(since) if sent - reported >= REPEAT_EVERY.as_millis() as u64 => {
                        reported = sent;
                        log!("设置窗口仍无响应（{:.0}s），正在：{}", (sent - since) as f32 / 1000.0, current());
                    }
                    Some(_) => {}
                }
            } else if let Some(since) = hung_since.take() {
                log!("设置窗口恢复响应（卡了 {:.1}s）", ack.saturating_sub(since) as f32 / 1000.0);
            }
        }
    });
}
