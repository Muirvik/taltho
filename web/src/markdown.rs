//! Markdown to HTML. What an agent writes can come from anywhere, so HTML in it is shown
//! as text, and a link goes to the web or nowhere.

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd, html};

use crate::charts;

fn safe(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    ["https://", "http://", "mailto:"]
        .iter()
        .any(|s| lower.starts_with(s))
}

/// One piece of HTML for each block. While an answer grows only its last block changes.
pub fn blocks(text: &str, copy: &str) -> Vec<String> {
    let mut list = Vec::new();
    let mut now: Vec<Event> = Vec::new();
    let mut depth = 0;
    // A fenced chart block is collected here and rendered as a whole figure.
    let mut chart: Option<String> = None;
    // Whether each open link is real, and the picture that is being skipped.
    let mut links = Vec::new();
    for event in Parser::new_ext(
        text,
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS,
    ) {
        if let Some(buf) = chart.as_mut() {
            match event {
                Event::Text(t) => buf.push_str(&t),
                Event::End(TagEnd::CodeBlock) => {
                    let source = chart.take().unwrap_or_default();
                    let html = match charts::parse(&source) {
                        Ok(parsed) => charts::render(&parsed),
                        Err(_) => charts::broken(&source, copy),
                    };
                    let mut out = String::new();
                    html::push_html(&mut out, [Event::Html(html.into())].into_iter());
                    list.push(out);
                }
                _ => {}
            }
            continue;
        }
        if let Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) = &event
            && depth == 0
            && info
                .split_whitespace()
                .next()
                .is_some_and(|n| matches!(n.to_lowercase().as_str(), "chart" | "grafiek"))
        {
            chart = Some(String::new());
            continue;
        }
        match &event {
            Event::Start(_) => depth += 1,
            Event::End(_) => depth -= 1,
            _ => {}
        }
        match event {
            Event::Html(t) | Event::InlineHtml(t) => now.push(Event::Text(t)),
            Event::Start(Tag::HtmlBlock) => now.push(Event::Start(Tag::Paragraph)),
            Event::End(TagEnd::HtmlBlock) => now.push(Event::End(TagEnd::Paragraph)),
            // A picture from elsewhere would tell that site that it was seen.
            Event::Start(tag @ (Tag::Link { .. } | Tag::Image { .. })) => {
                let (dest_url, image) = match tag {
                    Tag::Link { dest_url, .. } => (dest_url, false),
                    Tag::Image { dest_url, .. } => (dest_url, true),
                    _ => unreachable!(),
                };
                let good = safe(&dest_url) && !links.iter().any(|&open| open);
                links.push(good);
                if good {
                    let mut to = String::new();
                    escape(&mut to, dest_url.trim());
                    // External pictures and composing mail require an explicit choice.
                    let link = if image || to.to_ascii_lowercase().starts_with("mailto:") {
                        let kind = if image { "image" } else { "mail" };
                        format!(
                            "<a role=\"button\" tabindex=\"0\" data-out=\"{kind}\" data-address=\"{to}\">"
                        )
                    } else {
                        format!("<a href=\"{to}\" target=\"_blank\" rel=\"noopener noreferrer\">")
                    };
                    now.push(Event::InlineHtml(link.into()));
                }
            }
            Event::End(TagEnd::Link | TagEnd::Image) => {
                if links.pop() == Some(true) {
                    now.push(Event::InlineHtml("</a>".into()));
                }
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                let mut name = String::new();
                if let CodeBlockKind::Fenced(k) = &kind {
                    escape(&mut name, k.split_whitespace().next().unwrap_or(""));
                }
                let mut copy_label = String::new();
                escape(&mut copy_label, copy);
                now.push(Event::Html(format!("<div class=\"code\"><div><span>{name}</span><button type=\"button\" data-copy>{copy_label}</button></div>").into()));
                now.push(Event::Start(Tag::CodeBlock(kind)));
            }
            Event::End(TagEnd::CodeBlock) => {
                now.push(Event::End(TagEnd::CodeBlock));
                now.push(Event::Html("</div>".into()));
            }
            Event::Start(Tag::Table(a)) => {
                now.push(Event::Html("<div class=\"table\">".into()));
                now.push(Event::Start(Tag::Table(a)));
            }
            Event::End(TagEnd::Table) => {
                now.push(Event::End(TagEnd::Table));
                now.push(Event::Html("</div>".into()));
            }
            e => now.push(e),
        }
        if depth == 0 {
            let mut out = String::new();
            html::push_html(&mut out, now.drain(..));
            list.push(out);
        }
    }
    list
}

fn escape(out: &mut String, text: &str) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(t: &str) -> String {
        blocks(t, "Copy").concat()
    }

    #[test]
    fn nothing_dangerous_comes_through() {
        for bad in [
            "<script>alert(1)</script>",
            "a <img src=x onerror=alert(1)> b",
            "[a](javascript:alert(1))",
            "[a](JaVaScRiPt:x)",
            "![a](data:text/html,x)",
            "[a](file:///etc)",
            "```\"><script>\nx\n```",
        ] {
            let h = all(bad);
            assert!(
                !h.contains("<script") && !h.contains("<img") && !h.contains("<a "),
                "{h}"
            );
        }
        let h = all("[a](https://b.test/\"onclick=\"x)");
        assert!(h.contains("&quot;onclick"), "{h}");
        assert!(all("![cat](https://b.test/c.png)").contains(">cat</a>"));
        // Control characters in URLs are rejected, and linked badges never nest <a> inside <a>.
        assert!(!all("[x](https://b.test/\nfoo)").contains("<a "));
        let badge = all("[![status](https://b.test/s.svg)](https://b.test/build)");
        assert_eq!(badge.matches("<a ").count(), 1, "{badge}");
        assert_eq!(badge.matches("</a>").count(), 1, "{badge}");
        assert!(badge.contains("https://b.test/build") && badge.contains(">status</a>"));
        // Code block copy buttons are explicit non-submit buttons with escaped labels.
        let code = blocks("```sh\necho hi\n```", "Copy<x>").concat();
        assert!(code.contains("<button type=\"button\" data-copy>Copy&lt;x&gt;</button>"));
    }

    #[test]
    fn external_media_and_mail_wait_for_consent() {
        for text in ["![test](https://b.test/x)", "[mail](mailto:a@b.test)"] {
            let html = all(text);
            assert!(html.contains("data-out=") && !html.contains("href="));
        }
        assert!(all("[site](https://b.test/)").contains("href="));
    }

    #[test]
    fn blocks_by_themselves() {
        let b = blocks(
            "# Title\n\nHello **you**\n\n- a\n- b\n\n```rust\nlet a = 1 < 2;\n```\n\n|a|\n|-|\n|b|\n",
            "Copy",
        );
        assert_eq!(b.len(), 5);
        assert!(
            b[1].contains("<strong>you</strong>")
                && b[3].contains("<span>rust</span>")
                && b[3].contains("1 &lt; 2")
        );
        // Growing text leaves the blocks before it alone.
        assert_eq!(
            blocks("# Title\n\nHel", "")[0],
            blocks("# Title\n\nHello\n\nmore", "")[0]
        );
    }

    #[test]
    fn charts_render_and_broken_charts_stay_as_text() {
        let good =
            all("```chart\ntype: bar\ntitle: Sales\nlabels: Jan, Feb\nseries: Web: 10, 20\n```\n");
        assert!(
            good.contains("<figure class=\"chart\">")
                && good.contains("<table>")
                && good.contains("Sales")
        );
        let bad = all("```chart\ntype: bar\nlabels: one\n```\n");
        assert!(bad.contains("<pre>type: bar") && !bad.contains("<figure"));
    }
}
