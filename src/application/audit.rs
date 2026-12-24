//! Snapshots of text files, linked to the activity's shared event history.
mod timeline;
mod versions;

pub use timeline::{PreviewMode, timeline};
pub use versions::unpack;

use std::{
    collections::{BTreeMap, HashMap},
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, Read, Write},
    path::{Component, Path, PathBuf},
    sync::{Mutex, OnceLock},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use blake2::{Blake2s256, Digest};
use chrono::{SecondsFormat, Utc};
use flate2::{Compression, write::GzEncoder};
use serde::{Deserialize, Serialize};

use crate::history::HistoryEvent;
use crate::repository::{Repository, lock_file};

const MAX_FILE_BYTES: u64 = 1024 * 1024;
const FULL_SNAPSHOT_INTERVAL: usize = 10;

#[derive(Clone)]
struct CachedFile {
    content: String,
    hash: String,
    file_len: u64,
    diffs_since_full: usize,
}

static FILE_CACHE: OnceLock<Mutex<HashMap<PathBuf, CachedFile>>> = OnceLock::new();

#[derive(Deserialize)]
struct PreviousSnapshot {
    hash: String,
}

#[derive(Serialize)]
struct Snapshot<'a> {
    ts: i64,
    hash: &'a str,
    source: &'static str,
    mode: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    content: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ops: Option<Vec<DiffOperation>>,
}

#[derive(Serialize)]
struct DiffOperation {
    tag: &'static str,
    a1: usize,
    a2: usize,
    text: String,
}

/// Capture paths relative to a local task folder and return the changed paths.
pub fn capture(
    repository: &Repository,
    reference: &str,
    task_folder: &Path,
    paths: &[PathBuf],
) -> io::Result<Vec<String>> {
    let now = Utc::now();
    let changed = store_snapshots(repository, reference, task_folder, paths, "audit", now)?;
    if !changed.is_empty() {
        repository.append_history(
            reference,
            &serde_json::json!({
                "schema_version": 1,
                "timestamp": now.to_rfc3339_opts(SecondsFormat::Millis, true),
                "type": "audit",
                "reference": reference,
                "files": changed,
            }),
        )?;
    }
    Ok(changed)
}

/// Record a Tester event and keep the version of its solution alongside audit versions.
pub fn record_execution(
    repository: &Repository,
    reference: &str,
    task_folder: &Path,
    solution: &Path,
    event: &impl Serialize,
) -> io::Result<PathBuf> {
    let mut event = serde_json::to_value(event)?;
    if let (Ok(task), Ok(file)) = (task_folder.canonicalize(), solution.canonicalize())
        && let Ok(relative) = file.strip_prefix(task)
    {
        let now = event["timestamp"]
            .as_str()
            .and_then(|value| chrono::DateTime::parse_from_rfc3339(value).ok())
            .map_or_else(Utc::now, |value| value.with_timezone(&Utc));
        match store_snapshots(
            repository,
            reference,
            task_folder,
            &[relative.to_owned()],
            "execution",
            now,
        ) {
            Ok(changed) => {
                event["files"] = serde_json::json!(changed);
            }
            Err(error) => event["snapshot_error"] = serde_json::json!(error.to_string()),
        }
    }
    repository.append_history(reference, &event)
}

/// Count changed file snapshots by the operation that created them.
/// Older snapshots have no source field, so their timestamp and file path are
/// matched against the corresponding execution or audit event.
pub fn file_version_counts(
    repository: &Repository,
    reference: &str,
    events: &[HistoryEvent],
) -> io::Result<(u64, u64)> {
    let Some(history) = repository.paths.task_history_folder("history", reference) else {
        return Err(invalid("Invalid task reference."));
    };
    if !history.is_dir() {
        return Ok((0, 0));
    }

    let mut legacy_sources = BTreeMap::<(i64, String), Vec<&'static str>>::new();
    for event in events {
        let source = match event.kind() {
            "execution" => "execution",
            "audit" => "audit",
            _ => continue,
        };
        let Some(timestamp) = chrono::DateTime::parse_from_rfc3339(&event.timestamp)
            .ok()
            .map(|timestamp| timestamp.timestamp())
        else {
            continue;
        };
        let Some(files) = event
            .payload
            .get("files")
            .and_then(serde_json::Value::as_array)
        else {
            continue;
        };
        for file in files.iter().filter_map(serde_json::Value::as_str) {
            legacy_sources
                .entry((timestamp, file.replace('\\', "/")))
                .or_default()
                .push(source);
        }
    }

    let files = history.join("files");
    let snapshots_root = if files.is_dir() { files } else { history };
    let mut snapshots = Vec::new();
    collect_version_files(&snapshots_root, &mut snapshots)?;
    let mut executions = 0;
    let mut audits = 0;
    for path in snapshots {
        let relative = snapshot_file_reference(&snapshots_root, &path)?;
        for line in BufReader::new(File::open(&path)?).lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            let value: serde_json::Value = serde_json::from_str(&line).map_err(|error| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("{}: {error}", path.display()),
                )
            })?;
            let source = value
                .get("source")
                .and_then(serde_json::Value::as_str)
                .or_else(|| {
                    let timestamp = value.get("ts")?.as_i64()?;
                    legacy_sources
                        .get_mut(&(timestamp, relative.clone()))
                        .and_then(|sources| sources.pop())
                });
            match source {
                Some("execution") => executions += 1,
                Some("audit") => audits += 1,
                _ => {}
            }
        }
    }
    Ok((executions, audits))
}

fn collect_version_files(folder: &Path, output: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            continue;
        }
        let name = entry.file_name();
        if kind.is_dir() {
            if name != "events" {
                collect_version_files(&entry.path(), output)?;
            }
        } else if kind.is_file()
            && entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "jsonl")
            && name != "events.jsonl"
            && name != "track.jsonl"
        {
            output.push(entry.path());
        }
    }
    Ok(())
}

fn snapshot_file_reference(root: &Path, path: &Path) -> io::Result<String> {
    let relative = path.strip_prefix(root).map_err(io::Error::other)?;
    let mut components = relative
        .components()
        .filter_map(|component| component.as_os_str().to_str())
        .collect::<Vec<_>>();
    let Some(filename) = components.last_mut() else {
        return Err(invalid("Invalid snapshot path."));
    };
    *filename = filename
        .strip_suffix(".jsonl")
        .ok_or_else(|| invalid("Invalid snapshot file name."))?;
    Ok(components.join("/"))
}

fn store_snapshots(
    repository: &Repository,
    reference: &str,
    task_folder: &Path,
    paths: &[PathBuf],
    source: &'static str,
    now: chrono::DateTime<Utc>,
) -> io::Result<Vec<String>> {
    let root = repository.paths.root_dir.canonicalize()?;
    let task = task_folder.canonicalize()?;
    if !task.starts_with(&root) {
        return Err(invalid("Task is outside the repository."));
    }
    let (_, events) = repository.history_paths(reference)?;
    let snapshots = events.with_file_name("files");
    let mut contents = BTreeMap::new();
    for path in paths {
        if path.as_os_str().is_empty()
            || !path.components().all(|part| {
                matches!(part, Component::Normal(name)
                    if !matches!(name.to_str(), Some(".git" | ".tko" | ".cache")))
            })
        {
            return Err(invalid("Use paths relative to the task."));
        }
        let file = task.join(path).canonicalize()?;
        if !file.starts_with(&task) || !file.is_file() {
            return Err(invalid(format!("Invalid file: {}", path.display())));
        }
        let mut content = String::new();
        File::open(&file)?
            .take(MAX_FILE_BYTES + 1)
            .read_to_string(&mut content)?;
        if content.len() as u64 > MAX_FILE_BYTES || content.contains('\0') {
            return Err(invalid(format!(
                "Expected a text file no larger than 1 MiB: {}",
                path.display()
            )));
        }
        contents.insert(path, content);
    }
    fs::create_dir_all(&snapshots)?;
    let _lock = lock_file(&snapshots.join("watcher.lock"))?;
    let cache = FILE_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut cache = cache
        .lock()
        .map_err(|_| io::Error::other("Snapshot cache is unavailable."))?;
    let mut pending = Vec::new();
    for (path, content) in &contents {
        let mut name = path.file_name().expect("file name").to_os_string();
        name.push(".jsonl");
        let target = snapshots.join(path.with_file_name(name));
        let hash = format!("{:x}", Blake2s256::digest(content.as_bytes()));
        let current_len = target.metadata().map_or(0, |metadata| metadata.len());
        let is_current = cache
            .get(&target)
            .is_some_and(|entry| entry.file_len == current_len);
        if !is_current {
            cache.insert(target.clone(), load_cached_file(&target)?);
        }
        if cache.get(&target).map(|entry| entry.hash.as_str()) != Some(hash.as_str()) {
            pending.push((path, content, target, hash));
        }
    }
    let mut changed = Vec::new();
    for (path, content, target, hash) in pending {
        fs::create_dir_all(target.parent().expect("snapshot parent"))?;
        let previous = cache.get(&target).cloned();
        let write_full = previous.as_ref().is_none_or(|entry| {
            entry.hash.is_empty() || entry.diffs_since_full >= FULL_SNAPSHOT_INTERVAL
        });
        let (mode, full_content, ops) = if write_full {
            ("full", Some(encode_full(content)?), None)
        } else {
            let previous = previous.as_ref().expect("non-full has a previous version");
            ("diff", None, Some(make_diff(&previous.content, content)))
        };
        let mut line = serde_json::to_vec(&Snapshot {
            ts: now.timestamp(),
            hash: &hash,
            source,
            mode,
            content: full_content.as_deref(),
            ops,
        })?;
        line.push(b'\n');
        let mut file = OpenOptions::new().create(true).append(true).open(&target)?;
        file.write_all(&line)?;
        let file_len = file.metadata()?.len();
        cache.insert(
            target,
            CachedFile {
                content: content.clone(),
                hash,
                file_len,
                diffs_since_full: if write_full {
                    0
                } else {
                    previous
                        .expect("delta has previous version")
                        .diffs_since_full
                        + 1
                },
            },
        );
        changed.push(
            path.to_string_lossy()
                .replace(std::path::MAIN_SEPARATOR, "/"),
        );
    }
    Ok(changed)
}

fn load_cached_file(path: &Path) -> io::Result<CachedFile> {
    let metadata = match path.metadata() {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(CachedFile {
                content: String::new(),
                hash: String::new(),
                file_len: 0,
                diffs_since_full: 0,
            });
        }
        Err(error) => return Err(error),
    };
    let versions = versions::read_versions(path)?;
    let Some(last) = versions.last() else {
        return Ok(CachedFile {
            content: String::new(),
            hash: String::new(),
            file_len: metadata.len(),
            diffs_since_full: 0,
        });
    };
    let mut diffs_since_full = 0;
    for line in BufReader::new(File::open(path)?).lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let value: serde_json::Value = serde_json::from_str(&line).map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{}: {error}", path.display()),
            )
        })?;
        if value.get("mode").and_then(serde_json::Value::as_str) == Some("full") {
            diffs_since_full = 0;
        } else {
            diffs_since_full += 1;
        }
    }
    Ok(CachedFile {
        content: last.content.clone(),
        hash: last_hash(path)?.unwrap_or_default(),
        file_len: metadata.len(),
        diffs_since_full,
    })
}

fn make_diff(previous: &str, current: &str) -> Vec<DiffOperation> {
    let old = lines_with_endings(previous);
    let new = lines_with_endings(current);
    const MAX_LCS_CELLS: usize = 2_000_000;
    if old
        .len()
        .saturating_add(1)
        .saturating_mul(new.len().saturating_add(1))
        <= MAX_LCS_CELLS
    {
        return lcs_diff(&old, &new);
    }
    prefix_suffix_diff(&old, &new)
}

fn lcs_diff(old: &[&str], new: &[&str]) -> Vec<DiffOperation> {
    let width = new.len() + 1;
    let mut lcs = vec![0_u32; (old.len() + 1) * width];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            let value = if old[i] == new[j] {
                lcs[(i + 1) * width + j + 1] + 1
            } else {
                lcs[(i + 1) * width + j].max(lcs[i * width + j + 1])
            };
            lcs[i * width + j] = value;
        }
    }
    let (mut i, mut j, mut old_start, mut new_start) = (0, 0, 0, 0);
    let mut operations = Vec::new();
    while i < old.len() && j < new.len() {
        if old[i] == new[j] {
            push_diff(&mut operations, old_start, i, new_start, j, new);
            i += 1;
            j += 1;
            old_start = i;
            new_start = j;
        } else if lcs[(i + 1) * width + j] >= lcs[i * width + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    push_diff(
        &mut operations,
        old_start,
        old.len(),
        new_start,
        new.len(),
        new,
    );
    operations
}

fn push_diff(
    output: &mut Vec<DiffOperation>,
    old_start: usize,
    old_end: usize,
    new_start: usize,
    new_end: usize,
    new: &[&str],
) {
    if old_start == old_end && new_start == new_end {
        return;
    }
    let tag = match (old_start == old_end, new_start == new_end) {
        (true, false) => "insert",
        (false, true) => "delete",
        _ => "replace",
    };
    output.push(DiffOperation {
        tag,
        a1: old_start,
        a2: old_end,
        text: new[new_start..new_end].concat(),
    });
}

fn prefix_suffix_diff(old: &[&str], new: &[&str]) -> Vec<DiffOperation> {
    let mut prefix = 0;
    while prefix < old.len() && prefix < new.len() && old[prefix] == new[prefix] {
        prefix += 1;
    }
    let mut suffix = 0;
    while suffix < old.len() - prefix
        && suffix < new.len() - prefix
        && old[old.len() - 1 - suffix] == new[new.len() - 1 - suffix]
    {
        suffix += 1;
    }
    let old_end = old.len() - suffix;
    let new_end = new.len() - suffix;
    let mut result = Vec::new();
    push_diff(&mut result, prefix, old_end, prefix, new_end, new);
    result
}

fn encode_full(content: &str) -> io::Result<String> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(content.as_bytes())?;
    Ok(STANDARD.encode(encoder.finish()?))
}

fn lines_with_endings(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    for (index, ch) in text.char_indices() {
        if ch == '\n' {
            let end = index + ch.len_utf8();
            lines.push(&text[start..end]);
            start = end;
        }
    }
    if start < text.len() {
        lines.push(&text[start..]);
    }
    lines
}

fn last_hash(path: &Path) -> io::Result<Option<String>> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut hash = None;
    for (index, line) in BufReader::new(file).lines().enumerate() {
        let snapshot: PreviousSnapshot = serde_json::from_str(&line?).map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{}:{}: {error}", path.display(), index + 1),
            )
        })?;
        hash = Some(snapshot.hash);
    }
    Ok(hash)
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}
