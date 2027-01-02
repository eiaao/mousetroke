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

/// `live` 返回假后不再发新请求；已经发出的不中止。
fn request(url: &str, headers: &str, body: &[u8], cap: usize, seconds: u64, live: &dyn Fn() -> bool) -> Result<Response, Error> {
    if !live() {
        return Err(Error::Cancelled);
    }
    let mut curl = Command::new("/usr/bin/curl");
    // 测试只连本机模拟服务，不走环境里设置的代理
    #[cfg(test)]
    curl.env("no_proxy", "127.0.0.1");
    let mut child = curl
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
        llm::check(&request(&format!("{origin}{path}"), &headers, body, 8 * 1024 * 1024, 15, &|| true)?, false)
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
    recognize(&store.settings()?, &bytes, &|| true).map(|s| s.contains("4729"))
}

pub(crate) fn recognize(settings: &Settings, image: &[u8], live: &dyn Fn() -> bool) -> Result<String, Error> {
    llm::reply(&request(&settings.check()?, &settings.headers()?, &settings.recognize_body(image), CAP, 60, live)?, true)
}

pub(crate) fn translate(settings: &Settings, text: &str, language: mousetroke_core::i18n::Lang, live: &dyn Fn() -> bool) -> Result<String, Error> {
    llm::reply(&request(&settings.check()?, &settings.headers()?, &settings.translate_body(text, language), CAP, 60, live)?, false)
}

pub(crate) fn ask(settings: &Settings, image: &[u8], ask: &Ask, live: &dyn Fn() -> bool) -> Result<Answer, Error> {
    if settings.ocr_only {
        return Err(Error::OcrOnly);
    }
    let (url, headers) = (settings.check()?, settings.headers()?);
    let send = |limit| llm::answer(&request(&url, &headers, &settings.ask_body(image, &ask.prompt, ask.language, limit), CAP, 180, live)?, true);
    match send(true) {
        Err(Error::Status(400)) => send(false),
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mousetroke_core::i18n::Lang;
    use serde_json::Value;
    use std::io::{BufRead, BufReader, Read};
    use std::net::TcpListener;
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    };

    /// 本机模拟服务：每次都回同样的内容，收到的正文从通道取。`cancel`：收到请求后、回应之前取消。
    fn serve(status: u16, reply: &'static str, cancel: bool) -> (Settings, Arc<AtomicBool>, mpsc::Receiver<Value>) {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1", server.local_addr().unwrap());
        let live = Arc::new(AtomicBool::new(true));
        let (tx, requests) = mpsc::channel();
        let flag = live.clone();
        std::thread::spawn(move || {
            for socket in server.incoming() {
                let mut input = BufReader::new(socket.unwrap());
                let mut head = String::new();
                while !head.ends_with("\r\n\r\n") {
                    assert_ne!(input.read_line(&mut head).unwrap(), 0);
                }
                let length = head.lines().find_map(|l| l.strip_prefix("Content-Length: ")).unwrap();
                let mut body = vec![0; length.parse().unwrap()];
                input.read_exact(&mut body).unwrap();
                tx.send(serde_json::from_slice(&body).unwrap()).unwrap();
                if cancel {
                    flag.store(false, Ordering::Release);
                }
                write!(input.get_mut(), "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}", reply.len()).unwrap();
            }
        });
        (Settings { url, model: "vision-test".into(), limit: "max_tokens", ..Default::default() }, live, requests)
    }

    fn question() -> Ask {
        Ask { name: String::new(), prompt: "只列金额".into(), language: Lang::ZhCn }
    }

    #[test]
    fn a_cancelled_ask_does_not_send_the_image_again() {
        for (status, reply) in [(400, "{}"), (200, r#"{"error":{"code":400}}"#)] {
            let (settings, live, requests) = serve(status, reply, true);
            assert_eq!(ask(&settings, b"fake image", &question(), &|| live.load(Ordering::Acquire)), Err(Error::Cancelled));
            assert_eq!(requests.try_iter().count(), 1, "HTTP {status}");
        }
    }

    #[test]
    fn a_rejected_ask_is_sent_again_without_the_answer_limit() {
        let (settings, live, requests) = serve(400, "{}", false);
        assert_eq!(ask(&settings, b"fake image", &question(), &|| live.load(Ordering::Acquire)), Err(Error::Status(400)));
        let mut sent: Vec<Value> = requests.try_iter().collect();
        assert_eq!(sent.len(), 2);
        assert!(sent[0]["messages"][1]["content"][1]["image_url"]["url"].as_str().unwrap().starts_with("data:image/png;base64,"));
        assert!(sent[0].as_object_mut().unwrap().remove("max_tokens").is_some());
        assert_eq!(sent[0], sent[1], "除了长度上限，两次内容相同");
    }

    #[test]
    fn nothing_is_sent_after_cancelling() {
        let (settings, live, requests) = serve(200, "{}", false);
        live.store(false, Ordering::Release);
        let live = || live.load(Ordering::Acquire);
        assert_eq!(ask(&settings, b"fake image", &question(), &live), Err(Error::Cancelled));
        assert_eq!(recognize(&settings, b"fake image", &live), Err(Error::Cancelled));
        assert_eq!(translate(&settings, "金额", Lang::EnUs, &live), Err(Error::Cancelled));
        assert_eq!(requests.try_iter().count(), 0);
    }
}
