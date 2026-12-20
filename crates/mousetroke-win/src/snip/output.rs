//! 输出：剪贴板（位图 + PNG）、保存文件、另存为对话框。

use super::*;

/// 复制到剪贴板（`owner` 有值时）或保存到 `path`；完成后提示。
pub(super) fn output(image: &sk::Pixmap, owner: Option<HWND>, path: Option<&std::path::Path>) {
    let result = match (owner, path) {
        (Some(owner), _) => copy_image(owner, image).map(|_| t(keys::SNIP_COPIED).to_string()),
        (None, Some(path)) => save_png(image, path).map(|_| tf(keys::SNIP_SAVED, &[("path", &path.display().to_string())])),
        _ => return,
    };
    match result {
        Ok(msg) => mousetroke_engine::push_toast(msg, 2000),
        Err(e) => {
            crate::log!("自定义截图输出失败：{e}");
            mousetroke_engine::push_toast(tf(keys::SNIP_FAILED, &[("error", &e)]), 2400);
        }
    }
}

pub(super) fn save_png(image: &sk::Pixmap, path: &std::path::Path) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let png = image.encode_png().map_err(|e| e.to_string())?;
    std::fs::write(path, png).map_err(|e| format!("{}: {e}", path.display()))
}

/// 剪贴板同时放位图（CF_DIB，各种程序都认）和 PNG（Office、浏览器等优先取这个）。
pub(super) fn copy_image(owner: HWND, image: &sk::Pixmap) -> Result<(), String> {
    use windows::Win32::Foundation::{HANDLE, HGLOBAL};
    use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData};
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    const CF_DIB: u32 = 8;
    let (w, h) = (image.width() as i32, image.height() as i32);
    let header = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() };
    let mut dib = Vec::with_capacity(size_of::<BITMAPINFOHEADER>() + (w * h * 4) as usize);
    // SAFETY: BITMAPINFOHEADER 是纯数据结构，按字节拷出。
    dib.extend_from_slice(unsafe { std::slice::from_raw_parts((&header as *const BITMAPINFOHEADER).cast::<u8>(), size_of::<BITMAPINFOHEADER>()) });
    let data = image.data();
    for y in (0..h).rev() {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            dib.extend_from_slice(&[data[i + 2], data[i + 1], data[i], 255]);
        }
    }
    let png = image.encode_png().map_err(|e| e.to_string())?;
    let put = |format: u32, bytes: &[u8]| -> Result<(), String> {
        unsafe {
            let mem: HGLOBAL = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).map_err(|e| e.to_string())?;
            let ptr = GlobalLock(mem);
            if ptr.is_null() {
                return Err("GlobalLock failed".into());
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr.cast::<u8>(), bytes.len());
            let _ = GlobalUnlock(mem);
            // 成功后系统接管这块内存
            SetClipboardData(format, Some(HANDLE(mem.0))).map(|_| ()).map_err(|e| e.to_string())
        }
    };
    unsafe {
        let mut opened = false;
        for _ in 0..20 {
            if OpenClipboard(Some(owner)).is_ok() {
                opened = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        if !opened {
            return Err("Open clipboard".into());
        }
        let result = EmptyClipboard().map_err(|e| e.to_string()).and_then(|_| put(CF_DIB, &dib)).and_then(|_| put(RegisterClipboardFormatW(w!("PNG")), &png));
        let _ = CloseClipboard();
        result
    }
}

pub(super) fn pictures_dir() -> Option<String> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_Pictures, SHGetKnownFolderPath, KNOWN_FOLDER_FLAG};
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Pictures, KNOWN_FOLDER_FLAG(0), None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

pub(super) fn expand_env(s: &str) -> String {
    use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
    let wide: Vec<u16> = s.encode_utf16().chain([0]).collect();
    let mut buf = vec![0u16; 1024];
    let n = unsafe { ExpandEnvironmentStringsW(PCWSTR(wide.as_ptr()), Some(&mut buf)) } as usize;
    if n == 0 || n > buf.len() {
        return s.into();
    }
    String::from_utf16_lossy(&buf[..n.saturating_sub(1)])
}

/// 另存为对话框；取消返回 `None`。
pub(super) fn save_dialog(owner: HWND, dir: &str) -> Option<std::path::PathBuf> {
    use windows::Win32::UI::Controls::Dialogs::{GetSaveFileNameW, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW};
    let _ = std::fs::create_dir_all(dir);
    let name = model::file_name(crate::preset_datetime::local_now());
    let mut file: Vec<u16> = name.encode_utf16().collect();
    file.resize(4096, 0);
    let filter: Vec<u16> = format!("{}\0*.png\0\0", t(keys::SNIP_PNG_FILTER)).encode_utf16().collect();
    let dir_w: Vec<u16> = dir.encode_utf16().chain([0]).collect();
    let title: Vec<u16> = t(keys::SNIP_SAVE_TITLE).encode_utf16().chain([0]).collect();
    let mut ofn = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(file.as_mut_ptr()),
        nMaxFile: file.len() as u32,
        lpstrInitialDir: PCWSTR(dir_w.as_ptr()),
        lpstrTitle: PCWSTR(title.as_ptr()),
        lpstrDefExt: w!("png"),
        Flags: OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    if !unsafe { GetSaveFileNameW(&mut ofn) }.as_bool() {
        return None;
    }
    let end = file.iter().position(|c| *c == 0).unwrap_or(file.len());
    Some(String::from_utf16_lossy(&file[..end]).into())
}
