//! 程序标识 → .desktop 文件与图标。
use std::path::{Path, PathBuf};

use mousetroke_core::webdav::base64;
use mousetroke_linux::desktop;

pub fn resolve_exe(identity: &str) -> Option<PathBuf> {
    if identity.starts_with('/') {
        return Some(identity.into()).filter(|p: &PathBuf| p.exists());
    }
    desktop::find(identity).map(|e| e.path)
}

/// `identity` 也可以是 [`resolve_exe`] 返回的 .desktop 路径。
pub fn icon_data_url(identity: &str) -> Option<String> {
    let identity = identity.strip_suffix(".desktop").filter(|p| p.starts_with('/')).and_then(|p| p.rsplit('/').next()).unwrap_or(identity);
    let path = desktop::icon_path(&desktop::find(identity)?.icon)?;
    let kind = if path.extension() == Some(Path::new("svg").as_os_str()) { "svg+xml" } else { "png" };
    Some(format!("data:image/{kind};base64,{}", base64(&std::fs::read(path).ok()?)))
}
