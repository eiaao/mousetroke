//! 用系统文字属性排版。只处理解析器给出的文字和 HTTP(S) 链接，不载入 HTML 或远程图片。
use mousetroke_core::llm::markdown::{parse, Block, Span};
use objc2::{rc::Retained, AnyThread};
use objc2_app_kit::{
    NSBackgroundColorAttributeName, NSColor, NSFont, NSFontAttributeName, NSForegroundColorAttributeName,
    NSLinkAttributeName, NSFontDescriptorSymbolicTraits,
};
use objc2_foundation::{NSMutableAttributedString, NSRange, NSString};

pub(super) fn render(source: &str, size: f64) -> Option<Retained<NSMutableAttributedString>> {
    let blocks = parse(source)?;
    let out = NSMutableAttributedString::new();
    let write = |span: &Span, heading: u8, quote: bool| {
        let mut font = if span.code {
            NSFont::monospacedSystemFontOfSize_weight(size - 1.0, 0.0)
        } else if heading > 0 || span.bold {
            NSFont::boldSystemFontOfSize(size + match heading { 1 => 3.0, 2 => 2.0, 3 => 1.0, _ => 0.0 })
        } else {
            NSFont::systemFontOfSize(size)
        };
        if span.italic {
            let desc = font.fontDescriptor();
            let italic = desc.fontDescriptorWithSymbolicTraits(desc.symbolicTraits() | NSFontDescriptorSymbolicTraits::TraitItalic);
            font = NSFont::fontWithDescriptor_size(&italic, font.pointSize()).unwrap_or(font);
        }
        let color = if quote { NSColor::secondaryLabelColor() } else { NSColor::labelColor() };
        let text = NSMutableAttributedString::initWithString(NSMutableAttributedString::alloc(), &NSString::from_str(&span.text));
        let all = NSRange::new(0, text.length());
        // 安全：各属性的值类型与 AppKit 一致，范围使用 NSString 的 UTF-16 长度。
        unsafe {
            text.addAttribute_value_range(NSFontAttributeName, &font, all);
            text.addAttribute_value_range(NSForegroundColorAttributeName, &color, all);
            if span.code {
                text.addAttribute_value_range(NSBackgroundColorAttributeName, &NSColor::quaternaryLabelColor(), all);
            }
            if let Some(url) = &span.link {
                text.addAttribute_value_range(NSLinkAttributeName, &NSString::from_str(url), all);
            }
        }
        out.appendAttributedString(&text);
    };
    let plain = |s: &str| write(&Span { text: s.into(), ..Default::default() }, 0, false);
    for block in blocks {
        if out.length() > 0 {
            plain("\n");
        }
        match block {
            Block::Text(text) => {
                if text.quote {
                    plain("│ ");
                }
                if let Some(marker) = text.marker {
                    plain(&format!("{}{marker} ", "  ".repeat(text.level.saturating_sub(1))));
                }
                for span in text.spans {
                    write(&span, text.heading, text.quote);
                }
            }
            Block::Code { text, .. } => write(&Span { text, code: true, ..Default::default() }, 0, false),
            Block::Rule => plain("──────────"),
            Block::Table(rows) => {
                for (row, cells) in rows.into_iter().enumerate() {
                    if row > 0 {
                        plain("\n");
                    }
                    for (column, spans) in cells.into_iter().enumerate() {
                        if column > 0 {
                            plain("\t");
                        }
                        for mut span in spans {
                            span.bold |= row == 0;
                            write(&span, 0, false);
                        }
                    }
                }
            }
        }
    }
    Some(out)
}

#[test]
fn list_markers_use_body_attributes() {
    let text = render("- A\n# B\n- [C](https://example.com)\n- D", 13.0).unwrap();
    assert_eq!(text.string().to_string(), "• A\nB\n• C\n• D");
    // 安全：上面确认过各字符的位置，不需要返回属性范围。
    let attrs = |i| unsafe { text.attributesAtIndex_effectiveRange(i, std::ptr::null_mut()) };
    for marker in [0, 6, 10] {
        assert_eq!(attrs(marker), attrs(2));
    }
}
