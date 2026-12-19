//! Terminal-only Markdown presentation. Images and raw HTML are omitted.
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use ratatui::{
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
};

pub(super) fn render(input: &str) -> Text<'static> {
    let input = input.trim_start_matches('\u{feff}');
    // Keep front matter visible as code, as in the Python preview.
    let owned;
    let body = if input.starts_with("---\n") || input.starts_with("---\r\n") {
        let rest = input.split_once('\n').unwrap().1;
        let mut offset = 0;
        let closing = rest.split_inclusive('\n').find_map(|line| {
            let start = offset;
            offset += line.len();
            matches!(line.trim_end_matches(['\r', '\n']), "---" | "...").then_some((start, offset))
        });
        if let Some((start, end)) = closing {
            let fence = "`".repeat(
                rest[..start]
                    .split(|c| c != '`')
                    .map(str::len)
                    .max()
                    .unwrap_or(0)
                    .max(2)
                    + 1,
            );
            owned = format!("{fence}yaml\n{}{fence}\n\n{}", &rest[..start], &rest[end..]);
            owned.as_str()
        } else {
            input
        }
    } else {
        input
    };
    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut styles = vec![Style::default()];
    let mut lists: Vec<Option<u64>> = Vec::new();
    let mut image_depth = 0usize;
    let mut code = false;
    let mut quote = 0usize;
    fn flush(lines: &mut Vec<Line<'static>>, spans: &mut Vec<Span<'static>>) {
        lines.push(Line::from(std::mem::take(spans)));
    }
    for event in Parser::new_ext(
        body,
        Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS,
    ) {
        let inline_code = matches!(&event, Event::Code(_));
        match event {
            Event::Start(Tag::Image { .. }) => image_depth += 1,
            Event::End(TagEnd::Image) => image_depth = image_depth.saturating_sub(1),
            _ if image_depth > 0 => {}
            Event::Start(tag) => {
                let mut style = *styles.last().unwrap();
                match tag {
                    Tag::Heading { .. } => {
                        style = style.fg(Color::Cyan).add_modifier(Modifier::BOLD);
                    }
                    Tag::Strong => style = style.add_modifier(Modifier::BOLD),
                    Tag::Emphasis => style = style.add_modifier(Modifier::ITALIC),
                    Tag::Strikethrough => style = style.add_modifier(Modifier::CROSSED_OUT),
                    Tag::Link { .. } => {
                        style = style.fg(Color::Blue).add_modifier(Modifier::UNDERLINED)
                    }
                    Tag::CodeBlock(_) => {
                        code = true;
                        style = style.fg(Color::Green);
                    }
                    Tag::List(start) => lists.push(start),
                    Tag::Item => {
                        if !spans.is_empty() {
                            flush(&mut lines, &mut spans);
                        }
                        let marker = match lists.last_mut() {
                            Some(Some(n)) => {
                                let m = format!("{}. ", *n);
                                *n += 1;
                                m
                            }
                            _ => "• ".into(),
                        };
                        spans.push(Span::raw(format!(
                            "{}{}",
                            "  ".repeat(lists.len().saturating_sub(1)),
                            marker
                        )));
                    }
                    Tag::BlockQuote(_) => quote += 1,
                    _ => {}
                }
                styles.push(style);
            }
            Event::End(tag) => {
                match tag {
                    TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::CodeBlock => {
                        if !spans.is_empty() {
                            flush(&mut lines, &mut spans);
                        }
                        if lists.is_empty() && !lines.last().is_some_and(|l| l.spans.is_empty()) {
                            lines.push(Line::default());
                        }
                        if tag == TagEnd::CodeBlock {
                            code = false;
                        }
                    }
                    TagEnd::Item => {
                        if !spans.is_empty() {
                            flush(&mut lines, &mut spans);
                        }
                    }
                    TagEnd::List(_) => {
                        lists.pop();
                    }
                    TagEnd::BlockQuote(_) => {
                        quote = quote.saturating_sub(1);
                    }
                    _ => {}
                }
                if styles.len() > 1 {
                    styles.pop();
                }
            }
            Event::Text(text) | Event::Code(text) => {
                let style = if inline_code {
                    styles.last().unwrap().fg(Color::Green)
                } else {
                    *styles.last().unwrap()
                };
                for (i, part) in text.split('\n').enumerate() {
                    if i > 0 {
                        flush(&mut lines, &mut spans);
                    }
                    if !part.is_empty() {
                        if spans.is_empty() && (code || quote > 0) {
                            spans.push(Span::raw("  ".repeat(1 + quote)));
                        }
                        spans.push(Span::styled(part.to_owned(), style));
                    }
                }
            }
            Event::SoftBreak => spans.push(Span::raw(" ")),
            Event::HardBreak => flush(&mut lines, &mut spans),
            Event::Rule => {
                if !spans.is_empty() {
                    flush(&mut lines, &mut spans);
                }
                lines.push(Line::styled(
                    "────────",
                    Style::default().fg(Color::DarkGray),
                ));
            }
            Event::TaskListMarker(checked) => {
                spans.push(Span::raw(if checked { "[x] " } else { "[ ] " }))
            }
            _ => {}
        }
    }
    if !spans.is_empty() {
        flush(&mut lines, &mut spans);
    }
    while lines.last().is_some_and(|l| l.spans.is_empty()) {
        lines.pop();
    }
    Text::from(lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hides_images_and_styles_text() {
        let rendered = render("# Title\n\n**Bold** ![diagram](x.png) [link](https://example.com)");
        let plain: String = rendered
            .lines
            .iter()
            .flat_map(|l| &l.spans)
            .map(|s| s.content.as_ref())
            .collect();
        assert!(plain.contains("Title") && plain.contains("Bold") && plain.contains("link"));
        assert!(!plain.contains("diagram") && !plain.contains("x.png"));
        assert!(
            rendered
                .lines
                .iter()
                .flat_map(|l| &l.spans)
                .any(|s| s.style.add_modifier.contains(Modifier::BOLD))
        );
    }
    #[test]
    fn renders_front_matter_as_code() {
        let rendered = render("---\ntitle: Test\n---\n# Heading");
        assert!(
            rendered
                .lines
                .iter()
                .flat_map(|l| &l.spans)
                .any(|s| s.content.contains("title: Test") && s.style.fg == Some(Color::Green))
        );
    }
}
