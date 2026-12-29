//! 禁用 curl 配置和自动重定向；每一跳在连接之前验证协议、端口和主机。
use super::{Error, Source};
use crate::update_helpers::{redirect, response};
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard};

/// 取消开关：结束正在运行的 curl，并拒绝之后的请求，直到 reset。
pub(super) struct Cancel(Mutex<CancelState>);
struct CancelState {
    requested: bool,
    child: Option<Child>,
}
impl Cancel {
    pub(super) const fn new() -> Self {
        Self(Mutex::new(CancelState { requested: false, child: None }))
    }
    fn state(&self) -> MutexGuard<'_, CancelState> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub(super) fn request(&self) {
        let mut state = self.state();
        state.requested = true;
        if let Some(child) = &mut state.child {
            // 只负责让读取端看到 EOF；回收由 fetch 完成。
            let _ = child.kill();
        }
    }
    pub(super) fn check(&self) -> Result<(), Error> {
        if self.state().requested { Err(Error::Cancelled) } else { Ok(()) }
    }
    pub(super) fn reset(&self) {
        self.state().requested = false;
    }
}

pub(super) fn get(source: &Source, url: &str, api: bool, cap: usize, cancel: &Cancel) -> Result<Vec<u8>, Error> {
    fetch(source, url, api, cap, cancel, None)
}

/// 下载安装文件：慢网不限总时长到两分钟，只在连续 30 秒几乎没有数据时放弃。
/// `received` 收到当前这一跳已读的字节数。
pub(super) fn download(source: &Source, url: &str, cap: usize, cancel: &Cancel, received: &dyn Fn(u64)) -> Result<Vec<u8>, Error> {
    fetch(source, url, false, cap, cancel, Some(received))
}

fn fetch(source: &Source, url: &str, api: bool, cap: usize, cancel: &Cancel, received: Option<&dyn Fn(u64)>) -> Result<Vec<u8>, Error> {
    let mut url = redirect(source, url, api)?;
    for hop in 0..=5 {
        let protocol = if source.local.is_some() {
            "=http"
        } else {
            "=https"
        };
        let mut command = Command::new("/usr/bin/curl");
        // -q 必须是首参数；不使用 -L，防止重定向绕过逐跳校验。
        command.args([
            "-q",
            "--globoff",
            "--proto",
            protocol,
            "--proto-redir",
            protocol,
            "--max-redirs",
            "0",
            "--connect-timeout",
            "10",
            "--max-time",
            if api { "30" } else if received.is_some() { "1800" } else { "120" },
            "--max-filesize",
            &cap.to_string(),
            "--silent",
            "--fail",
            "--user-agent",
            concat!("Mousetroke/", env!("CARGO_PKG_VERSION")),
            "--write-out",
            "\n%{http_code}\n%{redirect_url}",
        ]);
        if api {
            command.args(["--header", "Accept: application/vnd.github+json"]);
        }
        if received.is_some() {
            command.args(["--speed-limit", "1024", "--speed-time", "30"]);
        }
        if source.local.is_some() {
            command.args(["--noproxy", "*"]);
        }
        let mut state = cancel.state();
        if state.requested {
            return Err(Error::Cancelled);
        }
        let mut child = command
            .args(["--url", &url])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| Error::Network)?;
        let stdout = child.stdout.take().ok_or(Error::Network)?;
        state.child = Some(child);
        drop(state);
        let mut data = Vec::new();
        // 即使无 Content-Length 或使用分块编码，也限制实际读取；尾字段另外预留有界空间。
        let limit = cap + 8192 + 16;
        let mut stdout = stdout.take(limit as u64);
        let mut chunk = [0; 64 * 1024];
        let read = loop {
            match stdout.read(&mut chunk) {
                Ok(0) => break Ok(()),
                Ok(n) => {
                    // 报告上一块为止的字节数：curl 的尾字段在最后一块，不会算进进度。
                    if let Some(received) = received {
                        received(data.len() as u64);
                    }
                    data.extend_from_slice(&chunk[..n]);
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(error) => break Err(error),
            }
        };
        let (mut child, cancelled) = {
            let mut state = cancel.state();
            (state.child.take().ok_or(Error::Network)?, state.requested)
        };
        if cancelled {
            let _ = child.wait();
            return Err(Error::Cancelled);
        }
        if read.is_err() || data.len() >= limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::Network);
        }
        if !child.wait().map_err(|_| Error::Network)?.success() {
            return Err(Error::Network);
        }
        let (body, status, next) = response(&data, cap)?;
        if status == 200 {
            return Ok(body.to_vec());
        }
        if api || hop == 5 || !matches!(status, 301 | 302 | 303 | 307 | 308) {
            return Err(Error::Network);
        }
        // redirect_url 由 curl 解析为绝对地址，包含相对 Location 的情况；日志不写签名 URL。
        url = redirect(source, next, false)?;
        crate::log!("更新资源重定向：第 {} 跳，目标已通过白名单", hop + 1);
    }
    Err(Error::Network)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;
    use std::time::{Duration, Instant};

    pub(crate) type Reply = Box<dyn FnOnce(&mut std::net::TcpStream) + Send>;

    /// 每个连接按顺序用一个处理函数应答，返回只允许访问它的来源。
    pub(crate) fn serve(replies: Vec<Reply>) -> Source {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let source = Source::local(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
        std::thread::spawn(move || {
            for reply in replies {
                let (mut stream, _) = listener.accept().unwrap();
                assert!(stream.read(&mut [0; 4096]).unwrap() > 0);
                reply(&mut stream);
            }
        });
        source
    }
    fn url(source: &Source) -> String {
        format!("{}/file", source.local.as_ref().unwrap())
    }

    #[test]
    fn download_reports_growing_bytes_across_a_redirect_without_the_trailer() {
        // 正文里带换行，和 curl 尾字段的分隔符相同
        let body = b"ab\n".repeat(200_000);
        let sent = body.clone();
        let source = serve(vec![
            Box::new(|s| s.write_all(b"HTTP/1.1 302 Found\r\nLocation: /real\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap()),
            Box::new(move |s| {
                write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", sent.len()).unwrap();
                for part in sent.chunks(150_000) {
                    s.write_all(part).unwrap();
                    std::thread::sleep(Duration::from_millis(50));
                }
            }),
        ]);
        let seen = std::cell::RefCell::new(Vec::new());
        let data = download(&source, &url(&source), 1024 * 1024, &Cancel::new(), &|n| seen.borrow_mut().push(n)).unwrap();
        assert_eq!(data, body);
        let seen = seen.into_inner();
        assert!(seen.windows(2).all(|w| w[0] <= w[1]), "{seen:?}");
        assert!(seen.iter().any(|&n| n > 0 && n < body.len() as u64), "{seen:?}");
        assert!(seen.iter().all(|&n| n <= body.len() as u64), "{seen:?}");
    }

    #[test]
    fn download_still_enforces_the_cap_without_a_content_length() {
        let source = serve(vec![Box::new(|s| {
            s.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n").unwrap();
            let _ = s.write_all(&[7; 200_000]);
        })]);
        assert_eq!(download(&source, &url(&source), 100_000, &Cancel::new(), &|_| {}), Err(Error::Network));
    }

    #[test]
    fn cancel_stops_a_stalled_download_at_once_and_blocks_later_requests_until_reset() {
        let source = serve(vec![
            Box::new(|s| {
                s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1000000\r\n\r\npartial").unwrap();
                std::thread::sleep(Duration::from_secs(20));
            }),
        ]);
        let cancel = Cancel::new();
        let started = Instant::now();
        std::thread::scope(|scope| {
            let running = scope.spawn(|| download(&source, &url(&source), 1024 * 1024, &cancel, &|_| {}));
            std::thread::sleep(Duration::from_millis(500));
            assert!(!running.is_finished());
            cancel.request();
            assert_eq!(running.join().unwrap(), Err(Error::Cancelled));
        });
        assert!(started.elapsed() < Duration::from_secs(2), "{:?}", started.elapsed());
        // 两个请求之间取消：下一个请求不再发出
        assert_eq!(get(&source, &url(&source), false, 100, &cancel), Err(Error::Cancelled));
        cancel.reset();
        let ok = serve(vec![Box::new(|s| s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok").unwrap())]);
        assert_eq!(get(&ok, &url(&ok), false, 100, &cancel).unwrap(), b"ok");
    }
}
