//! 大模型接口：设置的加密存储，以及识别、翻译、读模型列表的请求。纯逻辑在 [`mousetroke_core::llm`]。
//!
//! 设置含密钥，用 Windows 的 DPAPI 加密后单独存在配置文件旁边：只有这台电脑的当前用户能解开，
//! 不进配置文件，所以也不会随导出、同步和诊断信息出去。

use crate::http;
use mousetroke_core::i18n::Lang;
use mousetroke_core::llm::vendors::{vendor, Model};
use mousetroke_core::llm::{answer, check, origin, reply, Answer, Error, Settings, Store, CAP};
use mousetroke_core::presets::native::Ask;
use mousetroke_core::webdav::{Plain, Response};
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};

/// 大模型识别一张图可能要几十秒。
const TIMEOUT: Duration = Duration::from_secs(60);
/// 按要求生成一段回答，要等得更久。
const ASK_TIMEOUT: Duration = Duration::from_secs(180);
const LIST_TIMEOUT: Duration = Duration::from_secs(15);
/// 模型列表的读取上限；聚合平台有几百个模型，每个都带说明。
const LIST_CAP: usize = 8 * 1024 * 1024;

fn path() -> PathBuf {
    mousetroke_core::schema::default_config_path().with_file_name("llm.dat")
}

/// 用当前 Windows 用户的密钥加密或解密。
fn dpapi(data: &[u8], protect: bool) -> Result<Vec<u8>, String> {
    let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr().cast_mut() };
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if protect {
            CryptProtectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        } else {
            CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        }
        .map_err(|e| e.message())?;
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(out.pbData.cast())));
        Ok(bytes)
    }
}

/// 读取设置；没填过，或换了电脑、换了用户解不开时返回空设置。
pub fn load() -> Store {
    load_from(&path())
}

pub fn save(store: &Store) -> Result<(), String> {
    save_to(&path(), store)
}

/// 从指定的文件读，测试时不碰真实设置。
pub fn load_from(path: &Path) -> Store {
    std::fs::read(path).ok().and_then(|data| dpapi(&data, false).ok()).and_then(|json| serde_json::from_slice(&json).ok()).unwrap_or_default()
}

pub fn save_to(path: &Path, store: &Store) -> Result<(), String> {
    let data = dpapi(&serde_json::to_vec(store).map_err(|e| e.to_string())?, true)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, data).map_err(|e| e.to_string())
}

fn request(verb: &str, url: &str, headers: &str, body: &[u8], cap: usize, timeout: Duration, cancel: &http::Cancel) -> Result<Response, Error> {
    http::send(&http::Request { verb, url, headers, body, cap, timeout, redirects: 0, plain: Plain::Loopback }, cancel).map_err(|e| match e {
        http::Error::Invalid => Error::Url,
        http::Error::Network => Error::Network,
        http::Error::Timeout => Error::Timeout,
        http::Error::TooLarge => Error::TooLarge,
        http::Error::Cancelled => Error::Cancelled,
    })
}

fn send(settings: &Settings, body: &[u8], image: bool, cancel: &http::Cancel) -> Result<String, Error> {
    let (url, headers) = (settings.check()?, settings.headers()?);
    reply(&request("POST", &url, &headers, body, CAP, TIMEOUT, cancel)?, image)
}

/// 从服务商读能看图的模型。只向接口地址所在的域名请求，不需要密钥的接口也不带密钥。
pub fn models(store: &Store) -> Result<Vec<Model>, Error> {
    let settings = store.settings()?;
    let vendor = store.choice.as_ref().and_then(|c| vendor(&c.vendor)).ok_or(Error::NotSet)?;
    let origin = origin(&settings.url)?;
    let anonymous = Settings::default().headers()?;
    vendor.list(|path, body, key| {
        let verb = if body.is_empty() { "GET" } else { "POST" };
        let headers = if key { settings.headers()? } else { anonymous.clone() };
        check(&request(verb, &format!("{origin}{path}"), &headers, body, LIST_CAP, LIST_TIMEOUT, &http::Cancel::default())?, false)
    })
}

/// 识别图片里的文字。
pub(crate) fn recognize(settings: &Settings, image: &[u8], cancel: &http::Cancel) -> Result<String, Error> {
    send(settings, &settings.recognize_body(image), true, cancel)
}

pub(crate) fn translate(settings: &Settings, text: &str, to: Lang, cancel: &http::Cancel) -> Result<String, Error> {
    send(settings, &settings.translate_body(text, to), false, cancel)
}

/// 按要求处理图片。
pub(crate) fn ask(settings: &Settings, image: &[u8], ask: &Ask, cancel: &http::Cancel) -> Result<Answer, Error> {
    let (url, headers) = (settings.check()?, settings.headers()?);
    let send = |limit: bool| answer(&request("POST", &url, &headers, &settings.ask_body(image, &ask.prompt, ask.language, limit), CAP, ASK_TIMEOUT, cancel)?, true);
    let mut result = match send(true) {
        // 个别模型允许的长度更小，会拒绝；不写上限再发一次
        Err(Error::Status(400)) => send(false),
        result => result,
    }?;
    // 有的模型不听要求，仍用 Markdown 写表格；用户点名要 Markdown 的不动
    if !ask.prompt.to_ascii_lowercase().contains("markdown") {
        if let Some(table) = crate::read::as_tabs(&result.text) {
            result = Answer { text: table, raw: None, ..result };
        }
    }
    Ok(result)
}

/// 能按要求处理图片的设置；没设置好或模型只会识字时说明原因。
pub(crate) fn ready() -> Result<Settings, Error> {
    let settings = load().settings()?;
    settings.check()?;
    if settings.ocr_only { Err(Error::OcrOnly) } else { Ok(settings) }
}

/// 测试连接：发一张写着 [`TEST_TEXT`] 的小图。返回模型有没有认对（有的模型不看图也照样回答）。
pub fn test(store: &Store) -> Result<bool, Error> {
    let settings = store.settings()?;
    settings.check()?;
    let png = test_image().ok_or(Error::BadReply)?;
    recognize(&settings, &png, &http::Cancel::default()).map(|text| text.contains(TEST_TEXT))
}

const TEST_TEXT: &str = "4729";

fn test_image() -> Option<Vec<u8>> {
    use windows::core::w;
    use windows::Win32::Graphics::Gdi::*;
    let (w, h) = (240u32, 80u32);
    let mut dib = unsafe { crate::labs::window::Dib::new(w, h) }?;
    dib.px().fill(0xFFFF_FFFF);
    unsafe {
        let font = CreateFontW(-48, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, w!("Arial"));
        let old = SelectObject(dib.dc, font.into());
        let _ = TextOutW(dib.dc, 60, 12, &TEST_TEXT.encode_utf16().collect::<Vec<_>>());
        SelectObject(dib.dc, old);
        let _ = DeleteObject(font.into());
        let _ = GdiFlush();
    }
    let bgra: Vec<u8> = dib.px().iter().flat_map(|p| (p | 0xFF00_0000).to_le_bytes()).collect();
    crate::ocr::png(&bgra, w, h).ok()
}

#[cfg(test)]
#[path = "llm_tests.rs"]
pub(crate) mod tests;
