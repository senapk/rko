//! Modelo e renderização determinística de índices de atividades.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexEntry {
    pub source: String,
    pub relative_path: PathBuf,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexTask {
    pub checked: bool,
    pub fields: Vec<String>,
    pub title: String,
    pub link: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IndexLine {
    Raw(String),
    Task { raw: String, task: IndexTask },
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IndexDocument {
    pub lines: Vec<IndexLine>,
}

impl IndexDocument {
    pub fn parse(text: &str) -> Self {
        Self {
            lines: text
                .lines()
                .map(|line| match parse_task(line) {
                    Some(task) => IndexLine::Task {
                        raw: line.to_owned(),
                        task,
                    },
                    None => IndexLine::Raw(line.to_owned()),
                })
                .collect(),
        }
    }

    pub fn to_text(&self) -> String {
        let mut text = self
            .lines
            .iter()
            .map(|line| match line {
                IndexLine::Raw(raw) | IndexLine::Task { raw, .. } => raw.clone(),
            })
            .collect::<Vec<_>>()
            .join("\n");
        if !text.is_empty() {
            text.push('\n');
        }
        text
    }

    pub fn remove_missing_local_tasks(&mut self, index_root: &Path) -> usize {
        let before = self.lines.len();
        self.lines.retain(|line| match line {
            IndexLine::Raw(_) => true,
            IndexLine::Task { task, .. } => {
                let link = task.link.to_string_lossy();
                if link.starts_with("http://") || link.starts_with("https://") {
                    return true;
                }
                index_root.join(&task.link).is_file()
            }
        });
        before - self.lines.len()
    }

    pub fn missing_local_tasks(&self, index_root: &Path) -> usize {
        self.lines
            .iter()
            .filter(|line| match line {
                IndexLine::Raw(_) => false,
                IndexLine::Task { task, .. } => {
                    let link = task.link.to_string_lossy();
                    !link.starts_with("http://")
                        && !link.starts_with("https://")
                        && !index_root.join(&task.link).is_file()
                }
            })
            .count()
    }

    pub fn merge_discovered(&mut self, entries: &[IndexEntry], align: bool) -> usize {
        let existing = self
            .lines
            .iter()
            .filter_map(|line| match line {
                IndexLine::Task { task, .. } => Some(task.link.clone()),
                IndexLine::Raw(_) => None,
            })
            .collect::<std::collections::HashSet<_>>();
        let missing = entries
            .iter()
            .filter(|entry| !existing.contains(&entry.link()))
            .collect::<Vec<_>>();
        if missing.is_empty() {
            return 0;
        }
        let tasks = missing
            .iter()
            .map(|entry| IndexTask {
                checked: false,
                fields: vec!["eval=diff".to_owned()],
                title: entry.title.clone(),
                link: entry.link(),
            })
            .collect::<Vec<_>>();
        let width = aligned_fields_width(&tasks, align);
        let mut current_source: Option<&str> = None;
        for (entry, task) in missing.into_iter().zip(&tasks) {
            if current_source != Some(entry.source.as_str()) {
                if !matches!(self.lines.last(), Some(IndexLine::Raw(line)) if line.is_empty()) {
                    self.lines.push(IndexLine::Raw(String::new()));
                }
                self.lines
                    .push(IndexLine::Raw(format!("## {}", entry.source)));
                current_source = Some(&entry.source);
            }
            self.lines.push(IndexLine::Raw(task.render(width)));
        }
        tasks.len()
    }

    pub fn sync_titles(&mut self, index_root: &Path, save: bool, load: bool) -> io::Result<usize> {
        let mut changed = 0;
        for line in &mut self.lines {
            let IndexLine::Task { raw, task } = line else {
                continue;
            };
            let link = task.link.to_string_lossy();
            if link.starts_with("http://") || link.starts_with("https://") {
                continue;
            }
            let readme = index_root.join(&task.link);
            if !readme.is_file() {
                continue;
            }
            if load {
                if let Some(title) = read_markdown_title(&readme)?
                    && title != task.title
                {
                    *raw = replace_task_title(raw, &title).unwrap_or_else(|| raw.clone());
                    task.title = title;
                    changed += 1;
                }
            } else if save && replace_markdown_title(&readme, &task.title)? {
                changed += 1;
            }
        }
        Ok(changed)
    }
}

fn read_markdown_title(path: &Path) -> io::Result<Option<String>> {
    let content = fs::read_to_string(path)?;
    let mut front_matter = false;
    for (index, line) in content.lines().enumerate() {
        if index == 0 && line.trim() == "---" {
            front_matter = true;
            continue;
        }
        if front_matter {
            if matches!(line.trim(), "---" | "...") {
                front_matter = false;
            }
            continue;
        }
        if let Some(title) = line.trim().strip_prefix("# ")
            && !title.trim().is_empty()
        {
            return Ok(Some(title.trim().to_owned()));
        }
    }
    Ok(None)
}

fn replace_task_title(line: &str, title: &str) -> Option<String> {
    let marker = line.find("](")?;
    let title_start = line[..marker].rfind("[")? + 1;
    let mut result = line.to_owned();
    result.replace_range(title_start..marker, title);
    Some(result)
}

fn replace_markdown_title(path: &Path, title: &str) -> io::Result<bool> {
    let content = fs::read_to_string(path)?;
    let mut lines = content.lines().map(str::to_owned).collect::<Vec<_>>();
    let mut front_matter = false;
    let mut title_index = None;
    for (index, line) in lines.iter().enumerate() {
        if index == 0 && line.trim() == "---" {
            front_matter = true;
            continue;
        }
        if front_matter {
            if matches!(line.trim(), "---" | "...") {
                front_matter = false;
            }
            continue;
        }
        if line.trim().starts_with("# ") {
            title_index = Some(index);
            break;
        }
    }
    let changed = match title_index {
        Some(index) => {
            let indentation = lines[index].len() - lines[index].trim_start().len();
            let replacement = format!("{}# {title}", &lines[index][..indentation]);
            if lines[index] == replacement {
                false
            } else {
                lines[index] = replacement;
                true
            }
        }
        None => {
            lines.insert(0, format!("# {title}"));
            true
        }
    };
    if changed {
        fs::write(path, format!("{}\n", lines.join("\n")))?;
    }
    Ok(changed)
}

pub fn parse_task(line: &str) -> Option<IndexTask> {
    let rest = line.strip_prefix("- [")?;
    let (marker, rest) = rest.split_once("] ")?;
    let checked = match marker {
        " " => false,
        "x" | "X" => true,
        _ => return None,
    };
    let rest = rest.strip_prefix('`')?;
    let (fields, rest) = rest.split_once('`')?;
    let rest = rest.strip_prefix(" [")?;
    let (title, rest) = rest.split_once("](")?;
    let (link, suffix) = rest.split_once(')')?;
    if link.is_empty()
        || title.is_empty()
        || !(suffix.trim().is_empty()
            || suffix.trim_start().starts_with("<!-- source=")
            || suffix.trim_start().starts_with("<!-- source:")
            || suffix.trim_start().starts_with("<!--source")
            || suffix.trim_start().starts_with("<!-- source "))
    {
        return None;
    }
    Some(IndexTask {
        checked,
        fields: fields.split_whitespace().map(str::to_owned).collect(),
        title: title.to_owned(),
        link: link.into(),
    })
}

impl IndexTask {
    pub fn render(&self, fields_width: usize) -> String {
        let marker = if self.checked { 'x' } else { ' ' };
        let fields = self.fields.join(" ");
        format!(
            "- [{marker}] `{fields:<width$}` [{}]({})",
            self.title,
            self.link.to_string_lossy(),
            width = fields_width
        )
    }
}

pub fn aligned_fields_width(tasks: &[IndexTask], align: bool) -> usize {
    if !align {
        return 0;
    }
    tasks
        .iter()
        .map(|task| task.fields.join(" ").len())
        .max()
        .unwrap_or(0)
}

impl IndexEntry {
    pub fn link(&self) -> PathBuf {
        Path::new(&self.source)
            .join(&self.relative_path)
            .join("README.md")
    }
}

pub fn discover_source(source: impl Into<String>, directory: &Path) -> io::Result<Vec<IndexEntry>> {
    let source = source.into();
    let mut entries = Vec::new();
    discover_inner(&source, directory, directory, &mut entries)?;
    entries.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
    Ok(entries)
}

/// Discovers tasks from several local sources and returns one deterministic index.
pub fn discover_sources<I, S>(sources: I) -> io::Result<Vec<IndexEntry>>
where
    I: IntoIterator<Item = (S, PathBuf)>,
    S: Into<String>,
{
    let mut entries = Vec::new();
    for (source, directory) in sources {
        entries.extend(discover_source(source, &directory)?);
    }
    entries.sort_by(|left, right| {
        left.source
            .cmp(&right.source)
            .then_with(|| left.relative_path.cmp(&right.relative_path))
    });
    Ok(entries)
}

fn discover_inner(
    source: &str,
    root: &Path,
    directory: &Path,
    entries: &mut Vec<IndexEntry>,
) -> io::Result<()> {
    for item in fs::read_dir(directory)? {
        let path = item?.path();
        if !path.is_dir()
            || path
                .file_name()
                .is_some_and(|name| name == ".git" || name == ".tko")
        {
            continue;
        }
        let readme = path.join("README.md");
        if readme.is_file() {
            let relative_path = path
                .strip_prefix(root)
                .map_err(io::Error::other)?
                .to_owned();
            entries.push(IndexEntry {
                source: source.to_owned(),
                relative_path,
                title: read_title(&readme)?,
            });
        }
        discover_inner(source, root, &path, entries)?;
    }
    Ok(())
}

fn read_title(path: &Path) -> io::Result<String> {
    let text = fs::read_to_string(path)?;
    Ok(text
        .lines()
        .find_map(|line| line.strip_prefix("# ").map(str::trim))
        .filter(|title| !title.is_empty())
        .map(str::to_owned)
        .or_else(|| path.parent()?.file_name()?.to_str().map(str::to_owned))
        .unwrap_or_else(|| "Untitled".to_owned()))
}

pub fn render(entries: &[IndexEntry], align: bool) -> String {
    let mut output = String::new();
    let mut current_source: Option<&str> = None;
    for entry in entries {
        if current_source != Some(entry.source.as_str()) {
            if !output.is_empty() {
                output.push('\n');
            }
            output.push_str("## ");
            output.push_str(&entry.source);
            output.push('\n');
            current_source = Some(&entry.source);
        }
        output.push_str("- [ ] `@");
        output.push_str(&entry.relative_path.to_string_lossy());
        output.push_str("` [");
        output.push_str(&entry.title);
        output.push_str("] (");
        output.push_str(&entry.link().to_string_lossy());
        output.push_str(")\n");
    }
    if align {
        output
            .lines()
            .map(str::to_owned)
            .collect::<Vec<_>>()
            .join("\n")
            + if output.is_empty() { "" } else { "\n" }
    } else {
        output
    }
}
