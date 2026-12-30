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
    pub legacy_key: Option<String>,
    pub extra: String,
    pub suffix: String,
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

    /// Keep the first local task row for each resolved README path.
    pub fn remove_duplicate_local_tasks(&mut self, index_root: &Path) -> usize {
        let before = self.lines.len();
        let mut seen = std::collections::HashSet::new();
        self.lines.retain(|line| match line {
            IndexLine::Raw(_) => true,
            IndexLine::Task { task, .. } => {
                let link = task.link.to_string_lossy();
                if link.starts_with("http://") || link.starts_with("https://") {
                    return true;
                }
                let path = index_root.join(&task.link);
                let identity = path
                    .canonicalize()
                    .unwrap_or_else(|_| normalize_path(&path));
                seen.insert(identity)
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
            .map(|link| normalize_path(&link))
            .collect::<std::collections::HashSet<_>>();
        let missing = entries
            .iter()
            .filter(|entry| !existing.contains(&normalize_path(&entry.link())))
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
                legacy_key: None,
                extra: String::new(),
                suffix: String::new(),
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
            self.lines.push(IndexLine::Task {
                raw: task.render(width),
                task: task.clone(),
            });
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

    /// Canonicalize recognized task rows and apply one field width to the
    /// whole index, matching the Python index renderer.
    pub fn format_tasks(&mut self, align: bool) {
        let width = if align {
            self.lines
                .iter()
                .filter_map(|line| match line {
                    IndexLine::Task { task, .. } => Some(task.normalized_fields().join(" ").len()),
                    IndexLine::Raw(_) => None,
                })
                .max()
                .unwrap_or(0)
                .max("eval=diff gcs=32".len())
        } else {
            0
        };
        for line in &mut self.lines {
            if let IndexLine::Task { raw, task } = line {
                *raw = task.render(width);
            } else if let IndexLine::Raw(raw) = line
                && let Some(normalized) = normalize_quest_heading(raw)
            {
                *raw = normalized;
            }
        }
    }
}

fn normalize_path(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => match normalized.components().next_back() {
                Some(Component::Normal(_)) => {
                    normalized.pop();
                }
                Some(Component::RootDir | Component::Prefix(_)) => {}
                Some(Component::ParentDir) | None => normalized.push(component.as_os_str()),
                Some(Component::CurDir) => unreachable!("current directory was removed"),
            },
            other => normalized.push(other.as_os_str()),
        }
    }
    normalized
}

fn normalize_quest_heading(line: &str) -> Option<String> {
    let (level, heading) = if let Some(heading) = line.strip_prefix("## ") {
        ("##", heading)
    } else if let Some(heading) = line.strip_prefix("### ") {
        ("###", heading)
    } else {
        return None;
    };
    let (title_text, comment) = if let Some((title, comment)) = heading.split_once("<!--") {
        let (comment, trailing) = comment.split_once("-->")?;
        if !trailing.trim().is_empty() {
            return None;
        }
        (title, comment)
    } else {
        (heading, "")
    };
    let tokens = comment
        .split_whitespace()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let clean_title = title_text
        .split_whitespace()
        .filter(|word| {
            !word.starts_with("key=")
                && !word.starts_with("tag=")
                && !word.starts_with("lang=")
                && !word.starts_with("active=")
                && !word.starts_with("xpgoal=")
                && !word.starts_with("min=")
                && !word.starts_with("factor=")
                && !word.starts_with('@')
                && !word.starts_with('%')
                && !word.starts_with('=')
                && !word.starts_with('+')
        })
        .collect::<Vec<_>>()
        .join(" ");
    let clean_title = clean_title.trim();
    if clean_title.is_empty() {
        return None;
    }
    let mut key = None;
    let mut skill = None;
    let mut languages = std::collections::BTreeSet::new();
    let mut inactive = false;
    for token in tokens {
        if let Some(value) = token.strip_prefix("key=") {
            key = Some(value.trim_start_matches('@').to_owned());
        } else if token.starts_with('@') && key.is_none() {
            key = Some(token.trim_start_matches('@').to_owned());
        } else if let Some(value) = token.strip_prefix("tag=") {
            skill = value
                .split(',')
                .filter(|value| !value.is_empty())
                .last()
                .map(str::to_owned);
        } else if let Some(value) = token.strip_prefix("lang=") {
            languages.insert(value.to_owned());
        } else if let Some(value) = token.strip_prefix("active=") {
            inactive = !matches!(value.to_ascii_lowercase().as_str(), "true" | "1" | "yes");
        } else if token.starts_with('=') && token.len() > 1 {
            languages.insert(token[1..].to_owned());
        }
    }
    let key = key.unwrap_or_else(|| {
        clean_title
            .to_lowercase()
            .chars()
            .filter_map(|character| {
                if character == ' ' || character == '-' {
                    Some('-')
                } else if character == '_' || character.is_alphanumeric() {
                    Some(character)
                } else {
                    None
                }
            })
            .collect()
    });
    let mut fields = vec![format!("@{key}")];
    if let Some(skill) = skill.filter(|skill| skill != &key) {
        fields.push(format!("tag={skill}"));
    }
    fields.extend(
        languages
            .into_iter()
            .map(|language| format!("lang={language}")),
    );
    if inactive {
        fields.push("active=0".to_owned());
    }
    Some(format!(
        "{level} {clean_title} <!-- {} -->",
        fields.join(" ")
    ))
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
    let line_ending = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut lines = content
        .split_inclusive('\n')
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let mut front_matter = false;
    let mut title_index = None;
    let mut front_matter_end = 0;
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if index == 0 && trimmed == "---" {
            front_matter = true;
            continue;
        }
        if front_matter {
            if matches!(trimmed, "---" | "...") {
                front_matter = false;
                front_matter_end = index + 1;
            }
            continue;
        }
        if trimmed.starts_with("# ") {
            title_index = Some(index);
            break;
        }
    }
    let changed = match title_index {
        Some(index) => {
            let original = lines[index].trim_end_matches(['\r', '\n']);
            let indentation = original.len() - original.trim_start().len();
            let ending = if lines[index].ends_with("\r\n") {
                "\r\n"
            } else if lines[index].ends_with('\n') {
                "\n"
            } else {
                ""
            };
            let replacement = format!("{}# {title}{ending}", &original[..indentation]);
            if lines[index] == replacement {
                false
            } else {
                lines[index] = replacement;
                true
            }
        }
        None => {
            lines.insert(front_matter_end, format!("# {title}{line_ending}"));
            true
        }
    };
    if changed {
        fs::write(path, lines.concat())?;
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
    let link_start = rest.find("](")?;
    let title_start = rest[..link_start].rfind('[')?;
    let title = &rest[title_start + 1..link_start];
    let link_rest = &rest[link_start + 2..];
    let (link, suffix) = link_rest.split_once(')')?;
    if link.is_empty() || title.is_empty() {
        return None;
    }
    let tokens = rest[..title_start]
        .replace('`', " ")
        .split_whitespace()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let legacy_key = tokens.iter().find(|token| token.starts_with('@')).cloned();
    let extra = tokens
        .iter()
        .filter(|token| !token.starts_with('@') && !token.starts_with(':') && !token.contains('='))
        .cloned()
        .collect::<Vec<_>>()
        .join(" ");
    let legacy_eval = tokens
        .iter()
        .find_map(|token| match token.to_ascii_lowercase().as_str() {
            ":self" | ":read" => Some("eval=self".to_owned()),
            ":test" | ":diff" | ":make" => Some("eval=diff".to_owned()),
            _ => None,
        });
    let mut fields = tokens
        .into_iter()
        .filter(|token| token.contains('=') && !token.starts_with('@'))
        .collect::<Vec<_>>();
    let eval = fields
        .iter()
        .position(|token| token.starts_with("eval="))
        .map(|index| fields.remove(index))
        .or(legacy_eval)
        .unwrap_or_else(|| "eval=diff".to_owned());
    fields.insert(0, eval);
    Some(IndexTask {
        checked,
        fields,
        title: title.to_owned(),
        link: link.into(),
        legacy_key,
        extra,
        suffix: suffix.to_owned(),
    })
}

impl IndexTask {
    pub(crate) fn normalized_fields(&self) -> Vec<String> {
        let mut fields = self
            .fields
            .iter()
            .filter(|field| !field.starts_with('@'))
            .cloned()
            .collect::<Vec<_>>();
        if let Some(index) = fields.iter().position(|field| field.starts_with("eval=")) {
            let eval = fields.remove(index);
            let value = eval[5..].to_ascii_lowercase();
            let value = if value == "test" { "diff" } else { &value };
            fields.insert(0, format!("eval={value}"));
        } else {
            fields.insert(0, "eval=diff".to_owned());
        }
        fields
    }

    pub fn render(&self, fields_width: usize) -> String {
        let marker = if self.checked { 'x' } else { ' ' };
        let fields = self.normalized_fields().join(" ");
        let legacy_key = if self.link.to_string_lossy().starts_with("http://")
            || self.link.to_string_lossy().starts_with("https://")
        {
            self.legacy_key
                .as_deref()
                .map(|key| format!("{key} "))
                .unwrap_or_default()
        } else {
            String::new()
        };
        let extra = if self.extra.is_empty() {
            String::new()
        } else {
            format!("{} ", self.extra)
        };
        let link = if self.link.to_string_lossy().starts_with("http://")
            || self.link.to_string_lossy().starts_with("https://")
        {
            self.link.clone()
        } else {
            normalize_path(&self.link)
        };
        format!(
            "- [{marker}] `{legacy_key}{fields:<width$}` {extra}[{}]({}){}",
            self.title,
            link.to_string_lossy(),
            self.suffix,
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
        .map(|task| task.normalized_fields().join(" ").len())
        .max()
        .unwrap_or(0)
        .max(if align { "eval=diff gcs=32".len() } else { 0 })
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
    let tasks = entries
        .iter()
        .map(|entry| IndexTask {
            checked: false,
            fields: vec!["eval=diff".to_owned()],
            title: entry.title.clone(),
            link: entry.link(),
            legacy_key: None,
            extra: String::new(),
            suffix: String::new(),
        })
        .collect::<Vec<_>>();
    let width = aligned_fields_width(&tasks, align);
    let mut output = Vec::new();
    let mut current_source: Option<&str> = None;
    for (entry, task) in entries.iter().zip(&tasks) {
        if current_source != Some(entry.source.as_str()) {
            if !output.is_empty() {
                output.push(String::new());
            }
            let heading = format!("## {}", entry.source);
            output.push(normalize_quest_heading(&heading).unwrap_or(heading));
            current_source = Some(&entry.source);
        }
        output.push(task.render(width));
    }
    if output.is_empty() {
        String::new()
    } else {
        format!("{}\n", output.join("\n"))
    }
}
