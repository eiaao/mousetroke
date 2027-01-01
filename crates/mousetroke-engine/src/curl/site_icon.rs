//! 下载网站图标（#328），只在设置程序的后台线程调用。只发送域名，不带 Cookie 和登录信息。
use std::process::{Command, Stdio};

/// `https://域名/favicon.ico` 的内容，最多跟随 3 次跳转；取不到返回 None。
pub fn fetch(host: &str) -> Option<Vec<u8>> {
    let output = Command::new("/usr/bin/curl")
        .args(["-q", "--globoff", "--proto", "=https", "--proto-redir", "=https", "--location", "--max-redirs", "3"])
        .args(["--connect-timeout", "10", "--max-time", "20", "--max-filesize", "1048576", "--silent", "--fail"])
        .args(["--user-agent", concat!("Mousetroke/", env!("CARGO_PKG_VERSION"))])
        .arg(format!("https://{host}/favicon.ico"))
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    (output.status.success() && !output.stdout.is_empty()).then_some(output.stdout)
}
