//! Snapshots of text files, linked to the activity's shared event history.
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, Read, Write},
    path::{Component, Path, PathBuf},
};

use blake2::{Blake2s256, Digest};
use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};

use crate::repository::{Repository, lock_file};

const MAX_FILE_BYTES: u64 = 1024 * 1024;

#[derive(Deserialize)]
struct PreviousSnapshot {
    hash: String,
}

#[derive(Serialize)]
struct Snapshot<'a> {
    ts: i64,
    hash: &'a str,
    mode: &'static str,
    content: &'a str,
}

/// Capture paths relative to a local task folder and return the changed paths.
pub fn capture(
    repository: &Repository,
    reference: &str,
    task_folder: &Path,
    paths: &[PathBuf],
) -> io::Result<Vec<String>> {
    let now = Utc::now();
    let changed = store_snapshots(repository, reference, task_folder, paths, now)?;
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
            now,
        ) {
            Ok(_) => {
                event["files"] = serde_json::json!([relative
                    .to_string_lossy()
                    .replace(std::path::MAIN_SEPARATOR, "/")]);
            }
            Err(error) => event["snapshot_error"] = serde_json::json!(error.to_string()),
        }
    }
    repository.append_history(reference, &event)
}

fn store_snapshots(
    repository: &Repository,
    reference: &str,
    task_folder: &Path,
    paths: &[PathBuf],
    now: chrono::DateTime<Utc>,
) -> io::Result<Vec<String>> {
    let root = repository.paths.root_dir.canonicalize()?;
    let task = task_folder.canonicalize()?;
    if !task.starts_with(&root) {
        return Err(invalid("Atividade fora do repositório."));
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
            return Err(invalid("Use caminhos relativos à atividade."));
        }
        let file = task.join(path).canonicalize()?;
        if !file.starts_with(&task) || !file.is_file() {
            return Err(invalid(format!("Arquivo inválido: {}", path.display())));
        }
        let mut content = String::new();
        File::open(&file)?
            .take(MAX_FILE_BYTES + 1)
            .read_to_string(&mut content)?;
        if content.len() as u64 > MAX_FILE_BYTES || content.contains('\0') {
            return Err(invalid(format!(
                "Esperado arquivo de texto de até 1 MiB: {}",
                path.display()
            )));
        }
        contents.insert(path, content);
    }
    fs::create_dir_all(&snapshots)?;
    let _lock = lock_file(&snapshots.join("watcher.lock"))?;
    let mut pending = Vec::new();
    for (path, content) in &contents {
        let mut name = path.file_name().expect("file name").to_os_string();
        name.push(".jsonl");
        let target = snapshots.join(path.with_file_name(name));
        let hash = format!("{:x}", Blake2s256::digest(content.as_bytes()));
        if last_hash(&target)?.as_deref() != Some(hash.as_str()) {
            pending.push((path, content, target, hash));
        }
    }
    let mut changed = Vec::new();
    for (path, content, target, hash) in pending {
        fs::create_dir_all(target.parent().expect("snapshot parent"))?;
        let mut line = serde_json::to_vec(&Snapshot {
            ts: now.timestamp(),
            hash: &hash,
            mode: "full",
            content,
        })?;
        line.push(b'\n');
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(target)?
            .write_all(&line)?;
        changed.push(
            path.to_string_lossy()
                .replace(std::path::MAIN_SEPARATOR, "/"),
        );
    }
    Ok(changed)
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
