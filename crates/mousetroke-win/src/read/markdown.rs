//! 将大模型的回答排成 RTF，交给系统的 RichEdit 显示（[`super::rich`]）。
pub(super) use mousetroke_core::llm::markdown::{parse, Block, LINK};
use mousetroke_core::llm::markdown::{Span, Text};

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
