//! 截图输出。保存只写 PNG，复制同时提供 PNG 和 Mac 的 TIFF 位图。
use super::{capture::Image, step, tell_toast, toast, Task};
use mousetroke_core::i18n::{keys, t, tf};
use mousetroke_core::snip::file_name;
use objc2::{rc::Retained, AnyThread, MainThreadMarker};
use objc2_app_kit::{NSApplication, NSBitmapImageFileType, NSBitmapImageRep, NSModalResponseOK, NSPasteboardTypePNG, NSPasteboardTypeTIFF, NSSavePanel};
use objc2_foundation::{ns_string, NSArray, NSData, NSDataWritingOptions, NSDictionary, NSString, NSURL};
use std::path::PathBuf;

pub(super) enum Output {
    Copy,
    Save { path: PathBuf, quick: bool },
}

/// 另存为由主线程的选择窗口调用，取消后继续标注。快速保存不弹窗。
pub(super) fn destination(mtm: MainThreadMarker, folder: Option<&str>, quick: bool) -> Result<Option<Output>, String> {
    let home = || std::env::home_dir().ok_or("Home directory unavailable");
    let dir = match folder {
        None => home()?.join("Pictures/Mousetroke"),
        Some(path) if path.starts_with("~/") => home()?.join(&path[2..]),
        Some(path) => PathBuf::from(path),
    };
    let name = file_name(crate::preset_actions::local_now()?);
    let path = if quick {
        dir.join(name)
    } else {
        let panel = NSSavePanel::savePanel(mtm);
        panel.setTitle(Some(&NSString::from_str(t(keys::SNIP_SAVE_TITLE))));
        panel.setCanCreateDirectories(true);
        panel.setDirectoryURL(Some(&NSURL::fileURLWithPath_isDirectory(&NSString::from_str(&dir.to_string_lossy()), true)));
        panel.setNameFieldStringValue(&NSString::from_str(&name));
        #[allow(deprecated)]
        panel.setAllowedFileTypes(Some(&NSArray::from_slice(&[ns_string!("png")])));
        // 框选窗口不激活应用。另存为时先把保存面板带到前台。
        #[allow(deprecated)]
        NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
        if panel.runModal() != NSModalResponseOK {
            return Ok(None);
        }
        PathBuf::from(panel.URL().and_then(|u| u.path()).ok_or("Missing save path")?.to_string())
    };
    Ok(Some(Output::Save { path, quick }))
}

pub(super) fn failed(task: &Task, error: &str) {
    if task.tell() {
        toast(tf(keys::SNIP_FAILED, &[("error", error)]), 3200);
    }
}

pub(super) fn send(image: &Image, output: Output, task: &Task) -> Result<(), String> {
    task.live()?;
    objc2::rc::autoreleasepool(|_| {
        let picture = crate::labs::image(&image.px, image.w, image.h).ok_or("Create screenshot")?;
        let rep = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &picture);
        let encode = |kind| -> Result<Retained<NSData>, String> {
            // 安全：使用系统默认的编码参数。
            unsafe { rep.representationUsingType_properties(kind, &NSDictionary::new()) }.ok_or_else(|| "Encode screenshot".into())
        };
        let png = encode(NSBitmapImageFileType::PNG)?;
        match output {
            Output::Save { path, quick } => {
                task.live()?;
                let options = if quick {
                    std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
                    // 同一秒快速保存两次不能静默覆盖。
                    NSDataWritingOptions::WithoutOverwriting
                } else {
                    // 覆盖已经由保存面板确认，写入失败要保留旧文件。
                    NSDataWritingOptions::Atomic
                };
                let path = path.to_string_lossy();
                png.writeToFile_options_error(&NSString::from_str(&path), options).map_err(|e| e.localizedDescription().to_string())?;
                tell_toast(task, tf(keys::SNIP_SAVED, &[("path", &path)]), 2000)
            }
            Output::Copy => {
                let png = png.to_vec();
                let tiff = encode(NSBitmapImageFileType::TIFF)?.to_vec();
                let pending = task.clone();
                step(task, move || {
                    crate::actions::with_clipboard(move || {
                        if pending.cancelled() {
                            return;
                        }
                        let board = crate::actions::pasteboard();
                        board.clearContents();
                        // 安全：两种格式的数据均已编码，类型为系统常量。
                        let ok = unsafe {
                            board.setData_forType(Some(&NSData::with_bytes(&png)), NSPasteboardTypePNG)
                                && board.setData_forType(Some(&NSData::with_bytes(&tiff)), NSPasteboardTypeTIFF)
                        };
                        if ok {
                            pending.tell();
                            toast(t(keys::SNIP_COPIED).into(), 1600);
                        } else {
                            failed(&pending, "Write clipboard image failed");
                        }
                    });
                    Ok(())
                })
                .map(|_| ())
            }
        }
    })
}
