//! 检查新版本并提醒。只给出安装包的下载地址，由用户在浏览器里下载、自己安装。
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use mousetroke_core::i18n::{keys, t, tf};
use mousetroke_core::update::{automatic_check, select_release_for, state_path, with_fallback, Automatic, Source, UpdateState, MARKER_CAP, MIRROR_HOST};
pub use mousetroke_core::update::{Check, Error, RELEASES_URL};
use mousetroke_engine::curl::update::{get, Cancel};

use crate::log;
use crate::setup::{NOTIFICATIONS, NOTIFICATIONS_PATH};

const PAYLOAD: &str = "mousetroke_amd64.deb";
const CAP: usize = 1024 * 1024;
/// 通知留在屏幕上的时间，与 Windows 相同。过后按钮失效，托盘菜单和设置窗口里仍有提示。
const ON_SCREEN_MS: i32 = 60_000;

pub fn check() -> Result<Check, Error> {
    with_fallback(switching, |source| check_source(source, false))
}

fn check_automatic() -> Result<Check, Error> {
    with_fallback(switching, |source| check_source(source, true))
}

fn switching() {
    log!("GitHub 连接失败，改用镜像 {MIRROR_HOST}");
}

fn check_source(source: &Source, automatic: bool) -> Result<Check, Error> {
    log!("检查更新：当前 {}，来源 {}", env!("CARGO_PKG_VERSION"), if source.mirror { MIRROR_HOST } else { "GitHub" });
    let fetch = |url: &str, api, cap| get(source, url, api, cap, &Cancel::new());
    let check = || {
        let release = select_release_for(&fetch(&source.api, true, CAP)?, source, PAYLOAD)?;
        let deb = release.exe.clone();
        Ok(Check::from_release(release, Some(deb)))
    };
    let result = if automatic {
        automatic_check(|| fetch(&source.marker_url(), false, MARKER_CAP), check, |message| log!("{message}"))
    } else {
        check()
    };
    match &result {
        Ok(value) => log!("检查更新成功：最新 {}", value.latest),
        Err(error) => log!("检查更新失败：{error:?}"),
    }
    result
}

/// 安装包的下载地址。重新查一次，不接受界面传来的网址。
pub fn download() -> Result<String, Error> {
    check()?.download_url.ok_or(Error::Network)
}

static AUTOMATIC: Automatic = Automatic::new();

pub fn start_automatic(config: PathBuf, enabled: bool, popup: bool) {
    AUTOMATIC.set_notify(popup);
    AUTOMATIC.start(config, enabled, check_automatic, |message| log!("{message}"));
}

pub fn set_automatic(enabled: bool, popup: bool) {
    AUTOMATIC.set_notify(popup);
    AUTOMATIC.set(enabled);
}

/// 托盘菜单要显示的新版本（未忽略、比当前新）。
pub fn pending() -> Option<String> {
    AUTOMATIC.pending()
}

pub fn take_notice() -> Option<(String, mpsc::Sender<bool>)> {
    AUTOMATIC.take_notice()
}

/// 发出新版本通知，`ack` 告知是否已显示。点“查看更新”时调用 `view`。
pub fn notify(config: PathBuf, version: String, ack: mpsc::Sender<bool>, view: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || match ask(&version, || ack.send(true).unwrap_or_default()) {
        Ok(Some(action)) if action == "ignore" => ignore(&config, version),
        Ok(Some(_)) => view(),
        Ok(None) => {}
        Err(e) => {
            log!("无法显示新版本通知: {e}");
            let _ = ack.send(false);
        }
    });
}

/// 显示通知并等结果：点了哪个按钮；自己消失或被关掉时为 None。
fn ask(version: &str, shown: impl FnOnce()) -> zbus::Result<Option<String>> {
    let connection = zbus::blocking::Connection::session()?;
    let rule = zbus::MatchRule::builder().msg_type(zbus::message::Type::Signal).interface(NOTIFICATIONS)?.path(NOTIFICATIONS_PATH)?.build();
    let signals = zbus::blocking::MessageIterator::for_match_rule(rule, &connection, None)?;
    // default 是点通知本身
    let view = t(keys::UI_UPDATE_VIEW);
    let actions = vec!["default", view, "view", view, "ignore", t(keys::UI_UPDATE_IGNORE)];
    let hints = HashMap::from([("desktop-entry", zbus::zvariant::Value::from("org.mousetroke.Mousetroke"))]);
    let body = tf(keys::UPDATE_AVAILABLE, &[("version", version)]);
    let message = ("Mousetroke", 0u32, "org.mousetroke.Mousetroke", "Mousetroke", body, actions, hints, ON_SCREEN_MS);
    let id: u32 = connection.call_method(Some(NOTIFICATIONS), NOTIFICATIONS_PATH, Some(NOTIFICATIONS), "Notify", &message)?.body().deserialize()?;
    shown();
    for signal in signals {
        let signal = signal?;
        match signal.header().member().map(|m| m.as_str()) {
            Some("ActionInvoked") => {
                let (from, action): (u32, String) = signal.body().deserialize()?;
                if from == id {
                    return Ok(Some(action));
                }
            }
            Some("NotificationClosed") if signal.body().deserialize::<(u32, u32)>()?.0 == id => return Ok(None),
            _ => {}
        }
    }
    Ok(None)
}

/// 旧通知只在它的版本仍是最新版本时生效，不覆盖对更新版本的忽略。
fn ignore(config: &Path, version: String) {
    let saved = UpdateState::update(&state_path(config), |s| {
        if s.latest.as_ref() == Some(&version) {
            s.ignored = Some(version);
        }
    });
    if let Err(e) = saved {
        log!("忽略版本写入失败: {e}");
    }
    AUTOMATIC.wake();
}
