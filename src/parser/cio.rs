//! Compatibilidade com CioParser.parse_cio.
use crate::case::Case;
use std::path::Path;

pub fn parse(text: &str, source: &Path) -> Vec<Case> {
    let fenced = extract_fences(text);
    let mut pieces: Vec<(String, Vec<String>)> = Vec::new();
    let mut open = false;
    for line in fenced.lines() {
        if line.starts_with("#__case") || line.starts_with("#TEST_CASE") {
            pieces.push((line.to_owned(), Vec::new()));
            open = true;
        } else if open && let Some((_, output)) = pieces.last_mut() {
            output.push(line.to_owned());
            if line.starts_with("$end") {
                open = false;
            }
        }
    }
    for index in 0..pieces.len() {
        if pieces[index].1.last().map(String::as_str) != Some("$end") && index + 1 < pieces.len() {
            let previous = pieces[index].1.clone();
            pieces[index + 1].1.splice(0..0, previous);
            pieces[index].1.push("$end".to_owned());
        }
    }
    pieces
        .into_iter()
        .map(|(header, lines)| {
            let input: Vec<&str> = lines
                .iter()
                .filter_map(|line| line.strip_prefix('$'))
                .collect();
            let output: Vec<&str> = lines
                .iter()
                .filter(|line| !line.is_empty() && !line.starts_with('#'))
                .map(String::as_str)
                .collect();
            Case {
                name: header.split(' ').skip(1).collect::<Vec<_>>().join(" "),
                input: format!("{}\n", input.join("\n")),
                expected: format!("{}\n", output.join("\n")),
                grade: None,
                source: source.to_owned(),
            }
        })
        .collect()
}

fn extract_fences(text: &str) -> String {
    let mut output = String::new();
    let mut cursor = 0;
    while let Some(relative) = text[cursor..].find("```") {
        let start = cursor + relative;
        let Some(header_end) = text[start..].find('\n') else {
            break;
        };
        let content_start = start + header_end + 1;
        let Some(end) = text[content_start..].find("```") else {
            break;
        };
        output.push('\n');
        output.push_str(&text[content_start..content_start + end]);
        cursor = content_start + end + 3;
    }
    format!("\n{output}")
}
