//! Casos de uso de fontes para CLI e futuras interfaces.
use std::path::{Path, PathBuf};

use crate::file_io::read_utf8;
use crate::{
    case::Case,
    catalog::{Catalog, EvalMode, has_draft, task_folder},
    error::{ErrorKind, TkoError},
    history::HistoryEvent,
    loader,
    remote::{GitClient, SourceResolver, SystemGit},
    repository::{Repository, Source},
};

#[derive(Debug, Clone)]
pub struct SourceService<C = SystemGit> {
    pub repository: Repository,
    resolver: SourceResolver<C>,
}

impl SourceService<SystemGit> {
    pub fn new(repository: Repository) -> Self {
        let resolver = SourceResolver::new(repository.paths.root_dir.clone());
        Self {
            repository,
            resolver,
        }
    }
}

impl<C: GitClient> SourceService<C> {
    pub fn with_resolver(repository: Repository, resolver: SourceResolver<C>) -> Self {
        Self {
            repository,
            resolver,
        }
    }

    fn source(&self, label: &str) -> Result<Source, TkoError> {
        self.repository
            .load_config()?
            .profile
            .sources
            .remove(label)
            .ok_or_else(|| TkoError::new(ErrorKind::NotFound, format!("source not found: {label}")))
    }

    fn resolver(&self) -> &SourceResolver<C> {
        &self.resolver
    }

    pub fn elements(&self, label: &str, refresh: bool) -> Result<Vec<String>, TkoError> {
        let source = self.source(label)?;
        self.resolver()
            .list_elements(&source, refresh)
            .map_err(Into::into)
    }

    pub fn index(&self, label: &str, refresh: bool) -> Result<PathBuf, TkoError> {
        let source = self.source(label)?;
        self.resolver()
            .resolve_index(&source, refresh)?
            .ok_or_else(|| TkoError::new(ErrorKind::NotFound, "source index not found"))
    }

    pub fn resolve_git_index(&self, url: &str, refresh: bool) -> Result<PathBuf, TkoError> {
        self.resolver
            .resolve_index(&Source::git(url), refresh)?
            .ok_or_else(|| TkoError::new(ErrorKind::NotFound, "remote task index not found"))
    }

    pub fn element(&self, label: &str, element: &str, refresh: bool) -> Result<PathBuf, TkoError> {
        let source = self.source(label)?;
        self.resolver()
            .resolve_element(&source, element, refresh)
            .map_err(Into::into)
    }

    pub fn materialize(
        &self,
        label: &str,
        element: Option<&str>,
        destination: Option<&Path>,
        refresh: bool,
    ) -> Result<PathBuf, TkoError> {
        let source = self.source(label)?;
        let resolver = self.resolver();
        let file = match element {
            Some(value) => resolver.resolve_element(&source, value, refresh)?,
            None => resolver
                .resolve_index(&source, refresh)?
                .ok_or_else(|| TkoError::new(ErrorKind::NotFound, "source index not found"))?,
        };
        let target = destination.map(Path::to_owned).unwrap_or_else(|| {
            self.repository
                .paths
                .root_dir
                .join(label)
                .join(file.file_name().unwrap_or_default())
        });
        resolver
            .materialize_file(&file, &target)
            .map_err(Into::into)
    }

    pub fn cases(&self, label: &str, refresh: bool) -> Result<Vec<Case>, TkoError> {
        let index = self.index(label, refresh)?;
        loader::parse_source(&index, loader::DEFAULT_DIRECTORY_PATTERN)
            .map_err(|error| TkoError::new(ErrorKind::InvalidInput, error.to_string()))
    }

    pub fn quests(&self, label: &str, refresh: bool) -> Result<Vec<String>, TkoError> {
        let index = self.index(label, refresh)?;
        let text = read_utf8(&index).map_err(TkoError::from)?;
        let mut quests = Vec::new();
        for line in text.lines() {
            let heading = line
                .strip_prefix("## ")
                .or_else(|| line.strip_prefix("### "));
            let Some(heading) = heading else { continue };
            let normalized = heading
                .replace("<!--", " ")
                .replace("-->", " ")
                .replace('`', " ");
            let words: Vec<&str> = normalized.split_whitespace().collect();
            let key = words
                .iter()
                .find_map(|word| word.strip_prefix("key="))
                .or_else(|| words.iter().find(|word| word.starts_with('@')).copied());
            let title = words
                .iter()
                .filter(|word| {
                    !word.starts_with("key=")
                        && !word.starts_with("tag=")
                        && !word.starts_with("xpgoal=")
                        && !word.starts_with("min=")
                        && !word.starts_with("active=")
                        && !word.starts_with("lang=")
                        && !word.starts_with("factor=")
                        && !word.starts_with('@')
                        && !word.starts_with('%')
                        && !word.starts_with('=')
                        && !word.starts_with('+')
                })
                .copied()
                .collect::<Vec<_>>()
                .join(" ");
            let key = key
                .map(|value| value.trim_start_matches('@').to_owned())
                .unwrap_or_else(|| slugify(&title));
            if !key.is_empty() && !title.is_empty() {
                quests.push(format!("{label}@{key}\t{title}"));
            }
        }
        Ok(quests)
    }

    /// Load activity metadata from the index, preserving document order.
    pub fn catalog(&self, label: &str, refresh: bool) -> Result<Catalog, TkoError> {
        let source = self.source(label)?;
        let index = self.index(label, refresh)?;
        let content = read_utf8(&index)?;
        let external = source.r#type == crate::repository::SourceType::Git;
        let mut catalog = Catalog::try_parse(label, &content, external)
            .map_err(|error| TkoError::new(ErrorKind::InvalidInput, format!("{label}: {error}")))?;
        let config_text = read_utf8(&self.repository.paths.config_file())?;
        let config: toml::Value = toml::from_str(&config_text)
            .map_err(|error| TkoError::new(ErrorKind::InvalidInput, error.to_string()))?;
        let language = config
            .get("profile")
            .and_then(|profile| profile.get("language"))
            .and_then(toml::Value::as_str)
            .filter(|value| !value.is_empty())
            .or_else(|| {
                config
                    .get("preferences")
                    .and_then(|preferences| preferences.get("lang"))
                    .and_then(toml::Value::as_str)
            })
            .unwrap_or("");
        catalog.filter_language(language);
        let pinned = config
            .get("state")
            .and_then(|state| state.get("pinned"))
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(toml::Value::as_str)
            .collect::<std::collections::HashSet<_>>();
        let mut histories = std::collections::HashMap::new();
        let mut timeline = Vec::new();
        let mut legacy_logs = std::collections::HashMap::<String, Vec<HistoryEvent>>::new();
        for event in self.repository.load_legacy_log_events()? {
            legacy_logs
                .entry(event.reference.clone())
                .or_default()
                .push(event);
        }
        for task in catalog.quests.iter().flat_map(|quest| &quest.tasks) {
            let reference = format!("{}@{}", task.source, task.key);
            let mut events = self
                .repository
                .load_history_events(&reference)
                .unwrap_or_default();
            if let Some(legacy) = legacy_logs.remove(&reference) {
                let existing_raw = events
                    .iter()
                    .filter(|event| event.kind() == "legacy_log")
                    .filter_map(|event| event.payload.get("raw").and_then(|value| value.as_str()))
                    .map(str::to_owned)
                    .collect::<std::collections::HashSet<_>>();
                for event in legacy {
                    let raw = event
                        .payload
                        .get("raw")
                        .and_then(|value| value.as_str())
                        .unwrap_or_default();
                    if !existing_raw.contains(raw) {
                        events.push(event);
                    }
                }
            }
            for event in &events {
                if let Ok(timestamp) = chrono::DateTime::parse_from_rfc3339(&event.timestamp) {
                    timeline.push((timestamp, reference.clone()));
                }
            }
            histories.insert(reference, events);
        }
        timeline.sort_by_key(|(timestamp, reference)| (*timestamp, reference.clone()));
        let mut durations = std::collections::HashMap::<String, i64>::new();
        for pair in timeline.windows(2) {
            let [(before, old_key), (after, key)] = pair else {
                unreachable!()
            };
            let gap = (*after - *before).num_seconds();
            if old_key == key && (0..=1800).contains(&gap) {
                *durations.entry(key.clone()).or_default() += gap;
            }
        }
        for quest in &mut catalog.quests {
            for task in &mut quest.tasks {
                let folder = task_folder(&self.repository.paths.root_dir, &index, task);
                task.downloaded = !(task.evaluation == EvalMode::None && !task.external)
                    && has_draft(&folder, language);
                let reference = format!("{}@{}", task.source, task.key);
                task.pinned = pinned.contains(reference.as_str());
                // History is optional. A missing record leaves the initial progress unchanged.
                if let Some(mut events) = histories.remove(&reference) {
                    events.sort_by_key(|event| {
                        chrono::DateTime::parse_from_rfc3339(&event.timestamp).ok()
                    });
                    for event in events {
                        if task.evaluation == EvalMode::None {
                            continue;
                        }
                        let legacy = event.kind() == "legacy_log"
                            && event.payload.get("log_type").and_then(|v| v.as_str())
                                == Some("SELF");
                        let legacy_exec = event.kind() == "legacy_log"
                            && event.payload.get("log_type").and_then(|v| v.as_str())
                                == Some("EXEC");
                        if task.evaluation == EvalMode::Diff {
                            let rate = if legacy_exec {
                                event.payload.get("fields").and_then(|v| v.get("rate"))
                            } else if event.kind() == "execution" {
                                event.payload.get("report").and_then(|v| v.get("percent"))
                            } else {
                                None
                            };
                            if let Some(rate) = rate
                                .and_then(|v| {
                                    v.as_f64().or_else(|| v.as_str()?.parse::<f64>().ok())
                                })
                                .filter(|rate| (0.0..=100.0).contains(rate))
                            {
                                task.percent = rate;
                            }
                        }
                        if !event.kind().eq_ignore_ascii_case("self") && !legacy {
                            continue;
                        }
                        let info = event
                            .payload
                            .get(if legacy { "fields" } else { "info" })
                            .and_then(|value| value.as_object());
                        let value = |key: &str| {
                            info.and_then(|info| info.get(key))
                                .or_else(|| event.payload.get(key))
                        };
                        if task.evaluation == EvalMode::SelfAssessment
                            && let Some(percent) = value("rate")
                                .and_then(|value| {
                                    value
                                        .as_f64()
                                        .or_else(|| value.as_str()?.parse::<f64>().ok())
                                })
                                .filter(|rate| (0.0..=100.0).contains(rate))
                        {
                            task.percent = percent;
                        }
                        if let Some(feedback) = value("feedback")
                            .or_else(|| value("self"))
                            .and_then(|value| {
                                value
                                    .as_bool()
                                    .or_else(|| value.as_str().map(|s| s == "1"))
                                    .or_else(|| value.as_i64().map(|n| n == 1))
                            })
                        {
                            task.feedback = feedback;
                        }
                    }
                    task.minutes = (durations.get(&reference).copied().unwrap_or(0) / 60) as u64;
                }
            }
        }
        Ok(catalog)
    }
}

fn slugify(title: &str) -> String {
    title
        .to_lowercase()
        .chars()
        .filter_map(|character| {
            if character.is_alphanumeric() {
                Some(character)
            } else if character == ' ' || character == '-' {
                Some('-')
            } else if character == '_' {
                Some('_')
            } else {
                None
            }
        })
        .collect()
}
