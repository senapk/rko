//! Materialização de atividades GitHub referenciadas por um índice.
use std::{
    collections::HashSet,
    fs, io,
    path::{Component, Path, PathBuf},
};

use crate::{
    error::{ErrorKind, TkoError},
    file_io::read_utf8,
    index::parse_task,
    remote::{GitClient, SourceResolver},
    repository::Source,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadItem {
    pub line: usize,
    pub url: String,
    pub folder: PathBuf,
}

fn invalid(message: impl Into<String>) -> TkoError {
    TkoError::new(ErrorKind::InvalidInput, message)
}

fn safe_folder(path: &Path) -> bool {
    path.parent().is_some_and(|p| !p.as_os_str().is_empty())
        && path.file_name().is_some_and(|name| name == "README.md")
        && path
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
}

fn github_folder(url: &str) -> Option<PathBuf> {
    let mut parts = url.strip_prefix("https://github.com/")?.split('/');
    let owner = parts.next()?;
    let repo = parts.next()?;
    if owner.is_empty() || repo.is_empty() || parts.next()? != "blob" || parts.next()?.is_empty() {
        return None;
    }
    let relative = parts.collect::<Vec<_>>().join("/");
    let path = Path::new(&relative);
    safe_folder(path).then(|| path.parent().unwrap().to_owned())
}

fn source_comment(raw: &str) -> Result<Option<&str>, TkoError> {
    let pattern = regex::Regex::new(r"<!--\s*source\s*[=:]\s*(\S+?)\s*-->").unwrap();
    let mut matches = pattern.captures_iter(raw);
    let url = matches
        .next()
        .map(|capture| capture.get(1).unwrap().as_str());
    if matches.next().is_some() {
        return Err(invalid("duplicate source comment"));
    }
    Ok(url)
}

pub fn plan(text: &str, selected: &[PathBuf]) -> Result<Vec<DownloadItem>, TkoError> {
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for (line, raw) in text.lines().enumerate() {
        let Some(task) = parse_task(raw) else {
            continue;
        };
        let link = task.link.to_string_lossy();
        let (url, folder) = if link.starts_with("https://") || link.starts_with("http://") {
            let folder = github_folder(&link)
                .ok_or_else(|| invalid(format!("invalid GitHub task URL: {link}")))?;
            (link.into_owned(), folder)
        } else if let Some(url) = source_comment(raw)? {
            github_folder(url).ok_or_else(|| invalid("invalid GitHub source URL"))?;
            if !safe_folder(&task.link) {
                return Err(invalid("invalid local task link"));
            }
            (url.to_owned(), task.link.parent().unwrap().to_owned())
        } else {
            continue;
        };
        if !selected.is_empty() && !selected.iter().any(|path| path == &folder) {
            continue;
        }
        if !seen.insert(folder.clone()) {
            return Err(invalid("duplicate task destination"));
        }
        items.push(DownloadItem { line, url, folder });
    }
    Ok(items)
}

/// Downloads complete task folders, including assets, and updates provenance links.
pub fn download<C: GitClient>(
    index: &Path,
    selected: &[PathBuf],
    replace: bool,
    resolver: &SourceResolver<C>,
) -> Result<usize, TkoError> {
    let root = index
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()?;
    let text = read_utf8(index)?;
    let items = plan(&text, selected)?;
    let mut lines = text.lines().map(str::to_owned).collect::<Vec<_>>();
    let mut count = 0;
    let comment = regex::Regex::new(r"<!--\s*source\s*[=:]\s*\S+?\s*-->").unwrap();
    for item in items {
        let destination = root.join(&item.folder);
        let mut current = root.clone();
        for part in item.folder.components() {
            current.push(part.as_os_str());
            if fs::symlink_metadata(&current).is_ok_and(|m| m.file_type().is_symlink()) {
                return Err(invalid("symlink in task destination"));
            }
        }
        if destination.exists() {
            if !replace {
                continue;
            }
            if !destination.is_dir() {
                return Err(invalid("task destination is not a directory"));
            }
        }
        let source = resolver
            .resolve_index(&Source::git(&item.url), false)?
            .ok_or_else(|| TkoError::new(ErrorKind::NotFound, "remote README not found"))?;
        let parent = source
            .parent()
            .ok_or_else(|| invalid("invalid remote README"))?;
        let staging = destination.with_extension(format!("tko-stage-{}", std::process::id()));
        let backup = destination.with_extension(format!("tko-backup-{}", std::process::id()));
        if staging.exists() || backup.exists() {
            return Err(invalid("temporary destination already exists"));
        }
        if let Err(error) = copy_folder(parent, &staging) {
            let _ = fs::remove_dir_all(&staging);
            return Err(error.into());
        }
        let replacing = destination.exists();
        if replacing {
            fs::rename(&destination, &backup)?;
        }
        if let Err(error) = fs::rename(&staging, &destination) {
            if replacing {
                let _ = fs::rename(&backup, &destination);
            }
            let _ = fs::remove_dir_all(&staging);
            return Err(error.into());
        }
        if replacing {
            fs::remove_dir_all(&backup)?;
        }
        let raw = &lines[item.line];
        let task = parse_task(raw).ok_or_else(|| invalid("invalid task line"))?;
        let link = item
            .folder
            .join("README.md")
            .to_string_lossy()
            .replace('\\', "/");
        let clean = comment.replace_all(raw, "");
        let mut updated = clean
            .trim_end()
            .replace(&format!("({})", task.link.display()), &format!("({link})"));
        updated.push_str(&format!(" <!-- source={} -->", item.url));
        lines[item.line] = updated;
        count += 1;
        // Persist each completed item so a later failure keeps earlier links usable.
        fs::write(index, format!("{}\n", lines.join("\n")))?;
    }
    Ok(count)
}

pub(crate) fn copy_folder(source: &Path, destination: &Path) -> io::Result<()> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let name = entry.file_name();
        if name == ".git" || name == ".tko" || name == ".cache" {
            continue;
        }
        let kind = entry.file_type()?;
        let target = destination.join(name);
        if kind.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}
