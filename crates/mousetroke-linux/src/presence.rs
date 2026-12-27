//! 当前用户是否正在使用这台电脑：切换到别的用户或登录界面后，不能继续占用和读取鼠标。
use zbus::blocking::{Connection, MessageIterator};
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

const LOGIND: &str = "org.freedesktop.login1";
const SEAT: &str = "/org/freedesktop/login1/seat/seat0";

fn property(connection: &Connection, path: &str, interface: &str, name: &str) -> zbus::Result<OwnedValue> {
    connection.call_method(Some(LOGIND), path, Some("org.freedesktop.DBus.Properties"), "Get", &(interface, name))?.body().deserialize()
}

/// 前台会话属于当前用户。主程序可能由 systemd 启动、自己不在会话里，所以按用户而不是按会话判断。
fn present(connection: &Connection) -> zbus::Result<bool> {
    let (id, session): (String, OwnedObjectPath) = property(connection, SEAT, "org.freedesktop.login1.Seat", "ActiveSession")?.try_into()?;
    if id.is_empty() {
        return Ok(false); // 正在切换
    }
    let (uid, _): (u32, OwnedObjectPath) = property(connection, &session, "org.freedesktop.login1.Session", "User")?.try_into()?;
    // 安全：没有前提条件。
    Ok(uid == unsafe { libc::getuid() })
}

/// 在后台线程里报告：先报告当前状态，之后每次切换都报告。没有 logind 时当作一直在用。
pub fn watch(notify: impl Fn(bool) + Send + 'static) -> std::io::Result<()> {
    let run = move || -> zbus::Result<()> {
        let connection = Connection::system()?;
        let messages = MessageIterator::from(&connection);
        let rule = format!("type='signal',sender='{LOGIND}',path='{SEAT}',member='PropertiesChanged'");
        connection.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "AddMatch", &(&rule,))?;
        // 查询走另一条连接，答复不会挤进上面的接收队列
        let calls = Connection::system()?;
        // 会话可能刚好结束，查不到就等下一次变化
        let report = || present(&calls).into_iter().for_each(&notify);
        report();
        for message in messages {
            if message?.header().member().is_some_and(|m| m.as_str() == "PropertiesChanged") {
                report();
            }
        }
        Ok(())
    };
    std::thread::Builder::new().name("presence".into()).spawn(move || {
        if let Err(e) = run() {
            crate::log!("无法得知用户切换: {e}");
        }
    })?;
    Ok(())
}
