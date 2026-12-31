//! 系统 curl 下载，CommonCrypto 校验，按当前签名身份原地替换并交接重启。
mod install;
mod relaunch;
mod sha256;

use mousetroke_engine::curl::update as http;
use std::path::PathBuf;
use std::sync::mpsc;

pub(crate) use install::identity;
pub use install::{cancel, install};
use mousetroke_core::update::{select_release_for, with_fallback, Automatic, Release, Source, MARKER_CAP};
pub use mousetroke_core::update::{Check, Error, Progress, RELEASES_URL};
pub use relaunch::relaunch;

const CAP: usize = 1024 * 1024;

fn fetch_release(source: &Source, cancel: &http::Cancel) -> Result<Release, Error> {
    select_release_for(
        &http::get(source, &source.api, true, CAP, cancel)?,
        source,
        crate::update_helpers::PAYLOAD,
    )
}

pub fn check() -> Result<Check, Error> {
    with_fallback(switching, |source| check_source(source, false))
}

/// GitHub 连不上、改用镜像前记一笔。
pub(crate) fn switching() {
    crate::log!("GitHub 连接失败，改用镜像 {}", mousetroke_core::update::MIRROR_HOST);
}

fn check_automatic() -> Result<Check, Error> {
    with_fallback(switching, |source| check_source(source, true))
}

fn check_source(source: &Source, automatic: bool) -> Result<Check, Error> {
    let _ = crate::log::init();
    crate::log!("检查更新：当前 {}，来源 {}", env!("CARGO_PKG_VERSION"), if source.mirror { mousetroke_core::update::MIRROR_HOST } else { "GitHub" });
    let check = || {
        fetch_release(source, &http::Cancel::new()).map(|release| {
            let dmg = release.exe.clone();
            Check::from_release(release, Some(dmg))
        })
    };
    let result = if automatic {
        mousetroke_core::update::automatic_check(
            || http::get(source, &source.marker_url(), false, MARKER_CAP, &http::Cancel::new()),
            check,
            |message| crate::log!("{message}"),
        )
    } else {
        check()
    };
    match &result {
        Ok(value) => crate::log!("检查更新成功：最新 {}", value.latest),
        Err(error) => crate::log!("检查更新失败：{error:?}"),
    }
    result
}

// 前端只传操作名；手动下载也再次解析发布，避免接受任意 WebView URL。
pub fn download() -> Result<String, Error> {
    check()?.download_url.ok_or(Error::Network)
}

static AUTOMATIC: Automatic = Automatic::new();

pub fn set_automatic(enabled: bool, popup: bool) {
    AUTOMATIC.set_notify(popup);
    AUTOMATIC.set(enabled);
}

/// 菜单栏要显示的新版本（未忽略、比当前新）。
pub fn pending() -> Option<String> {
    AUTOMATIC.pending()
}

pub fn start_automatic(config: PathBuf, enabled: bool, popup: bool) {
    AUTOMATIC.set_notify(popup);
    AUTOMATIC.start(config, enabled, check_automatic, |message| {
        crate::log!("{message}")
    });
}

pub fn take_notice() -> Option<(String, mpsc::Sender<bool>)> {
    AUTOMATIC.take_notice()
}
