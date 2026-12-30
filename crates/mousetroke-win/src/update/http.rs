//! WinHTTP 同步下载，只能在更新工作线程调用；每次跳转先校验再连接。

use super::{Error, Source};
use std::sync::atomic::{AtomicBool, Ordering};
use std::ffi::c_void;
use windows::core::PCWSTR;
use windows::Win32::Networking::WinHttp::*;

use mousetroke_core::update::parse_url;

struct Internet(*mut c_void);
impl Internet {
    fn new(p: *mut c_void) -> Result<Self, Error> {
        if p.is_null() { Err(Error::Network) } else { Ok(Self(p)) }
    }
}
impl Drop for Internet {
    fn drop(&mut self) { unsafe { let _ = WinHttpCloseHandle(self.0); } }
}

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

fn location(request: &Internet) -> Result<String, Error> {
    let mut buf = [0u16; 8192];
    let mut bytes = std::mem::size_of_val(&buf) as u32;
    unsafe { WinHttpQueryHeaders(request.0, WINHTTP_QUERY_LOCATION, PCWSTR::null(), Some(buf.as_mut_ptr().cast()), &mut bytes, std::ptr::null_mut()) }
        .map_err(|_| Error::Network)?;
    String::from_utf16(&buf[..(bytes as usize / 2).min(buf.len())]).map(|s| s.trim_end_matches('\0').to_string()).map_err(|_| Error::Network)
}

/// 取消标记：只在两次 WinHTTP 调用之间检查。同步请求的句柄不能从别的线程关闭，
/// 所以卡在一次网络操作里时，要等它返回或超时（实测十几秒）才生效。
pub(super) struct Cancel(AtomicBool);
impl Cancel {
    pub(super) const fn new() -> Self { Self(AtomicBool::new(false)) }
    pub(super) fn request(&self) { self.0.store(true, Ordering::Release); }
    pub(super) fn reset(&self) { self.0.store(false, Ordering::Release); }
    pub(super) fn check(&self) -> Result<(), Error> {
        if self.0.load(Ordering::Acquire) { Err(Error::Cancelled) } else { Ok(()) }
    }
}

pub(super) fn get(source: &Source, url: &str, api: bool, cap: usize, cancel: &Cancel) -> Result<Vec<u8>, Error> {
    let result = fetch(source, url, api, cap, cancel, None);
    // 等待期间取消、随后才超时的，按取消处理，不再改走镜像
    cancel.check()?;
    result
}

/// 下载安装文件：慢网不限总时长到两分钟，中断由单次操作的超时发现。
/// `received` 收到当前这一跳已读的字节数。
pub(super) fn download(source: &Source, url: &str, cap: usize, cancel: &Cancel, received: &dyn Fn(u64)) -> Result<Vec<u8>, Error> {
    let result = fetch(source, url, false, cap, cancel, Some(received));
    cancel.check()?;
    result
}

fn fetch(source: &Source, url: &str, api: bool, cap: usize, cancel: &Cancel, received: Option<&dyn Fn(u64)>) -> Result<Vec<u8>, Error> {
    let mut url = url.to_string();
    let agent = wide(concat!("Mousetroke/", env!("CARGO_PKG_VERSION")));
    unsafe {
        // 本地测试绕过系统代理；正式请求沿用 Windows 代理配置，不发送登录凭证。
        let access = if source.local.is_some() { WINHTTP_ACCESS_TYPE_NO_PROXY } else { WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY };
        let session = Internet::new(WinHttpOpen(PCWSTR(agent.as_ptr()), access, PCWSTR::null(), PCWSTR::null(), 0))?;
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 10_000, 10_000).map_err(|_| Error::Network)?;
        for _ in 0..=5 {
            cancel.check()?;
            if !source.allowed(&url, api) { return Err(Error::Network); }
            let parsed = parse_url(&url).ok_or(Error::Network)?;
            let host = wide(parsed.host);
            let path = wide(parsed.path);
            let connection = Internet::new(WinHttpConnect(session.0, PCWSTR(host.as_ptr()), parsed.port, 0))?;
            let flags = if parsed.secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
            let request = Internet::new(WinHttpOpenRequest(connection.0, windows::core::w!("GET"), PCWSTR(path.as_ptr()), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), flags))?;
            WinHttpSetOption(Some(request.0), WINHTTP_OPTION_REDIRECT_POLICY, Some(&WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes())).map_err(|_| Error::Network)?;
            // 禁止 WinHTTP 自动认证，更新请求没有用户身份信息。
            WinHttpSetOption(Some(request.0), WINHTTP_OPTION_AUTOLOGON_POLICY, Some(&WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH.to_ne_bytes())).map_err(|_| Error::Network)?;
            WinHttpSendRequest(request.0, None, None, 0, 0, 0).map_err(|_| Error::Network)?;
            cancel.check()?;
            WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(|_| Error::Network)?;
            let mut status = 0u32;
            let mut size = 4;
            WinHttpQueryHeaders(request.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some((&mut status as *mut u32).cast()), &mut size, std::ptr::null_mut()).map_err(|_| Error::Network)?;
            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                let next = location(&request)?;
                url = if next.starts_with('/') && !next.starts_with("//") {
                    let origin = url.find("://").unwrap() + 3;
                    let end = url[origin..].find('/').map(|i| origin + i).unwrap_or(url.len());
                    format!("{}{next}", &url[..end])
                } else { next };
                continue;
            }
            if status != 200 { return Err(Error::Network); }
            // 连接提前正常关闭时 WinHTTP 不报错，只表现为读完；要自己和声明的长度比较
            let mut length = 0u32;
            let mut size = 4;
            let length = WinHttpQueryHeaders(request.0, WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some((&mut length as *mut u32).cast()), &mut size, std::ptr::null_mut())
                .ok().map(|_| length as usize);
            let mut data = Vec::new();
            let mut chunk = [0u8; 32 * 1024];
            // 超时防慢响应，大小上限防止错误页面耗尽内存。
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(if received.is_some() { 1800 } else { 120 });
            loop {
                cancel.check()?;
                let mut read = 0;
                WinHttpReadData(request.0, chunk.as_mut_ptr().cast(), chunk.len() as u32, &mut read).map_err(|_| Error::Network)?;
                if read == 0 { return if length.is_none_or(|n| n == data.len()) { Ok(data) } else { Err(Error::Network) }; }
                if data.len() + read as usize > cap || std::time::Instant::now() > deadline { return Err(Error::Network); }
                data.extend_from_slice(&chunk[..read as usize]);
                if let Some(received) = received { received(data.len() as u64); }
            }
        }
    }
    Err(Error::Network)
}
