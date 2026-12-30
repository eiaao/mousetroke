//! 用本机模拟服务测试，不连外部网络。
use super::*;
use mousetroke_core::llm::{Choice, CUSTOM};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;

const KEY: &str = "sk-unit-test-0123456789";

/// 依次用 `replies`（状态码、正文）回应请求；收到的完整请求从通道取。正文为空时不回应，过一会儿断开。
pub(crate) fn serve(replies: Vec<(u16, String)>) -> (String, mpsc::Receiver<String>) {
    serve_slowly(replies, Duration::ZERO)
}

/// 同 [`serve`]，每次过 `delay` 才回应。
pub(crate) fn serve_slowly(replies: Vec<(u16, String)>, delay: Duration) -> (String, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for (status, body) in replies {
            let (mut stream, _) = listener.accept().unwrap();
            let (mut data, mut buf) = (Vec::new(), [0u8; 65536]);
            loop {
                let n = stream.read(&mut buf).unwrap();
                data.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&data);
                let Some((head, rest)) = text.split_once("\r\n\r\n") else { continue };
                let len: usize = head.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length: ").map(|v| v.parse().unwrap())).unwrap_or(0);
                if rest.len() >= len || n == 0 {
                    break;
                }
            }
            let _ = tx.send(String::from_utf8_lossy(&data).into_owned());
            if body.is_empty() {
                // 一直不回应，过一会儿断开
                std::thread::sleep(Duration::from_millis(800));
                continue;
            }
            std::thread::sleep(delay);
            let _ = write!(stream, "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        }
    });
    (url, rx)
}

pub(crate) fn answer(text: &str) -> (u16, String) {
    (200, serde_json::json!({ "choices": [{ "message": { "content": text } }] }).to_string())
}

fn choice(vendor: &str, url: &str) -> Choice {
    Choice { vendor: vendor.into(), model: "vision-test".into(), url: url.into(), ..Default::default() }
}

pub(crate) fn store(url: String, key: &str) -> Store {
    Store::default().with(choice(CUSTOM, &url), key).ok().unwrap()
}

fn settings(url: String) -> Settings {
    store(url, KEY).settings().ok().unwrap()
}

#[test]
fn recognizes_and_translates_through_a_compatible_server() {
    let (url, requests) = serve(vec![answer("金额 ¥12,800.00"), answer("Amount ¥12,800.00"), answer(TEST_TEXT), answer("I can't see images")]);
    let (st, s) = (store(url.clone(), KEY), settings(url));
    let cancel = http::Cancel::default();
    assert_eq!(recognize(&s, b"png", &cancel).as_deref(), Ok("金额 ¥12,800.00"));
    assert_eq!(translate(&s, "金额", Lang::EnUs, &cancel).as_deref(), Ok("Amount ¥12,800.00"));
    assert_eq!(test(&st), Ok(true));
    assert_eq!(test(&st), Ok(false), "不看图的模型");
    let request = requests.recv().unwrap();
    assert!(request.starts_with("POST /v1/chat/completions HTTP/1.1\r\n"));
    assert!(request.contains(&format!("Authorization: Bearer {KEY}\r\n")));
    assert!(request.contains("data:image/png;base64,"));
    assert!(!requests.recv().unwrap().contains("image_url"), "翻译只发文字");
}

#[test]
fn failures_are_reported_without_the_key() {
    let echo = format!(r#"{{"error":{{"message":"Incorrect API key provided: {KEY}"}}}}"#);
    let (url, _requests) = serve(vec![(401, echo), (429, "{}".into()), (400, r#"{"error":"image input is not supported"}"#.into()), (302, "x".into())]);
    let s = settings(url);
    let cancel = http::Cancel::default();
    for expected in [Error::Auth, Error::RateLimit, Error::NoImage, Error::NotFound] {
        let error = recognize(&s, b"png", &cancel).unwrap_err();
        assert_eq!(error, expected);
        assert!(!error.message().contains(KEY) && !format!("{error:?}").contains(KEY));
    }
    // 没有服务在监听
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    assert_eq!(recognize(&settings(format!("http://127.0.0.1:{port}/v1")), b"png", &cancel), Err(Error::Network));
    assert_eq!(recognize(&Settings { url: "http://example.com/v1".into(), model: "m".into(), ..Default::default() }, b"png", &cancel), Err(Error::Url));
    assert_eq!(recognize(&Settings::default(), b"png", &cancel), Err(Error::NotSet));
}

/// 真的发出去的请求里，旧密钥只会出现在它原来的域名上。
#[test]
fn an_old_key_is_not_sent_after_switching_vendor_or_address() {
    let (first, first_requests) = serve(vec![answer(TEST_TEXT)]);
    let (second, second_requests) = serve(vec![answer(TEST_TEXT), answer(TEST_TEXT)]);
    let ollama = serde_json::json!({ "models": [] }).to_string();
    let (local, local_requests) = serve(vec![answer(TEST_TEXT), (200, ollama)]);
    let saved = store(first, KEY);
    assert_eq!(test(&saved), Ok(true));
    assert!(first_requests.recv().unwrap().contains(KEY));
    // 改了地址：不管是界面里没重新填密钥，还是存着的设置里地址对不上
    assert_eq!(test(&saved.with(choice(CUSTOM, &second), "").ok().unwrap()), Ok(true));
    assert_eq!(test(&Store { choice: Some(choice(CUSTOM, &second)), ..saved.clone() }), Ok(true));
    // 换了服务商，读模型列表也不带
    assert_eq!(test(&saved.with(choice("ollama", &local), "").ok().unwrap()), Ok(true));
    assert_eq!(models(&Store { choice: Some(choice("ollama", &local)), ..saved.clone() }), Err(Error::NoModel));
    let others: Vec<String> = second_requests.try_iter().chain(local_requests.try_iter()).collect();
    assert_eq!(others.len(), 4);
    for request in others {
        assert!(!request.contains(KEY) && !request.contains("Authorization"), "{request}");
    }
    assert!(matches!(saved.with(choice("openai", ""), ""), Err(Error::NoKey)));
}

#[test]
fn local_models_are_read_from_the_service() {
    let json = |v: serde_json::Value| (200, v.to_string());
    let (url, requests) = serve(vec![
        json(serde_json::json!({ "models": [{ "model": "gemma4:12b" }, { "model": "llama:8b" }] })),
        json(serde_json::json!({ "capabilities": ["completion", "vision"] })),
        json(serde_json::json!({ "capabilities": ["completion"] })),
    ]);
    let found = models(&Store::default().with(choice("ollama", &url), "").ok().unwrap()).unwrap();
    assert_eq!(found.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["gemma4:12b"]);
    assert!(requests.recv().unwrap().starts_with("GET /api/tags HTTP/1.1\r\n"));
    assert!(requests.recv().unwrap().starts_with("POST /api/show HTTP/1.1\r\n"));
    let (url, _requests) = serve(vec![(401, "{}".into())]);
    assert_eq!(models(&Store::default().with(choice("lmstudio", &url), "").ok().unwrap()), Err(Error::Auth));
}

#[test]
fn cancelled_requests_report_cancelled_and_send_nothing_more() {
    let (url, requests) = serve(vec![(200, String::new())]);
    let cancel = http::Cancel::default();
    let (s, other) = (settings(url), cancel.clone());
    let worker = std::thread::spawn(move || recognize(&s, b"png", &other));
    requests.recv().unwrap();
    cancel.cancel();
    assert_eq!(worker.join().unwrap(), Err(Error::Cancelled));
    let (url, requests) = serve(vec![answer("late")]);
    assert_eq!(recognize(&settings(url), b"png", &cancel), Err(Error::Cancelled));
    assert!(requests.try_recv().is_err());
}

#[test]
fn stored_settings_are_encrypted() {
    let dir = std::env::temp_dir().join(format!("mousetroke-llm-{}", std::process::id()));
    let path = dir.join("llm.dat");
    let s = store("https://api.example.com/v1".into(), KEY);
    save_to(&path, &s).unwrap();
    let raw = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
    assert!(!raw.contains(KEY) && !raw.contains("example.com") && !raw.contains("vision-test"));
    assert!(load_from(&path) == s);
    // 损坏或来自别的电脑：当作没填过
    std::fs::write(&path, b"garbage").unwrap();
    assert!(load_from(&path) == Store::default());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn asks_report_success_truncation_errors_and_cancel() {
    let request = Ask { prompt: "只列金额".into(), name: String::new(), language: Lang::ZhCn };
    let cut = serde_json::json!({ "choices": [{ "message": { "content": "half" }, "finish_reason": "length" }] }).to_string();
    // 不接受长度上限的服务：去掉后再发一次
    let (url, requests) = serve(vec![answer("键盘\t398"), (200, cut), (400, "{}".into()), answer("ok"), (402, "{}".into()), (200, String::new())]);
    let s = settings(url);
    let cancel = http::Cancel::default();
    let send = |cancel: &http::Cancel| ask(&s, b"png", &request, cancel);
    assert_eq!(send(&cancel), Ok(Answer { text: "键盘\t398".into(), raw: None, cut: false }));
    assert_eq!(send(&cancel), Ok(Answer { text: "half".into(), raw: None, cut: true }));
    assert_eq!(send(&cancel).map(|a| a.text), Ok("ok".into()));
    assert_eq!(send(&cancel), Err(Error::Payment));
    let sent: Vec<String> = requests.try_iter().collect();
    assert_eq!(sent.iter().map(|r| r.contains("max_tokens")).collect::<Vec<_>>(), [true, true, true, false, true]);
    assert!(sent[0].contains("只列金额") && sent[0].contains("data:image/png;base64,"));
    std::thread::scope(|scope| {
        let worker = scope.spawn(|| send(&cancel));
        requests.recv().unwrap();
        cancel.cancel();
        assert_eq!(worker.join().unwrap(), Err(Error::Cancelled));
    });
}
