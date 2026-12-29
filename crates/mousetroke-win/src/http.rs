//! 发一次 HTTP 请求（WinHTTP）：WebDAV 同步和大模型接口共用。只在后台线程调用。
//!
//! 与更新下载的 `update/http.rs` 一致：自身句柄 RAII、自动代理、不跟随重定向（免得把认证头带到别的主机）、
//! 禁用自动登录。请求头和正文不进日志。明文 http 只用于本机。

use mousetroke_core::update::parse_url;
use mousetroke_core::webdav::Response;
use std::ffi::c_void;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::{HRESULT, PCWSTR};
use windows::Win32::Networking::WinHttp::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Error {
    Invalid,
    Network,
    Timeout,
    TooLarge,
    Cancelled,
}

impl From<windows::core::Error> for Error {
    fn from(e: windows::core::Error) -> Self {
        if e.code() == HRESULT::from_win32(ERROR_WINHTTP_TIMEOUT) { Error::Timeout } else { Error::Network }
    }
}

struct Handle(*mut c_void);
impl Handle {
    fn new(p: *mut c_void) -> Result<Self, Error> {
        if p.is_null() { Err(windows::core::Error::from_thread().into()) } else { Ok(Self(p)) }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { let _ = WinHttpCloseHandle(self.0); }
    }
}

/// 从别的线程取消请求：关掉请求句柄，正在等待的调用立刻返回。
#[derive(Clone, Default)]
pub(crate) struct Cancel(Arc<Mutex<CancelState>>);

#[derive(Default)]
struct CancelState {
    cancelled: bool,
    /// 进行中的请求句柄；谁取走谁关闭。
    request: Option<usize>,
}

impl Cancel {
    pub(crate) fn cancel(&self) {
        let Ok(mut s) = self.0.lock() else { return };
        s.cancelled = true;
        if let Some(h) = s.request.take() {
            drop(Handle(h as *mut c_void));
        }
    }

    pub(crate) fn cancelled(&self) -> bool {
        self.0.lock().is_ok_and(|s| s.cancelled)
    }
}

/// 登记在 [`Cancel`] 里的请求句柄。
struct Registered<'a>(&'a Cancel);
impl<'a> Registered<'a> {
    fn new(cancel: &'a Cancel, request: Handle) -> Result<Self, Error> {
        let mut s = cancel.0.lock().map_err(|_| Error::Network)?;
        if s.cancelled {
            return Err(Error::Cancelled);
        }
        s.request = Some(request.0 as usize);
        std::mem::forget(request);
        Ok(Self(cancel))
    }
}
impl Drop for Registered<'_> {
    fn drop(&mut self) {
        if let Some(h) = self.0 .0.lock().ok().and_then(|mut s| s.request.take()) {
            drop(Handle(h as *mut c_void));
        }
    }
}

pub(crate) struct Request<'a> {
    pub(crate) verb: &'a str,
    pub(crate) url: &'a str,
    /// 每行以 `\r\n` 结尾。
    pub(crate) headers: &'a str,
    pub(crate) body: &'a [u8],
    /// 响应正文上限（字节）。
    pub(crate) cap: usize,
    /// 等响应、读正文各自的上限。
    pub(crate) timeout: Duration,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// 发送一次请求并读完响应，状态码原样返回。
pub(crate) fn send(r: &Request, cancel: &Cancel) -> Result<Response, Error> {
    let result = unsafe { send_inner(r, cancel) };
    if cancel.cancelled() { Err(Error::Cancelled) } else { result }
}

unsafe fn send_inner(r: &Request, cancel: &Cancel) -> Result<Response, Error> {
    let parsed = parse_url(r.url).ok_or(Error::Invalid)?;
    let local = parsed.host == "127.0.0.1" || parsed.host.eq_ignore_ascii_case("localhost");
    if !parsed.secure && !local {
        return Err(Error::Invalid);
    }
    let agent = wide(concat!("Mousetroke/", env!("CARGO_PKG_VERSION")));
    let (host, path, verb) = (wide(parsed.host), wide(parsed.path), wide(r.verb));
    // WinHttpSendRequest 的头部长度按 WCHAR 计，末尾的 NUL 不计入。
    let headers: Vec<u16> = r.headers.encode_utf16().collect();
    // 与系统浏览器一致地走代理；本机地址直连
    let access = if local { WINHTTP_ACCESS_TYPE_NO_PROXY } else { WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY };
    let session = Handle::new(WinHttpOpen(PCWSTR(agent.as_ptr()), access, PCWSTR::null(), PCWSTR::null(), 0))?;
    WinHttpSetTimeouts(session.0, 10_000, 10_000, 10_000, r.timeout.as_millis() as i32)?;
    let connection = Handle::new(WinHttpConnect(session.0, PCWSTR(host.as_ptr()), parsed.port, 0))?;
    let flags = if parsed.secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
    let request = Handle::new(WinHttpOpenRequest(connection.0, PCWSTR(verb.as_ptr()), PCWSTR(path.as_ptr()), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), flags))?;
    let h = request.0;
    let _request = Registered::new(cancel, request)?;
    WinHttpSetOption(Some(h), WINHTTP_OPTION_REDIRECT_POLICY, Some(&WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes()))?;
    // 禁止用 Windows 登录凭据自动认证：只认用户填的凭据。
    WinHttpSetOption(Some(h), WINHTTP_OPTION_AUTOLOGON_POLICY, Some(&WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH.to_ne_bytes()))?;
    WinHttpSendRequest(h, Some(&headers), None, 0, r.body.len() as u32, 0)?;
    // 正文可能远超单次发送的上限，分块写。
    for chunk in r.body.chunks(64 * 1024) {
        let mut written = 0u32;
        WinHttpWriteData(h, Some(chunk.as_ptr().cast()), chunk.len() as u32, &mut written)?;
        if written as usize != chunk.len() {
            return Err(Error::Network);
        }
    }
    WinHttpReceiveResponse(h, std::ptr::null_mut())?;
    let mut status = 0u32;
    let mut size = 4;
    WinHttpQueryHeaders(h, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some((&mut status as *mut u32).cast()), &mut size, std::ptr::null_mut())?;
    let mut data = Vec::new();
    let mut chunk = [0u8; 32 * 1024];
    let deadline = Instant::now() + r.timeout;
    loop {
        let mut read = 0u32;
        WinHttpReadData(h, chunk.as_mut_ptr().cast(), chunk.len() as u32, &mut read)?;
        if read == 0 {
            break;
        }
        // 上限防止错误页或异常响应耗尽内存；超时防慢速响应。
        if data.len() + read as usize > r.cap {
            return Err(Error::TooLarge);
        }
        if Instant::now() > deadline {
            return Err(Error::Timeout);
        }
        data.extend_from_slice(&chunk[..read as usize]);
    }
    Ok(Response { status: status as u16, body: data })
}
