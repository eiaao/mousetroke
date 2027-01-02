//! 下载网站图标（#328），只在设置程序的后台线程调用。只发送域名，不带 Cookie 和登录信息。
use crate::http::{send, Cancel, Request};
use mousetroke_core::webdav::Plain;
use std::time::Duration;

/// `https://域名/favicon.ico` 的内容，最多跟随 3 次跳转；取不到返回 None。
pub fn fetch(host: &str) -> Option<Vec<u8>> {
    let url = format!("https://{host}/favicon.ico");
    let request = Request { verb: "GET", url: &url, headers: "", body: &[], cap: 1 << 20, timeout: Duration::from_secs(10), redirects: 3, plain: Plain::Loopback };
    send(&request, &Cancel::default()).ok().filter(|r| r.status == 200).map(|r| r.body)
}
