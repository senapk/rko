//! Conversão Markdown para HTML para o perfil de conteúdo do TKO.
//!
//! A API de fragmento recebe apenas Markdown. A API de documento pode receber uma
//! raiz de assets para embutir arquivos locais sem conhecer o modelo de repositório.

use std::{fs, path::Path, sync::OnceLock};

use base64::{Engine, engine::general_purpose::STANDARD};
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd, html};
use syntect::{highlighting::ThemeSet, html::highlighted_html_for_string, parsing::SyntaxSet};

static SYNTAXES: OnceLock<SyntaxSet> = OnceLock::new();
static THEMES: OnceLock<ThemeSet> = OnceLock::new();

#[derive(Debug)]
struct Tab {
    title: String,
    markdown: String,
    selected: bool,
}

#[derive(Debug)]
struct TabHeader {
    title: String,
    selected: bool,
    new_group: bool,
}

/// Render a Markdown fragment using the TKO authoring profile.
///
/// Supported extensions include tables, task lists, footnotes, heading attributes,
/// dollar-delimited math and Material-style content tabs (`=== "Title"`).
pub fn render_fragment(markdown: &str) -> String {
    render_fragment_inner(markdown, None, None).expect("rendering without assets cannot fail")
}

/// Render a standalone activity document and embed its local links and images as data URIs.
pub fn render_document_with_assets(
    title: &str,
    markdown: &str,
    asset_root: &Path,
) -> std::io::Result<String> {
    let body = render_fragment_inner(markdown, Some(asset_root), None)?;
    Ok(document(title, &body))
}

/// Render a document that keeps local assets as relative file references.
pub fn render_document_indexed(
    title: &str,
    markdown: &str,
    asset_root: &Path,
    asset_prefix: &str,
) -> std::io::Result<String> {
    let body = render_fragment_inner(markdown, Some(asset_root), Some(asset_prefix))?;
    Ok(document(title, &body))
}

fn render_fragment_inner(
    markdown: &str,
    asset_root: Option<&Path>,
    asset_prefix: Option<&str>,
) -> std::io::Result<String> {
    let lines = markdown.lines().collect::<Vec<_>>();
    let mut html = String::new();
    let mut plain = String::new();
    let mut fence = None;
    let mut index = 0;
    let mut group_id = 0;

    while index < lines.len() {
        let line = lines[index];
        if fence.is_some() {
            plain.push_str(line);
            plain.push('\n');
            update_fence(line, &mut fence);
            index += 1;
            continue;
        }

        if let Some(header) = parse_tab_header(line) {
            append_markdown(&mut html, &plain, asset_root, asset_prefix)?;
            plain.clear();
            group_id += 1;
            let tabs = parse_tab_group(&lines, &mut index, header);
            html.push_str(&render_tab_group(
                &tabs,
                group_id,
                asset_root,
                asset_prefix,
            )?);
            continue;
        }

        plain.push_str(line);
        plain.push('\n');
        update_fence(line, &mut fence);
        index += 1;
    }

    append_markdown(&mut html, &plain, asset_root, asset_prefix)?;
    Ok(html)
}

/// Render a complete HTML document with TKO tab styles and MathJax support.
pub fn render_document(title: &str, markdown: &str) -> String {
    document(title, &render_fragment(markdown))
}

fn document(title: &str, body: &str) -> String {
    let mut document = String::from(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<meta name=\"generator\" content=\"rko-markdown-html-v2\">\n<title>",
    );
    document.push_str(&escape_html(title));
    document.push_str("</title>\n<style>");
    document.push_str(stylesheet());
    document.push_str(
        r#"</style>
<script>window.MathJax={tex:{inlineMath:[["\\(","\\)"]],displayMath:[["\\[","\\]"]],processEscapes:true,processEnvironments:true},options:{ignoreHtmlClass:".*",processHtmlClass:"arithmatex"}};</script>
<script defer src="https://cdn.jsdelivr.net/npm/mathjax@3/es5/tex-chtml.js"></script>
</head>
<body>
<main class="tko-markdown">
"#,
    );
    document.push_str(body);
    document.push_str("\n</main>\n</body>\n</html>\n");
    document
}

/// CSS for tab groups and highlighted source code in fragments rendered by this module.
pub fn stylesheet() -> &'static str {
    r#"
.tko-markdown{font-family:system-ui,sans-serif;line-height:1.6}
.tko-markdown img{max-width:100%;height:auto}
.tko-markdown table{border-collapse:collapse;max-width:100%}
.tko-markdown th,.tko-markdown td{border:1px solid #c8cdd3;padding:.4rem .65rem;text-align:left}
.tko-markdown pre{overflow:auto;padding:.8rem;border-radius:.35rem}
.tko-mermaid{max-width:100%;overflow-x:auto;margin:1rem 0}
.tko-mermaid svg{display:block;max-width:100%;height:auto;margin:0 auto}
.tko-mermaid-fallback>p{color:#8a3b12;font-size:.9rem}
.tko-tabs{display:flex;flex-wrap:wrap;gap:0;border-bottom:1px solid #c8cdd3;margin:1rem 0}
.tko-tabs input{position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%)}
.tko-tabs label{order:0;cursor:pointer;padding:.45rem .8rem;border:1px solid transparent;border-bottom:0;color:#424b55}
.tko-tabs input:checked+label{background:#eef1f4;border-color:#c8cdd3;border-radius:.35rem .35rem 0 0;color:#111;font-weight:600}
.tko-tabs input:focus-visible+label{outline:2px solid #3978c5;outline-offset:2px}
.tko-tabs .tko-tab-panel{display:none;order:1;width:100%;box-sizing:border-box;padding:.8rem 0}
.tko-tabs input:checked+label+.tko-tab-panel{display:block}
"#
}

fn append_markdown(
    output: &mut String,
    markdown: &str,
    asset_root: Option<&Path>,
    asset_prefix: Option<&str>,
) -> std::io::Result<()> {
    if markdown.is_empty() {
        return Ok(());
    }
    let mut events = Parser::new_ext(markdown, markdown_options())
        .map(|event| rewrite_local_asset_event(event, asset_root, asset_prefix))
        .collect::<std::io::Result<Vec<_>>>()?;
    add_generated_heading_ids(&mut events);
    let mut index = 0;
    while index < events.len() {
        match &events[index] {
            Event::Start(Tag::CodeBlock(kind)) => {
                let language = code_language(kind);
                index += 1;
                let mut code = String::new();
                while index < events.len() {
                    match &events[index] {
                        Event::End(TagEnd::CodeBlock) => {
                            index += 1;
                            break;
                        }
                        Event::Text(text) | Event::Code(text) => code.push_str(text),
                        _ => {}
                    }
                    index += 1;
                }
                if language.is_some_and(|language| language.eq_ignore_ascii_case("mermaid")) {
                    match mermaid_svg::render(&code) {
                        Ok(svg) => {
                            output.push_str("<div class=\"tko-mermaid\">\n");
                            output.push_str(&svg);
                            output.push_str("\n</div>\n");
                        }
                        Err(_) => {
                            output.push_str("<div class=\"tko-mermaid-fallback\" role=\"note\"><p>Diagram could not be rendered; showing its source.</p>");
                            output.push_str(&highlight_code(&code, language));
                            output.push_str("</div>\n");
                        }
                    }
                } else {
                    output.push_str(&highlight_code(&code, language));
                }
            }
            Event::InlineMath(math) => {
                output.push_str("<span class=\"arithmatex\">\\(");
                output.push_str(&escape_html(math));
                output.push_str("\\)</span>");
                index += 1;
            }
            Event::DisplayMath(math) => {
                output.push_str("<span class=\"arithmatex\">\\[");
                output.push_str(&escape_html(math));
                output.push_str("\\]</span>");
                index += 1;
            }
            _ => {
                let start = index;
                while index < events.len()
                    && !matches!(
                        events[index],
                        Event::Start(Tag::CodeBlock(_))
                            | Event::InlineMath(_)
                            | Event::DisplayMath(_)
                    )
                {
                    index += 1;
                }
                let mut rendered = String::new();
                html::push_html(&mut rendered, events[start..index].iter().cloned());
                output.push_str(&rendered);
            }
        }
    }
    Ok(())
}

fn add_generated_heading_ids(events: &mut [Event<'_>]) {
    let mut index = 0;
    while index < events.len() {
        let needs_id = matches!(&events[index], Event::Start(Tag::Heading { id: None, .. }));
        if needs_id {
            let mut title = String::new();
            let mut end = index + 1;
            while end < events.len() && !matches!(events[end], Event::End(TagEnd::Heading(_))) {
                match &events[end] {
                    Event::Text(text) | Event::Code(text) | Event::InlineMath(text) => {
                        title.push_str(text);
                    }
                    Event::SoftBreak | Event::HardBreak => title.push(' '),
                    _ => {}
                }
                end += 1;
            }
            let id = heading_slug(&title);
            if !id.is_empty()
                && let Event::Start(Tag::Heading { id: heading_id, .. }) = &mut events[index]
            {
                *heading_id = Some(id.into());
            }
        }
        index += 1;
    }
}

/// Match the heading slug generated by TKO's `toc` and `toch` builders.
fn heading_slug(title: &str) -> String {
    let title = title
        .split("<!--")
        .next()
        .unwrap_or(title)
        .split("[](")
        .next()
        .unwrap_or(title)
        .trim_start_matches([' ', '#']);
    title
        .chars()
        .flat_map(char::to_lowercase)
        .filter_map(|character| match character {
            ' ' | '-' => Some('-'),
            '_' => Some('_'),
            '\\' => None,
            character if character.is_alphanumeric() => Some(character),
            _ => None,
        })
        .collect()
}

fn markdown_options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_MATH
        | Options::ENABLE_HEADING_ATTRIBUTES
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
}

fn parse_tab_header(line: &str) -> Option<TabHeader> {
    let trimmed = line.trim_start_matches(' ');
    if line.len() - trimmed.len() > 3 {
        return None;
    }
    let marker = trimmed.strip_prefix("===")?;
    let (marker, rest) = if let Some(rest) = marker.strip_prefix('!') {
        ("!", rest)
    } else if let Some(rest) = marker.strip_prefix('+') {
        ("+", rest)
    } else {
        ("", marker)
    };
    let title = rest.trim().strip_prefix('"')?.strip_suffix('"')?;
    Some(TabHeader {
        title: title.to_owned(),
        selected: marker == "+",
        new_group: marker == "!",
    })
}

fn parse_tab_group(lines: &[&str], index: &mut usize, first: TabHeader) -> Vec<Tab> {
    let mut tabs = Vec::new();
    let mut current_header = first;
    loop {
        *index += 1;
        let mut body = String::new();
        let mut body_fence = None;
        while *index < lines.len() {
            let line = lines[*index];
            if body_fence.is_none() && parse_tab_header(line).is_some() {
                break;
            }
            if line.trim().is_empty() {
                body.push('\n');
                *index += 1;
                continue;
            }
            let Some(content) = dedent_tab_line(line) else {
                tabs.push(Tab {
                    title: current_header.title,
                    markdown: body,
                    selected: current_header.selected,
                });
                return tabs;
            };
            body.push_str(content);
            body.push('\n');
            update_fence(content, &mut body_fence);
            *index += 1;
        }
        tabs.push(Tab {
            title: current_header.title,
            markdown: body,
            selected: current_header.selected,
        });
        let Some(next_header) = lines.get(*index).and_then(|line| parse_tab_header(line)) else {
            break;
        };
        if next_header.new_group {
            break;
        }
        current_header = next_header;
    }
    tabs
}

fn dedent_tab_line(line: &str) -> Option<&str> {
    if let Some(content) = line.strip_prefix("    ") {
        Some(content)
    } else if let Some(content) = line.strip_prefix('\t') {
        Some(content)
    } else {
        None
    }
}

fn render_tab_group(
    tabs: &[Tab],
    group_id: usize,
    asset_root: Option<&Path>,
    asset_prefix: Option<&str>,
) -> std::io::Result<String> {
    if tabs.is_empty() {
        return Ok(String::new());
    }
    let selected = tabs.iter().position(|tab| tab.selected).unwrap_or(0);
    let mut output =
        format!("<div class=\"tko-tabs\" role=\"tablist\" aria-label=\"Content options\">\n");
    for (index, tab) in tabs.iter().enumerate() {
        let id = format!("tko-tab-{group_id}-{index}");
        let checked = if index == selected { " checked" } else { "" };
        output.push_str(&format!(
            "<input type=\"radio\" name=\"tko-tabs-{group_id}\" id=\"{id}\"{checked}>\n<label for=\"{id}\" role=\"tab\">{}</label>\n<div class=\"tko-tab-panel\" role=\"tabpanel\">\n{}\n</div>\n",
            escape_html(&tab.title),
            render_fragment_inner(&tab.markdown, asset_root, asset_prefix)?,
        ));
    }
    output.push_str("</div>\n");
    Ok(output)
}

fn rewrite_local_asset_event<'a>(
    event: Event<'a>,
    asset_root: Option<&Path>,
    asset_prefix: Option<&str>,
) -> std::io::Result<Event<'a>> {
    let Some(asset_root) = asset_root else {
        return Ok(event);
    };
    match event {
        Event::Start(Tag::Image {
            link_type,
            dest_url,
            title,
            id,
        }) => Ok(Event::Start(Tag::Image {
            link_type,
            dest_url: rewrite_local_asset(&dest_url, asset_root, asset_prefix)?.into(),
            title,
            id,
        })),
        Event::Start(Tag::Link {
            link_type,
            dest_url,
            title,
            id,
        }) => Ok(Event::Start(Tag::Link {
            link_type,
            dest_url: rewrite_local_asset(&dest_url, asset_root, asset_prefix)?.into(),
            title,
            id,
        })),
        event => Ok(event),
    }
}

fn rewrite_local_asset(
    destination: &str,
    asset_root: &Path,
    asset_prefix: Option<&str>,
) -> std::io::Result<String> {
    if destination.is_empty()
        || destination.starts_with('#')
        || destination.starts_with("//")
        || destination.starts_with("www.")
        || destination.contains(':')
    {
        return Ok(destination.to_owned());
    }
    let path = destination
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .replace('\\', "/");
    if path.is_empty() {
        return Ok(destination.to_owned());
    }
    let decoded = percent_decode(&path)?;
    let root = asset_root.canonicalize()?;
    let relative = decoded.trim_start_matches('/');
    let target = root.join(relative);
    if !target.exists() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("local Markdown asset does not exist: {destination}"),
        ));
    }
    let target = target.canonicalize()?;
    if !target.starts_with(&root) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("local Markdown asset escapes the activity folder: {destination}"),
        ));
    }
    if target.is_dir() {
        return Ok(asset_prefix.map_or_else(
            || destination.to_owned(),
            |prefix| indexed_asset_path(&path, destination, prefix),
        ));
    }
    if !target.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("local Markdown asset is not a regular file: {destination}"),
        ));
    }
    if let Some(prefix) = asset_prefix {
        return Ok(indexed_asset_path(&path, destination, prefix));
    }
    let mime = mime_type(&target);
    let content = fs::read(target)?;
    let mut uri = format!("data:{mime};base64,{}", STANDARD.encode(content));
    if let Some((_, fragment)) = destination.split_once('#') {
        uri.push('#');
        uri.push_str(fragment);
    }
    Ok(uri)
}

fn indexed_asset_path(path: &str, destination: &str, prefix: &str) -> String {
    let rebased = if prefix.is_empty() || prefix == "." {
        path.to_owned()
    } else {
        format!(
            "{}/{}",
            prefix.trim_end_matches('/'),
            path.trim_start_matches('/')
        )
    };
    let suffix = destination
        .find(['?', '#'])
        .map(|index| &destination[index..])
        .unwrap_or_default();
    format!("{rebased}{suffix}")
}

fn percent_decode(value: &str) -> std::io::Result<String> {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let Some(pair) = bytes.get(index + 1..index + 3) else {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "invalid percent-encoded Markdown asset path",
                ));
            };
            let digits = std::str::from_utf8(pair).map_err(std::io::Error::other)?;
            decoded.push(u8::from_str_radix(digits, 16).map_err(std::io::Error::other)?);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(decoded).map_err(std::io::Error::other)
}

fn mime_type(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "avif" => "image/avif",
        "gif" => "image/gif",
        "jpeg" | "jpg" => "image/jpeg",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        "webp" => "image/webp",
        "pdf" => "application/pdf",
        "md" => "text/markdown",
        "html" | "htm" => "text/html",
        "txt" => "text/plain",
        _ => "application/octet-stream",
    }
}

fn code_language<'a>(kind: &'a CodeBlockKind<'a>) -> Option<&'a str> {
    match kind {
        CodeBlockKind::Fenced(info) => info
            .split_whitespace()
            .next()
            .map(|value| value.trim_start_matches('{').trim_start_matches('.')),
        CodeBlockKind::Indented => None,
    }
}

fn highlight_code(code: &str, language: Option<&str>) -> String {
    let syntaxes = SYNTAXES.get_or_init(SyntaxSet::load_defaults_newlines);
    let themes = THEMES.get_or_init(ThemeSet::load_defaults);
    let syntax = language
        .and_then(|language| syntaxes.find_syntax_by_token(language))
        .unwrap_or_else(|| syntaxes.find_syntax_plain_text());
    let theme = themes
        .themes
        .get("InspiredGitHub")
        .or_else(|| themes.themes.values().next());
    let Some(theme) = theme else {
        return format!("<pre><code>{}</code></pre>\n", escape_html(code));
    };
    match highlighted_html_for_string(code, syntaxes, syntax, theme) {
        Ok(rendered) => format!(
            "<div class=\"tko-code-block\" data-language=\"{}\">{rendered}</div>\n",
            escape_html(language.unwrap_or("text")),
        ),
        Err(_) => format!("<pre><code>{}</code></pre>\n", escape_html(code)),
    }
}

fn update_fence(line: &str, fence: &mut Option<(u8, usize)>) {
    let line = line.trim_start();
    let Some(first) = line.as_bytes().first().copied() else {
        return;
    };
    if first != b'`' && first != b'~' {
        return;
    }
    let count = line.bytes().take_while(|byte| *byte == first).count();
    if count < 3 {
        return;
    }
    match *fence {
        Some((active, minimum)) if active == first && count >= minimum => *fence = None,
        None => *fence = Some((first, count)),
        _ => {}
    }
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(test)]
mod tests {
    use super::render_fragment;

    #[test]
    fn renders_basic_markdown_and_tables() {
        let html = render_fragment("# Title\n\n**bold**\n\n| A | B |\n|---|---|\n| 1 | 2 |\n");
        assert!(html.contains("<h1 id=\"title\">Title</h1>"));
        assert!(html.contains("<strong>bold</strong>"));
        assert!(html.contains("<table>"));
    }

    #[test]
    fn generated_heading_ids_match_vertical_and_horizontal_toc_links() {
        let html = render_fragment(
            "- [Regular](#regular-heading)\n\n| [Horizontal](#horizontal_toc) |\n|---|\n\n## Regular Heading\n\n## Horizontal_TOC\n",
        );
        assert!(html.contains("href=\"#regular-heading\""), "{html}");
        assert!(
            html.contains("<h2 id=\"regular-heading\">Regular Heading</h2>"),
            "{html}"
        );
        assert!(html.contains("href=\"#horizontal_toc\""), "{html}");
        assert!(
            html.contains("<h2 id=\"horizontal_toc\">Horizontal_TOC</h2>"),
            "{html}"
        );
    }

    #[test]
    fn preserves_explicit_heading_id() {
        let html = render_fragment("## Heading {#custom-anchor}\n");
        assert!(
            html.contains("<h2 id=\"custom-anchor\">Heading</h2>"),
            "{html}"
        );
    }

    #[test]
    fn skips_mkdocs_yaml_front_matter() {
        let html = render_fragment("---\ntitle: Hidden metadata\n---\n\n# Visible title\n");
        assert!(html.contains("<h1 id=\"visible-title\">Visible title</h1>"));
        assert!(!html.contains("Hidden metadata"));
    }

    #[test]
    fn renders_code_tabs_with_a_single_selected_panel() {
        let html = render_fragment(
            "=== \"Python\"\n    ```python\n    print(1)\n    ```\n\n=== \"C++\"\n    ```cpp\n    int main() {}\n    ```\n",
        );
        assert_eq!(html.matches("class=\"tko-tab-panel\"").count(), 2);
        assert_eq!(html.matches(" checked>").count(), 1);
        assert!(html.contains("Python</label>"));
        assert!(html.contains("C++</label>"));
        assert!(html.contains("print</span>"), "{html}");
        assert!(html.contains("class=\"tko-code-block\""));
    }

    #[test]
    fn leaves_tab_like_text_inside_fenced_code_untouched() {
        let html = render_fragment("```text\n=== \"Python\"\n```\n");
        assert!(!html.contains("tko-tabs"));
    }

    #[test]
    fn renders_mermaid_class_diagrams_as_inline_svg() {
        let html = render_fragment(
            "```mermaid\n%%{init: {'theme': 'base', 'fontFamily': 'monospace'}}%%\nclassDiagram\n    direction LR\n    class Person {\n        -val name : String\n        +getName() String\n    }\n    class Mode {\n        <<enumeration>>\n        SOLO\n        FARM\n    }\n    Person o-- Mode : selects\n```\n",
        );
        assert!(html.contains("class=\"tko-mermaid\""), "{html}");
        assert!(html.contains("<svg"), "{html}");
        assert!(html.contains("Person"), "{html}");
        assert!(html.contains("SOLO"), "{html}");
        assert!(!html.contains("tko-code-block"), "{html}");
    }

    #[test]
    fn invalid_mermaid_keeps_its_source_visible() {
        let html = render_fragment("```mermaid\nthis is not a diagram\n```\n");
        assert!(html.contains("Diagram could not be rendered"), "{html}");
        assert!(html.contains("this is not a diagram"), "{html}");
        assert!(html.contains("class=\"tko-code-block\""), "{html}");
    }

    #[test]
    fn renders_multiple_mermaid_diagrams_in_one_document() {
        let html = render_fragment(
            "```mermaid\nflowchart TD\n  A[First] --> B[Second]\n```\n\n```mermaid\nclassDiagram\n  Animal <|-- Cat\n```\n",
        );
        assert_eq!(html.matches("class=\"tko-mermaid\"").count(), 2, "{html}");
        assert_eq!(html.matches("<svg").count(), 2, "{html}");
        let mut ids = std::collections::HashSet::new();
        for attribute in html.split(" id=\"").skip(1) {
            let id = attribute.split('"').next().unwrap_or_default();
            assert!(ids.insert(id.to_owned()), "duplicate SVG id {id}: {html}");
        }
    }

    #[test]
    fn escapes_tab_titles() {
        let html = render_fragment("=== \"<script>alert(1)</script>\"\n    text\n");
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(!html.contains("<label for=\"tko-tab-1-0\" role=\"tab\"><script>"));
    }

    #[test]
    fn renders_math_as_generic_mathjax_markup() {
        let html = render_fragment("The result is $x^2$.\n\n$$\ny = x + 1\n$$\n");
        assert!(html.contains("<span class=\"arithmatex\">\\(x^2\\)</span>"));
        assert!(
            html.contains("<span class=\"arithmatex\">\\[\ny = x + 1\n\\]</span>"),
            "{html}"
        );
    }

    #[test]
    fn demo_document_renders_inline_display_and_tabbed_math() {
        let markdown = include_str!("../examples/markdown-html-demo/README.md");
        let html = super::render_document("Markdown HTML demo", markdown);

        assert_eq!(html.matches("class=\"tko-tab-panel\"").count(), 2);
        assert_eq!(html.matches(" checked>").count(), 1);
        assert!(html.contains("Python</label>"));
        assert!(html.contains("C++</label>"));
        assert!(html.contains("\\(a^2 + b^2 = c^2\\)"), "{html}");
        assert!(html.contains("\\[\n\\int_0^1 x^2\\,dx = "), "{html}");
        assert!(html.contains("\\(T(n) = n^2\\)"), "{html}");
        assert!(html.contains("class=\"tko-code-block\""));
    }

    #[test]
    fn complete_document_escapes_title_and_includes_tab_styles() {
        let html = super::render_document("<Activity>", "# Hello");
        assert!(html.contains("<title>&lt;Activity&gt;</title>"));
        assert!(html.contains(".tko-tabs"));
        assert!(html.contains("tex-chtml.js"));
    }

    #[test]
    fn embeds_local_images_in_activity_documents() {
        let task = tempfile::tempdir().unwrap();
        std::fs::create_dir(task.path().join("assets")).unwrap();
        std::fs::write(task.path().join("assets/diagram.svg"), "<svg />").unwrap();
        let html = super::render_document_with_assets(
            "Activity",
            "![Diagram](assets/diagram.svg)",
            task.path(),
        )
        .unwrap();
        assert!(html.contains("data:image/svg+xml;base64,PHN2ZyAvPg=="));
    }

    #[test]
    fn rejects_asset_paths_that_escape_the_activity_folder() {
        let fixture = tempfile::tempdir().unwrap();
        let task = fixture.path().join("activity");
        std::fs::create_dir(&task).unwrap();
        let outside = fixture.path().join("outside.png");
        std::fs::write(&outside, b"outside").unwrap();
        let error =
            super::render_document_with_assets("Activity", "![Outside](../outside.png)", &task)
                .unwrap_err();
        assert!(error.to_string().contains("escapes the activity folder"));
        let _ = std::fs::remove_file(outside);
    }
}
