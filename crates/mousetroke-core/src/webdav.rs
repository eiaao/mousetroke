//! WebDAV 配置同步的纯逻辑：目标地址、认证头、状态码映射。
//!
//! 上传/下载都只由设置界面的显式操作发起；这里不含网络实现，
//! 平台层（Windows 的 WinHTTP、macOS 与 Linux 的系统 curl）按 [`Method`] 发请求。

use crate::i18n::keys;
use crate::update::parse_url;

/// 配置文件的读取上限；正常配置远小于此值，超出即视为错误响应。
pub const CAP: usize = 4 * 1024 * 1024;

pub const CONTENT_TYPE: &str = "application/json";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Put,
    /// 查看目录（`Depth: 0`）；坚果云等服务器拒绝 GET 目录（403），PROPFIND 返回 207。
    Propfind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// 地址或路径不合法（或路径为空）。
    Invalid,
    Network,
    Auth,
    NotFound,
    /// 409：父文件夹不存在或路径冲突。
    Conflict,
    /// 423：远端文件被锁定。
    Locked,
    Quota,
    TooLarge,
    /// 远端返回的不是可解析的 Mousetroke 配置（格式错、编码错或无关 JSON）。
    InvalidContent,
    Disabled,
}

impl Error {
    pub fn key(self) -> &'static str {
        match self {
            Self::Invalid => keys::UI_SYNC_ERROR_INVALID,
            Self::Network => keys::UI_SYNC_ERROR_NETWORK,
            Self::Auth => keys::UI_SYNC_ERROR_AUTH,
            Self::NotFound => keys::UI_SYNC_ERROR_NOT_FOUND,
            Self::Conflict => keys::UI_SYNC_ERROR_CONFLICT,
            Self::Locked => keys::UI_SYNC_ERROR_CONFLICT,
            Self::Quota => keys::UI_SYNC_ERROR_QUOTA,
            Self::TooLarge => keys::UI_SYNC_ERROR_TOO_LARGE,
            Self::InvalidContent => keys::UI_SYNC_ERROR_INVALID_CONTENT,
            Self::Disabled => keys::UI_SYNC_ERROR_DISABLED,
        }
    }
}

/// 服务器根目录（带结尾 `/`）：连接测试对它发 PROPFIND，比目标文件存在与否更能说明账号有效。
pub fn root(url: &str) -> Result<String, Error> {
    let base = url.trim().trim_end_matches('/');
    parse_url(base).ok_or(Error::Invalid)?;
    // curl 配置里 url = "…" 用双引号包裹：地址里出现引号会提前结束取值，把请求发到别的路径。
    if base.contains('?') || base.contains('"') {
        return Err(Error::Invalid);
    }
    Ok(format!("{base}/"))
}

/// 把状态码归到词条。200/201/204 之外的 2xx 也接受（代理偶尔重写状态码）。
pub fn check(status: u16) -> Result<(), Error> {
    match status {
        200..=299 => Ok(()),
        401 | 403 => Err(Error::Auth),
        404 => Err(Error::NotFound),
        409 => Err(Error::Conflict),
        423 => Err(Error::Locked),
        507 => Err(Error::Quota),
        _ => Err(Error::Network),
    }
}

/// 服务器根地址 + 相对路径 → 完整目标地址。路径逐段百分号编码，拒绝 `.`/`..`。
pub fn target(url: &str, path: &str) -> Result<String, Error> {
    let base = url.trim().trim_end_matches('/');
    // 校验主机、端口与协议；查询串会吞掉拼上的路径
    root(url)?;
    let mut encoded = String::new();
    for segment in path.trim().split('/').filter(|s| !s.is_empty()) {
        // `.` 与 `..` 都是相对目录段：拼进完整地址后会被规范化，指到别的资源，一律拒绝。
        if segment == "." || segment == ".." {
            return Err(Error::Invalid);
        }
        if !encoded.is_empty() {
            encoded.push('/');
        }
        encode_segment(segment, &mut encoded);
    }
    if encoded.is_empty() {
        return Err(Error::Invalid);
    }
    Ok(format!("{base}/{encoded}"))
}

/// 目标文件所在的远端文件夹（路径最后一段之前的部分，保留原有段顺序）。
/// 文件直接放在根目录时返回 `None`。
pub fn parent(path: &str) -> Option<String> {
    let mut segments: Vec<&str> = path.trim().split('/').filter(|s| !s.is_empty()).collect();
    segments.pop()?;
    if segments.is_empty() {
        None
    } else {
        Some(segments.join("/"))
    }
}

/// RFC 3986 非保留字符之外的字节一律编码（UTF-8 大写十六进制）。
fn encode_segment(segment: &str, out: &mut String) {
    for &b in segment.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push_str(&format!("{b:02X}"));
        }
    }
}

/// `Basic base64(user:password)`。密码只进请求头，不进命令行参数与日志。
pub fn authorization(username: &str, password: &str) -> String {
    format!("Basic {}", base64(format!("{username}:{password}").as_bytes()))
}

/// 用于 HTTP 认证头与图标的 data 地址，不用于校验或持久化。
pub fn base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = u32::from(b[0]) << 16 | u32::from(b[1]) << 8 | u32::from(b[2]);
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { TABLE[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[n as usize & 63] as char } else { '=' });
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

impl Response {
    /// 状态码成功时返回 body，否则返回对应错误。
    pub fn take(self) -> Result<Vec<u8>, Error> {
        check(self.status)?;
        Ok(self.body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_joins_and_encodes_segments() {
        assert_eq!(target("https://dav.jianguoyun.com/dav/", "mousetroke/config.json").unwrap(), "https://dav.jianguoyun.com/dav/mousetroke/config.json");
        assert_eq!(target("https://dav.jianguoyun.com/dav", "/my dir/配置.json").unwrap(), "https://dav.jianguoyun.com/dav/my%20dir/%E9%85%8D%E7%BD%AE.json");
        assert!(parse_url(&target("https://example.com/dav/", "a b.json").unwrap()).is_some());
        // 单点段同样会被规范化（`config/./..`），指向别的资源，与 `..` 一并拒绝。
        for bad in ["", "   ", "../x", "a/../x", "a/./x", "./config.json", "config.json"] {
            let expected = if bad == "config.json" { Ok("https://example.com/config.json".into()) } else { Err(Error::Invalid) };
            assert_eq!(target("https://example.com/", bad), expected, "{bad:?}");
        }
        for bad in ["http://", "example.com", "https://example.com/?a=b", "https://user@example.com/"] {
            assert_eq!(target(bad, "x.json"), Err(Error::Invalid), "{bad:?}");
        }
    }

    #[test]
    fn root_requires_https_style_base_without_query() {
        assert_eq!(root("https://dav.jianguoyun.com/dav"), Ok("https://dav.jianguoyun.com/dav/".into()));
        assert_eq!(root(" https://dav.jianguoyun.com/dav/ "), Ok("https://dav.jianguoyun.com/dav/".into()));
        assert_eq!(root("https://example.com/?a=1"), Err(Error::Invalid));
        assert_eq!(root("dav.jianguoyun.com"), Err(Error::Invalid));
        // 引号会破坏 curl 配置里的 url = "…"，必须拒绝，否则 PUT 可能发到别的路径。
        assert_eq!(root(r#"https://example.com/dav/a"b/"#), Err(Error::Invalid));
        assert_eq!(target(r#"https://example.com/dav/a"b/"#, "x.json"), Err(Error::Invalid));
    }

    #[test]
    fn basic_authorization_matches_reference_vectors() {
        assert_eq!(authorization("", ""), "Basic Og==");
        assert_eq!(authorization("Aladdin", "open sesame"), "Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ==");
        assert_eq!(authorization("a@b.c", "x"), "Basic YUBiLmM6eA==");
    }

    #[test]
    fn base64_pads_each_remainder() {
        for (input, expected) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="), ("fooba", "Zm9vYmE="), ("foobar", "Zm9vYmFy")] {
            assert_eq!(base64(input.as_bytes()), expected, "{input:?}");
        }
    }

    #[test]
    fn parent_returns_folder_part_of_path() {
        assert_eq!(parent("我的坚果云/mousetroke-config.json").as_deref(), Some("我的坚果云"));
        assert_eq!(parent("team/sub/config.json").as_deref(), Some("team/sub"));
        assert_eq!(parent("/team/config.json").as_deref(), Some("team"));
        assert_eq!(parent("config.json"), None);
        assert_eq!(parent("/config.json"), None);
        assert_eq!(parent("  "), None);
    }

    #[test]
    fn statuses_map_to_user_facing_errors() {
        assert_eq!(check(200), Ok(()));
        assert_eq!(check(204), Ok(()));
        assert_eq!(check(207), Ok(()));
        assert_eq!(check(401), Err(Error::Auth));
        assert_eq!(check(403), Err(Error::Auth));
        assert_eq!(check(404), Err(Error::NotFound));
        assert_eq!(check(409), Err(Error::Conflict));
        assert_eq!(check(423), Err(Error::Locked));
        assert_eq!(Error::Locked.key(), "ui.sync.error.conflict");
        assert_eq!(check(507), Err(Error::Quota));
        assert_eq!(check(500), Err(Error::Network));
        assert_eq!(Error::InvalidContent.key(), "ui.sync.error.invalid_content");
        assert_eq!(Response { status: 404, body: b"nope".to_vec() }.take(), Err(Error::NotFound));
        assert_eq!(Response { status: 201, body: b"ok".to_vec() }.take(), Ok(b"ok".to_vec()));
    }
}