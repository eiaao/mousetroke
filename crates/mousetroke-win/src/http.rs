//! 发一次 HTTP 请求（WinHTTP）：WebDAV 同步和大模型接口共用。只在后台线程调用。
//!
//! 与更新下载的 `update/http.rs` 一致：自身句柄 RAII、自动代理、默认不跟随重定向（免得把认证头带到别的主机）、
//! 禁用自动登录。请求头和正文不进日志。明文 http 默认只用于本机，WebDAV 可以放宽（见 [`Plain`]）。

use mousetroke_core::update::parse_url;
use mousetroke_core::webdav::{Plain, Response};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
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

/// 从别的线程取消请求。只做标记：同步的 WinHTTP 句柄不能由别的线程关闭，
/// 请求线程在各步之间检查，正等着响应时要等那一步结束；界面不用等它。
#[derive(Clone, Default)]
pub(crate) struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub(crate) fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }

    pub(crate) fn cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }

    fn check(&self) -> Result<(), Error> {
        if self.cancelled() { Err(Error::Cancelled) } else { Ok(()) }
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
    /// 最多跟随几次跳转（只跟到 https）；带认证头的请求必须为 0。
    pub(crate) redirects: u32,
    /// 明文 http 放行到哪一步。
    pub(crate) plain: Plain,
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
    if !parsed.secure && !local && r.plain == Plain::Loopback {
        return Err(Error::Invalid);
    }
    let agent = wide(concat!("Mousetroke/", env!("CARGO_PKG_VERSION")));
    let (host, path, verb) = (wide(parsed.host), wide(parsed.path), wide(r.verb));
    // WinHttpSendRequest 的头部长度按 WCHAR 计，末尾的 NUL 不计入。
    let headers: Vec<u16> = r.headers.encode_utf16().collect();
    // 与系统浏览器一致地走代理；本机和局域网 http 直连
    let access = if local || (!parsed.secure && r.plain == Plain::Lan) { WINHTTP_ACCESS_TYPE_NO_PROXY } else { WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY };
    let session = Handle::new(WinHttpOpen(PCWSTR(agent.as_ptr()), access, PCWSTR::null(), PCWSTR::null(), 0))?;
    WinHttpSetTimeouts(session.0, 10_000, 10_000, 10_000, r.timeout.as_millis() as i32)?;
    let connection = Handle::new(WinHttpConnect(session.0, PCWSTR(host.as_ptr()), parsed.port, 0))?;
    let flags = if parsed.secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
    let request = Handle::new(WinHttpOpenRequest(connection.0, PCWSTR(verb.as_ptr()), PCWSTR(path.as_ptr()), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), flags))?;
    let h = request.0;
    let policy = if r.redirects > 0 { WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP } else { WINHTTP_OPTION_REDIRECT_POLICY_NEVER };
    WinHttpSetOption(Some(h), WINHTTP_OPTION_REDIRECT_POLICY, Some(&policy.to_ne_bytes()))?;
    if r.redirects > 0 {
        WinHttpSetOption(Some(h), WINHTTP_OPTION_MAX_HTTP_AUTOMATIC_REDIRECTS, Some(&r.redirects.to_ne_bytes()))?;
    }
    // 禁止用 Windows 登录凭据自动认证：只认用户填的凭据。
    WinHttpSetOption(Some(h), WINHTTP_OPTION_AUTOLOGON_POLICY, Some(&WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH.to_ne_bytes()))?;
    cancel.check()?;
    // 空切片的指针是悬空的，WinHTTP 仍会去读
    WinHttpSendRequest(h, Some(headers.as_slice()).filter(|h| !h.is_empty()), None, 0, r.body.len() as u32, 0)?;
    // 正文可能远超单次发送的上限，分块写。
    for chunk in r.body.chunks(64 * 1024) {
        cancel.check()?;
        let mut written = 0u32;
        WinHttpWriteData(h, Some(chunk.as_ptr().cast()), chunk.len() as u32, &mut written)?;
        if written as usize != chunk.len() {
            return Err(Error::Network);
        }
    }
    cancel.check()?;
    WinHttpReceiveResponse(h, std::ptr::null_mut())?;
    let mut status = 0u32;
    let mut size = 4;
    WinHttpQueryHeaders(h, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some((&mut status as *mut u32).cast()), &mut size, std::ptr::null_mut())?;
    let mut data = Vec::new();
    let mut chunk = [0u8; 32 * 1024];
    let deadline = Instant::now() + r.timeout;
    loop {
        cancel.check()?;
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
