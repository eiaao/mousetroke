//! WebDAV 请求。只在设置界面的显式同步操作里、阻塞线程调用。认证头由 core 生成，密码不进日志。

use crate::http;
use mousetroke_core::webdav::{Error, Method, Plain, Response};
use std::time::Duration;

/// 发送一次请求并读完响应（状态码原样返回，由 `webdav::check` 归类）。
/// `body` 只在上传时使用；读取上限为 `cap` 字节。
pub fn request(method: Method, url: &str, authorization: &str, body: &[u8], cap: usize, plain: Plain) -> Result<Response, Error> {
    let (verb, extra, body) = match method {
        Method::Get => ("GET", "", &[][..]),
        Method::Put => ("PUT", "Content-Type: application/json\r\n", body),
        Method::Propfind => ("PROPFIND", "Depth: 0\r\n", &[][..]),
    };
    let headers = format!("Authorization: {authorization}\r\n{extra}");
    http::send(&http::Request { verb, url, headers: &headers, body, cap, timeout: Duration::from_secs(60), redirects: 0, plain }, &http::Cancel::default()).map_err(|e| match e {
        http::Error::Invalid => Error::Invalid,
        http::Error::TooLarge => Error::TooLarge,
        _ => Error::Network,
    })
}
