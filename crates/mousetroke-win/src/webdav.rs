//! WebDAV 请求（WinHTTP）。只在设置界面的显式同步操作里、阻塞线程调用。
//!
//! 与更新下载的 `update/http.rs` 一致：自身句柄 RAII、自动代理、不跟随重定向、
//! 禁用自动登录，认证头由 core 生成，密码不进日志。明文 http 只用于本机测试服务器。

use mousetroke_core::webdav::{Error, Method, Response};
use mousetroke_core::update::parse_url;
use std::ffi::c_void;
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Networking::WinHttp::*;

struct Handle(*mut c_void);
impl Handle {
    fn new(p: *mut c_void) -> Result<Self, Error> {
        if p.is_null() { Err(Error::Network) } else { Ok(Self(p)) }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { let _ = WinHttpCloseHandle(self.0); }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// 发送一次请求并读完响应（状态码原样返回，由 `webdav::check` 归类）。
/// `body` 只在上传时使用；读取上限为 `cap` 字节。
pub fn request(method: Method, url: &str, authorization: &str, body: &[u8], cap: usize) -> Result<Response, Error> {
    let parsed = parse_url(url).ok_or(Error::Invalid)?;
    // 明文只用于本机测试；正式同步必须 https，否则凭据与配置会明文上链。
    let plain_local = !parsed.secure && (parsed.host == "127.0.0.1" || parsed.host == "localhost");
    if !parsed.secure && !plain_local {
        return Err(Error::Invalid);
    }
    let agent = wide(concat!("Mousetroke/", env!("CARGO_PKG_VERSION")));
    let host = wide(parsed.host);
    let path = wide(parsed.path);
    let verb = match method {
        Method::Get => windows::core::w!("GET"),
        Method::Put => windows::core::w!("PUT"),
        Method::Propfind => windows::core::w!("PROPFIND"),
    };
    let mut headers = format!("Authorization: {authorization}\r\n");
    if method == Method::Put {
        headers.push_str("Content-Type: application/json\r\n");
    } else if method == Method::Propfind {
        headers.push_str("Depth: 0\r\n");
    }
    // WinHttpSendRequest 的头部长度按 WCHAR 计，末尾的 NUL 不计入。
    let headers = wide(&headers);
    let headers = &headers[..headers.len() - 1];
    let body_len = if method == Method::Put { body.len() as u32 } else { 0 };
    unsafe {
        // 与系统浏览器一致地走代理；WebDAV 是终端请求，不跟随重定向，避免把认证头带到别的主机。
        let session = Handle::new(WinHttpOpen(PCWSTR(agent.as_ptr()), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 10_000, 60_000).map_err(|_| Error::Network)?;
        let connection = Handle::new(WinHttpConnect(session.0, PCWSTR(host.as_ptr()), parsed.port, 0))?;
        let flags = if parsed.secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
        let request = Handle::new(WinHttpOpenRequest(connection.0, verb, PCWSTR(path.as_ptr()), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), flags))?;
        WinHttpSetOption(Some(request.0), WINHTTP_OPTION_REDIRECT_POLICY, Some(&WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes())).map_err(|_| Error::Network)?;
        // 禁止用 Windows 登录凭据自动认证：同步只认用户填的账号与应用密码。
        WinHttpSetOption(Some(request.0), WINHTTP_OPTION_AUTOLOGON_POLICY, Some(&WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH.to_ne_bytes())).map_err(|_| Error::Network)?;
        WinHttpSendRequest(request.0, Some(headers), None, 0, body_len, 0).map_err(|_| Error::Network)?;
        // 配置可能远超单次发送的上限，正文用 WinHttpWriteData 分块写。
        if method == Method::Put {
            for chunk in body.chunks(64 * 1024) {
                let mut written = 0u32;
                WinHttpWriteData(request.0, Some(chunk.as_ptr().cast()), chunk.len() as u32, &mut written).map_err(|_| Error::Network)?;
                if written as usize != chunk.len() {
                    return Err(Error::Network);
                }
            }
        }
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(|_| Error::Network)?;
        let mut status = 0u32;
        let mut size = 4;
        WinHttpQueryHeaders(request.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some((&mut status as *mut u32).cast()), &mut size, std::ptr::null_mut()).map_err(|_| Error::Network)?;
        let mut data = Vec::new();
        let mut chunk = [0u8; 32 * 1024];
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            let mut read = 0u32;
            WinHttpReadData(request.0, chunk.as_mut_ptr().cast(), chunk.len() as u32, &mut read).map_err(|_| Error::Network)?;
            if read == 0 {
                break;
            }
            // 上限防止错误页或异常响应耗尽内存；超时防慢速响应。
            if data.len() + read as usize > cap || Instant::now() > deadline {
                return Err(Error::TooLarge);
            }
            data.extend_from_slice(&chunk[..read as usize]);
        }
        Ok(Response { status: status as u16, body: data })
    }
}