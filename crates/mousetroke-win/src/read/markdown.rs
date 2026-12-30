//! 大模型回答里的 Markdown：拆成段落、代码块和表格，再写成 RTF 交给系统的 RichEdit 显示（[`super::rich`]）。
//!
//! 图片只留替代文字，HTML 标签当普通文字。解析库认不出的标记照原样留在文字里。

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use std::ops::Range;

/// 链接文字在 RTF 里的起止标记（私用区字符），载入 RichEdit 后换成链接格式并删掉。
pub(super) const LINK: [char; 2] = ['\u{E000}', '\u{E001}'];

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    /// 能点开的网址。
    pub link: Option<String>,
}

/// 整个回答就是一张 Markdown 表格时，换成制表符分隔的文字，和约定的表格一样能贴进 Excel。
pub(crate) fn as_tabs(source: &str) -> Option<String> {
    let blocks = parse(source)?;
    let [Block::Table(rows)] = blocks.as_slice() else { return None };
    let cell = |spans: &Vec<Span>| spans.iter().map(|s| s.text.as_str()).collect::<String>().replace(['\t', '\n'], " ");
    Some(rows.iter().map(|r| r.iter().map(cell).collect::<Vec<_>>().join("\t")).collect::<Vec<_>>().join("\n"))
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Text {
    pub spans: Vec<Span>,
    /// 标题级别，0 是正文。
    pub heading: u8,
    /// 在第几层列表里。
    pub level: usize,
    /// 列表项开头的圆点或编号。
    pub marker: Option<String>,
    pub quote: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Block {
    Text(Text),
    Code { text: String, level: usize },
    /// 第一行是表头。
    Table(Vec<Vec<Vec<Span>>>),
    Rule,
}

/// 拆开 Markdown；没有任何 Markdown 格式的普通文字返回 `None`。
/// 只有斜体不算：普通文字里的“长*宽*高”也是这个样子。
pub(super) fn parse(source: &str) -> Option<Vec<Block>> {
    let source = &source.replace("\r\n", "\n");
    if source.contains(LINK) {
        return None;
    }
    let mut b = Builder { source, ..Default::default() };
    let (mut depth, mut seen) = (0, 0);
    for (event, range) in Parser::new_ext(source, Options::ENABLE_TABLES).into_offset_iter() {
        if depth == 0 {
            b.skipped(seen..range.start);
        }
        match &event {
            Event::Start(_) => depth += 1,
            Event::End(_) => depth -= 1,
            _ => {}
        }
        seen = seen.max(range.end);
        b.event(event, range);
    }
    b.skipped(seen..source.len());
    b.flush();
    b.formatted.then_some(b.blocks)
}

#[derive(Default)]
struct Builder<'a> {
    source: &'a str,
    blocks: Vec<Block>,
    text: Text,
    /// 还没关上的强调：是不是真的强调（`2*3*4` 这样的不算），和它的标记。
    marks: Vec<(bool, &'static str)>,
    bold: usize,
    italic: usize,
    link: Option<String>,
    level: usize,
    quotes: usize,
    code: Option<String>,
    rows: Vec<Vec<Vec<Span>>>,
    /// 有的行比表头的格子多；解析库会丢掉多出的，这样的表格按原文显示。
    overflow: bool,
    /// 刚结束的这一格后面，同一行里还有内容。
    last_rest: bool,
    formatted: bool,
}

impl Builder<'_> {
    /// 解析库不输出的部分（链接定义，如 `[备注]: 含税`）按原文显示。
    fn skipped(&mut self, range: Range<usize>) {
        if let Some(text) = self.source.get(range).map(str::trim).filter(|t| !t.is_empty()) {
            self.push(text, false);
            self.flush();
        }
    }

    fn push(&mut self, text: &str, code: bool) {
        let span = Span { text: text.into(), bold: self.bold > 0, italic: self.italic > 0, code, link: self.link.clone() };
        match self.text.spans.last_mut() {
            Some(last) if Span { text: String::new(), ..last.clone() } == Span { text: String::new(), ..span.clone() } => last.text.push_str(text),
            _ => self.text.spans.push(span),
        }
    }

    /// 结束当前段落。
    fn flush(&mut self) {
        let mut text = std::mem::take(&mut self.text);
        if let Some(last) = text.spans.last_mut() {
            last.text.truncate(last.text.trim_end_matches('\n').len());
        }
        if text.marker.is_some() || text.spans.iter().any(|s| !s.text.is_empty()) {
            self.blocks.push(Block::Text(Text { level: self.level, quote: self.quotes > 0, ..text }));
        }
    }

    fn event(&mut self, event: Event, range: Range<usize>) {
        match event {
            Event::Text(text) => match &mut self.code {
                Some(code) => code.push_str(&text),
                None => self.push(&text, false),
            },
            Event::Code(text) => {
                self.formatted = true;
                self.push(&text, true);
            }
            Event::SoftBreak | Event::HardBreak => self.push("\n", false),
            Event::Rule => {
                self.formatted = true;
                self.flush();
                self.blocks.push(Block::Rule);
            }
            Event::Start(tag) => self.start(tag, range),
            Event::End(tag) => self.end(tag, range),
            // HTML 不解释
            _ => self.push(&self.source[range], false),
        }
    }

    fn start(&mut self, tag: Tag, range: Range<usize>) {
        let source = self.source;
        self.formatted |= !matches!(tag, Tag::Paragraph | Tag::Emphasis | Tag::Strong | Tag::HtmlBlock | Tag::CodeBlock(CodeBlockKind::Indented));
        match tag {
            Tag::Emphasis | Tag::Strong => {
                let strong = tag == Tag::Strong;
                // 两边都紧贴字母或数字的多半是乘号
                let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric());
                let real = !(word(source[..range.start].chars().next_back()) && word(source[range.end..].chars().next()));
                self.marks.push((real, if strong { "**" } else { "*" }));
                match (real, strong) {
                    (true, true) => (self.formatted, self.bold) = (true, self.bold + 1),
                    (true, false) => self.italic += 1,
                    (false, _) => self.push(if strong { "**" } else { "*" }, false),
                }
            }
            Tag::Link { dest_url, .. } => {
                let lower = dest_url.to_ascii_lowercase();
                self.link = ((lower.starts_with("http://") || lower.starts_with("https://")) && !dest_url.contains(char::is_control)).then(|| dest_url.to_string());
            }
            // 没有替代文字的图片，留下网址
            Tag::Image { dest_url, .. } if source[range.clone()].starts_with("![]") => self.push(&dest_url, false),
            Tag::CodeBlock(_) => {
                self.flush();
                self.code = Some(String::new());
            }
            Tag::Heading { level, .. } => {
                self.flush();
                self.text.heading = level as u8;
            }
            Tag::BlockQuote(_) => {
                self.flush();
                self.quotes += 1;
            }
            Tag::List(_) => {
                self.flush();
                self.level += 1;
            }
            Tag::Item => {
                self.flush();
                // 编号照原文写，解析库会重新编
                let marker = source[range].split_whitespace().next().unwrap_or_default();
                self.text.marker = Some(if marker.starts_with(|c: char| c.is_ascii_digit()) { marker.into() } else { "•".into() });
            }
            Tag::Paragraph if self.text.marker.is_some() => {}
            Tag::Paragraph | Tag::HtmlBlock | Tag::Table(_) => self.flush(),
            Tag::TableHead | Tag::TableRow => self.rows.push(vec![]),
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd, range: Range<usize>) {
        match tag {
            TagEnd::Emphasis | TagEnd::Strong => match self.marks.pop() {
                Some((false, mark)) => self.push(mark, false),
                _ if tag == TagEnd::Strong => self.bold -= 1,
                _ => self.italic -= 1,
            },
            TagEnd::Link => self.link = None,
            TagEnd::CodeBlock => {
                let text = self.code.take().unwrap_or_default();
                self.blocks.push(Block::Code { text: text.trim_end_matches('\n').into(), level: self.level });
            }
            TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::Item | TagEnd::HtmlBlock => self.flush(),
            TagEnd::BlockQuote(_) => {
                self.flush();
                self.quotes -= 1;
            }
            TagEnd::List(_) => self.level -= 1,
            TagEnd::TableCell => {
                let cell = std::mem::take(&mut self.text.spans);
                // 每一格都重新判断，留下的是最后一格的结果；替缺的格子补的空格，位置在下一行开头，不看
                let filler = range.is_empty() && self.source[..range.start].ends_with('\n');
                let rest = self.source[range.end..].lines().next().unwrap_or_default();
                self.last_rest = !filler && !rest.trim_matches(['|', ' ', '\t']).is_empty();
                if let Some(row) = self.rows.last_mut() {
                    row.push(cell);
                }
            }
            TagEnd::TableRow => self.overflow |= self.last_rest,
            TagEnd::Table => {
                let rows = std::mem::take(&mut self.rows);
                if std::mem::take(&mut self.overflow) {
                    self.push(&self.source[range], false);
                    self.flush();
                } else {
                    self.blocks.push(Block::Table(rows));
                }
            }
            _ => {}
        }
    }
}

/// 写 RTF 要用的尺寸和颜色。
pub(super) struct Look<'a> {
    pub face: &'a str,
    /// 正文字号，半磅。
    pub size: i32,
    /// 一像素（按界面缩放算过的 1px）是多少缇。
    pub unit: f64,
    /// 能用的宽度，单位同上。
    pub width: f64,
    /// 正文、次要文字、代码底色、线、链接，0xRRGGBB。
    pub colors: [u32; 5],
    /// 正文字体下一段文字的宽度，单位同上。
    pub measure: &'a dyn Fn(&str) -> f64,
}

const PAD: f64 = 7.0;

/// 写成 RTF；同时按出现顺序给出能点开的网址，和 [`LINK`] 标记一一对应。
pub(super) fn rtf(blocks: &[Block], look: &Look) -> (String, Vec<String>) {
    let mut links = vec![];
    let tw = |v: f64| (v * look.unit).round() as i32;
    let colors: String = look.colors.iter().map(|c| format!("\\red{}\\green{}\\blue{};", c >> 16, c >> 8 & 255, c & 255)).collect();
    let mut out = format!("{{\\rtf1\\ansi\\uc0\\deff0{{\\fonttbl{{\\f0 {};}}{{\\f1\\fmodern Consolas;}}}}{{\\colortbl;{colors}}}", escape(look.face));
    // 有两位数的编号时留宽一点，前后才对得齐
    let step = if blocks.iter().any(|b| matches!(b, Block::Text(Text { marker: Some(m), .. }) if m.is_ascii() && m.len() > 2)) { 27.0 } else { 18.0 };
    let indent = |level: usize| step * level as f64;
    let mut ended = true;
    for (i, block) in blocks.iter().enumerate() {
        // 段落之间用 \par 分开；表格自带结尾
        if !ended {
            out.push_str("\\par");
        }
        ended = false;
        let tight = matches!((block, blocks.get(i + 1)), (Block::Text(Text { level: 1.., .. }), Some(Block::Text(Text { level: 1.., .. }))));
        match block {
            Block::Text(t) => {
                let left = indent(t.level) + if t.quote { 12.0 } else { 0.0 };
                let size = look.size + match t.heading { 1 => 6, 2 => 4, 3 => 2, _ => 0 };
                out.push_str(&format!("\\pard\\sa{}\\li{}", tw(if tight { 2.0 } else { 7.0 }), tw(left)));
                if t.marker.is_some() {
                    out.push_str(&format!("\\fi{}\\tx{}", tw(-step), tw(left)));
                }
                out.push_str(&format!("\\plain\\f0\\fs{size}\\cf{} ", if t.quote { 2 } else { 1 }));
                if let Some(marker) = &t.marker {
                    out.push_str(&format!("{}\\tab ", escape(marker)));
                }
                spans(&mut out, &mut links, &t.spans, t.heading > 0);
            }
            Block::Code { text, level } => {
                let left = indent(*level);
                row(&mut out, tw(left), &[tw(look.width)], tw(PAD), true, 3, &tw);
                out.push_str(&format!("\\pard\\intbl\\sb{0}\\sa{0}\\plain\\f1\\fs{1}\\cf1 {2}\\cell\\row", tw(4.0), look.size - 2, escape(text)));
                ended = true;
            }
            Block::Table(rows) => {
                table(&mut out, &mut links, rows, look, &tw);
                ended = true;
            }
            Block::Rule => {
                out.push_str(&format!("\\trowd\\trgaph0\\trrh-{}\\clcbpat4\\cellx{}\\pard\\intbl\\plain\\fs2\\cell\\row", tw(1.0), tw(look.width)));
                ended = true;
            }
        }
        if ended {
            // 表格后面必须有一段，正好当间距
            out.push_str(if i + 1 < blocks.len() { "\\pard\\plain\\fs8\\par" } else { "\\pard\\plain\\fs2" });
        }
    }
    out.push('}');
    (out, links)
}

/// 表格一行的格子定义；`fill` 有底色，`line` 是边线颜色在颜色表里的序号。
fn row(out: &mut String, left: i32, edges: &[i32], gap: i32, fill: bool, line: u8, tw: &dyn Fn(f64) -> i32) {
    out.push_str(&format!("\\trowd\\trgaph{gap}\\trleft{left}"));
    for edge in edges {
        for side in ["t", "l", "b", "r"] {
            out.push_str(&format!("\\clbrdr{side}\\brdrs\\brdrw{}\\brdrcf{line}", tw(1.0)));
        }
        if fill {
            out.push_str("\\clcbpat3");
        }
        out.push_str(&format!("\\cellx{edge}"));
    }
}

fn table(out: &mut String, links: &mut Vec<String>, rows: &[Vec<Vec<Span>>], look: &Look, tw: &dyn Fn(f64) -> i32) {
    let plain = |cell: &[Span]| cell.iter().map(|s| s.text.as_str()).collect::<String>();
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    // 粗体比量出来的宽一点
    let wanted: Vec<f64> = (0..columns).map(|c| rows.iter().filter_map(|r| r.get(c)).map(|cell| (look.measure)(&plain(cell)) * 1.08).fold(16.0, f64::max) + 2.0 * PAD + 2.0).collect();
    let body = |out: &mut String| out.push_str(&format!("\\plain\\f0\\fs{}\\cf1 ", look.size));
    let Some(widths) = fit(&wanted, look.width - 1.0) else {
        // 列太多放不下：每行拆成“表头: 内容”
        let head = &rows[0];
        for (i, cells) in rows.iter().enumerate().skip(usize::from(rows.len() > 1)) {
            for (c, cell) in cells.iter().enumerate() {
                out.push_str(&format!("\\pard\\sa{}", tw(if c + 1 == cells.len() { 7.0 } else { 0.0 })));
                body(out);
                if i > 0 {
                    spans(out, links, head.get(c).map_or(&[], Vec::as_slice), true);
                    out.push_str(": ");
                }
                spans(out, links, cell, i == 0);
                out.push_str("\\par");
            }
        }
        return;
    };
    let edges: Vec<i32> = widths.iter().scan(0.0, |x, w| { *x += w; Some(tw(*x)) }).collect();
    for (i, cells) in rows.iter().enumerate() {
        row(out, 0, &edges, tw(PAD), i == 0, 4, tw);
        for c in 0..columns {
            out.push_str(&format!("\\pard\\intbl\\sb{0}\\sa{0}", tw(3.0)));
            body(out);
            spans(out, links, cells.get(c).map_or(&[], Vec::as_slice), i == 0);
            out.push_str("\\cell");
        }
        out.push_str("\\row");
    }
}

/// 把列宽压进 `width`：窄的列保持原宽，宽的平分剩下的。每列分不到 64px 就放不下。
fn fit(wanted: &[f64], width: f64) -> Option<Vec<f64>> {
    let mut sorted = wanted.to_vec();
    sorted.sort_by(f64::total_cmp);
    let mut rest = width;
    for (i, w) in sorted.iter().enumerate() {
        let share = rest / (sorted.len() - i) as f64;
        if *w > share {
            return (share >= 64.0).then(|| wanted.iter().map(|w| w.min(share)).collect());
        }
        rest -= w;
    }
    Some(wanted.to_vec())
}

fn spans(out: &mut String, links: &mut Vec<String>, spans: &[Span], bold: bool) {
    for s in spans {
        // 控制字后面的空格是分隔符，没有控制字时会显示出来，所以总写一个
        out.push_str(if s.bold || bold { "{\\b" } else { "{\\b0" });
        for (on, code) in [(s.italic, "\\i"), (s.code, "\\f1\\highlight3"), (s.link.is_some(), "\\cf5")] {
            if on {
                out.push_str(code);
            }
        }
        out.push(' ');
        match &s.link {
            Some(url) => {
                links.push(url.clone());
                out.push_str(&escape(&format!("{}{}{}", LINK[0], s.text, LINK[1])));
            }
            None => out.push_str(&escape(&s.text)),
        }
        out.push('}');
    }
}

fn escape(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '\\' | '{' | '}' => out.extend(['\\', c]),
            '\n' => out.push_str("\\line "),
            '\t' => out.push_str("\\tab "),
            ' '..='~' => out.push(c),
            c if c.is_control() => {}
            c => c.encode_utf16(&mut [0; 2]).iter().for_each(|u| out.push_str(&format!("\\u{} ", *u as i16))),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 每段一行：开头是类型，粗体、斜体、代码、链接用标签括起来。
    fn show(source: &str) -> Option<String> {
        let line = |spans: &[Span]| {
            spans.iter().map(|s| [(s.bold, "b"), (s.italic, "i"), (s.code, "code"), (s.link.is_some(), "a")].iter().filter(|(on, _)| *on).fold(s.text.clone(), |t, (_, tag)| format!("<{tag}>{t}</{tag}>"))).collect::<String>()
        };
        let block = |b: &Block| match b {
            Block::Text(t) => format!("{}{}{}{}{}", if t.quote { "引用 " } else { "" }, if t.heading > 0 { format!("h{} ", t.heading) } else { String::new() }, "  ".repeat(t.level), t.marker.as_ref().map_or(String::new(), |m| format!("{m} ")), line(&t.spans)),
            Block::Code { text, .. } => format!("代码 {text}"),
            Block::Table(rows) => format!("表格 {}", rows.iter().map(|r| r.iter().map(|c| line(c)).collect::<Vec<_>>().join("|")).collect::<Vec<_>>().join(" / ")),
            Block::Rule => "线".into(),
        };
        parse(source).map(|blocks| blocks.iter().map(block).collect::<Vec<_>>().join("\n"))
    }

    #[test]
    fn markdown_becomes_formatted_blocks() {
        let cases = [
            ("# 标题\n正文 **粗** *斜* `x*y`\n第二行", "h1 标题\n正文 <b>粗</b> <i>斜</i> <code>x*y</code>\n第二行"),
            ("- 甲\n  1. 乙\n  3. 丙\n- 丁\n\n> 引\n\n---", "  • 甲\n    1. 乙\n    3. 丙\n  • 丁\n引用 引\n线"),
            ("看：\n```rust\n# a {\n\n\t}\n```", "看：\n代码 # a {\n\n\t}"),
            ("前\n\n|名称|价|\n|-|-|\n|**键盘**|2|\n\n后", "前\n表格 名称|价 / <b>键盘</b>|2\n后"),
            ("[官网](https://a.com) [本机](file:///c:/x) ![图](https://a.com/x.png) ![](y.png)", "<a>官网</a> 本机 图 y.png"),
            // 标签不解释，认不出和没写完的照原样留着
            ("**a** <br> <script>x</script>\n**没写完", "<b>a</b> <br> <script>x</script>\n**没写完"),
            ("`a`\n\n[备注]: 含税\n\n```\n没写完", "<code>a</code>\n[备注]: 含税\n代码 没写完"),
            ("**合计** 2*3*4 = 24", "<b>合计</b> 2*3*4 = 24"),
        ];
        for (source, expected) in cases {
            assert_eq!(show(source).as_deref(), Some(expected), "{source}");
        }
        for plain in ["键盘 2 个，合计 527 元。\n第二行", "长*宽*高 = 2**3**4", "a_b_c <b>x</b>"] {
            assert_eq!(show(plain), None, "{plain}");
        }
    }

    #[test]
    fn an_answer_that_is_only_a_table_becomes_tabs() {
        assert_eq!(as_tabs("| 名称 | 价 |\n|---|--:|\n| **键盘** | 2 |\n|  | [3](https://a.com) |").as_deref(), Some("名称\t价\n键盘\t2\n\t3"));
        assert_eq!(as_tabs("共两件：\n\n|a|b|\n|-|-|\n|1|2|"), None);
        assert_eq!(as_tabs("a\tb\n1\t2"), None);
        assert_eq!(as_tabs("|a|b|\n|-|-|\n|`x  y`|\n|1|2| |").as_deref(), Some("a\tb\nx  y\t\n1\t2"), "空格照原样，缺的和多出的空格子不算");
        // 多出的格子不能丢：不换成制表符，显示原文
        let more = "| 商品 | 数量 |\n| --- | --- |\n| 键盘 | 2 | ¥398 |\n| 鼠标 | 1 |";
        assert_eq!(as_tabs(more), None);
        assert_eq!(as_tabs("|a|b|\n|-|-|\n|||x|"), None);
        assert_eq!(as_tabs("|a|b|\n|-|-|\n|1|2|x"), None);
        assert_eq!(show(more).as_deref(), Some(more));
        assert_eq!(show(&format!("**共两件**\n\n{more}\n\n|a|b|\n|-|-|\n|1|2|")).unwrap(), format!("<b>共两件</b>\n{more}\n表格 a|b / 1|2"));
    }

    #[test]
    fn wide_tables_shrink_and_then_split_into_lines() {
        assert_eq!(fit(&[50.0, 60.0], 300.0), Some(vec![50.0, 60.0]));
        assert_eq!(fit(&[50.0, 400.0, 300.0], 300.0), Some(vec![50.0, 125.0, 125.0]), "窄的列不动，宽的平分");
        assert_eq!(fit(&[100.0; 6], 300.0), None);
        let blocks = parse("|a|b\\\\{|\n|-|-|\n|[x](https://a.com)|2|").unwrap();
        let look = |width| rtf(&blocks, &Look { face: "Segoe UI", size: 22, unit: 15.0, width, colors: [0; 5], measure: &|_| 80.0 });
        let (wide, links) = look(300.0);
        assert!(wide.contains("\\trowd") && wide.contains("\\\\\\{"), "{wide}");
        assert_eq!(links, ["https://a.com"]);
        let (narrow, links) = look(100.0);
        assert!(!narrow.contains("\\trowd") && links.len() == 1);
    }
}
