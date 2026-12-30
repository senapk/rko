use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::Serialize;

use crate::{
    error::{ErrorKind, TkoError},
    file_io::read_utf8,
    index::{IndexDocument, IndexLine, discover_sources},
    loader,
};

#[derive(Debug, Clone)]
pub struct IndexBuildOptions {
    pub index: PathBuf,
    pub sources: Vec<PathBuf>,
    pub remove_missing: bool,
    pub align: bool,
    pub save_titles: bool,
    pub load_titles: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IndexBuildReport {
    pub removed: usize,
    pub added: usize,
    pub title_changes: usize,
    pub warnings: Vec<String>,
    pub changed: bool,
}

pub fn build_index(options: &IndexBuildOptions) -> Result<IndexBuildReport, TkoError> {
    let index = options
        .index
        .canonicalize()
        .unwrap_or_else(|_| options.index.clone());
    let root = index.parent().unwrap_or_else(|| Path::new("."));
    let mut sources = Vec::with_capacity(options.sources.len());
    for source in &options.sources {
        let source = if source.is_absolute() {
            source.clone()
        } else {
            root.join(source)
        };
        if !source.is_dir() {
            return Err(TkoError::new(
                ErrorKind::InvalidInput,
                format!("source directory not found: {}", source.display()),
            ));
        }
        let label = source
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| {
                TkoError::new(
                    ErrorKind::InvalidInput,
                    "source directory has no valid name",
                )
            })?;
        sources.push((label.to_owned(), source));
    }
    if sources.is_empty() {
        return Err(TkoError::new(
            ErrorKind::InvalidInput,
            "at least one source is required",
        ));
    }

    let original = if index.is_file() {
        read_utf8(&index).map_err(io_error)?
    } else {
        String::new()
    };
    let mut document = IndexDocument::parse(&original);
    let removed_missing = if options.remove_missing {
        document.remove_missing_local_tasks(root)
    } else {
        0
    };
    let title_changes = document
        .sync_titles(root, options.save_titles, options.load_titles)
        .map_err(io_error)?;
    // Python emits eval/test warnings before the merger removes duplicates or
    // adds newly discovered rows.
    let warnings = test_type_warnings(&document, root);
    let removed_duplicates = document.remove_duplicate_local_tasks(root);
    let removed = removed_missing + removed_duplicates;
    let entries = discover_sources(sources).map_err(io_error)?;
    let added = document.merge_discovered(&entries, options.align);
    document.format_tasks(options.align);
    let rendered = document.to_text();
    let changed = rendered != original || title_changes > 0;
    if changed {
        write_utf8_atomic(&index, &rendered).map_err(io_error)?;
    }
    Ok(IndexBuildReport {
        removed,
        added,
        title_changes,
        warnings,
        changed,
    })
}

fn test_type_warnings(document: &IndexDocument, index_root: &Path) -> Vec<String> {
    let mut warnings = Vec::new();
    for line in &document.lines {
        let IndexLine::Task { task, .. } = line else {
            continue;
        };
        let fields = task.normalized_fields();
        let Some(eval) = fields.iter().find_map(|field| field.strip_prefix("eval=")) else {
            continue;
        };
        if eval != "self" && eval != "diff" {
            continue;
        }
        let link = task.link.to_string_lossy();
        let folder = if link.starts_with("http://") || link.starts_with("https://") {
            let Some(key) = task.legacy_key.as_deref() else {
                continue;
            };
            index_root.join(key.trim_start_matches('@'))
        } else {
            index_root
                .join(&task.link)
                .parent()
                .unwrap_or(index_root)
                .to_owned()
        };
        if !folder.is_dir() {
            continue;
        }
        let has_tests = loader::sources(&folder).is_ok_and(|sources| {
            sources.into_iter().any(|source| {
                loader::parse_source(&source, loader::DEFAULT_DIRECTORY_PATTERN)
                    .is_ok_and(|cases| !cases.is_empty())
            })
        });
        if eval == "self" && has_tests {
            warnings.push(format!(
                "Task '{}' ({}) uses eval=self but has tests.",
                task_key(task),
                task.title
            ));
        } else if eval == "diff" && !has_tests {
            warnings.push(format!(
                "Task '{}' ({}) uses eval=diff but has no tests.",
                task_key(task),
                task.title
            ));
        }
    }
    warnings
}

fn task_key(task: &crate::index::IndexTask) -> String {
    let link = task.link.to_string_lossy();
    if link.starts_with("http://") || link.starts_with("https://") {
        return task
            .legacy_key
            .as_deref()
            .unwrap_or(task.title.as_str())
            .trim_start_matches('@')
            .to_owned();
    }
    task.link
        .parent()
        .map(|path| {
            path.to_string_lossy()
                .replace('\\', "/")
                .trim_start_matches("./")
                .to_owned()
        })
        .unwrap_or_else(|| task.title.clone())
}

fn write_utf8_atomic(path: &Path, content: &str) -> io::Result<()> {
    let temporary = path.with_extension("tko-index.tmp");
    fs::write(&temporary, content.as_bytes())?;
    fs::rename(temporary, path)
}

fn io_error(error: io::Error) -> TkoError {
    TkoError::new(ErrorKind::InvalidInput, error.to_string())
}
