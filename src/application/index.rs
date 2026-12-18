use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::Serialize;

use crate::{
    error::{ErrorKind, TkoError},
    file_io::read_utf8,
    index::{IndexDocument, discover_sources},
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
    let removed = if options.remove_missing {
        document.remove_missing_local_tasks(root)
    } else {
        0
    };
    let entries = discover_sources(sources).map_err(io_error)?;
    let added = document.merge_discovered(&entries, options.align);
    let title_changes = document
        .sync_titles(root, options.save_titles, options.load_titles)
        .map_err(io_error)?;
    let rendered = document.to_text();
    let changed = rendered != original || title_changes > 0;
    if changed {
        write_utf8_atomic(&index, &rendered).map_err(io_error)?;
    }
    Ok(IndexBuildReport {
        removed,
        added,
        title_changes,
        changed,
    })
}

fn write_utf8_atomic(path: &Path, content: &str) -> io::Result<()> {
    let temporary = path.with_extension("tko-index.tmp");
    fs::write(&temporary, content.as_bytes())?;
    fs::rename(temporary, path)
}

fn io_error(error: io::Error) -> TkoError {
    TkoError::new(ErrorKind::InvalidInput, error.to_string())
}
