//! 不依赖 Apple API 的更新协议、路径与替换事务，可在 Windows 回归。
use mousetroke_core::update::{Error, Source};
use std::path::{Component, Path, PathBuf};

pub(crate) const BUNDLE_ID: &str = "io.github.eiaao.mousetroke";
pub(crate) const PAYLOAD: &str = "Mousetroke.dmg";

pub(crate) fn bundle_root(exe: &Path) -> Result<&Path, Error> {
    if exe.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(Error::NotWritable);
    }
    let macos = exe
        .parent()
        .filter(|p| p.file_name().is_some_and(|s| s == "MacOS"));
    let contents = macos
        .and_then(Path::parent)
        .filter(|p| p.file_name().is_some_and(|s| s == "Contents"));
    contents
        .and_then(Path::parent)
        .filter(|p| {
            p.extension().is_some_and(|s| s == "app")
                && exe.file_name().is_some_and(|s| s == "mousetroke")
        })
        .ok_or(Error::NotWritable)
}

#[derive(Debug)]
pub(crate) struct UpdatePaths {
    pub bundle: PathBuf,
    pub staging: PathBuf,
    pub old: PathBuf,
}

impl UpdatePaths {
    pub fn new(bundle: &Path) -> Result<Self, Error> {
        let directory = bundle.parent().ok_or(Error::NotWritable)?;
        let staging = directory.join(".Mousetroke-update.app");
        let old = directory.join(".Mousetroke-old.app");
        if bundle == staging || bundle == old {
            return Err(Error::NotWritable);
        }
        Ok(Self {
            bundle: bundle.into(),
            staging,
            old,
        })
    }

    pub fn swap(&self) -> Result<(), Error> {
        // 不覆盖任何遗留备份，尤其不能递归删除用户的应用。
        absent(&self.old)?;
        std::fs::rename(&self.bundle, &self.old).map_err(|_| Error::Replace)?;
        if std::fs::rename(&self.staging, &self.bundle).is_err() {
            std::fs::rename(&self.old, &self.bundle).map_err(|_| Error::Replace)?;
            return Err(Error::Replace);
        }
        Ok(())
    }

    pub fn rollback(&self) -> Result<(), Error> {
        self.restore_from(&self.old)
    }

    pub fn restore_from(&self, previous: &Path) -> Result<(), Error> {
        absent(&self.staging)?;
        std::fs::rename(&self.bundle, &self.staging).map_err(|_| Error::Replace)?;
        if std::fs::rename(previous, &self.bundle).is_err() {
            let _ = std::fs::rename(&self.staging, &self.bundle);
            return Err(Error::Replace);
        }
        Ok(())
    }
}

pub(crate) fn absent(path: &Path) -> Result<(), Error> {
    match std::fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        _ => Err(Error::Busy),
    }
}

/// 能参与更新的签名身份只有这两类，其余（ad-hoc、别的团队、别的标识、更宽的要求）都无法得到此类型的值。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Identity {
    /// 自签名证书，值为小写的根证书指纹。
    SelfSigned(String),
    /// 本项目团队为本应用签的 Developer ID Application。
    DeveloperId,
}

/// 与 codesign 为 Developer ID 生成并读回的指定要求逐字相同，既用于比对声明，也用于 `codesign -R`。
/// 依次约束：标识、Apple 信任锚、Developer ID 中间证书、Application 叶证书、团队。
const DEVELOPER_ID_CERTIFICATE: &str = "anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] /* exists */ and certificate leaf[field.1.2.840.113635.100.6.1.13] /* exists */ and certificate leaf[subject.OU] = RY3KT7LYMP";

impl Identity {
    /// 从 `codesign -d -r-` 的输出识别；只认这两种要求的完整原文，声明得更宽或更窄都拒绝。
    pub fn declared(output: &str) -> Result<Self, Error> {
        let mut lines = output
            .lines()
            .filter_map(|line| line.trim().strip_prefix("designated => "));
        let requirement = lines.next().ok_or(Error::Signature)?.trim();
        if lines.next().is_some() {
            return Err(Error::Signature);
        }
        if requirement == Self::DeveloperId.requirement() {
            return Ok(Self::DeveloperId);
        }
        requirement
            .strip_prefix(&format!("identifier \"{BUNDLE_ID}\" and certificate root = H\""))
            .and_then(|s| s.strip_suffix('"'))
            .filter(|s| s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .map(|s| Self::SelfSigned(s.to_ascii_lowercase()))
            .ok_or(Error::Signature)
    }

    /// 实际证书必须满足的要求，交给 `codesign -R` 核实。
    pub fn requirement(&self) -> String {
        match self {
            Self::SelfSigned(root) => {
                format!("identifier \"{BUNDLE_ID}\" and certificate root = H\"{root}\"")
            }
            Self::DeveloperId => {
                format!("identifier \"{BUNDLE_ID}\" and {DEVELOPER_ID_CERTIFICATE}")
            }
        }
    }

    /// 当前应用能否更新到 `target`：身份不变，或从自签名换到 Developer ID；换过去就不能退回。
    pub fn accepts(&self, target: &Self) -> bool {
        self == target || matches!((self, target), (Self::SelfSigned(_), Self::DeveloperId))
    }
}

/// 从 `codesign -dv` 的 `Format=app bundle with Mach-O universal (x86_64 arm64)` 取架构；
/// `-d -r-` 每次只显示一个架构的要求，要逐个读取。
pub(crate) fn architectures(output: &str) -> Result<Vec<&str>, Error> {
    output
        .lines()
        .find_map(|line| line.strip_prefix("Format=app bundle with Mach-O "))
        .and_then(|format| format.split_once('('))
        .and_then(|(_, list)| list.strip_suffix(')'))
        .map(|list| list.split_whitespace().collect())
        .ok_or(Error::Signature)
}

pub(crate) fn redirect(source: &Source, url: &str, api: bool) -> Result<String, Error> {
    if url.len() > 8192 || !source.allowed(url, api) {
        return Err(Error::Network);
    }
    Ok(url.into())
}

/// curl 的两个尾字段从后往前拆分，DMG 中的换行不会影响状态码解析。
pub(crate) fn response(data: &[u8], cap: usize) -> Result<(&[u8], u16, &str), Error> {
    let last = data
        .iter()
        .rposition(|&b| b == b'\n')
        .ok_or(Error::Network)?;
    let status_start = data[..last]
        .iter()
        .rposition(|&b| b == b'\n')
        .ok_or(Error::Network)?;
    let status = std::str::from_utf8(&data[status_start + 1..last]).map_err(|_| Error::Network)?;
    if status.len() != 3 || !status.bytes().all(|b| b.is_ascii_digit()) || status_start > cap {
        return Err(Error::Network);
    }
    let next = std::str::from_utf8(&data[last + 1..]).map_err(|_| Error::Network)?;
    Ok((
        &data[..status_start],
        status.parse().map_err(|_| Error::Network)?,
        next,
    ))
}

#[cfg(test)]
#[path = "update_tests.rs"]
mod tests;
