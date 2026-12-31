//! 鼠标权限：检查、提示，以及 `mousetroke setup` 安装 udev 规则。
use std::fs;
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use mousetroke_core::i18n::{keys, t, tf};

use crate::guard::PHYS;

const RULES: &str = include_str!("../assets/70-mousetroke.rules");
const INSTALLED: &str = "/etc/udev/rules.d/70-mousetroke.rules";
/// deb 安装包带的同一条规则，由包管理器安装和删除。
const PACKAGED: &str = "/usr/lib/udev/rules.d/70-mousetroke.rules";
/// 用 sudo 运行的全部内容；先开放 uinput 再开放鼠标：正在运行的守护在鼠标权限变化时重新扫描，那时要已能建虚拟鼠标。
/// 规则文本从标准输入传入。scripts/linux/uninstall.sh 做相反的事。
const INSTALL: &str = "\
set -e
cat > /etc/udev/rules.d/70-mousetroke.rules
chmod 644 /etc/udev/rules.d/70-mousetroke.rules
modprobe uinput || true
udevadm control --reload
udevadm trigger --action=change --sysname-match=uinput
udevadm settle
udevadm trigger --action=change --subsystem-match=input
udevadm settle";

fn accessible(path: &Path, mode: libc::c_int) -> bool {
    let Ok(path) = std::ffi::CString::new(path.as_os_str().as_bytes()) else { return false };
    // 安全：路径以 0 结尾。
    unsafe { libc::access(path.as_ptr(), mode) == 0 }
}

/// 读不了某个鼠标，或不能创建虚拟鼠标。没插鼠标时看规则装了没有：uinput 可能是别的软件（如 Steam）开放的，插上鼠标仍会读不了。
pub fn missing() -> bool {
    let events = fs::read_dir("/sys/class/input").into_iter().flatten().flatten();
    let mice: Vec<_> = events.map(|e| (e.file_name(), e.path()))
        .filter(|(name, path)| name.to_string_lossy().starts_with("event") && is_mouse(&path.join("device/capabilities")))
        // 自己建的虚拟鼠标不用读；刚建好时系统还没给它授权，算进来会误报
        .filter(|(_, path)| !fs::read_to_string(path.join("device/phys")).is_ok_and(|p| p.starts_with(PHYS)))
        .collect();
    !accessible(Path::new("/dev/uinput"), libc::W_OK)
        || mice.iter().any(|(name, _)| !accessible(&Path::new("/dev/input").join(name), libc::R_OK))
        || mice.is_empty() && ![INSTALLED, PACKAGED].iter().any(|p| Path::new(p).exists())
}

/// 与守护（guard/device.rs）的判断一致：有左键和相对移动，不是键盘，没有绝对坐标。内核按从高到低列出 64 位的字。
fn is_mouse(capabilities: &Path) -> bool {
    let bit = |file: &str, index: usize| {
        let text = fs::read_to_string(capabilities.join(file)).unwrap_or_default();
        let word = text.split_whitespace().rev().nth(index / 64).and_then(|w| u64::from_str_radix(w, 16).ok());
        word.is_some_and(|w| w >> (index % 64) & 1 == 1)
    };
    const EV_ABS: usize = 3;
    bit("key", 0x110) && bit("rel", 0) && bit("rel", 1) && !bit("ev", EV_ABS) && !(1..32).all(|k| bit("key", k))
}

/// 可以直接粘贴到终端的命令。
fn command() -> String {
    let program = std::env::current_exe().map_or("mousetroke".into(), |p| p.to_string_lossy().into_owned());
    let plain = program.chars().all(|c| c.is_alphanumeric() || "/._-".contains(c));
    if plain { format!("{program} setup") } else { format!("'{}' setup", program.replace('\'', "'\\''")) }
}

pub(crate) const NOTIFICATIONS: &str = "org.freedesktop.Notifications";
pub(crate) const NOTIFICATIONS_PATH: &str = "/org/freedesktop/Notifications";
/// 正在显示的权限通知，0 = 没有。
static SHOWN: AtomicU32 = AtomicU32::new(0);
/// 已发出、桌面还没答复。这时不知道编号，再发就会多出一条。
static SENDING: AtomicBool = AtomicBool::new(false);

fn call<B: serde::Serialize + zbus::zvariant::DynamicType>(method: &str, body: &B) -> zbus::Result<zbus::Message> {
    zbus::blocking::Connection::session()?.call_method(Some(NOTIFICATIONS), NOTIFICATIONS_PATH, Some(NOTIFICATIONS), method, body)
}

/// 已有权限，或程序要退出：收起通知。不等答复：桌面忙时会拖住退出，期间总线名还占着，新启动的程序会以为已有实例。
pub fn dismiss() {
    let id = SHOWN.swap(0, Ordering::Relaxed);
    if id == 0 {
        return;
    }
    let close = || -> zbus::Result<()> {
        let message = zbus::Message::method_call(NOTIFICATIONS_PATH, "CloseNotification")?
            .destination(NOTIFICATIONS)?
            .interface(NOTIFICATIONS)?
            .with_flags(zbus::message::Flags::NoReplyExpected)?
            .build(&(id,))?;
        zbus::blocking::Connection::session()?.send(&message)
    };
    let _ = close();
}

/// 说明缺什么权限、要运行哪条命令。通知一直留到用户关掉或得到权限。
pub fn notify() {
    let body = tf(keys::LINUX_PERMISSION_BODY, &[("command", &command())]);
    eprintln!("{}\n{body}", t(keys::LINUX_PERMISSION_TITLE));
    if SENDING.swap(true, Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        let hints = std::collections::HashMap::from([("desktop-entry", zbus::zvariant::Value::from("org.mousetroke.Mousetroke"))]);
        let escaped = body.replace('&', "&amp;").replace('<', "&lt;");
        let message = ("Mousetroke", SHOWN.load(Ordering::Relaxed), "org.mousetroke.Mousetroke", t(keys::LINUX_PERMISSION_TITLE), escaped, Vec::<&str>::new(), hints, 0i32);
        match call("Notify", &message).and_then(|reply| reply.body().deserialize()) {
            Ok(id) => SHOWN.store(id, Ordering::Relaxed),
            Err(e) => crate::log!("无法显示权限通知: {e}"),
        }
        SENDING.store(false, Ordering::Relaxed);
    });
}

/// `mousetroke setup`：说明、等用户确认、用 sudo 安装规则。
pub fn run() -> Result<(), String> {
    if !missing() {
        println!("{}", t(keys::LINUX_SETUP_ALREADY));
        return Ok(());
    }
    // 再往 /etc 写一份，卸载安装包后权限就撤不掉了
    if Path::new(PACKAGED).exists() {
        println!("{}", t(keys::LINUX_SETUP_RELOGIN));
        return Ok(());
    }
    println!("{}\n\n{}\n{}\n", t(keys::LINUX_SETUP_EXPLAIN), RULES.trim_end(), INSTALL.trim_start_matches("set -e\n"));
    print!("{}", t(keys::LINUX_SETUP_CONFIRM));
    let _ = io::stdout().flush();
    if io::stdin().read_line(&mut String::new()).map_err(|e| e.to_string())? == 0 {
        return Err("cancelled".into());
    }
    let install = || -> io::Result<bool> {
        let mut child = Command::new("sudo").args(["sh", "-c", INSTALL]).stdin(Stdio::piped()).spawn()?;
        let sent = child.stdin.take().map_or(Ok(()), |mut pipe| pipe.write_all(RULES.as_bytes()));
        Ok(child.wait()?.success() && sent.is_ok())
    };
    match install() {
        Ok(true) => println!("{}", t(if missing() { keys::LINUX_SETUP_RELOGIN } else { keys::LINUX_SETUP_DONE })),
        Ok(false) => return Err("sudo failed".into()),
        Err(e) => return Err(format!("sudo: {e}")),
    }
    // 已在运行的主程序马上开始工作
    if let Err(e) = crate::app::forward("Resume", "") {
        eprintln!("mousetroke resume: {e}");
    }
    Ok(())
}
