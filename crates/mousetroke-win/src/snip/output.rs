//! 输出：剪贴板（位图 + PNG）、保存文件、另存为对话框。

use super::*;

/// 有 `path` 就保存成 PNG，否则复制到剪贴板；完成后提示。
pub(super) fn output(image: &sk::Pixmap, path: Option<&std::path::Path>) {
    let result = match path {
        Some(path) => save_png(image, path).map(|_| tf(keys::SNIP_SAVED, &[("path", &path.display().to_string())])),
        None => copy_image(image).map(|_| t(keys::SNIP_COPIED).to_string()),
    };
    match result {
        Ok(msg) => mousetroke_engine::push_toast(msg, 2000),
        Err(e) => {
            crate::log!("自定义截图输出失败：{e}");
            mousetroke_engine::push_toast(tf(keys::SNIP_FAILED, &[("error", &e)]), 2400);
        }
    }
}

/// 识别图像里的文字并复制；没认出文字或出错时不动剪贴板，只提示。
pub(super) fn output_text(image: &sk::Pixmap, engine: OcrEngine) {
    match crate::ocr::recognize(image.data(), image.width(), image.height(), engine) {
        Ok(text) if text.is_empty() => mousetroke_engine::push_toast(t(keys::OCR_EMPTY).to_string(), 2000),
        Ok(text) if crate::input::set_clipboard_text(&text) => {
            mousetroke_engine::push_toast(tf(keys::OCR_COPIED, &[("text", &mousetroke_core::ocr::preview(&text, 40))]), 2400);
        }
        Ok(_) => mousetroke_engine::push_toast(tf(keys::OCR_FAILED, &[("error", "Copy to clipboard")]), 3200),
        Err(e) => {
            crate::log!("文字识别失败：{e}");
            mousetroke_engine::push_toast(tf(keys::OCR_FAILED, &[("error", &e)]), 3200);
        }
    }
}

fn save_png(image: &sk::Pixmap, path: &std::path::Path) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(path, draw::png(image)?).map_err(|e| format!("{}: {e}", path.display()))
}

/// 剪贴板同时放位图（CF_DIB，各种程序都认）和 PNG（Office、浏览器等优先取这个）。
fn copy_image(image: &sk::Pixmap) -> Result<(), String> {
    let (w, h) = (image.width() as i32, image.height() as i32);
    let header = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() };
    // SAFETY: BITMAPINFOHEADER 是纯数据结构，按字节拷出。
    let mut dib = unsafe { std::slice::from_raw_parts((&header as *const BITMAPINFOHEADER).cast::<u8>(), size_of::<BITMAPINFOHEADER>()) }.to_vec();
    // 画布已是 BGRA；位图从下往上存
    dib.extend(image.data().chunks_exact(w as usize * 4).rev().flatten());
    let png = draw::png(image)?;
    const CF_DIB: u32 = 8;
    let ok = crate::input::set_clipboard_formats(&[(CF_DIB, &dib), (crate::input::clipboard_format("PNG"), &png)]);
    ok.then_some(()).ok_or_else(|| "Copy to clipboard".into())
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

/// 另存为对话框；取消返回 `None`。
pub(super) fn save_dialog(owner: HWND, dir: &str, name: &str) -> Option<std::path::PathBuf> {
    use windows::Win32::UI::Controls::Dialogs::{GetSaveFileNameW, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW};
    let _ = std::fs::create_dir_all(dir);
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
