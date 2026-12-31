//! 大模型设置只进 KDE 钱包。请求交给系统 curl，认证头、图片和提示词只走管道。
use std::io::Write;
use std::process::{Command, Stdio};

use mousetroke_core::i18n::{keys, t};
use mousetroke_core::llm::{
    self,
    vendors::{vendor, Model},
    Answer, Error, Settings, Store, CAP,
};
use mousetroke_core::presets::native::Ask;
use mousetroke_core::webdav::Response;
use zbus::blocking::{Connection, Proxy};

const APP: &str = "Mousetroke";
const ENTRY: &str = "llm";

fn wallet<T>(f: impl FnOnce(&Proxy, i32) -> zbus::Result<Option<T>>) -> Result<T, String> {
    let access = || {
        let bus = Connection::session()?;
        let proxy = Proxy::new(&bus, "org.kde.kwalletd6", "/modules/kwalletd6", "org.kde.KWallet")?;
        let name: String = proxy.call("networkWallet", &())?;
        if name.is_empty() {
            return Ok(None);
        }
        let handle: i32 = proxy.call("open", &(name, 0i64, APP))?;
        if handle < 0 {
            return Ok(None);
        }
        f(&proxy, handle)
    };
    access().ok().flatten().ok_or_else(|| t(keys::LINUX_WALLET).into())
}

pub fn load() -> Result<Store, String> {
    wallet(|p, h| {
        let entry = (h, APP, ENTRY, APP);
        if !p.call::<_, _, bool>("hasEntry", &entry)? {
            return Ok(Some(Store::default()));
        }
        let data: String = p.call("readPassword", &entry)?;
        Ok(serde_json::from_str(&data).ok())
    })
}

pub fn save(store: &Store) -> Result<(), String> {
    wallet(|p, h| {
        if !p.call::<_, _, bool>("hasFolder", &(h, APP, APP))? && !p.call::<_, _, bool>("createFolder", &(h, APP, APP))? {
            return Ok(None);
        }
        let Ok(data) = serde_json::to_string(store) else { return Ok(None) };
        let status: i32 = p.call("writePassword", &(h, APP, ENTRY, data, APP))?;
        Ok((status == 0).then_some(()))
    })
}

fn request(url: &str, headers: &str, body: &[u8], cap: usize, seconds: u64) -> Result<Response, Error> {
    let mut child = Command::new("/usr/bin/curl")
        .args([
            "-q",
            "-gs",
            "--proto",
            "=https,http",
            "--max-time",
            &seconds.to_string(),
            "--max-filesize",
            &cap.to_string(),
            "-w",
            "%{http_code}",
            "-K",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Error::Network)?;
    // curl 配置的双引号内转义反斜线和引号；正文是 core 序列化好的单行 JSON。
    let mut input = std::io::BufWriter::new(child.stdin.take().unwrap());
    let mut field = |name: &str, value: &str| writeln!(input, "{name} = {}", serde_json::Value::String(value.into())).map_err(|_| Error::Network);
    field("url", url)?;
    for line in headers.lines() {
        field("header", line)?;
    }
    if !body.is_empty() {
        field("data-raw", std::str::from_utf8(body).map_err(|_| Error::BadReply)?)?;
    }
    input.flush().map_err(|_| Error::Network)?;
    drop(input);
    let out = child.wait_with_output().map_err(|_| Error::Network)?;
    match out.status.code() {
        Some(0) if out.stdout.len() >= 3 => {
            let mut body = out.stdout;
            let code = body.split_off(body.len() - 3);
            let status = String::from_utf8_lossy(&code).parse().map_err(|_| Error::BadReply)?;
            Ok(Response { status, body })
        }
        Some(28) => Err(Error::Timeout),
        Some(63) => Err(Error::TooLarge),
        _ => Err(Error::Network),
    }
}

pub fn models(store: &Store) -> Result<Vec<Model>, Error> {
    let settings = store.settings()?;
    let vendor = store.choice.as_ref().and_then(|c| vendor(&c.vendor)).ok_or(Error::NotSet)?;
    let origin = llm::origin(&settings.url)?;
    vendor.list(|path, body, key| {
        let headers = if key { settings.headers()? } else { Settings::default().headers()? };
        llm::check(&request(&format!("{origin}{path}"), &headers, body, 8 * 1024 * 1024, 15)?, false)
    })
}

pub fn test(store: &Store) -> Result<bool, Error> {
    let image = cairo::ImageSurface::create(cairo::Format::Rgb24, 180, 80).map_err(|_| Error::BadReply)?;
    let ctx = cairo::Context::new(&image).map_err(|_| Error::BadReply)?;
    ctx.set_source_rgb(1., 1., 1.);
    ctx.paint().map_err(|_| Error::BadReply)?;
    ctx.set_source_rgb(0., 0., 0.);
    ctx.set_font_size(48.);
    ctx.move_to(25., 58.);
    ctx.show_text("4729").map_err(|_| Error::BadReply)?;
    let mut bytes = vec![];
    image.write_to_png(&mut bytes).map_err(|_| Error::BadReply)?;
    recognize(&store.settings()?, &bytes).map(|s| s.contains("4729"))
}

pub(crate) fn recognize(settings: &Settings, image: &[u8]) -> Result<String, Error> {
    llm::reply(&request(&settings.check()?, &settings.headers()?, &settings.recognize_body(image), CAP, 60)?, true)
}

pub(crate) fn translate(settings: &Settings, text: &str, language: mousetroke_core::i18n::Lang) -> Result<String, Error> {
    llm::reply(&request(&settings.check()?, &settings.headers()?, &settings.translate_body(text, language), CAP, 60)?, false)
}

pub(crate) fn ask(settings: &Settings, image: &[u8], ask: &Ask) -> Result<Answer, Error> {
    if settings.ocr_only {
        return Err(Error::OcrOnly);
    }
    let (url, headers) = (settings.check()?, settings.headers()?);
    let send = |limit| llm::answer(&request(&url, &headers, &settings.ask_body(image, &ask.prompt, ask.language, limit), CAP, 180)?, true);
    match send(true) {
        Err(Error::Status(400)) => send(false),
        result => result,
    }
}
