use super::*;

fn line(text: &str, left: f32, top: f32, right: f32, bottom: f32) -> Line {
    Line { text: text.into(), bounds: [left, top, right, bottom] }
}

#[test]
fn engine_param() {
    assert_eq!(OcrEngine::from_param("ocr_system"), OcrEngine::System);
    assert_eq!(OcrEngine::from_param("ocr_wechat"), OcrEngine::WeChat);
    assert_eq!(OcrEngine::from_param("ocr_auto"), OcrEngine::Auto);
    assert_eq!(OcrEngine::from_param(""), OcrEngine::Auto);
}

#[test]
fn words_join_without_spaces_between_cjk() {
    assert_eq!(join_words(["使", "用", "Rust", "开", "发"]), "使用Rust开发");
    assert_eq!(join_words(["hello", "world"]), "hello world");
    assert_eq!(join_words(["版本", "0.4.7", "，", "发布"]), "版本0.4.7，发布");
    assert_eq!(join_words(["こんにちは", "世界"]), "こんにちは世界");
    assert_eq!(join_words(["안녕", "하세요"]), "안녕 하세요");
    assert_eq!(join_words(["", " a ", "b"]), "a b");
}

#[test]
fn arrange_reads_rows_left_to_right() {
    // 两列数据，识别结果先按列返回
    let lines = vec![line("名称", 0.0, 0.0, 40.0, 20.0), line("苹果", 0.0, 30.0, 40.0, 50.0), line("数量", 100.0, 1.0, 140.0, 21.0), line("3", 100.0, 31.0, 110.0, 49.0)];
    assert_eq!(arrange(lines), "名称 数量\n苹果 3");
}

#[test]
fn arrange_keeps_separate_lines_and_drops_blank() {
    let lines = vec![line("second", 0.0, 22.0, 50.0, 40.0), line("  ", 0.0, 0.0, 5.0, 5.0), line("first", 0.0, 0.0, 50.0, 18.0)];
    assert_eq!(arrange(lines), "first\nsecond");
    assert_eq!(arrange(Vec::new()), "");
}

#[test]
fn preview_flattens_and_truncates() {
    assert_eq!(preview("a\nb  c", 10), "a b c");
    assert_eq!(preview("一二三四五", 3), "一二三…");
}

#[test]
fn wechat_messages_round_trip() {
    let req = wechat::request(300, "C:\\t\\a.png");
    assert_eq!(&req[..3], &[0x08, 0xAC, 0x02]);
    assert_eq!(req[3..5], [0x12, 10]);
    assert_eq!(&req[5..15], b"C:\\t\\a.png");

    assert!(wechat::handshake_ok(&[0x08, 1]));
    assert!(!wechat::handshake_ok(&[0x08, 0]));
    assert!(!wechat::handshake_ok(&[0xFF]));

    // 一行文字 "Hi"，左上右下 1, 2, 3, 4
    let mut l = vec![0x12, 2, b'H', b'i'];
    for (n, v) in [(5u8, 1.0f32), (6, 2.0), (7, 3.0), (8, 4.0)] {
        l.push(n << 3 | 5);
        l.extend_from_slice(&v.to_le_bytes());
    }
    let mut info = vec![0x1A, l.len() as u8];
    info.extend(&l);
    let mut resp = vec![0x08, 7, 0x10, 0, 0x1A, info.len() as u8];
    resp.extend(&info);
    let (task, lines) = wechat::response(&resp);
    assert_eq!(task, 7);
    assert_eq!(lines, Ok(vec![line("Hi", 1.0, 2.0, 3.0, 4.0)]));

    assert_eq!(wechat::response(&[0x08, 7, 0x10, 5]).1, Err(5));
    assert_eq!(wechat::response(&[0x08, 7]).1, Err(-1));
}
