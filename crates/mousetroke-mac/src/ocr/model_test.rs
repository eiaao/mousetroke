use super::*;
use crate::llm;
use mousetroke_core::i18n::Lang;
use mousetroke_core::llm::{Choice, Store, CUSTOM};
use serde_json::json;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;

#[test]
#[ignore = "Uses a temporary Keychain item and a loopback server"]
fn ask_about_a_selection_and_copy_the_markdown_source() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", server.local_addr().unwrap());
    let choice = Choice { vendor: CUSTOM.into(), model: "vision".into(), url, ..Default::default() };
    let store = Store::default().with(choice, "test-token").unwrap();
    let raw = "# Title\n**Result**";
    let service = std::thread::spawn(move || {
        for answer in ["4729", raw] {
            let (socket, _) = server.accept().unwrap();
            let mut input = BufReader::new(socket);
            let mut headers = String::new();
            while !headers.ends_with("\r\n\r\n") {
                assert_ne!(input.read_line(&mut headers).unwrap(), 0);
            }
            assert!(headers.starts_with("POST /v1/chat/completions "));
            assert!(headers.contains("Authorization: Bearer test-token\r\n"));
            let length = headers.lines().find_map(|l| l.strip_prefix("Content-Length: ")).unwrap();
            let mut data = vec![0; length.parse().unwrap()];
            input.read_exact(&mut data).unwrap();
            let request: serde_json::Value = serde_json::from_slice(&data).unwrap();
            let content = &request["messages"][1]["content"];
            assert!(content[1]["image_url"]["url"].as_str().unwrap().starts_with("data:image/jpeg;base64,/9j/"));
            if answer == raw {
                assert_eq!(content[0]["text"], "Explain");
            }
            let body = json!({"choices":[{"message":{"content": answer}}]}).to_string();
            write!(input.get_mut(), "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        }
    });
    assert!(llm::test(&store).unwrap());
    llm::save(&store).unwrap();
    let ask = Ask { name: "Explain".into(), prompt: "Explain".into(), language: Lang::EnUs };
    let image = Image { w: 160, h: 80, px: vec![0xffffffff; 160 * 80] };
    let result = model(image, Rect::new(10, 10, 160, 80), &Task::default(), Some(ask), false, None);
    security_framework::passwords::delete_generic_password(&llm::service(), "settings").unwrap();
    result.unwrap();
    crate::actions::tick();
    assert_eq!(crate::actions::clipboard_text(), raw);
    assert_eq!(markdown::render(raw, 13.0).unwrap().string().to_string(), "Title\nResult");
    service.join().unwrap();
}
