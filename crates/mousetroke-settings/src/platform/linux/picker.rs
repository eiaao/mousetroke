//! 选取窗口用 KWin 自带的十字光标；选择文件时取程序标识。
use std::collections::HashMap;
use std::path::Path;

use mousetroke_linux::{desktop, identity, launch};
use serde::Serialize;

use crate::{keys, Msg, MsgResult};

#[derive(Serialize)]
pub struct PickedApp {
    pub exe: String,
    pub title: String,
}

/// 按 Esc 取消时为 None。
pub fn pick_window() -> MsgResult<Option<PickedApp>> {
    let Some(info) = mousetroke_linux::kwin::pick_window().map_err(|_| Msg::new(keys::ERROR_PICK_FAILED, &[]))? else { return Ok(None) };
    let text = |info: &HashMap<String, String>, key: &str| info.get(key).cloned().unwrap_or_default();
    let exe = text(&info, "pid").parse().ok().and_then(identity::exe_of);
    let exe = identity::app_identity(&text(&info, "desktopFile"), &text(&info, "resourceClass"), exe.as_deref()).ok_or_else(|| Msg::new(keys::ERROR_PICK_FAILED, &[]))?;
    Ok(Some(PickedApp { exe, title: text(&info, "caption") }))
}

/// .desktop 文件、它们启动的可执行文件 → 程序标识；其他文件保持路径。
pub fn resolve_app(path: &str) -> MsgResult<String> {
    let file = Path::new(path);
    if file.extension().is_some_and(|e| e == "desktop") {
        let id = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        // 安装在别处的 .desktop 按标识找不到，保持路径
        return Ok(if desktop::find(&id).is_some() { id } else { path.into() });
    }
    if file.is_file() {
        // 窗口报告的是 .desktop 标识，存路径的话手势认不出这个程序
        // 同名的可能是另一个程序：只写了名称的按 PATH 找到实际文件再比
        let real = file.canonicalize().ok();
        let search = std::env::var_os("PATH").unwrap_or_default();
        let resolve = |program: &str| std::env::split_paths(&search).map(|d| d.join(program)).find(|p| p.is_file())?.canonicalize().ok();
        let same_name = |program: &str| Path::new(program).file_name() == file.file_name();
        let starts = |e: &desktop::Entry| launch::command_line(e, vec![]).is_some_and(|line| line[0] == path || same_name(&line[0]) && resolve(&line[0]) == real);
        Ok(desktop::all().into_iter().find(|e| !e.hidden && starts(e)).map_or(path.into(), |e| e.id))
    } else { Err(Msg::new(keys::ERROR_UNKNOWN_LOCATION, &[("what", path.into())])) }
}
