//! Localização e ciclo de vida mínimo de um repositório TKO.
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use chrono::{DateTime, NaiveDateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};

use crate::{
    file_io::read_utf8,
    history::{HistoryEvent, HistorySource},
};

pub const CONFIG_FOLDER: &str = ".tko";
pub const CONFIG_FILE: &str = "repository.toml";
pub const LEGACY_CONFIG_FILE: &str = "repository.yaml";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceType {
    #[default]
    Local,
    Git,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Source {
    pub uri: String,
    #[serde(default)]
    pub writeable: bool,
    #[serde(default)]
    pub r#type: SourceType,
}

impl<'de> Deserialize<'de> for Source {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct SourceData {
            uri: String,
            #[serde(default)]
            writeable: bool,
            #[serde(rename = "type")]
            source_type: Option<SourceType>,
        }

        let data = SourceData::deserialize(deserializer)?;
        let source_type = data.source_type.unwrap_or_else(|| {
            if is_github_blob_uri(&data.uri) {
                SourceType::Git
            } else {
                SourceType::Local
            }
        });
        Ok(Self {
            uri: data.uri,
            writeable: data.writeable,
            r#type: source_type,
        })
    }
}

fn is_github_blob_uri(uri: &str) -> bool {
    let Some(rest) = uri.strip_prefix("https://github.com/") else {
        return false;
    };
    let mut parts = rest.split('/');
    !parts.next().unwrap_or_default().is_empty()
        && !parts.next().unwrap_or_default().is_empty()
        && parts.next() == Some("blob")
        && parts.next().is_some_and(|branch| !branch.is_empty())
        && parts.any(|part| !part.is_empty())
}

impl Source {
    pub fn local(uri: impl Into<String>, writeable: bool) -> Self {
        Self {
            uri: uri.into(),
            writeable,
            r#type: SourceType::Local,
        }
    }

    pub fn git(uri: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            writeable: false,
            r#type: SourceType::Git,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepositoryProfile {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub language: String,
    #[serde(default = "default_authoring_source")]
    pub authoring_source: String,
    #[serde(default = "default_sources")]
    pub sources: BTreeMap<String, Source>,
    #[serde(default)]
    pub audit: AuditSettings,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditSettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub interval_seconds: Option<u64>,
}

fn default_authoring_source() -> String {
    "labs".to_owned()
}

fn default_sources() -> BTreeMap<String, Source> {
    BTreeMap::from([("labs".to_owned(), Source::local("README.md", true))])
}

impl Default for RepositoryProfile {
    fn default() -> Self {
        Self {
            authoring_source: default_authoring_source(),
            name: String::new(),
            language: String::new(),
            sources: default_sources(),
            audit: AuditSettings::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RepositoryConfig {
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default)]
    pub profile: RepositoryProfile,
    #[serde(default)]
    pub link: Option<ProfileLink>,
    /// Preserve Python TKO's local preferences/state tables and future config.
    #[serde(flatten)]
    pub extra: BTreeMap<String, toml::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileLink {
    pub uri: String,
    #[serde(default = "default_profile_refresh_minutes")]
    pub refresh_minutes: u64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub updated_at: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub revision: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub content_hash: String,
}

fn default_profile_refresh_minutes() -> u64 {
    60
}

fn default_version() -> String {
    "0.3".to_owned()
}

impl Default for RepositoryConfig {
    fn default() -> Self {
        Self {
            version: default_version(),
            profile: RepositoryProfile::default(),
            link: None,
            extra: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositoryPaths {
    pub root_dir: PathBuf,
}

impl RepositoryPaths {
    pub fn new(root_dir: PathBuf) -> Self {
        Self { root_dir }
    }
    pub fn config_folder(&self) -> PathBuf {
        self.root_dir.join(CONFIG_FOLDER)
    }
    pub fn config_file(&self) -> PathBuf {
        self.config_folder().join(CONFIG_FILE)
    }
    pub fn legacy_config_file(&self) -> PathBuf {
        self.config_folder().join(LEGACY_CONFIG_FILE)
    }
    pub fn track_folder(&self) -> PathBuf {
        self.config_folder().join("track")
    }
    pub fn audit_folder(&self) -> PathBuf {
        self.config_folder().join("audit")
    }
    pub fn history_folder(&self) -> PathBuf {
        self.config_folder().join("history")
    }
    pub fn log_folder(&self) -> PathBuf {
        self.config_folder().join("log")
    }

    pub fn task_history_folder(&self, kind: &str, label: &str) -> Option<PathBuf> {
        let (source, task) = label.split_once('@')?;
        Some(self.config_folder().join(kind).join(source).join(task))
    }

    pub fn find_parent(start: &Path) -> Option<PathBuf> {
        let mut current = start.canonicalize().ok()?;
        if current.is_file() {
            current.pop();
        }
        loop {
            let paths = Self::new(current.clone());
            if paths.config_file().is_file() || paths.legacy_config_file().is_file() {
                return Some(current);
            }
            if !current.pop() {
                return None;
            }
        }
    }

    pub fn find_nested(folder: &Path) -> io::Result<Vec<PathBuf>> {
        let mut result = Vec::new();
        visit_repositories(folder, &mut result)?;
        result.sort();
        Ok(result)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repository {
    pub paths: RepositoryPaths,
}

impl Repository {
    pub fn open(start: &Path) -> Option<Self> {
        RepositoryPaths::find_parent(start).map(|root| Self {
            paths: RepositoryPaths::new(root),
        })
    }

    pub fn init(root: &Path) -> io::Result<Self> {
        let root = root.canonicalize().unwrap_or_else(|_| root.to_owned());
        let paths = RepositoryPaths::new(root);
        fs::create_dir_all(paths.config_folder())?;
        if !paths.config_file().exists() {
            Self::save_config_at(&paths.config_file(), &RepositoryConfig::default())?;
        }
        let index = paths.root_dir.join("README.md");
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&index)
        {
            Ok(mut file) => file.write_all(b"# labs\n\n")?,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
        Ok(Self { paths })
    }

    pub fn load_config(&self) -> io::Result<RepositoryConfig> {
        let mut config = Self::load_config_at(&self.paths.config_file())?;
        if crate::application::profile::refresh_if_due(self, &mut config, false)? {
            self.save_config(&config)?;
        }
        Ok(config)
    }

    pub fn save_config(&self, config: &RepositoryConfig) -> io::Result<()> {
        Self::save_config_at(&self.paths.config_file(), config)
    }

    pub fn load_config_at(path: &Path) -> io::Result<RepositoryConfig> {
        let text = read_utf8(path)?;
        toml::from_str(&text).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
    }

    fn save_config_at(path: &Path, config: &RepositoryConfig) -> io::Result<()> {
        let text = toml::to_string_pretty(config)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        let temporary = path.with_extension("toml.tmp");
        fs::write(&temporary, text.as_bytes())?;
        fs::rename(temporary, path)
    }

    pub fn set_source(&self, label: impl Into<String>, source: Source) -> io::Result<()> {
        let label = label.into();
        let mut config = self.load_config()?;
        if config.link.is_some() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "sources are controlled by the linked profile",
            ));
        }
        if label == config.profile.authoring_source && !source.writeable {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "authoring source must be writeable",
            ));
        }
        config.profile.sources.insert(label, source);
        self.save_config(&config)
    }

    pub fn remove_source(&self, label: &str) -> io::Result<bool> {
        let mut config = self.load_config()?;
        if config.link.is_some() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "sources are controlled by the linked profile",
            ));
        }
        if label == config.profile.authoring_source {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "cannot remove authoring source",
            ));
        }
        let removed = config.profile.sources.remove(label).is_some();
        if removed {
            self.save_config(&config)?;
        }
        Ok(removed)
    }

    pub fn set_authoring_source(&self, label: &str) -> io::Result<()> {
        let mut config = self.load_config()?;
        if config.link.is_some() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "sources are controlled by the linked profile",
            ));
        }
        let source = config
            .profile
            .sources
            .get(label)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "source not found"))?;
        if !source.writeable || source.r#type != SourceType::Local {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "authoring source must be a writeable local source",
            ));
        }
        config.profile.authoring_source = label.to_owned();
        self.save_config(&config)
    }

    pub fn save_history<T: Serialize>(&self, reference: &str, value: &T) -> io::Result<PathBuf> {
        let (source, task) = reference.split_once('@').ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "task reference must be source@task",
            )
        })?;
        if source.is_empty() || task.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid task reference",
            ));
        }
        let relative = Path::new(task);
        if relative.is_absolute()
            || relative
                .components()
                .any(|component| component == std::path::Component::ParentDir)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid task path",
            ));
        }
        let folder = self.paths.history_folder().join(source).join(relative);
        fs::create_dir_all(&folder)?;
        let target = folder.join("run.json");
        let temporary = target.with_extension("json.tmp");
        let text = serde_json::to_vec_pretty(value)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        fs::write(&temporary, text)?;
        fs::rename(&temporary, &target)?;
        Ok(target)
    }

    pub fn history_paths(&self, reference: &str) -> io::Result<(PathBuf, PathBuf)> {
        let (source, task) = reference.split_once('@').ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "task reference must be source@task",
            )
        })?;
        if source.is_empty()
            || source.contains(['/', '\\'])
            || !Path::new(source)
                .components()
                .all(|part| matches!(part, std::path::Component::Normal(_)))
            || task.is_empty()
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid task reference",
            ));
        }
        let relative = Path::new(task);
        if relative.is_absolute()
            || relative
                .components()
                .any(|component| component == std::path::Component::ParentDir)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid task path",
            ));
        }
        let folder = self.paths.history_folder().join(source).join(relative);
        Ok((folder.join("run.json"), folder.join("events.jsonl")))
    }

    pub fn history_events_folder(&self, reference: &str) -> io::Result<PathBuf> {
        let (_, events) = self.history_paths(reference)?;
        Ok(events.with_file_name("events"))
    }

    pub fn has_history_events(&self, reference: &str) -> io::Result<bool> {
        let (_, events) = self.history_paths(reference)?;
        if events.is_file() {
            return Ok(true);
        }
        let folder = self.history_events_folder(reference)?;
        Ok(folder.is_dir()
            && fs::read_dir(folder)?.filter_map(Result::ok).any(|entry| {
                entry
                    .path()
                    .extension()
                    .is_some_and(|extension| extension == "jsonl")
            }))
    }

    pub fn track_history_path(&self, reference: &str) -> io::Result<PathBuf> {
        let (source, task) = reference.split_once('@').ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "task reference must be source@task",
            )
        })?;
        let relative = Path::new(task);
        if source.is_empty()
            || task.is_empty()
            || relative.is_absolute()
            || relative
                .components()
                .any(|component| component == std::path::Component::ParentDir)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid task path",
            ));
        }
        Ok(self
            .paths
            .track_folder()
            .join(source)
            .join(relative)
            .join("track.jsonl"))
    }

    pub fn legacy_history_csv_path(&self) -> PathBuf {
        self.paths.config_folder().join("history.csv")
    }

    pub fn legacy_log_folder(&self) -> PathBuf {
        self.paths.log_folder()
    }

    pub fn append_history<T: Serialize>(&self, reference: &str, value: &T) -> io::Result<PathBuf> {
        let (_, target) = self.history_paths(reference)?;
        let mut line = serde_json::to_vec(value)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        line.push(b'\n');
        fs::create_dir_all(target.parent().expect("history parent"))?;
        // Match Python's separate lock file so both producers can append safely.
        let _lock = lock_file(&target.with_extension("jsonl.lock"))?;
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&target)?
            .write_all(&line)?;
        Ok(target)
    }

    pub fn load_history<T: DeserializeOwned>(&self, reference: &str) -> io::Result<Vec<T>> {
        let (legacy, current_events) = self.history_paths(reference)?;
        let events_folder = current_events.with_file_name("events");
        let mut event_files = Vec::new();
        if events_folder.is_dir() {
            event_files.extend(
                fs::read_dir(&events_folder)?
                    .filter_map(Result::ok)
                    .map(|entry| entry.path())
                    .filter(|path| {
                        path.extension()
                            .is_some_and(|extension| extension == "jsonl")
                    }),
            );
        }
        event_files.sort();
        if current_events.is_file() {
            event_files.push(current_events);
        }
        if !event_files.is_empty() {
            let mut records = Vec::new();
            for events in event_files {
                records.extend(
                    read_utf8(&events)?
                        .lines()
                        .enumerate()
                        .filter(|(_, line)| !line.trim().is_empty())
                        .map(|(index, line)| {
                            serde_json::from_str(line).map_err(|error| {
                                io::Error::new(
                                    io::ErrorKind::InvalidData,
                                    format!(
                                        "{}:{}: invalid history event: {error}",
                                        events.display(),
                                        index + 1
                                    ),
                                )
                            })
                        })
                        .collect::<io::Result<Vec<T>>>()?,
                );
            }
            return Ok(records);
        }
        if legacy.is_file() {
            let text = read_utf8(&legacy)?;
            let value = serde_json::from_str(&text)
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
            return Ok(vec![value]);
        }
        Ok(Vec::new())
    }

    pub fn load_history_events(&self, reference: &str) -> io::Result<Vec<HistoryEvent>> {
        let records: Vec<serde_json::Value> = self.load_history(reference)?;
        let mut events = records
            .into_iter()
            .enumerate()
            .map(|(index, record)| {
                normalize_history_event(record, reference).map_err(|message| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("history event {}:{}: {message}", reference, index + 1),
                    )
                })
            })
            .collect::<io::Result<Vec<_>>>()?;
        for (index, event) in events.iter().enumerate() {
            event.validate(reference).map_err(|message| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("history event {}:{}: {message}", reference, index + 1),
                )
            })?;
        }
        events.sort_by_cached_key(|event| DateTime::parse_from_rfc3339(&event.timestamp).ok());
        Ok(events)
    }

    pub fn migrate_history<T>(&self, reference: &str) -> io::Result<Option<PathBuf>>
    where
        T: DeserializeOwned + Serialize,
    {
        let (source, task) = reference.split_once('@').ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "task reference must be source@task",
            )
        })?;
        if source.is_empty() || task.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid task reference",
            ));
        }
        let relative = Path::new(task);
        if relative.is_absolute()
            || relative
                .components()
                .any(|component| component == std::path::Component::ParentDir)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid task path",
            ));
        }
        let folder = self.paths.history_folder().join(source).join(relative);
        if self.has_history_events(reference)? {
            return Ok(None);
        }
        let legacy = folder.join("run.json");
        if !legacy.is_file() {
            return Ok(None);
        }
        let value: T = serde_json::from_str(&read_utf8(&legacy)?)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        self.append_history(reference, &value).map(Some)
    }

    pub fn migrate_track_history(&self, reference: &str) -> io::Result<Option<PathBuf>> {
        let (_, events) = self.history_paths(reference)?;
        let (source, task) = reference.split_once('@').expect("validated reference");
        let track = self
            .paths
            .track_folder()
            .join(source)
            .join(Path::new(task))
            .join("track.jsonl");
        if self.has_history_events(reference)? || !track.is_file() {
            return Ok(None);
        }
        for (number, line) in read_utf8(&track)?.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let value: serde_json::Value = serde_json::from_str(line).map_err(|error| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "{}:{}: invalid track JSONL: {error}",
                        track.display(),
                        number + 1
                    ),
                )
            })?;
            let timestamp = value
                .get("timestamp")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidData, "track event has no timestamp")
                })?;
            let parsed = NaiveDateTime::parse_from_str(timestamp, "%Y-%m-%d_%H-%M-%S")
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
            let normalized = DateTime::<Utc>::from_naive_utc_and_offset(parsed, Utc)
                .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
            let event = serde_json::json!({
                "schema_version": 1,
                "timestamp": normalized,
                "type": "track",
                "reference": reference,
                "result": value.get("result").cloned().unwrap_or(serde_json::Value::Null),
                "files": value.get("files").cloned().unwrap_or_else(|| serde_json::json!([])),
                "legacy_timestamp": timestamp,
            });
            self.append_history(reference, &event)?;
        }
        Ok(Some(events))
    }

    /// Import legacy per-task execution records from `.tko/track/.../track.csv`.
    /// The CSV remains in place, and exact records already in unified history are skipped.
    pub fn migrate_track_csv(&self, reference: &str) -> io::Result<usize> {
        let (_, events_path) = self.history_paths(reference)?;
        let (source, task) = reference.split_once('@').expect("validated reference");
        let track = self
            .paths
            .track_folder()
            .join(source)
            .join(Path::new(task))
            .join("track.csv");
        if !track.is_file() {
            return Ok(0);
        }

        // Parse the whole source before appending anything, so malformed input cannot
        // leave a partially migrated history.
        let mut imported = Vec::new();
        for (number, line) in read_utf8(&track)?.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let row = parse_csv_row(line).map_err(|message| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "{}:{}: invalid track CSV: {message}",
                        track.display(),
                        number + 1
                    ),
                )
            })?;
            if row.len() != 3 {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "{}:{}: expected three track CSV columns",
                        track.display(),
                        number + 1
                    ),
                ));
            }
            let parsed =
                NaiveDateTime::parse_from_str(&row[0], "%Y-%m-%d_%H-%M-%S").map_err(|error| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!(
                            "{}:{}: invalid track timestamp: {error}",
                            track.display(),
                            number + 1
                        ),
                    )
                })?;
            let timestamp = DateTime::<Utc>::from_naive_utc_and_offset(parsed, Utc)
                .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
            let file_stamps = if row[2].is_empty() {
                Vec::new()
            } else {
                row[2].split(';').map(str::to_owned).collect::<Vec<_>>()
            };
            let files = file_stamps
                .iter()
                .map(|file_stamp| {
                    file_stamp
                        .split_once(':')
                        .map_or(file_stamp.as_str(), |(file, _)| file)
                        .to_owned()
                })
                .collect::<Vec<_>>();
            imported.push(serde_json::json!({
                "schema_version": 1,
                "timestamp": timestamp,
                "type": "execution",
                "reference": reference,
                "result": row[1],
                "files": files,
                "file_stamps": file_stamps,
                "legacy_timestamp": row[0],
            }));
        }

        fs::create_dir_all(events_path.parent().expect("history parent"))?;
        let _lock = lock_file(&events_path.with_extension("jsonl.lock"))?;
        let existing = self
            .load_history_events(reference)?
            .into_iter()
            .map(|event| track_event_identity(&event))
            .collect::<std::collections::HashSet<_>>();
        let mut imported_identities = std::collections::HashSet::new();
        let mut count = 0;
        for event in imported {
            let normalized = normalize_history_event(event, reference)
                .map_err(|message| io::Error::new(io::ErrorKind::InvalidData, message))?;
            let identity = track_event_identity(&normalized);
            if existing.contains(&identity) || !imported_identities.insert(identity) {
                continue;
            }
            let mut line = serde_json::to_vec(&normalized)
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
            line.push(b'\n');
            fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&events_path)?
                .write_all(&line)?;
            count += 1;
        }
        Ok(count)
    }

    pub fn migrate_legacy_history_csv(&self) -> io::Result<usize> {
        let path = self.legacy_history_csv_path();
        if !path.is_file() {
            return Ok(0);
        }
        let mut pending = Vec::new();
        for (number, line) in read_utf8(&path)?.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let row = parse_csv_row(line).map_err(|message| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "{}:{}: invalid history.csv row: {message}",
                        path.display(),
                        number + 1
                    ),
                )
            })?;
            if row.len() >= 4 && row[2].eq_ignore_ascii_case("action") {
                continue;
            }
            if row.len() < 5 {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "{}:{}: history.csv requires at least five columns",
                        path.display(),
                        number + 1
                    ),
                ));
            }
            let timestamp = parse_legacy_timestamp(&row[1]).map_err(|message| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "{}:{}: invalid history.csv timestamp: {message}",
                        path.display(),
                        number + 1
                    ),
                )
            })?;
            let reference = row[3].clone();
            self.history_paths(&reference)?;
            let columns: serde_json::Map<String, serde_json::Value> = row
                .iter()
                .enumerate()
                .map(|(index, value)| {
                    (
                        format!("column_{index}"),
                        serde_json::Value::String(value.clone()),
                    )
                })
                .collect();
            pending.push((
                reference.clone(),
                serde_json::json!({
                    "schema_version": 1, "timestamp": timestamp, "type": "legacy_history",
                    "reference": reference, "columns": columns,
                }),
            ));
        }
        let mut migrated = 0;
        for (reference, event) in pending {
            if !self.has_history_events(&reference)? {
                self.append_history(&reference, &event)?;
                migrated += 1;
            }
        }
        Ok(migrated)
    }

    pub fn migrate_legacy_logs(&self) -> io::Result<usize> {
        let pending = self
            .load_legacy_log_events()?
            .into_iter()
            .map(|event| {
                let reference = event.reference.clone();
                let value = serde_json::to_value(event)
                    .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
                Ok((reference, value))
            })
            .collect::<io::Result<Vec<_>>>()?;
        let mut migrated = 0;
        let mut existing = std::collections::HashMap::new();
        for (reference, event) in pending {
            let already_present = match existing.get(&reference) {
                Some(value) => *value,
                None => {
                    let value = self.has_history_events(&reference)?;
                    existing.insert(reference.clone(), value);
                    value
                }
            };
            if !already_present {
                self.append_history(&reference, &event)?;
                migrated += 1;
            }
        }
        Ok(migrated)
    }

    /// Read legacy daily logs as events without changing repository files.
    pub fn load_legacy_log_events(&self) -> io::Result<Vec<HistoryEvent>> {
        let folder = self.legacy_log_folder();
        if !folder.is_dir() {
            return Ok(Vec::new());
        }
        let mut files: Vec<PathBuf> = fs::read_dir(&folder)?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|extension| extension == "log"))
            .collect();
        files.sort();
        let mut events = Vec::new();
        for path in files {
            for (number, line) in read_utf8(&path)?.lines().enumerate() {
                if line.trim().is_empty() {
                    continue;
                }
                let parts: Vec<&str> = line.split(", ").collect();
                if parts.len() < 2 {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!(
                            "{}:{}: invalid legacy log entry",
                            path.display(),
                            number + 1
                        ),
                    ));
                }
                let timestamp = parse_legacy_timestamp(parts[0]).map_err(|message| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!(
                            "{}:{}: invalid legacy log timestamp: {message}",
                            path.display(),
                            number + 1
                        ),
                    )
                })?;
                let mut fields = serde_json::Map::new();
                let mut reference = None;
                for part in &parts[2..] {
                    if let Some((key, value)) = part.split_once(':') {
                        let key = key.trim().to_owned();
                        let value = value.trim().to_owned();
                        if key == "k" {
                            reference = Some(value.clone());
                        }
                        fields.insert(key, serde_json::Value::String(value));
                    }
                }
                let reference = reference.ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!(
                            "{}:{}: legacy log entry has no task key",
                            path.display(),
                            number + 1
                        ),
                    )
                })?;
                self.history_paths(&reference)?;
                events.push(HistoryEvent {
                    schema_version: 1,
                    timestamp,
                    event_type: "legacy_log".to_owned(),
                    reference: reference.clone(),
                    payload: serde_json::Map::from_iter([
                        (
                            "log_type".to_owned(),
                            serde_json::Value::String(parts[1].to_owned()),
                        ),
                        ("fields".to_owned(), serde_json::Value::Object(fields)),
                        ("raw".to_owned(), serde_json::Value::String(line.to_owned())),
                    ]),
                });
            }
        }
        Ok(events)
    }
}

pub(crate) fn lock_file(path: &Path) -> io::Result<fs::File> {
    let file = fs::OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(path)?;
    file.lock()?;
    Ok(file)
}

/// Read the original Python execution and audit records as the current event envelope.
/// The conversion is in-memory only; all writes continue to use the current schema.
fn normalize_history_event(
    value: serde_json::Value,
    expected_reference: &str,
) -> Result<HistoryEvent, String> {
    let current_error = match serde_json::from_value::<HistoryEvent>(value.clone()) {
        Ok(event) => return Ok(event),
        Err(error) => error,
    };

    let Some(object) = value.as_object() else {
        return Err(current_error.to_string());
    };
    let kind = object.get("type").and_then(serde_json::Value::as_str);
    let is_legacy_python_event = !object.contains_key("schema_version")
        && !object.contains_key("reference")
        && match kind {
            Some("execution") => object.contains_key("result"),
            Some("audit") => object.get("files").is_some_and(serde_json::Value::is_array),
            _ => false,
        };
    if !is_legacy_python_event {
        return Err(current_error.to_string());
    }
    let kind = kind.expect("recognized legacy event type");

    let legacy_timestamp = object
        .get("timestamp")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| format!("legacy {kind} event has no timestamp"))?;
    let parsed = NaiveDateTime::parse_from_str(legacy_timestamp, "%Y-%m-%d_%H-%M-%S")
        .map_err(|error| format!("invalid legacy {kind} timestamp: {error}"))?;
    let timestamp = DateTime::<Utc>::from_naive_utc_and_offset(parsed, Utc)
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);

    let mut payload = object
        .iter()
        .filter(|(key, _)| key.as_str() != "timestamp" && key.as_str() != "type")
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect::<serde_json::Map<_, _>>();
    if kind == "execution"
        && let Some(percent) = object
            .get("result")
            .and_then(|result| {
                result
                    .as_f64()
                    .or_else(|| result.as_str()?.parse::<f64>().ok())
            })
            .filter(|percent| percent.is_finite())
    {
        payload.insert(
            "report".to_owned(),
            serde_json::json!({ "percent": percent }),
        );
    }

    let event = HistoryEvent {
        schema_version: 1,
        timestamp,
        event_type: kind.to_owned(),
        reference: expected_reference.to_owned(),
        payload,
    };
    event.validate(expected_reference)?;
    Ok(event)
}

fn parse_legacy_timestamp(value: &str) -> Result<String, io::Error> {
    let parsed = NaiveDateTime::parse_from_str(value.trim(), "%Y-%m-%d %H:%M:%S")
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    Ok(DateTime::<Utc>::from_naive_utc_and_offset(parsed, Utc)
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
}

fn parse_csv_row(line: &str) -> Result<Vec<String>, String> {
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = line.trim_end_matches('\r').chars().peekable();
    while let Some(character) = chars.next() {
        match (character, quoted) {
            ('"', true) if chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            ('"', _) => quoted = !quoted,
            (',', false) => row.push(std::mem::take(&mut field)),
            (character, _) => field.push(character),
        }
    }
    if quoted {
        return Err("unterminated quoted field".to_owned());
    }
    row.push(field);
    Ok(row)
}

fn track_event_identity(event: &HistoryEvent) -> (String, String, String, String) {
    (
        event.timestamp.clone(),
        event.event_type.clone(),
        event
            .payload
            .get("result")
            .map_or_else(String::new, serde_json::Value::to_string),
        event
            .payload
            .get("files")
            .map_or_else(String::new, serde_json::Value::to_string),
    )
}

impl HistorySource for Repository {
    fn read_events(&self, reference: &str) -> io::Result<Vec<HistoryEvent>> {
        self.load_history_events(reference)
    }
}

fn visit_repositories(folder: &Path, result: &mut Vec<PathBuf>) -> io::Result<()> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    for entry in entries {
        let path = entry?.path();
        if path
            .file_name()
            .is_some_and(|name| name == ".git" || name == ".tko")
        {
            continue;
        }
        if path.is_dir() {
            let config = path.join(CONFIG_FOLDER).join(CONFIG_FILE);
            let legacy = path.join(CONFIG_FOLDER).join(LEGACY_CONFIG_FILE);
            if config.is_file() || legacy.is_file() {
                result.push(path.clone());
            }
            visit_repositories(&path, result)?;
        }
    }
    Ok(())
}
