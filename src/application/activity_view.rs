//! Builds and caches the rendered HTML for a materialized activity.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use crate::markdown_html;

const README: &str = "README.md";
const CACHED_HTML: &str = ".cache/README.html";

/// Return the cached HTML path, rebuilding it when it is missing or older than README.md.
pub fn ensure_html(task_folder: &Path) -> io::Result<PathBuf> {
    let readme = task_folder.join(README);
    let output = task_folder.join(CACHED_HTML);
    if output.is_file() {
        let source_time = fs::metadata(&readme)?.modified()?;
        let output_time = fs::metadata(&output)?.modified()?;
        let generated_by_rko = fs::read_to_string(&output)
            .is_ok_and(|html| html.contains("name=\"generator\" content=\"rko-markdown-html-v2\""));
        if output_time >= source_time && generated_by_rko {
            return Ok(output);
        }
    }
    generate_html(task_folder)
}

/// Generate a fresh HTML document from the task README and store it in `.cache`.
pub fn generate_html(task_folder: &Path) -> io::Result<PathBuf> {
    let readme = task_folder.join(README);
    let source = fs::read_to_string(&readme)?;
    let title = title_from_markdown(&source).unwrap_or_else(|| {
        task_folder
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("Activity")
            .to_owned()
    });
    let output = task_folder.join(CACHED_HTML);
    let parent = output
        .parent()
        .ok_or_else(|| io::Error::other("invalid activity cache path"))?;
    fs::create_dir_all(parent)?;

    let temporary = parent.join(format!(".README.html.{}.tmp", std::process::id()));
    let rendered = markdown_html::render_document_with_assets(&title, &source, task_folder)?;
    fs::write(&temporary, rendered)?;
    if output.exists() {
        fs::remove_file(&output)?;
    }
    if let Err(error) = fs::rename(&temporary, &output) {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    Ok(output)
}

fn title_from_markdown(markdown: &str) -> Option<String> {
    markdown.lines().find_map(|line| {
        let heading = line.trim_start().strip_prefix("# ")?;
        let title = heading.trim();
        (!title.is_empty()).then(|| title.to_owned())
    })
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use super::{ensure_html, generate_html};

    #[test]
    fn generates_document_in_task_cache() {
        let task = tempfile::tempdir().unwrap();
        fs::write(task.path().join("README.md"), "# Activity\n\n**Text**\n").unwrap();

        let output = generate_html(task.path()).unwrap();

        assert_eq!(output, task.path().join(".cache/README.html"));
        let html = fs::read_to_string(output).unwrap();
        assert!(html.contains("<title>Activity</title>"));
        assert!(html.contains("<strong>Text</strong>"));
    }

    #[test]
    fn generated_activity_html_contains_rendered_mermaid_svg() {
        let task = tempfile::tempdir().unwrap();
        fs::write(
            task.path().join("README.md"),
            "# Activity\n\n```mermaid\nclassDiagram\n  Animal <|-- Cat\n```\n",
        )
        .unwrap();

        let html = fs::read_to_string(generate_html(task.path()).unwrap()).unwrap();

        assert!(html.contains("class=\"tko-mermaid\""));
        assert!(html.contains("<svg"));
        assert!(html.contains("Animal"));
    }

    #[test]
    fn ensure_generates_missing_html_for_an_existing_task() {
        let task = tempfile::tempdir().unwrap();
        fs::write(task.path().join("README.md"), "# Before\n").unwrap();
        let output = ensure_html(task.path()).unwrap();
        assert!(output.is_file());

        // Removing the generated artifact models an older materialized task without HTML.
        fs::remove_file(&output).unwrap();
        assert!(ensure_html(task.path()).unwrap().is_file());
    }

    #[test]
    fn ensure_rebuilds_html_with_the_previous_generator_version() {
        let task = tempfile::tempdir().unwrap();
        fs::write(task.path().join("README.md"), "## Course section\n").unwrap();
        let cache = task.path().join(".cache");
        fs::create_dir_all(&cache).unwrap();
        let output = cache.join("README.html");
        fs::write(
            &output,
            "<meta name=\"generator\" content=\"rko-markdown-html-v1\">",
        )
        .unwrap();

        let html = fs::read_to_string(ensure_html(task.path()).unwrap()).unwrap();

        assert!(html.contains("rko-markdown-html-v2"));
        assert!(html.contains("<h2 id=\"course-section\">Course section</h2>"));
    }

    #[test]
    fn title_falls_back_to_folder_name() {
        let task = tempfile::tempdir().unwrap();
        fs::write(task.path().join("README.md"), "No heading\n").unwrap();
        let html = fs::read_to_string(generate_html(task.path()).unwrap()).unwrap();
        let folder = Path::new(task.path())
            .file_name()
            .unwrap()
            .to_str()
            .unwrap();
        assert!(html.contains(&format!("<title>{folder}</title>")));
    }
}
