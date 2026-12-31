//! 直接输入文字：KWin 的 fake_input 逐字输入，不碰剪贴板；不可用时临时借用剪贴板粘贴。
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::{delegate_noop, Connection, Dispatch, QueueHandle};
use xkbcommon::xkb;

mod protocol {
    #![allow(non_upper_case_globals, unused_imports, clippy::all)]
    use wayland_client;
    use wayland_client::protocol::*;
    pub mod __interfaces {
        use wayland_client::backend as wayland_backend;
        use wayland_client::protocol::__interfaces::*;
        wayland_scanner::generate_interfaces!("protocols/fake-input.xml");
    }
    use self::__interfaces::*;
    wayland_scanner::generate_client_code!("protocols/fake-input.xml");
}
use protocol::org_kde_kwin_fake_input::OrgKdeKwinFakeInput;

/// 每输入这么多字等 KWin 处理完一次，免得一口气塞满目标程序的事件队列。
const BATCH: usize = 16;

struct State;

/// 输入法是否会经手接下来的按键。会的话不能逐字输入：中文状态下字母变成拼音；
/// 切到英文状态也不行，KWin 经输入法转发时大写错位、键盘上没有的字符会丢失（KWin 6.6 与 fcitx5 实测）。
fn input_method_active() -> bool {
    let Ok(connection) = zbus::blocking::Connection::session() else { return false };
    // active 只表示光标在输入框里，没配置输入法时也为真；available 才表示配置了输入法
    let kwin = |property: &str| -> zbus::Result<bool> {
        let reply = connection.call_method(Some("org.kde.KWin"), "/VirtualKeyboard", Some("org.freedesktop.DBus.Properties"), "Get", &("org.kde.kwin.VirtualKeyboard", property))?;
        Ok(reply.body().deserialize::<zbus::zvariant::OwnedValue>()?.try_into()?)
    };
    // 不经 KWin、由程序自己连接 fcitx5 的情况。先查名称：直接调用会让 D-Bus 启动没在运行的 fcitx5
    const FCITX: &str = "org.fcitx.Fcitx5";
    let chinese = || -> zbus::Result<bool> {
        let bus = "org.freedesktop.DBus";
        let running: bool = connection.call_method(Some(bus), "/org/freedesktop/DBus", Some(bus), "NameHasOwner", &(FCITX,))?.body().deserialize()?;
        const ACTIVE: i32 = 2;
        Ok(running && connection.call_method(Some(FCITX), "/controller", Some("org.fcitx.Fcitx.Controller1"), "State", &())?.body().deserialize::<i32>()? == ACTIVE)
    };
    (kwin("available").unwrap_or(false) && kwin("active").unwrap_or(false)) || chinese().unwrap_or(false)
}

/// 逐字输入。输入法在用、KWin 没有授权（没有安装 .desktop）或版本太旧时返回错误，此时还没有输入任何文字。
/// `allowed` 变为 false（锁屏、切走用户）后，剩下的文字不再输入。
pub fn type_text(text: &str, allowed: &AtomicBool) -> io::Result<()> {
    if input_method_active() {
        return Err(io::Error::other("an input method is active"));
    }
    let connection = Connection::connect_to_env().map_err(io::Error::other)?;
    let (globals, mut queue) = registry_queue_init::<State>(&connection).map_err(io::Error::other)?;
    let fake: OrgKdeKwinFakeInput = globals.bind(&queue.handle(), 6..=6, ()).map_err(io::Error::other)?;
    fake.authenticate("Mousetroke".into(), "type text for a mouse gesture".into());
    let characters: Vec<char> = text.replace("\r\n", "\n").chars().collect();
    for batch in characters.chunks(BATCH).take_while(|_| allowed.load(Ordering::Relaxed)) {
        for c in batch {
            let keysym = match c {
                '\n' | '\r' => 0xff0d, // Return
                '\t' => 0xff09,
                c => xkb::utf32_to_keysym(*c as u32).raw(),
            };
            fake.keyboard_keysym(keysym, 1);
            fake.keyboard_keysym(keysym, 0);
        }
        queue.roundtrip(&mut State).map_err(io::Error::other)?;
        std::thread::sleep(Duration::from_millis(2));
    }
    fake.destroy();
    connection.flush().map_err(io::Error::other)
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(_: &mut Self, _: &WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
delegate_noop!(State: OrgKdeKwinFakeInput);

pub fn move_pointer(x: i32, y: i32) -> io::Result<()> {
    let connection = Connection::connect_to_env().map_err(io::Error::other)?;
    let (globals, mut queue) = registry_queue_init::<State>(&connection).map_err(io::Error::other)?;
    let fake: OrgKdeKwinFakeInput = globals.bind(&queue.handle(), 6..=6, ()).map_err(io::Error::other)?;
    fake.authenticate("Mousetroke".into(), "move pointer for a mouse gesture".into());
    fake.pointer_motion_absolute(x.into(), y.into());
    fake.destroy();
    queue.roundtrip(&mut State).map_err(io::Error::other)?;
    Ok(())
}
