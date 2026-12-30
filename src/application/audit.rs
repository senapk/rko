//! Snapshots of text files, linked to the activity's shared event history.
mod timeline;
mod versions;

pub use timeline::{PreviewMode, Timeline, timeline};
pub use versions::unpack;

use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write},
    path::{Component, Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use base64::{Engine, engine::general_purpose::STANDARD};
use blake2::{Blake2s256, Digest};
use chrono::{SecondsFormat, Utc};
use flate2::{Compression, write::GzEncoder};
use serde::{Deserialize, Serialize};

use crate::history::HistoryEvent;
use crate::{application::workspace::Workspace, repository::Repository, repository::lock_file};

const MAX_FILE_BYTES: u64 = 1024 * 1024;
const FULL_SNAPSHOT_INTERVAL: usize = 10;
const AUDIT_POLL_INTERVAL: Duration = Duration::from_secs(20);

/// Poll materialized task files for each running RKO process. Per-file locks
/// make overlapping monitors safe and allow a process to keep working if
/// another monitor exits.
pub struct AuditMonitor {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl AuditMonitor {
    pub fn start(repository: &Repository, workspace: &Workspace) -> io::Result<Option<Self>> {
        let config = repository.load_config().map_err(io::Error::other)?;
        if !config.profile.audit.enabled {
            return Ok(None);
        }
        let interval = match config.profile.audit.interval_seconds {
            Some(0) => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "audit interval_seconds must be greater than zero",
                ));
            }
            Some(seconds) => Duration::from_secs(seconds),
            None => AUDIT_POLL_INTERVAL,
        };
        let mut tasks = Vec::new();
        for task in workspace
            .catalogs
            .iter()
            .flat_map(|catalog| &catalog.quests)
            .flat_map(|quest| &quest.tasks)
        {
            let folder = if task.external {
                if task.source.is_empty()
                    || task.source.contains(['/', '\\'])
                    || task.key.is_empty()
                    || !Path::new(&task.source)
                        .components()
                        .all(|part| matches!(part, Component::Normal(_)))
                    || !Path::new(&task.key)
                        .components()
                        .all(|part| matches!(part, Component::Normal(_)))
                {
                    continue;
                }
                repository.paths.root_dir.join(&task.source).join(&task.key)
            } else {
                let Some(source) = config.profile.sources.get(&task.source) else {
                    continue;
                };
                if source.r#type != crate::repository::SourceType::Local {
                    continue;
                }
                let index = Path::new(&source.uri);
                let index = if index.is_absolute() {
                    index.to_owned()
                } else {
                    repository.paths.root_dir.join(index)
                };
                index
                    .parent()
                    .unwrap_or(&repository.paths.root_dir)
                    .join(&task.key)
            };
            tasks.push((format!("{}@{}", task.source, task.key), folder));
        }

        let repository = repository.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = Arc::clone(&stop);
        let thread = thread::Builder::new()
            .name("rko-audit-monitor".to_owned())
            .spawn(move || {
                while !thread_stop.load(Ordering::Relaxed) {
                    audit_once(&repository, &tasks, &thread_stop);
                    let mut waited = Duration::ZERO;
                    while waited < interval && !thread_stop.load(Ordering::Relaxed) {
                        let step = Duration::from_millis(250).min(interval - waited);
                        thread::sleep(step);
                        waited += step;
                    }
                }
            })?;
        Ok(Some(Self {
            stop,
            thread: Some(thread),
        }))
    }
}

fn audit_once(repository: &Repository, tasks: &[(String, PathBuf)], stop: &AtomicBool) {
    for (reference, task_path) in tasks {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let Ok(root) = repository.paths.root_dir.canonicalize() else {
            continue;
        };
        let Ok(folder) = task_path.canonicalize() else {
            continue;
        };
        if !folder.starts_with(&root) {
            continue;
        }
        let mut files = Vec::new();
        if folder.is_dir()
            && collect_auditable_files(&folder, &folder, &mut files).is_ok()
            && !files.is_empty()
        {
            let _ = capture(repository, reference, &folder, &files);
        }
    }
}

impl Drop for AuditMonitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn collect_auditable_files(
    root: &Path,
    folder: &Path,
    output: &mut Vec<PathBuf>,
) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let name = entry.file_name();
        let Some(name_text) = name.to_str() else {
            continue;
        };
        if file_type.is_dir() {
            if name_text.starts_with('.')
                || matches!(
                    name_text.to_ascii_lowercase().as_str(),
                    "target" | "node_modules" | "__pycache__"
                )
            {
                continue;
            }
            collect_auditable_files(root, &entry.path(), output)?;
            continue;
        }
        if !file_type.is_file() {
            continue;
        }
        let path = entry.path();
        let relative = path
            .strip_prefix(root)
            .map_err(io::Error::other)?
            .to_owned();
        let extension = path
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if matches!(
            extension.as_str(),
            "exe"
                | "bin"
                | "out"
                | "tmp"
                | "log"
                | "bak"
                | "swp"
                | "last"
                | "auditlog"
                | "lock"
                | "tio"
                | "vpl"
                | "json"
                | "jsonl"
                | "png"
                | "jpg"
                | "jpeg"
                | "gif"
                | "bmp"
                | "pdf"
                | "docx"
                | "xlsx"
                | "pptx"
                | "zip"
                | "gz"
                | "7z"
        ) || name_text.ends_with('~')
            || matches!(
                name_text.to_ascii_lowercase().as_str(),
                "readme.md" | "extra.md" | "audit-runtime.json" | "audit-runtime.lock"
            )
        {
            continue;
        }
        let metadata = entry.metadata()?;
        if metadata.len() > MAX_FILE_BYTES {
            continue;
        }
        let bytes = fs::read(&path)?;
        if bytes.contains(&0) || std::str::from_utf8(&bytes).is_err() {
            continue;
        }
        output.push(relative);
    }
    Ok(())
}

/// Build the timeline from the selected task's per-file snapshot histories.
/// Both terminal and Web views use this path so they expose the same versions.
pub fn task_timeline(repository: &Repository, reference: &str) -> io::Result<Timeline> {
    let history = repository
        .paths
        .task_history_folder("history", reference)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Invalid task reference."))?;
    let files = history.join("files");
    if !files.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "The selected task has no recorded file versions yet.",
        ));
    }
    timeline(&[files])
}

#[derive(Clone)]
struct CachedFile {
    content: String,
    hash: String,
    log_offset: u64,
    timestamp: Option<i64>,
    diffs_since_full: usize,
}

#[derive(Deserialize, Serialize)]
struct Checkpoint {
    schema_version: u8,
    content: String,
    hash: String,
    timestamp: Option<i64>,
    log_offset: u64,
    diffs_since_full: usize,
}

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
    let mut files = BTreeMap::new();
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
        // Validate every requested input before creating history or lock files.
        let _ = read_auditable_text(&file, path)?;
        files.insert(path, file);
    }
    fs::create_dir_all(&snapshots)?;
    let mut changed = Vec::new();
    for (path, _) in &files {
        let mut name = path.file_name().expect("file name").to_os_string();
        name.push(".jsonl");
        let target = snapshots.join(path.with_file_name(name));
        fs::create_dir_all(target.parent().expect("snapshot parent"))?;
        let lock_path = target.with_extension("lock");
        let _lock = lock_file(&lock_path)?;
        // Read the source only after acquiring the per-file history lock. A
        // second process may have observed an older editor state before it
        // waited for this lock.
        let file = task.join(path).canonicalize()?;
        if !file.starts_with(&task) || !file.is_file() {
            return Err(invalid(format!("Invalid file: {}", path.display())));
        }
        let content = read_auditable_text(&file, path)?;
        let hash = format!("{:x}", Blake2s256::digest(content.as_bytes()));
        let checkpoint_path = target.with_extension("json");
        let previous = load_checkpoint(&target, &checkpoint_path)?;
        if previous.hash == hash {
            continue;
        }
        let write_full =
            previous.hash.is_empty() || previous.diffs_since_full >= FULL_SNAPSHOT_INTERVAL;
        let (mode, full_content, ops) = if write_full {
            ("full", Some(encode_full(&content)?), None)
        } else {
            ("diff", None, Some(make_diff(&previous.content, &content)))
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
        file.sync_data()?;
        let log_offset = file.metadata()?.len();
        let checkpoint = CachedFile {
            content: content.clone(),
            hash,
            log_offset,
            timestamp: Some(now.timestamp()),
            diffs_since_full: if write_full {
                0
            } else {
                previous.diffs_since_full + 1
            },
        };
        save_checkpoint(&checkpoint_path, &checkpoint)?;
        changed.push(
            path.to_string_lossy()
                .replace(std::path::MAIN_SEPARATOR, "/"),
        );
    }
    Ok(changed)
}

fn read_auditable_text(file: &Path, relative: &Path) -> io::Result<String> {
    let mut content = String::new();
    File::open(file)?
        .take(MAX_FILE_BYTES + 1)
        .read_to_string(&mut content)?;
    if content.len() as u64 > MAX_FILE_BYTES || content.contains('\0') {
        return Err(invalid(format!(
            "Expected a text file no larger than 1 MiB: {}",
            relative.display()
        )));
    }
    Ok(content)
}

fn load_checkpoint(log_path: &Path, checkpoint_path: &Path) -> io::Result<CachedFile> {
    let log_len = log_path.metadata().map_or_else(
        |error| {
            if error.kind() == io::ErrorKind::NotFound {
                Ok(0)
            } else {
                Err(error)
            }
        },
        |metadata| Ok(metadata.len()),
    )?;

    if let Ok(bytes) = fs::read(checkpoint_path)
        && let Ok(checkpoint) = serde_json::from_slice::<Checkpoint>(&bytes)
        && checkpoint.schema_version == 1
        && checkpoint.log_offset == log_len
        && (checkpoint.hash.is_empty() && checkpoint.content.is_empty()
            || checkpoint.hash
                == format!("{:x}", Blake2s256::digest(checkpoint.content.as_bytes())))
    {
        return Ok(CachedFile {
            content: checkpoint.content,
            hash: checkpoint.hash,
            log_offset: checkpoint.log_offset,
            timestamp: checkpoint.timestamp,
            diffs_since_full: checkpoint.diffs_since_full,
        });
    }

    // A stale checkpoint means a process may have appended a version and
    // stopped before replacing its checkpoint. Discard any incomplete tail,
    // then rebuild once from the journal while holding this file's lock.
    if log_len > 0 {
        truncate_incomplete_tail(log_path)?;
    }
    let log_len = log_path.metadata().map_or(0, |metadata| metadata.len());
    let rebuilt = load_from_journal(log_path, log_len)?;
    save_checkpoint(checkpoint_path, &rebuilt)?;
    Ok(rebuilt)
}

fn load_from_journal(path: &Path, log_offset: u64) -> io::Result<CachedFile> {
    if log_offset == 0 {
        return Ok(CachedFile {
            content: String::new(),
            hash: String::new(),
            log_offset: 0,
            timestamp: None,
            diffs_since_full: 0,
        });
    }
    let versions = versions::read_versions(path)?;
    let Some(last) = versions.last() else {
        return Ok(CachedFile {
            content: String::new(),
            hash: String::new(),
            log_offset,
            timestamp: None,
            diffs_since_full: 0,
        });
    };
    let mut diffs_since_full = 0;
    for (index, line) in BufReader::new(File::open(path)?).lines().enumerate() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let value: serde_json::Value = serde_json::from_str(&line).map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{}:{}: {error}", path.display(), index + 1),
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
        log_offset,
        timestamp: Some(last.timestamp.timestamp()),
        diffs_since_full,
    })
}

fn save_checkpoint(path: &Path, state: &CachedFile) -> io::Result<()> {
    let checkpoint = Checkpoint {
        schema_version: 1,
        content: state.content.clone(),
        hash: state.hash.clone(),
        timestamp: state.timestamp,
        log_offset: state.log_offset,
        diffs_since_full: state.diffs_since_full,
    };
    let mut temporary_name = path.file_name().unwrap_or_default().to_os_string();
    temporary_name.push(format!(".{}.tmp", std::process::id()));
    let temporary = path.with_file_name(temporary_name);
    let bytes = serde_json::to_vec(&checkpoint)?;
    let mut file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(&temporary)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    replace_file(&temporary, path)?;
    Ok(())
}

#[cfg(not(windows))]
fn replace_file(source: &Path, target: &Path) -> io::Result<()> {
    fs::rename(source, target)
}

#[cfg(windows)]
fn replace_file(source: &Path, target: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    };

    let source = source
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect::<Vec<_>>();
    let target = target
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect::<Vec<_>>();
    // SAFETY: both paths are NUL-terminated UTF-16 buffers that stay alive for
    // the duration of the call. The API only replaces the checkpoint file.
    let succeeded = unsafe {
        MoveFileExW(
            source.as_ptr(),
            target.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if succeeded == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn truncate_incomplete_tail(path: &Path) -> io::Result<()> {
    let mut file = OpenOptions::new().read(true).write(true).open(path)?;
    let length = file.metadata()?.len();
    if length == 0 {
        return Ok(());
    }
    file.seek(SeekFrom::End(-1))?;
    let mut last = [0; 1];
    file.read_exact(&mut last)?;
    if last[0] == b'\n' {
        return Ok(());
    }
    let mut position = length;
    let mut buffer = [0; 8192];
    while position > 0 {
        let take = usize::try_from(position.min(buffer.len() as u64)).unwrap_or(buffer.len());
        position -= take as u64;
        file.seek(SeekFrom::Start(position))?;
        file.read_exact(&mut buffer[..take])?;
        if let Some(index) = buffer[..take].iter().rposition(|byte| *byte == b'\n') {
            file.set_len(position + index as u64 + 1)?;
            return Ok(());
        }
    }
    file.set_len(0)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{Catalog, CatalogQuest, CatalogTask, EvalMode};

    fn task_folder(root: &Path, source: &str, task: &str) -> PathBuf {
        let folder = root.join(source).join(task);
        fs::create_dir_all(folder.join("src/py")).unwrap();
        folder
    }

    fn sample_task(source: &str, key: &str) -> CatalogTask {
        CatalogTask {
            source: source.to_owned(),
            key: key.to_owned(),
            title: key.to_owned(),
            quest: String::new(),
            evaluation: EvalMode::Diff,
            external: true,
            origin_url: None,
            downloaded: false,
            available_locally: false,
            xp: 0.0,
            percent: 0.0,
            feedback: false,
            assessment_solo: false,
            minutes: 0,
            execution_versions: 0,
            audit_versions: 0,
        }
    }

    #[test]
    fn audit_cycle_filters_materialized_files_and_ignores_unchanged_content() {
        let fixture = tempfile::tempdir().unwrap();
        let repository = Repository::init(fixture.path()).unwrap();
        let task = task_folder(fixture.path(), "labs", "echo");
        let source = task.join("src/py/draft.py");
        fs::write(&source, "print('one')\n").unwrap();
        fs::write(task.join("README.md"), "instructions\n").unwrap();
        fs::write(task.join("diagram.png"), [0, 1, 2, 3]).unwrap();
        let tasks = vec![("labs@echo".to_owned(), task.clone())];
        let stop = AtomicBool::new(false);

        audit_once(&repository, &tasks, &stop);
        audit_once(&repository, &tasks, &stop);

        let history = repository
            .history_paths("labs@echo")
            .unwrap()
            .1
            .with_file_name("files/src/py/draft.py.jsonl");
        assert_eq!(fs::read_to_string(&history).unwrap().lines().count(), 1);
        let snapshots = repository
            .history_paths("labs@echo")
            .unwrap()
            .1
            .with_file_name("files");
        assert!(!snapshots.join("README.md.jsonl").exists());

        fs::write(&source, "print('two')\n").unwrap();
        audit_once(&repository, &tasks, &stop);
        assert_eq!(fs::read_to_string(&history).unwrap().lines().count(), 2);
    }

    #[test]
    fn monitor_starts_polling_and_drop_stops_it() {
        let fixture = tempfile::tempdir().unwrap();
        let repository = Repository::init(fixture.path()).unwrap();
        let task = task_folder(fixture.path(), "labs", "monitor");
        fs::write(task.join("src/py/draft.py"), "print('monitored')\n").unwrap();
        let workspace = Workspace {
            catalogs: vec![Catalog {
                quests: vec![CatalogQuest {
                    source: "labs".to_owned(),
                    key: "intro".to_owned(),
                    title: "Intro".to_owned(),
                    skill: None,
                    xp_goal: 0.0,
                    active: true,
                    languages: vec!["py".to_owned()],
                    tasks: vec![sample_task("labs", "monitor")],
                }],
            }],
        };

        let mut config = repository.load_config().unwrap();
        config.profile.audit.enabled = true;
        config.profile.audit.interval_seconds = Some(1);
        repository.save_config(&config).unwrap();
        let started = std::time::Instant::now();
        let monitor = AuditMonitor::start(&repository, &workspace)
            .unwrap()
            .unwrap();
        let history = repository
            .history_paths("labs@monitor")
            .unwrap()
            .1
            .with_file_name("files/src/py/draft.py.jsonl");
        for _ in 0..100 {
            if history.is_file() {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(
            history.is_file(),
            "the monitor did not capture its first scan"
        );
        drop(monitor);
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn monitor_does_not_start_when_audit_is_disabled() {
        let fixture = tempfile::tempdir().unwrap();
        let repository = Repository::init(fixture.path()).unwrap();
        let workspace = Workspace {
            catalogs: Vec::new(),
        };

        assert!(
            AuditMonitor::start(&repository, &workspace)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn stale_checkpoint_rebuilds_after_journal_append() {
        let fixture = tempfile::tempdir().unwrap();
        let repository = Repository::init(fixture.path()).unwrap();
        let task = task_folder(fixture.path(), "labs", "checkpoint");
        let solution = task.join("src/py/draft.py");
        let reference = "labs@checkpoint";
        fs::write(&solution, "version one\n").unwrap();
        capture(&repository, reference, &task, &["src/py/draft.py".into()]).unwrap();

        let journal = repository
            .history_paths(reference)
            .unwrap()
            .1
            .with_file_name("files/src/py/draft.py.jsonl");
        let checkpoint = journal.with_extension("json");
        let previous_checkpoint = fs::read(&checkpoint).unwrap();
        let next_content = "version two\n";
        let next_hash = format!("{:x}", Blake2s256::digest(next_content.as_bytes()));
        let encoded = encode_full(next_content).unwrap();
        let mut line = serde_json::to_vec(&Snapshot {
            ts: Utc::now().timestamp(),
            hash: &next_hash,
            source: "audit",
            mode: "full",
            content: Some(&encoded),
            ops: None,
        })
        .unwrap();
        line.push(b'\n');
        OpenOptions::new()
            .append(true)
            .open(&journal)
            .unwrap()
            .write_all(&line)
            .unwrap();
        fs::write(&solution, next_content).unwrap();

        assert_eq!(
            capture(&repository, reference, &task, &["src/py/draft.py".into()]).unwrap(),
            Vec::<String>::new()
        );
        let state: Checkpoint = serde_json::from_slice(&fs::read(&checkpoint).unwrap()).unwrap();
        assert_eq!(state.content, next_content);
        assert_eq!(state.hash, next_hash);
        assert_eq!(state.log_offset, journal.metadata().unwrap().len());
        assert_ne!(fs::read(&checkpoint).unwrap(), previous_checkpoint);
        assert_eq!(fs::read_to_string(journal).unwrap().lines().count(), 2);
    }

    #[test]
    fn invalid_checkpoint_rebuilds_from_journal_without_duplicate_version() {
        let fixture = tempfile::tempdir().unwrap();
        let repository = Repository::init(fixture.path()).unwrap();
        let task = task_folder(fixture.path(), "labs", "invalid-checkpoint");
        let solution = task.join("src/py/draft.py");
        let reference = "labs@invalid-checkpoint";
        fs::write(&solution, "stable version\n").unwrap();
        capture(&repository, reference, &task, &["src/py/draft.py".into()]).unwrap();

        let journal = repository
            .history_paths(reference)
            .unwrap()
            .1
            .with_file_name("files/src/py/draft.py.jsonl");
        let checkpoint = journal.with_extension("json");
        fs::write(&checkpoint, "{not valid json").unwrap();

        assert!(
            capture(&repository, reference, &task, &["src/py/draft.py".into()])
                .unwrap()
                .is_empty()
        );
        let state: Checkpoint = serde_json::from_slice(&fs::read(&checkpoint).unwrap()).unwrap();
        assert_eq!(state.content, "stable version\n");
        assert_eq!(state.log_offset, journal.metadata().unwrap().len());
        assert_eq!(fs::read_to_string(journal).unwrap().lines().count(), 1);
    }

    #[test]
    fn incomplete_journal_tail_is_removed_during_recovery() {
        let fixture = tempfile::tempdir().unwrap();
        let repository = Repository::init(fixture.path()).unwrap();
        let task = task_folder(fixture.path(), "labs", "tail");
        let solution = task.join("src/py/draft.py");
        let reference = "labs@tail";
        fs::write(&solution, "stable\n").unwrap();
        capture(&repository, reference, &task, &["src/py/draft.py".into()]).unwrap();

        let journal = repository
            .history_paths(reference)
            .unwrap()
            .1
            .with_file_name("files/src/py/draft.py.jsonl");
        let mut file = OpenOptions::new().append(true).open(&journal).unwrap();
        file.write_all(b"{incomplete").unwrap();
        file.sync_all().unwrap();

        assert!(
            capture(&repository, reference, &task, &["src/py/draft.py".into()])
                .unwrap()
                .is_empty()
        );
        let text = fs::read_to_string(&journal).unwrap();
        assert_eq!(text.lines().count(), 1);
        assert!(text.ends_with('\n'));
        let checkpoint: Checkpoint =
            serde_json::from_slice(&fs::read(journal.with_extension("json")).unwrap()).unwrap();
        assert_eq!(checkpoint.log_offset, journal.metadata().unwrap().len());
    }
}
