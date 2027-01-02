//! WebDAV 配置同步的纯逻辑：目标地址、认证头、状态码映射。
//!
//! 上传/下载都只由设置界面的显式操作发起；这里不含网络实现，
//! 平台层（Windows 的 WinHTTP、macOS 与 Linux 的系统 curl）按 [`Method`] 发请求。

use crate::i18n::keys;
use crate::update::parse_url;
use std::net::{IpAddr, Ipv4Addr};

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

/// 明文 http 放行到哪一步；对 https 没有影响。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plain {
    /// 只放行本机。大模型等其他联网功能一律用这个。
    Loopback,
    /// 局域网地址，直连不走代理。
    Lan,
    /// 用户确认过的公网地址。
    Public,
}

/// 判断这个地址能不能用明文 http。公网或拿不准、又没确认过时返回 `Err(主机名:端口)`，由界面去问用户。
/// `confirmed` 是上次确认的地址；`resolve` 查域名的全部 IP，查不到返回空。
pub fn plain(url: &str, confirmed: Option<&str>, resolve: impl FnOnce(&str, u16) -> Vec<IpAddr>) -> Result<Plain, String> {
    let Some(parsed) = parse_url(url.trim()).filter(|u| !u.secure) else { return Ok(Plain::Loopback) };
    let host = parsed.host.to_ascii_lowercase();
    // 不含点但以数字开头的名字（3221226032、0xC0000230）是 IPv4 的整数写法，网络栈会还原成 IP，
    // 不能当短名放行，也走 resolve 查出真实地址再判断；查不到按拿不准去问。
    // 其余不带点的名字与 .local、.lan 只在局域网里用。不查 DNS：它们常同时带设备的公网 IPv6，查了反而误判
    let lan = if !host.contains('.') && !host.starts_with(|c: char| c.is_ascii_digit())
        || host.ends_with(".local") || host.ends_with(".lan")
    {
        true
    } else if let Ok(ip) = host.parse::<Ipv4Addr>() {
        is_lan(ip.into())
    } else {
        let ips = resolve(&host, parsed.port);
        !ips.is_empty() && ips.into_iter().all(is_lan)
    };
    if lan {
        return Ok(Plain::Lan);
    }
    let address = format!("{host}:{}", parsed.port);
    if confirmed == Some(address.as_str()) { Ok(Plain::Public) } else { Err(address) }
}

/// 本机、内网、链路本地地址，以及 Tailscale 用的 100.64/10（它的 IPv6 在 fc00::/7 里）。
fn is_lan(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => ip.is_loopback() || ip.is_private() || ip.is_link_local() || (ip.octets()[0] == 100 && ip.octets()[1] & 0xC0 == 64),
        IpAddr::V6(ip) => ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local(),
    }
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
    fn plain_http_is_allowed_on_lan_or_after_confirmation() {
        let never = |_: &str, _: u16| -> Vec<IpAddr> { panic!("不该查 DNS") };
        for url in ["https://dav.example.com/", "not a url"] {
            assert_eq!(plain(url, None, never), Ok(Plain::Loopback), "{url}");
        }
        for host in ["localhost", "127.0.0.1", "10.0.0.2", "172.16.0.1", "172.31.9.9", "192.168.1.20", "169.254.3.4", "100.64.0.1", "100.127.1.1", "nas", "NAS.local", "nas.lan"] {
            assert_eq!(plain(&format!("http://{host}:5005/dav"), None, never), Ok(Plain::Lan), "{host}");
        }
        for host in ["8.8.8.8", "172.32.0.1", "100.128.0.1", "198.18.0.5"] {
            assert_eq!(plain(&format!("http://{host}/dav"), None, never), Err(format!("{host}:80")), "{host}");
        }
        // 整数写法的 IPv4（系统把 3221226032、0xC0000230 解析成 192.0.2.48）：不含点但以数字开头，
        // 不能当短名直接算局域网，交给 resolve 还原真实地址再判断——公网要问、内网照常放行、查不到也去问
        let numeric = |host: &str, ips: &[&str]| {
            let ips: Vec<IpAddr> = ips.iter().map(|ip| ip.parse().unwrap()).collect();
            plain(&format!("http://{host}/dav"), None, |h, port| {
                assert_eq!((h, port), (host, 80));
                ips
            })
        };
        for host in ["3221226032", "0xc0000230"] {
            assert_eq!(numeric(host, &["192.0.2.48"]), Err(format!("{host}:80")), "{host}");
            assert_eq!(numeric(host, &["192.168.1.20"]), Ok(Plain::Lan), "{host}");
            assert_eq!(numeric(host, &[]), Err(format!("{host}:80")), "{host}");
        }

        let dns = |ips: &[&str]| {
            let ips: Vec<IpAddr> = ips.iter().map(|ip| ip.parse().unwrap()).collect();
            plain("http://Dav.Example.com:8080/", Some("dav.example.com:80"), |host, port| {
                assert_eq!((host, port), ("dav.example.com", 8080));
                ips
            })
        };
        assert_eq!(dns(&["192.168.1.20", "fd7a:115c:a1e0::1", "fe80::1"]), Ok(Plain::Lan));
        // 有一个公网地址、代理软件的假 IP、查不到：都去问用户
        for ips in [&["192.168.1.20", "2001:db8::1"][..], &["198.18.0.5"], &[]] {
            assert_eq!(dns(ips), Err("dav.example.com:8080".into()), "{ips:?}");
        }
        assert_eq!(plain("http://Dav.Example.com:8080/", Some("dav.example.com:8080"), |_, _| Vec::new()), Ok(Plain::Public));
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