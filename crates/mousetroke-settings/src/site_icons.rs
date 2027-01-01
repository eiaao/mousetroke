//! 网站图标（#328）：打开设置时由界面取来、解码成 PNG，存在本机；弹出菜单只读这里存下的文件。
//! 只按域名存，不写进配置，也不随配置同步。

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use serde::Serialize;

use crate::platform;

/// 存了多久之后再取一次。
const REFRESH: Duration = Duration::from_secs(30 * 24 * 3600);

#[derive(Serialize)]
pub struct SiteIcon {
    /// 存下的图标（data URL）；没有为 null。
    url: Option<String>,
    /// 还没有，或已经旧了，该去取。
    stale: bool,
}

/// 域名对应的文件；不是普通域名时为 None，不会拼出别的路径。
fn file(host: &str) -> Option<PathBuf> {
    let host = mousetroke_core::menu_icon::site_host(host).filter(|h| h == host)?;
    Some(mousetroke_core::menu_icon::site_dir(&platform::log_path()).join(format!("{host}.png")))
}

/// 一批网站在本机存下的图标。
#[tauri::command(async)]
pub fn site_icons(hosts: Vec<String>) -> HashMap<String, SiteIcon> {
    hosts.into_iter().filter_map(|host| {
        let path = file(&host)?;
        let age = std::fs::metadata(&path).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        let url = std::fs::read(&path).ok().map(|png| data_url("png", &png));
        Some((host, SiteIcon { stale: url.is_none() || age.is_some_and(|age| age > REFRESH), url }))
    }).collect()
}

/// 从网站取图标原文件（data URL，格式多是 ICO，由界面解码）；取不到或不是图片时为 null。
#[tauri::command(async)]
pub fn fetch_site_icon(host: String) -> Option<String> {
    file(&host)?;
    let data = platform::site_icon::fetch(&host)?;
    Some(data_url(kind(&data)?, &data))
}

/// 存下界面解码好的 PNG。
#[tauri::command(async)]
pub fn save_site_icon(host: String, image: String) -> Result<(), String> {
    let path = file(&host).ok_or("invalid host")?;
    let png = mousetroke_labs::floater::decode(&image).and_then(|pm| pm.encode_png().ok()).ok_or("invalid image")?;
    std::fs::create_dir_all(path.parent().ok_or("no folder")?).and_then(|()| std::fs::write(&path, png)).map_err(|e| e.to_string())
}

fn data_url(kind: &str, data: &[u8]) -> String {
    format!("data:image/{kind};base64,{}", mousetroke_core::webdav::base64(data))
}

/// 按内容认图片格式；网站常把错误页当作图标返回。
fn kind(data: &[u8]) -> Option<&'static str> {
    let text = String::from_utf8_lossy(&data[..data.len().min(512)]).to_lowercase();
    match data {
        [0, 0, 1, 0, ..] => Some("x-icon"),
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [0xff, 0xd8, 0xff, ..] => Some("jpeg"),
        [b'G', b'I', b'F', b'8', ..] => Some("gif"),
        [b'R', b'I', b'F', b'F', ..] => Some("webp"),
        _ => (text.contains("<svg") && !text.contains("<html")).then_some("svg+xml"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_hosts_and_real_images_are_accepted() {
        assert!(file("www.example.com").is_some_and(|p| p.ends_with("site-icons/www.example.com.png")));
        assert!(file("../x.png").is_none() && file("a.com/../../b.com").is_none() && file("https://a.com").is_none());
        assert_eq!((kind(&[0, 0, 1, 0, 1]), kind(b"<!doctype html><html><svg>"), kind(b"<?xml?><svg/>")), (Some("x-icon"), None, Some("svg+xml")));
    }

    /// 真的联网：`MOUSETROKE_SHOTS=<目录> cargo test -p mousetroke-settings fetches_real -- --ignored --nocapture`
    #[test]
    #[ignore = "联网"]
    fn fetches_real_icons() {
        for host in ["www.google.com", "www.bing.com", "www.bilibili.com", "github.com", "www.douban.com", "www.taobao.com", "www.zhihu.com", "www.jd.com"] {
            let begin = std::time::Instant::now();
            let icon = platform::site_icon::fetch(host);
            println!("{host}: {:?} {:?}", icon.as_ref().map(|d| (d.len(), kind(d))), begin.elapsed());
        }
    }
}
