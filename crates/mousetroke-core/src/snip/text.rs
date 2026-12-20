//! 文字工具的编辑模型：文字内容加一个光标（字节位置，总在字符边界上）。
//! 上下移动要按字宽找位置，由平台层量好字宽后用 [`Caret::set`] 放光标。

/// 文字框里的光标。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Caret(pub usize);

/// 光标左右、行首行尾、上下行。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaretMove {
    Left,
    Right,
    Home,
    End,
}

impl Caret {
    /// 放在文字末尾。
    pub fn end_of(text: &str) -> Caret {
        Caret(text.len())
    }

    /// 放到 `pos`，越界或不在字符边界时往前找最近的边界。
    pub fn set(&mut self, text: &str, pos: usize) {
        let mut pos = pos.min(text.len());
        while !text.is_char_boundary(pos) {
            pos -= 1;
        }
        self.0 = pos;
    }

    /// 输入的字符（输入法上屏的字也逐个进来）：退格删光标前一个字，回车换行，其余控制字符忽略。
    /// 返回文字是否变了。
    pub fn type_char(&mut self, text: &mut String, ch: char) -> bool {
        match ch {
            '\u{8}' => self.backspace(text),
            '\r' | '\n' => self.insert(text, "\n"),
            c if c.is_control() => false,
            c => self.insert(text, c.encode_utf8(&mut [0; 4])),
        }
    }

    /// 粘贴：统一换行，制表符换成空格，其余控制字符去掉。
    pub fn paste(&mut self, text: &mut String, s: &str) -> bool {
        let clean: String = s.replace("\r\n", "\n").replace('\r', "\n").replace('\t', "    ").chars().filter(|c| *c == '\n' || !c.is_control()).collect();
        self.insert(text, &clean)
    }

    fn insert(&mut self, text: &mut String, s: &str) -> bool {
        if s.is_empty() {
            return false;
        }
        text.insert_str(self.0, s);
        self.0 += s.len();
        true
    }

    pub fn backspace(&mut self, text: &mut String) -> bool {
        let Some(c) = text[..self.0].chars().next_back() else { return false };
        self.0 -= c.len_utf8();
        text.remove(self.0);
        true
    }

    /// Delete 键：删光标后一个字。
    pub fn delete(&mut self, text: &mut String) -> bool {
        if self.0 >= text.len() {
            return false;
        }
        text.remove(self.0);
        true
    }

    /// 返回光标是否动了。
    pub fn step(&mut self, text: &str, m: CaretMove) -> bool {
        let before = self.0;
        self.0 = match m {
            CaretMove::Left => text[..self.0].chars().next_back().map_or(self.0, |c| self.0 - c.len_utf8()),
            CaretMove::Right => text[self.0..].chars().next().map_or(self.0, |c| self.0 + c.len_utf8()),
            CaretMove::Home => text[..self.0].rfind('\n').map_or(0, |i| i + 1),
            CaretMove::End => text[self.0..].find('\n').map_or(text.len(), |i| self.0 + i),
        };
        self.0 != before
    }

    /// 光标所在的行号（从 0 起）。
    pub fn line(&self, text: &str) -> usize {
        text[..self.0].matches('\n').count()
    }
}

/// 第 `line` 行在全文里的字节范围（不含换行）；行号越界时取最后一行。
pub fn line_range(text: &str, line: usize) -> std::ops::Range<usize> {
    let mut start = 0;
    for (i, l) in text.split('\n').enumerate() {
        let end = start + l.len();
        if i == line || end == text.len() {
            return start..end;
        }
        start = end + 1;
    }
    0..0
}
