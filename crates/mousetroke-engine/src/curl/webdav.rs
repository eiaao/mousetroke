//! WebDAV 请求（系统 curl）。认证头经 stdin 的 curl 配置传入，密码不出现在命令行参数里。
//!
//! 与检查更新一致：禁用 curl 配置文件、不跟随重定向、限制协议与超时。
//! 明文 http 默认只允许回环地址，局域网和用户确认过的公网地址由调用方用 [`Plain`] 放行。

use mousetroke_core::update::parse_url;
use mousetroke_core::webdav::{Error, Method, Plain, Response};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// 上传体写入 0600 的临时文件，命令结束后删除（curl 读不到正文时无法发 PUT）。
struct BodyFile(PathBuf);
impl Drop for BodyFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

impl BodyFile {
    fn create(data: &[u8]) -> Result<Self, Error> {
        use std::os::unix::fs::OpenOptionsExt;
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or_default();
        let path = std::env::temp_dir().join(format!("mousetroke-sync-{}-{stamp}.json", std::process::id()));
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path).map_err(|_| Error::Network)?;
        // 先登记守卫再写：写到一半失败时 Drop 才能删掉这个半截临时文件。
        let guard = Self(path);
        file.write_all(data).map_err(|_| Error::Network)?;
        Ok(guard)
    }
}

/// 拆出 curl 末尾写入的状态码行。
fn split_status(data: &[u8], cap: usize) -> Result<Response, Error> {
    let last = data.iter().rposition(|&b| b == b'\n').ok_or(Error::Network)?;
    let start = data[..last].iter().rposition(|&b| b == b'\n').map(|i| i + 1).unwrap_or(0);
    let status = std::str::from_utf8(&data[start..last]).map_err(|_| Error::Network)?;
    if status.len() != 3 || !status.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Error::Network);
    }
    // --write-out 先输出一个换行再由状态码收尾：正文的末尾换行属于它，裁掉一个。
    let body = data[..start].strip_suffix(b"\n").unwrap_or(&data[..start]);
    if body.len() > cap {
        return Err(Error::TooLarge);
    }
    Ok(Response { status: status.parse().map_err(|_| Error::Network)?, body: body.to_vec() })
}

/// curl 的 `-K -` 配置：URL、认证头，按方法附上 `request` 行与正文。纯字符串，便于单测。
fn request_config(method: Method, url: &str, authorization: &str, body_file: Option<&std::path::Path>) -> String {
    // 配置走 stdin（-K -）：认证头不进 argv，也不会留在磁盘上。
    let mut config = format!("url = \"{url}\"\nheader = \"Authorization: {authorization}\"\n");
    match method {
        Method::Put => {
            config.push_str("request = \"PUT\"\nheader = \"Content-Type: application/json\"\n");
            if let Some(f) = body_file {
                config.push_str(&format!("data-binary = \"@{}\"\n", f.display()));
            }
        }
        Method::Propfind => {
            // 自定义方法必须写 request 行；Depth: 0 只查目录本身，不列子项。
            config.push_str("request = \"PROPFIND\"\nheader = \"Depth: 0\"\n");
        }
        Method::Get => {}
    }
    config
}

pub fn request(method: Method, url: &str, authorization: &str, body: &[u8], cap: usize, plain: Plain) -> Result<Response, Error> {
    let parsed = parse_url(url).ok_or(Error::Invalid)?;
    let local = parsed.host == "127.0.0.1" || parsed.host == "localhost";
    if !parsed.secure && !local && plain == Plain::Loopback {
        return Err(Error::Invalid);
    }
    let body_file = match method {
        Method::Put => Some(BodyFile::create(body)?),
        Method::Get | Method::Propfind => None,
    };
    let config = request_config(method, url, authorization, body_file.as_ref().map(|f| f.0.as_path()));
    let proto = if parsed.secure { "=https" } else { "=https,=http" };
    // 超过上限时 curl 以 63 退出，状态码为空；这是文件太大，不是网络问题。
    let mut command = Command::new("/usr/bin/curl");
    command
        .args([
            "-q",
            "--globoff",
            "--proto",
            proto,
            "--proto-redir",
            proto,
            "--max-redirs",
            "0",
            "--connect-timeout",
            "10",
            "--max-time",
            "60",
            "--max-filesize",
            &cap.to_string(),
            "--silent",
            "--user-agent",
            concat!("Mousetroke/", env!("CARGO_PKG_VERSION")),
            "--write-out",
            "\n%{http_code}\n",
            "-K",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    // 局域网直连，不走 http_proxy 之类的环境变量
    if !parsed.secure && plain == Plain::Lan {
        command.args(["--noproxy", "*"]);
    }
    let mut child = command.spawn().map_err(|_| Error::Network)?;
    if let Some(mut stdin) = child.stdin.take() {
        // 配置很小，写入后立即关闭，curl 才开始发请求。
        stdin.write_all(config.as_bytes()).map_err(|_| Error::Network)?;
    }
    let limit = cap + 16;
    let mut data = Vec::new();
    let read = child.stdout.take().ok_or(Error::Network)?.take(limit as u64).read_to_end(&mut data);
    if read.is_err() || data.len() >= limit {
        let _ = child.kill();
        let _ = child.wait();
        return Err(Error::TooLarge);
    }
    let status = child.wait().map_err(|_| Error::Network)?;
    if !status.success() {
        return Err(if status.code() == Some(63) { Error::TooLarge } else { Error::Network });
    }
    split_status(&data, cap)
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_is_split_from_curl_tail() {
        assert_eq!(split_status(b"body\n404\n", 100).unwrap(), Response { status: 404, body: b"body".to_vec() });
        assert_eq!(split_status(b"\n201\n", 100).unwrap(), Response { status: 201, body: Vec::new() });
        assert_eq!(split_status(b"x\ny\n500\n", 100).unwrap().status, 500);
        assert_eq!(split_status(b"body", 100), Err(Error::Network));
        assert_eq!(split_status(b"body\nabc\n", 100), Err(Error::Network));
        // 状态码之前的正文超过上限即拒绝，避免把远端文件读进内存。
        assert_eq!(split_status(b"0123456789\n200\n", 4), Err(Error::TooLarge));
        assert_eq!(split_status(b"0123\n200\n", 4).unwrap().body, b"0123");
    }

    #[test]
    fn body_file_is_private_and_removed() {
        let file = BodyFile::create(b"{}").unwrap();
        let meta = std::fs::metadata(&file.0).unwrap();
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&meta.permissions()) & 0o777, 0o600);
        let path = file.0.clone();
        drop(file);
        assert!(!path.exists());
    }

    #[test]
    fn propfind_uses_request_line_and_zero_depth() {
        // 请求配置的构造是纯字符串逻辑：把构造抽出来单独校验，避免靠真实网络。
        let cfg = request_config(Method::Propfind, "http://127.0.0.1:8787/dav/%E6%88%91", "Basic Og==", None);
        assert!(cfg.contains("request = \"PROPFIND\"\n"));
        assert!(cfg.contains("header = \"Depth: 0\"\n"));
        assert!(!cfg.contains("data-binary"));
        let put = request_config(Method::Put, "http://127.0.0.1:8787/dav/x.json", "Basic Og==", Some(std::path::Path::new("/tmp/body")));
        assert!(put.contains("request = \"PUT\"\n"));
        assert!(put.contains("data-binary = \"@/tmp/body\"\n"));
        let get = request_config(Method::Get, "http://127.0.0.1:8787/dav/x.json", "Basic Og==", None);
        assert!(!get.contains("request = "));
    }

    #[test]
    fn plain_http_is_refused_off_loopback() {
        assert_eq!(request(Method::Get, "http://example.com/x", "Basic Og==", &[], 16, Plain::Loopback), Err(Error::Invalid));
        assert_eq!(request(Method::Get, "not a url", "Basic Og==", &[], 16, Plain::Public), Err(Error::Invalid));
    }
}
