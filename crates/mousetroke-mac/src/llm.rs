//! 在钥匙串里保存整份大模型设置。识别、翻译和提问只在工作线程上联网。
use crate::ocr::Task;
use curl::easy::{Easy, List};
use mousetroke_core::i18n::Lang;
use mousetroke_core::llm::{self, vendors::{vendor, Model}, Answer, Error, Settings, Store, CAP};
use mousetroke_core::presets::native::Ask;
use mousetroke_core::webdav::Response;
use objc2::AnyThread;
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImageCompressionFactor};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGBitmapContextCreate, CGBitmapContextCreateImage, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo};
use objc2_foundation::{NSDictionary, NSNumber};
use security_framework::passwords::{get_generic_password, set_generic_password};
use std::time::Duration;

#[cfg(test)]
pub(crate) fn service() -> String {
    format!("mousetroke.tests.{}.llm", std::process::id())
}

#[cfg(not(test))]
fn service() -> String {
    let id = objc2_foundation::NSBundle::mainBundle().bundleIdentifier().map_or_else(|| "mousetroke.dev".into(), |s| s.to_string());
    format!("{id}.llm")
}

pub fn load() -> Result<Store, String> {
    match get_generic_password(&service(), "settings") {
        Ok(data) => serde_json::from_slice(&data).map_err(|e| format!("JSON {:?}", e.classify())),
        Err(e) if e.code() == -25300 => Ok(Store::default()), // errSecItemNotFound
        Err(e) => Err(e.to_string()),
    }
}

pub fn save(store: &Store) -> Result<(), String> {
    let data = serde_json::to_vec(store).map_err(|e| e.to_string())?;
    set_generic_password(&service(), "settings", &data).map_err(|e| e.to_string())
}

/// libcurl 默认不跟随重定向。只传回分类后的错误，不带地址、密钥和服务端错误正文。
fn request(url: &str, headers: &str, body: &[u8], cap: usize, seconds: u64, task: &Task) -> Result<Response, Error> {
    if task.cancelled() {
        return Err(Error::Cancelled);
    }
    let send = || -> Result<Response, curl::Error> {
        let mut http = Easy::new();
        http.url(url)?;
        http.timeout(Duration::from_secs(seconds))?;
        let mut list = List::new();
        for line in headers.lines() {
            list.append(line)?;
        }
        http.http_headers(list)?;
        if !body.is_empty() {
            http.post_fields_copy(body)?;
        }
        http.progress(true)?;
        let mut data = Vec::new();
        {
            let mut transfer = http.transfer();
            transfer.progress_function(|_, _, _, _| !task.cancelled())?;
            transfer.write_function(|chunk| {
                if data.len() + chunk.len() > cap {
                    return Ok(0);
                }
                data.extend_from_slice(chunk);
                Ok(chunk.len())
            })?;
            transfer.perform()?;
        }
        Ok(Response { status: http.response_code()? as u16, body: data })
    };
    send().map_err(|e| {
        if e.is_aborted_by_callback() { Error::Cancelled }
        else if e.is_operation_timedout() { Error::Timeout }
        else if e.is_write_error() { Error::TooLarge }
        else { Error::Network }
    })
}

pub fn models(store: &Store) -> Result<Vec<Model>, Error> {
    let settings = store.settings()?;
    let vendor = store.choice.as_ref().and_then(|c| vendor(&c.vendor)).ok_or(Error::NotSet)?;
    let origin = llm::origin(&settings.url)?;
    vendor.list(|path, body, key| {
        let headers = if key { settings.headers()? } else { Settings::default().headers()? };
        llm::check(&request(&format!("{origin}{path}"), &headers, body, 8 * 1024 * 1024, 15, &Task::default())?, false)
    })
}

/// 连接测试只发送自带的小图，不接触屏幕。
pub fn test(store: &Store) -> Result<bool, Error> {
    let image = crate::ocr::vision::draw("4729").map_err(|_| Error::BadReply)?;
    recognize(&store.settings()?, &encode(&image)?, &Task::default()).map(|s| s.contains("4729"))
}

/// 和 Windows 一样限制截图长边，避免把整张 Retina 原图交给服务商。
pub(crate) fn encode(image: &CGImage) -> Result<Vec<u8>, Error> {
    let (w, h) = (CGImage::width(Some(image)), CGImage::height(Some(image)));
    let scale = (64.0 / w.min(h) as f64).max(1.0).min(2560.0 / w.max(h) as f64);
    let scaled;
    let image = if scale == 1.0 {
        image
    } else {
        let (w, h) = ((w as f64 * scale).round() as usize, (h as f64 * scale).round() as usize);
        let space = CGColorSpace::new_device_rgb().ok_or(Error::BadReply)?;
        // 安全：由 Core Graphics 分配、管理 RGBA 缓冲区。
        let context = unsafe { CGBitmapContextCreate(std::ptr::null_mut(), w, h, 8, 0, Some(&space), CGImageAlphaInfo::PremultipliedLast.0) }.ok_or(Error::BadReply)?;
        CGContext::draw_image(Some(&context), CGRect::new(CGPoint::ZERO, CGSize::new(w as f64, h as f64)), Some(image));
        scaled = CGBitmapContextCreateImage(Some(&context)).ok_or(Error::BadReply)?;
        &scaled
    };
    let bitmap = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), image);
    // 安全：JPEG 的压缩质量使用 NSNumber。
    let data = unsafe {
        let quality = NSNumber::new_f32(0.85);
        let options = NSDictionary::from_slices(&[NSImageCompressionFactor], &[quality.as_ref()]);
        bitmap.representationUsingType_properties(NSBitmapImageFileType::JPEG, &options)
    };
    data.map(|d| d.to_vec()).ok_or(Error::BadReply)
}

fn send(settings: &Settings, body: &[u8], image: bool, task: &Task) -> Result<String, Error> {
    llm::reply(&request(&settings.check()?, &settings.headers()?, body, CAP, 60, task)?, image)
}

pub(crate) fn recognize(settings: &Settings, image: &[u8], task: &Task) -> Result<String, Error> {
    send(settings, &settings.recognize_body(image), true, task)
}

pub(crate) fn translate(settings: &Settings, text: &str, to: Lang, task: &Task) -> Result<String, Error> {
    send(settings, &settings.translate_body(text, to), false, task)
}

pub(crate) fn ask(settings: &Settings, image: &[u8], ask: &Ask, task: &Task) -> Result<Answer, Error> {
    if settings.ocr_only {
        return Err(Error::OcrOnly);
    }
    let (url, headers) = (settings.check()?, settings.headers()?);
    let send = |limit| llm::answer(&request(&url, &headers, &settings.ask_body(image, &ask.prompt, ask.language, limit), CAP, 180, task)?, true);
    match send(true) {
        // 与 Windows 一致，模型拒绝回答长度参数时去掉它。
        Err(Error::Status(400)) => send(false),
        result => result,
    }
}
