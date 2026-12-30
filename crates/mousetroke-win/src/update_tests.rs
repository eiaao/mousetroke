use super::*;

#[test]
fn hashes_and_sums_support_standard_text_and_binary_lines() {
    let digest = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    assert_eq!(sha256(b"abc").unwrap(), digest);
    for marker in [" ", " *"] {
        assert_eq!(checksum_line(&format!("\u{feff}{}{}mousetroke.exe\r\n", digest.to_uppercase(), marker)).unwrap(), digest);
    }
    for text in [String::new(), format!("{digest}  ./mousetroke.exe"), "xyz  mousetroke.exe".into(), format!("{digest}  mousetroke.exe\n{digest} *mousetroke.exe")] {
        assert_eq!(checksum_line(&text), Err(Error::Checksum));
    }
}

fn sample(origin: &str) -> serde_json::Value {
    serde_json::json!({ "tag_name": "v1.2.3", "draft": false, "prerelease": false,
        "body": "### English\n- From the API\n### 中文\n- 来自 API",
        "html_url": format!("{origin}/releases/tag/v1.2.3"), "assets": [
            {"name":"other.exe", "browser_download_url":format!("{origin}/other")},
            {"name":"mousetroke.exe", "browser_download_url":format!("{origin}/exe")},
            {"name":"SHA256SUMS.txt", "browser_download_url":format!("{origin}/sums")}
        ] })
}

#[test]
fn release_requires_stable_version_and_both_exact_assets() {
    let source = Source::production();
    let valid = sample("https://github.com");
    let parse = |v: &serde_json::Value| select_release(&serde_json::to_vec(v).unwrap(), &source);
    let release = parse(&valid).unwrap();
    assert_eq!(release.latest, "1.2.3");
    assert_eq!(release_notes(&release.body, "en-US"), ["From the API"]);
    let mut no_body = valid.clone(); no_body["body"] = serde_json::Value::Null;
    assert!(release_notes(&parse(&no_body).unwrap().body, "en-US").is_empty());
    assert_eq!(release.exe, "https://github.com/exe");
    assert_eq!(release.sums, "https://github.com/sums");
    for field in ["draft", "prerelease"] { let mut v = valid.clone(); v[field] = true.into(); assert!(parse(&v).is_err()); }
    for tag in ["nightly", "v1.2.3-rc1"] { let mut v = valid.clone(); v["tag_name"] = tag.into(); assert!(parse(&v).is_err()); }
    let mut v = valid.clone(); v["assets"].as_array_mut().unwrap().pop(); assert!(parse(&v).is_err());
    let mut v = valid.clone(); v["assets"][1]["browser_download_url"] = "https://evil.test/a".into(); assert!(parse(&v).is_err());
    let mut v = valid.clone(); v["html_url"] = "http://github.com/a".into(); assert!(parse(&v).is_err());
    let mut v = valid.clone(); let duplicate = v["assets"][1].clone(); v["assets"].as_array_mut().unwrap().push(duplicate); assert!(parse(&v).is_err());
}

#[test]
fn environment_override_is_debug_only() {
    // 本模块其他测试显式传 Source，不读取环境；结束时恢复原值。
    let previous = std::env::var_os("MOUSETROKE_UPDATE_BASE");
    std::env::set_var("MOUSETROKE_UPDATE_BASE", "http://127.0.0.1:8770/fixture");
    let source = Source::configured();
    if let Some(value) = previous { std::env::set_var("MOUSETROKE_UPDATE_BASE", value); }
    else { std::env::remove_var("MOUSETROKE_UPDATE_BASE"); }
    if cfg!(debug_assertions) {
        assert_eq!(source.api, "http://127.0.0.1:8770/fixture/repos/eiaao/mousetroke/releases/latest");
        assert_eq!(source.marker_url(), "http://127.0.0.1:8770/latest.txt");
        assert!(source.allowed("http://127.0.0.1:8770/exe", false));
    } else {
        assert_eq!(source.api, API);
        assert_eq!(source.marker_url(), "https://github.com/eiaao/mousetroke/releases/latest/download/latest.txt");
        assert!(!source.allowed("http://127.0.0.1:8770/exe", false));
    }
}

#[test]
#[ignore = "本地 HTTP 下载、校验和替换集成测试；不重启程序"]
fn local_checks_download_verify_replace_and_rollback() {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, atomic::{AtomicBool, AtomicUsize, Ordering}};
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let mut mixed = sample(&origin);
    mixed["assets"].as_array_mut().unwrap().push(serde_json::json!({
        "name": "Mousetroke.dmg", "browser_download_url": format!("{origin}/mac")
    }));
    let release_json = serde_json::to_vec(&mixed).unwrap();
    let data = b"test replacement payload";
    let sums = format!("{}  Mousetroke.dmg\n{} *mousetroke.exe\n", "a".repeat(64), sha256(data).unwrap()).into_bytes();
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let requests = Arc::new(Mutex::new(Vec::new()));
    let received = requests.clone();
    let marker_mode = Arc::new(AtomicUsize::new(0));
    let mode = marker_mode.clone();
    let server = std::thread::spawn(move || {
        while !flag.load(Ordering::Acquire) {
            if let Ok((mut socket, _)) = listener.accept() {
                socket.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
                let mut buf = [0; 4096];
                let len = socket.read(&mut buf).unwrap();
                let req = String::from_utf8_lossy(&buf[..len]);
                let path = req.split_whitespace().nth(1).unwrap_or("");
                received.lock().unwrap().push(path.to_string());
                assert!(req.to_ascii_lowercase().contains(&format!("user-agent: mousetroke/{}", env!("CARGO_PKG_VERSION"))));
                let (status, extra, body): (&str, &str, &[u8]) = match path {
                    "/latest.txt" => match mode.load(Ordering::Acquire) {
                        1 => ("200 OK", "", b"invalid\n"),
                        2 => ("404 Not Found", "", b""),
                        3 => ("200 OK", "", b"v999.0.0\n"),
                        4 => ("200 OK", "", &[b'x'; MARKER_CAP + 1]),
                        5 => ("302 Found", "Location: /marker\r\n", b""),
                        6 => ("302 Found", "Location: http://example.com/\r\n", b""),
                        _ => ("200 OK", "", b"v1.2.3\n"),
                    },
                    "/marker" => ("200 OK", "", b"v1.2.3\n"),
                    "/repos/eiaao/mousetroke/releases/latest" if mode.load(Ordering::Acquire) == 7 => ("503 Service Unavailable", "", b""),
                    "/repos/eiaao/mousetroke/releases/latest" => ("200 OK", "", &release_json),
                    "/sums" => ("200 OK", "", &sums),
                    "/bad-sums" => ("200 OK", "", b"0000000000000000000000000000000000000000000000000000000000000000  mousetroke.exe"),
                    "/exe" => ("200 OK", "", data),
                    "/redirect" => ("302 Found", "Location: /exe\r\n", b""),
                    "/escape" => ("302 Found", "Location: http://example.com/\r\n", b""),
                    _ => ("404 Not Found", "", b""),
                };
                write!(socket, "HTTP/1.1 {status}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n", body.len()).unwrap();
                let _ = socket.write_all(body);
            } else { std::thread::sleep(Duration::from_millis(5)); }
        }
    });
    struct Server(Arc<AtomicBool>, Option<std::thread::JoinHandle<()>>);
    impl Drop for Server { fn drop(&mut self) { self.0.store(true, Ordering::Release); self.1.take().unwrap().join().unwrap(); } }
    let _server = Server(stop, Some(server));
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/update-test-{}-{}", std::process::id(), now()));
    std::fs::create_dir_all(&dir).unwrap();
    struct Dir(PathBuf);
    impl Drop for Dir { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
    let _dir = Dir(dir.clone());
    let exe = dir.join("mousetroke.exe");
    std::fs::write(&exe, b"original").unwrap();
    let source = Source::local(&origin).unwrap();
    let take_requests = || std::mem::take(&mut *requests.lock().unwrap());
    let api_path = "/repos/eiaao/mousetroke/releases/latest";
    let manual = serde_json::to_value(check_source(&source, false).unwrap()).unwrap();
    assert_eq!(take_requests(), [api_path]);
    for mode in 0..=6 {
        marker_mode.store(mode, Ordering::Release);
        let automatic = check_source(&source, true).unwrap();
        assert_eq!(serde_json::to_value(automatic).unwrap(), manual);
        let expected = if mode == 5 { vec!["/latest.txt", "/marker", api_path] } else { vec!["/latest.txt", api_path] };
        assert_eq!(take_requests(), expected);
        assert_eq!(serde_json::to_value(check_source(&source, false).unwrap()).unwrap(), manual);
        assert_eq!(take_requests(), [api_path]);
    }
    marker_mode.store(4, Ordering::Release);
    assert!(http::get(&source, &source.marker_url(), false, MARKER_CAP, &http::Cancel::new()).is_err());
    assert_eq!(take_requests(), ["/latest.txt"]);
    marker_mode.store(7, Ordering::Release);
    assert!(matches!(check_source(&source, true), Err(Error::Network)));
    assert_eq!(take_requests(), ["/latest.txt", api_path]);
    assert!(matches!(check_source(&source, false), Err(Error::Network)));
    assert_eq!(take_requests(), [api_path]);
    marker_mode.store(0, Ordering::Release);
    let mut release = fetch_release(&source, &http::Cancel::new()).unwrap();
    let transaction = download_replace(&source, &release, &exe, &http::Cancel::new(), &|_| {}).unwrap();
    assert_eq!(std::fs::read(&exe).unwrap(), data);
    assert_eq!(std::fs::read(sidecar(&exe, ".old")).unwrap(), b"original");
    transaction.rollback().unwrap();
    assert_eq!(std::fs::read(&exe).unwrap(), b"original");
    release.sums = format!("{origin}/bad-sums");
    assert!(matches!(download_replace(&source, &release, &exe, &http::Cancel::new(), &|_| {}), Err(Error::Checksum)));
    assert!(!sidecar(&exe, ".new").exists());
    assert_eq!(std::fs::read(&exe).unwrap(), b"original");
    assert_eq!(http::get(&source, &format!("{origin}/redirect"), false, 100, &http::Cancel::new()).unwrap(), data);
    assert!(http::get(&source, &format!("{origin}/escape"), false, 100, &http::Cancel::new()).is_err());
    assert!(http::get(&source, &format!("{origin}/exe"), false, 2, &http::Cancel::new()).is_err());
    let state_path = dir.join("update-state.json");
    let state = UpdateState { last_check: Some(now()), last_notified: Some("1.2.3".into()), ..Default::default() };
    state.save(&state_path).unwrap();
    state.save(&state_path).unwrap();
    assert!(!UpdateState::load(&state_path).due(now()));
    assert_eq!(UpdateState::load(&state_path).last_notified.as_deref(), Some("1.2.3"));
    // 设置窗口单实例，不会并发更新；残留的半个 .new 来自中断的上次更新，应被覆盖而不是误报不可写。
    release.sums = format!("{origin}/sums");
    std::fs::write(sidecar(&exe, ".new"), b"stale").unwrap();
    let transaction = download_replace(&source, &release, &exe, &http::Cancel::new(), &|_| {}).unwrap();
    assert_eq!(std::fs::read(&exe).unwrap(), data);
    transaction.rollback().unwrap();
    assert_eq!(std::fs::read(&exe).unwrap(), b"original");
}

#[test]
fn mixed_mac_windows_release_selects_and_verifies_only_windows_payload() {
    let data = b"Windows executable payload";
    let expected = sha256(data).unwrap();
    let mac_hash = "a".repeat(64);
    for sums in [format!("{mac_hash}  Mousetroke.dmg\n{expected}  mousetroke.exe\n"),
        format!("{expected} *mousetroke.exe\n{mac_hash} *Mousetroke.dmg\n")] {
        assert_eq!(checksum_line(&sums).unwrap(), sha256(data).unwrap());
        assert_ne!(checksum_line(&sums).unwrap(), sha256(b"corrupt exe").unwrap());
    }
    let mut json = sample("https://github.com");
    json["assets"].as_array_mut().unwrap().insert(0, serde_json::json!({
        "name": "Mousetroke.dmg", "browser_download_url": "https://github.com/Mousetroke.dmg"
    }));
    let release = select_release(&serde_json::to_vec(&json).unwrap(), &Source::production()).unwrap();
    assert_eq!(release.exe, "https://github.com/exe");
    assert_eq!(release.sums, "https://github.com/sums");
}

/// 发布信息、校验清单固定，`exe` 决定安装文件怎么应答；返回来源、发布信息和装有旧程序的临时目录。
fn fixture(name: &str, body: &[u8], exe: impl Fn(&mut std::net::TcpStream) + Send + 'static) -> (Source, Release, PathBuf) {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let sums = format!("{} *mousetroke.exe\n", sha256(body).unwrap());
    std::thread::spawn(move || {
        for socket in listener.incoming() {
            let mut socket = socket.unwrap();
            let mut request = [0; 4096];
            let len = socket.read(&mut request).unwrap();
            if request[..len].starts_with(b"GET /sums ") {
                write!(socket, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{sums}", sums.len()).unwrap();
            } else { exe(&mut socket); }
        }
    });
    let mut json = sample(&origin);
    json["assets"][1]["size"] = body.len().into();
    let source = Source::local(&origin).unwrap();
    let release = select_release(&serde_json::to_vec(&json).unwrap(), &source).unwrap();
    let dir = std::env::temp_dir().join(format!("mousetroke-update-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("mousetroke.exe"), b"original").unwrap();
    (source, release, dir)
}

fn only_original_left(dir: &Path) {
    let files: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(files, ["mousetroke.exe"]);
    assert_eq!(std::fs::read(dir.join("mousetroke.exe")).unwrap(), b"original");
}

/// 每 20 毫秒发 16 KB，发到 `until` 字节为止。
fn drip(socket: &mut std::net::TcpStream, body: &[u8], until: usize) {
    use std::io::Write;
    write!(socket, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).unwrap();
    for part in body[..until].chunks(16 * 1024) {
        // 客户端取消后写入会失败
        if socket.write_all(part).is_err() { return; }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn cancelled_download_keeps_the_old_program_and_can_be_started_again() {
    let body = vec![7u8; 800_000];
    let sent = body.clone();
    let (source, release, dir) = fixture("cancel", &body, move |s| drip(s, &sent, sent.len()));
    let exe = dir.join("mousetroke.exe");
    let cancel = http::Cancel::new();
    let result = download_replace(&source, &release, &exe, &cancel, &|p| {
        if matches!(p, Progress::Downloading { received, .. } if received > 0) { cancel.request(); }
        assert!(matches!(p, Progress::Downloading { received, .. } if received < 800_000), "取消后不再继续：{p:?}");
    });
    assert_eq!(result.err(), Some(Error::Cancelled));
    only_original_left(&dir);
    // 下载已结束、界面还显示着取消按钮的那一刻
    cancel.reset();
    let result = download_replace(&source, &release, &exe, &cancel, &|p| {
        if matches!(p, Progress::Downloading { received: 800_000, .. }) { cancel.request(); }
        assert!(matches!(p, Progress::Downloading { .. }), "取消后不再继续：{p:?}");
    });
    assert_eq!(result.err(), Some(Error::Cancelled));
    only_original_left(&dir);
    // 两个请求之间取消：下一个请求不再发出
    assert_eq!(http::get(&source, &release.sums, false, 1024, &cancel), Err(Error::Cancelled));
    cancel.reset();
    let phases = std::cell::RefCell::new(Vec::new());
    let replaced = download_replace(&source, &release, &exe, &cancel, &|p| phases.borrow_mut().push(p)).unwrap();
    assert_eq!(std::fs::read(&exe).unwrap(), body);
    replaced.rollback().unwrap();
    only_original_left(&dir);
    let phases = phases.into_inner();
    let (received, rest) = phases.split_at(phases.len() - 2);
    assert_eq!(rest, [Progress::Verifying, Progress::Installing]);
    let received: Vec<_> = received.iter().map(|p| match p {
        Progress::Downloading { received, total: Some(800_000), mirror: false } => *received,
        other => panic!("{other:?}"),
    }).collect();
    assert!(received.len() > 2 && received.is_sorted(), "{received:?}");
    assert_eq!((received[0], received[received.len() - 1]), (0, 800_000));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn broken_or_corrupt_download_keeps_the_old_program() {
    let body = vec![7u8; 200_000];
    let sent = body.clone();
    let (source, release, dir) = fixture("dropped", &body, move |s| drip(s, &sent, 100_000));
    let run = |source, release, dir: &Path| download_replace(source, release, &dir.join("mousetroke.exe"), &http::Cancel::new(), &|_| {}).err();
    assert_eq!(run(&source, &release, &dir), Some(Error::Network));
    only_original_left(&dir);
    std::fs::remove_dir_all(dir).unwrap();
    let mut sent = body.clone();
    sent[150_000] ^= 1;
    let (source, release, dir) = fixture("corrupt", &body, move |s| drip(s, &sent, sent.len()));
    assert_eq!(run(&source, &release, &dir), Some(Error::Checksum));
    only_original_left(&dir);
    std::fs::remove_dir_all(dir).unwrap();
}
