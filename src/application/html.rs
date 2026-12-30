//! Convert an activity Markdown file into a complete HTML document.

use std::{fs, io, path::Path};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HtmlMode {
    Indexed,
    SelfContained,
}

pub fn convert_file(
    input: &Path,
    output: &Path,
    title: Option<&str>,
    mode: HtmlMode,
) -> io::Result<()> {
    if input.extension().and_then(|value| value.to_str()) != Some("md") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "input Markdown file must have the .md extension",
        ));
    }
    if output.extension().and_then(|value| value.to_str()) != Some("html") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "output HTML file must have the .html extension",
        ));
    }
    let markdown = fs::read_to_string(input)?;
    let title = title
        .map(str::to_owned)
        .or_else(|| title_from_markdown(&markdown))
        .unwrap_or_else(|| "Problema".to_owned());
    let source_root = input.parent().unwrap_or(Path::new("."));
    let output_root = output.parent().unwrap_or(Path::new("."));
    let rendered = match mode {
        HtmlMode::Indexed => {
            let prefix = crate::application::tools::relative_folder(output_root, source_root)
                .map_err(|error| io::Error::other(error.to_string()))?;
            crate::markdown_html::render_document_indexed(&title, &markdown, source_root, &prefix)?
        }
        HtmlMode::SelfContained => {
            crate::markdown_html::render_document_with_assets(&title, &markdown, source_root)?
        }
    };
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = output.with_extension(format!("html.{}.tmp", std::process::id()));
    fs::write(&temporary, rendered)?;
    if output.exists() {
        fs::remove_file(output)?;
    }
    if let Err(error) = fs::rename(&temporary, output) {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    Ok(())
}

fn title_from_markdown(markdown: &str) -> Option<String> {
    markdown.lines().find_map(|line| {
        let heading = line.trim_start().strip_prefix("# ")?.trim();
        (!heading.is_empty()).then(|| heading.to_owned())
    })
}
