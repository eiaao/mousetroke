//! 文字识别（OCR）的纯逻辑：引擎选项、把识别出的行整理成文字、微信识别组件的消息格式。
//! 调用系统和微信的部分在各平台的 crate 里。

/// 识别引擎（动作参数 `engine`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OcrEngine {
    /// 本机微信的识别组件可用时用微信，否则用系统自带的。
    #[default]
    Auto,
    /// 系统自带（Windows.Media.Ocr）。
    System,
    /// 本机微信的识别组件。
    WeChat,
    /// 用户填的大模型接口（见 [`crate::llm`]），会上传截图；只在用户选了它时使用，自动模式不会选。
    Llm,
}

impl OcrEngine {
    pub fn from_param(value: &str) -> Self {
        match value {
            "ocr_system" => OcrEngine::System,
            "ocr_wechat" => OcrEngine::WeChat,
            "ocr_llm" => OcrEngine::Llm,
            _ => OcrEngine::Auto,
        }
    }
}

/// 识别出的一行（或一段）文字和它的外框（图像像素：左、上、右、下）。
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub text: String,
    pub bounds: [f32; 4],
}

/// 中文、日文这类词之间不加空格的文字（含全角标点）。韩文词之间有空格，不算。
fn is_cjk(c: char) -> bool {
    matches!(c as u32, 0x2E80..=0x2FDF | 0x3000..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF | 0x20000..=0x2FA1F)
}

/// 把一行里的词拼起来：两边都是西文时加空格，挨着中日文字时不加。
/// （系统识别中文时每个字都算一个词，直接用它拼好的行会在字之间多出空格。）
pub fn join_words<'a>(words: impl IntoIterator<Item = &'a str>) -> String {
    let mut out = String::new();
    for w in words.into_iter().map(str::trim).filter(|w| !w.is_empty()) {
        let glued = out.chars().last().is_none_or(is_cjk) || w.chars().next().is_some_and(is_cjk);
        if !glued {
            out.push(' ');
        }
        out.push_str(w);
    }
    out
}

/// 按位置排成文字：上下位置重叠过半的算同一行，行内从左到右用空格隔开，行与行换行。
/// 表格、两列数据这样按行读，和屏幕上看到的一致。
pub fn arrange(mut lines: Vec<Line>) -> String {
    lines.retain(|l| !l.text.trim().is_empty());
    lines.sort_by(|a, b| a.bounds[1].total_cmp(&b.bounds[1]));
    let mut rows: Vec<Vec<Line>> = Vec::new();
    for line in lines {
        let [_, top, _, bottom] = line.bounds;
        let same_row = |row: &Vec<Line>| {
            row.iter().any(|o| {
                let overlap = bottom.min(o.bounds[3]) - top.max(o.bounds[1]);
                overlap > 0.5 * (bottom - top).min(o.bounds[3] - o.bounds[1])
            })
        };
        match rows.iter_mut().rev().find(|r| same_row(r)) {
            Some(row) => row.push(line),
            None => rows.push(vec![line]),
        }
    }
    let row_text = |mut row: Vec<Line>| {
        row.sort_by(|a, b| a.bounds[0].total_cmp(&b.bounds[0]));
        row.iter().map(|l| l.text.trim()).collect::<Vec<_>>().join(" ")
    };
    rows.into_iter().map(row_text).collect::<Vec<_>>().join("\n")
}

/// 识别结果的简短预览（提示里用）：换行换成空格，超长截断。
pub fn preview(text: &str, max_chars: usize) -> String {
    let flat: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match flat.char_indices().nth(max_chars) {
        Some((i, _)) => format!("{}…", &flat[..i]),
        None => flat,
    }
}

/// 微信识别组件的消息（protobuf 编码）。字段编号参考社区项目 wechat_ocr_sdk（MIT）。
pub mod wechat {
    use super::Line;

    /// 消息类型。
    pub const HANDSHAKE: u32 = 10001;
    pub const REQUEST: u32 = 10010;
    pub const RESPONSE: u32 = 10011;

    fn varint(out: &mut Vec<u8>, mut v: u64) {
        while v >= 0x80 {
            out.push(v as u8 | 0x80);
            v >>= 7;
        }
        out.push(v as u8);
    }

    fn field(out: &mut Vec<u8>, number: u32, wire: u64) {
        varint(out, (number as u64) << 3 | wire);
    }

    fn bytes(out: &mut Vec<u8>, number: u32, data: &[u8]) {
        field(out, number, 2);
        varint(out, data.len() as u64);
        out.extend_from_slice(data);
    }

    /// 识别请求：任务号和图片文件路径。
    pub fn request(task: u64, image_path: &str) -> Vec<u8> {
        let mut out = Vec::new();
        field(&mut out, 1, 0);
        varint(&mut out, task);
        bytes(&mut out, 2, image_path.as_bytes());
        // 识别选项：前两项开、第三项关，和微信自己发的一样
        bytes(&mut out, 6, &[0x08, 1, 0x10, 1, 0x18, 0]);
        out
    }

    /// 一个字段的值：整数（varint 或定长）或一段字节。
    enum Value<'a> {
        Int(u64),
        Bytes(&'a [u8]),
    }

    impl Value<'_> {
        fn int(&self) -> u64 {
            match self {
                Value::Int(v) => *v,
                Value::Bytes(_) => 0,
            }
        }

        fn float(&self) -> f32 {
            f32::from_bits(self.int() as u32)
        }

        fn bytes(&self) -> &[u8] {
            match self {
                Value::Bytes(b) => b,
                Value::Int(_) => &[],
            }
        }
    }

    /// 逐个读出消息的字段；格式不对就停下。
    fn fields(mut buf: &[u8]) -> impl Iterator<Item = (u32, Value<'_>)> {
        fn read_varint(buf: &mut &[u8]) -> Option<u64> {
            let mut v = 0u64;
            for shift in (0..64).step_by(7) {
                let (&b, rest) = buf.split_first()?;
                *buf = rest;
                v |= ((b & 0x7F) as u64) << shift;
                if b < 0x80 {
                    return Some(v);
                }
            }
            None
        }
        fn take<'a>(buf: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
            (n <= buf.len()).then(|| {
                let (head, rest) = buf.split_at(n);
                *buf = rest;
                head
            })
        }
        std::iter::from_fn(move || {
            let key = read_varint(&mut buf)?;
            let value = match key & 7 {
                0 => Value::Int(read_varint(&mut buf)?),
                1 => Value::Int(u64::from_le_bytes(take(&mut buf, 8)?.try_into().ok()?)),
                2 => {
                    let n = read_varint(&mut buf)? as usize;
                    Value::Bytes(take(&mut buf, n)?)
                }
                5 => Value::Int(u32::from_le_bytes(take(&mut buf, 4)?.try_into().ok()?) as u64),
                _ => return None,
            };
            Some(((key >> 3) as u32, value))
        })
    }

    /// 握手消息：识别组件是否就绪。
    pub fn handshake_ok(buf: &[u8]) -> bool {
        fields(buf).any(|(n, v)| n == 1 && v.int() != 0)
    }

    /// 识别结果：任务号和各行文字；出错时是错误码。
    pub fn response(buf: &[u8]) -> (u64, Result<Vec<Line>, i32>) {
        let (mut task, mut code, mut lines) = (0, 0, None);
        for (n, v) in fields(buf) {
            match n {
                1 => task = v.int(),
                2 => code = v.int() as i32,
                3 => lines = Some(fields(v.bytes()).filter(|(n, _)| *n == 3).map(|(_, l)| line(l.bytes())).collect()),
                _ => {}
            }
        }
        let result = match lines {
            Some(lines) if code == 0 => Ok(lines),
            _ => Err(if code == 0 { -1 } else { code }),
        };
        (task, result)
    }

    fn line(buf: &[u8]) -> Line {
        let mut l = Line { text: String::new(), bounds: [0.0; 4] };
        for (n, v) in fields(buf) {
            match n {
                2 => l.text = String::from_utf8_lossy(v.bytes()).into_owned(),
                5..=8 => l.bounds[n as usize - 5] = v.float(),
                _ => {}
            }
        }
        l
    }
}

#[cfg(test)]
#[path = "ocr_tests.rs"]
mod tests;
