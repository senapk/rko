//! Linked professor profile loading and refresh, shared by TUI and Web.
use std::{
    fs, io,
    path::{Component, Path, PathBuf},
    process::Command,
    time::Duration,
};

use blake2::{Blake2s256, Digest};
use chrono::{DateTime, Utc};
use toml::Value;

use crate::{
    config::LanguagesSettings,
    remote::{GitCache, SystemGit},
    repository::{AuditSettings, ProfileLink, Repository, RepositoryConfig, Source, SourceType},
};

const DEFAULT_REFRESH_MINUTES: u64 = 60;

#[derive(Debug, Clone)]
struct GithubLocation {
    repository_url: String,
    branch: String,
    branch_explicit: bool,
    path: Option<String>,
}

pub fn link(repository: &Repository, uri: &str) -> io::Result<RepositoryConfig> {
    let mut config = repository.load_config()?;
    let (profile, link) = load(repository, &config, uri, DEFAULT_REFRESH_MINUTES, true)?;
    config.profile = profile;
    config.link = Some(link);
    repository.save_config(&config)?;
    Ok(config)
}

pub fn update(repository: &Repository) -> io::Result<RepositoryConfig> {
    let mut config = Repository::load_config_at(&repository.paths.config_file())?;
    let current = config
        .link
        .clone()
        .ok_or_else(|| invalid("workspace is not linked to a profile"))?;
    let (profile, link) = load(
        repository,
        &config,
        &current.uri,
        current.refresh_minutes,
        true,
    )?;
    config.profile = profile;
    config.link = Some(link);
    repository.save_config(&config)?;
    Ok(config)
}

pub fn unlink(repository: &Repository) -> io::Result<RepositoryConfig> {
    let mut config = Repository::load_config_at(&repository.paths.config_file())?;
    if config.link.take().is_none() {
        return Err(invalid("workspace is not linked to a profile"));
    }
    repository.save_config(&config)?;
    Ok(config)
}

/// Refresh an expired link while retaining its previous valid profile on failure.
pub fn refresh_if_due(
    repository: &Repository,
    config: &mut RepositoryConfig,
    force: bool,
) -> io::Result<bool> {
    let Some(previous) = config.link.clone() else {
        return Ok(false);
    };
    if !force && !is_due(&previous) {
        return Ok(false);
    }
    match load(
        repository,
        config,
        &previous.uri,
        previous.refresh_minutes,
        force,
    ) {
        Ok((profile, link)) => {
            config.profile = profile;
            config.link = Some(link);
            Ok(true)
        }
        Err(error) if force => Err(error),
        Err(error) => {
            eprintln!("rko: linked profile update failed; keeping the last valid profile: {error}");
            Ok(false)
        }
    }
}

fn load(
    repository: &Repository,
    current: &RepositoryConfig,
    uri: &str,
    refresh_minutes: u64,
    force: bool,
) -> io::Result<(crate::repository::RepositoryProfile, ProfileLink)> {
    let location = parse_github(uri)?;
    if location
        .path
        .as_deref()
        .is_some_and(|path| path != ".tko/repository.toml")
    {
        return Err(invalid("expected a GitHub repository URL"));
    }
    let cache = GitCache::<SystemGit>::new(repository.paths.config_folder().join("cache"));
    let checkout = cache
        .get_repository_dir(
            &location.repository_url,
            (location.branch != "main").then_some(location.branch.as_str()),
            force,
        )?
        .ok_or_else(|| invalid("could not load professor repository"))?;
    let config_path = checkout.join(".tko/repository.toml");
    let content = fs::read_to_string(&config_path)?;
    let teacher: Value = toml::from_str(&content).map_err(|error| invalid(&error.to_string()))?;
    let teacher = teacher
        .as_table()
        .ok_or_else(|| invalid("invalid repository configuration"))?;
    if teacher.get("version").and_then(Value::as_str) != Some("0.3") {
        return Err(invalid("unsupported repository version"));
    }
    let raw_profile = teacher
        .get("profile")
        .and_then(Value::as_table)
        .ok_or_else(|| invalid("missing [profile]"))?;
    let authoring = raw_profile
        .get("authoring_source")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| invalid("missing authoring source"))?;
    let sources = raw_profile
        .get("sources")
        .and_then(Value::as_table)
        .ok_or_else(|| invalid("missing profile sources"))?;
    let authoring_uri = sources
        .get(authoring)
        .and_then(Value::as_table)
        .and_then(|source| source.get("uri"))
        .and_then(Value::as_str)
        .ok_or_else(|| invalid("authoring source is not in sources"))?;
    if parse_github(authoring_uri).is_ok() {
        return Err(invalid("authoring source must be local"));
    }
    let authoring_path = safe_relative(authoring_uri)?;
    let professor_index = checkout.join(&authoring_path);
    if !professor_index.is_file() {
        return Err(invalid("professor authoring index does not exist"));
    }

    let mut remote_sources = std::collections::BTreeMap::new();
    for (label, raw_source) in sources {
        if label == authoring {
            continue;
        }
        let source_uri = raw_source
            .as_table()
            .and_then(|source| source.get("uri"))
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| invalid(&format!("invalid source: {label}")))?;
        if let Ok(remote) = parse_github(source_uri) {
            if label == "labs" || label == "prof" {
                return Err(invalid(&format!("reserved source label: {label}")));
            }
            remote_sources.insert(label.clone(), Source::git(normalize_source_uri(&remote)));
        }
    }

    let labs_uri = current
        .profile
        .sources
        .get("labs")
        .filter(|source| source.r#type == SourceType::Local)
        .map(|source| source.uri.clone())
        .unwrap_or_else(|| "README.md".to_owned());
    safe_relative(&labs_uri).map_err(|_| invalid("labs must be a local source"))?;
    let prof_uri = format!(
        "{}/blob/{}/{}",
        location.repository_url.trim_end_matches(".git"),
        location.branch,
        authoring_uri.trim_start_matches("./")
    );
    remote_sources.insert("labs".to_owned(), Source::local(labs_uri, true));
    remote_sources.insert("prof".to_owned(), Source::git(prof_uri));

    let name = raw_profile
        .get("name")
        .map(|value| {
            value
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| invalid("invalid profile name"))
        })
        .transpose()?
        .unwrap_or_default();
    let language = raw_profile
        .get("language")
        .map(|value| {
            value
                .as_str()
                .filter(|language| LanguagesSettings::defaults().get(language).is_some())
                .map(str::to_owned)
                .ok_or_else(|| invalid("unsupported profile language"))
        })
        .transpose()?
        .unwrap_or_default();
    let audit = match raw_profile.get("audit") {
        None => AuditSettings::default(),
        Some(Value::Table(table)) => {
            let enabled = table
                .get("enabled")
                .map(|value| {
                    value
                        .as_bool()
                        .ok_or_else(|| invalid("invalid audit config"))
                })
                .transpose()?
                .unwrap_or(false);
            let interval_seconds = table
                .get("interval_seconds")
                .map(|value| {
                    value
                        .as_integer()
                        .filter(|interval| *interval > 0)
                        .map(|interval| interval as u64)
                        .ok_or_else(|| invalid("invalid audit config"))
                })
                .transpose()?;
            AuditSettings {
                enabled,
                interval_seconds,
            }
        }
        Some(_) => return Err(invalid("invalid audit config")),
    };
    let profile = crate::repository::RepositoryProfile {
        name,
        language,
        authoring_source: "labs".to_owned(),
        sources: remote_sources,
        audit,
    };

    let revision = git_revision(&checkout);
    let content_hash = if revision.is_empty() {
        format!("blake2s256:{:x}", Blake2s256::digest(content.as_bytes()))
    } else {
        String::new()
    };
    let link_uri = if !location.branch_explicit {
        location.repository_url.trim_end_matches(".git").to_owned()
    } else {
        format!(
            "{}/tree/{}",
            location.repository_url.trim_end_matches(".git"),
            location.branch
        )
    };
    let link = ProfileLink {
        uri: link_uri,
        refresh_minutes: refresh_minutes.max(1),
        updated_at: Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        revision,
        content_hash,
    };
    Ok((profile, link))
}

fn parse_github(uri: &str) -> io::Result<GithubLocation> {
    let rest = uri
        .strip_prefix("https://github.com/")
        .ok_or_else(|| invalid("expected a GitHub repository URL"))?;
    let parts = rest.trim_end_matches('/').split('/').collect::<Vec<_>>();
    if parts.len() < 2 || parts[0].is_empty() || parts[1].is_empty() {
        return Err(invalid("expected a GitHub repository URL"));
    }
    let repo = parts[1].strip_suffix(".git").unwrap_or(parts[1]);
    let mut branch = "main".to_owned();
    let mut branch_explicit = false;
    let mut path = None;
    match parts.as_slice() {
        [_, _, ..] if parts.len() == 2 => {}
        [_, _, kind] if *kind == "tree" || *kind == "blob" => {}
        [_, _, kind, branch_name, rest @ ..] if *kind == "tree" || *kind == "blob" => {
            branch = (*branch_name).to_owned();
            branch_explicit = true;
            if *kind == "blob" && !rest.is_empty() {
                path = Some(rest.join("/"));
            }
        }
        _ => {
            return Err(invalid(
                "expected a GitHub repository, branch, or config URL",
            ));
        }
    }
    Ok(GithubLocation {
        repository_url: format!("https://github.com/{}/{}.git", parts[0], repo),
        branch,
        branch_explicit,
        path,
    })
}

fn normalize_source_uri(location: &GithubLocation) -> String {
    format!(
        "{}/blob/{}/{}",
        location.repository_url.trim_end_matches(".git"),
        location.branch,
        location.path.as_deref().unwrap_or("README.md")
    )
}

fn safe_relative(value: &str) -> io::Result<PathBuf> {
    let path = Path::new(value);
    if path.as_os_str().is_empty()
        || path.is_absolute()
        || path.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(invalid("path must stay inside the repository"));
    }
    Ok(path.to_owned())
}

fn git_revision(folder: &Path) -> String {
    Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(folder)
        .output()
        .ok()
        .filter(|result| result.status.success())
        .map(|result| String::from_utf8_lossy(&result.stdout).trim().to_owned())
        .unwrap_or_default()
}

fn is_due(link: &ProfileLink) -> bool {
    let Ok(updated) = DateTime::parse_from_rfc3339(&link.updated_at) else {
        return true;
    };
    let age = Utc::now().signed_duration_since(updated.with_timezone(&Utc));
    age.to_std().unwrap_or(Duration::ZERO).as_secs() >= link.refresh_minutes.max(1) * 60
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("invalid linked profile: {message}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repository::RepositoryConfig;
    use std::fs;

    fn cached_teacher(repository: &Repository, uri: &str) -> PathBuf {
        let location = parse_github(uri).unwrap();
        let cache = GitCache::<SystemGit>::new(repository.paths.config_folder().join("cache"));
        let checkout = cache.repository_dir(
            &location.repository_url,
            (location.branch != "main").then_some(location.branch.as_str()),
        );
        fs::create_dir_all(checkout.join(".git")).unwrap();
        fs::write(checkout.join(".tko-fetch"), b"ok").unwrap();
        fs::create_dir_all(checkout.join(".tko")).unwrap();
        fs::create_dir_all(checkout.join("content")).unwrap();
        fs::write(checkout.join("content/README.md"), "# Course\n").unwrap();
        fs::write(
            checkout.join(".tko/repository.toml"),
            r#"version = "0.3"

[profile]
name = "Course 2026"
authoring_source = "course"
language = "py"

[profile.sources.course]
uri = "content/README.md"

[profile.sources.local_extra]
uri = "extra/README.md"

[profile.sources.assignments]
uri = "https://github.com/example/assignments/blob/main/README.md"

[profile.sources.references]
uri = "https://github.com/example/references/tree/dev"

[profile.audit]
enabled = true
interval_seconds = 25

[preferences]
lang = "java"
side = "left"

[state]
selected = "local-task"
"#,
        )
        .unwrap();
        checkout
    }

    #[test]
    fn parses_repository_branch_and_config_urls() {
        let repository = parse_github("https://github.com/example/course").unwrap();
        assert_eq!(repository.branch, "main");
        assert_eq!(repository.path, None);
        let branch = parse_github("https://github.com/example/course/tree/2026").unwrap();
        assert_eq!(branch.branch, "2026");
        let explicit_main = parse_github("https://github.com/example/course/tree/main").unwrap();
        assert!(explicit_main.branch_explicit);
        let config =
            parse_github("https://github.com/example/course/blob/2026/.tko/repository.toml")
                .unwrap();
        assert_eq!(config.path.as_deref(), Some(".tko/repository.toml"));
    }

    #[test]
    fn rejects_paths_that_escape_repository() {
        assert!(safe_relative("../secret.md").is_err());
        assert!(safe_relative("/tmp/secret.md").is_err());
        assert!(safe_relative("content/README.md").is_ok());
    }

    #[test]
    fn cached_profile_maps_teacher_sources_and_preserves_student_labs() {
        let folder = tempfile::tempdir().unwrap();
        let repository = Repository::init(folder.path()).unwrap();
        let mut current = RepositoryConfig::default();
        current
            .profile
            .sources
            .insert("labs".to_owned(), Source::local("student/README.md", true));
        current.extra.insert(
            "preferences".to_owned(),
            toml::from_str("lang = \"rust\"\nside = \"right\"").unwrap(),
        );
        let uri = "https://github.com/example/course";
        let checkout = cached_teacher(&repository, uri);
        let (profile, link) = load(&repository, &current, uri, 60, false).unwrap();

        assert_eq!(profile.name, "Course 2026");
        assert_eq!(profile.language, "py");
        assert_eq!(profile.authoring_source, "labs");
        assert_eq!(profile.audit.enabled, true);
        assert_eq!(profile.audit.interval_seconds, Some(25));
        assert_eq!(profile.sources["labs"].uri, "student/README.md");
        assert_eq!(
            profile.sources["prof"].uri,
            "https://github.com/example/course/blob/main/content/README.md"
        );
        assert_eq!(
            profile.sources["assignments"].uri,
            "https://github.com/example/assignments/blob/main/README.md"
        );
        assert_eq!(
            profile.sources["references"].uri,
            "https://github.com/example/references/blob/dev/README.md"
        );
        assert!(!profile.sources.contains_key("local_extra"));
        assert_eq!(link.uri, uri);
        assert!(link.revision.is_empty());
        assert!(link.content_hash.starts_with("blake2s256:"));
        assert!(checkout.join("content/README.md").is_file());
        assert_eq!(current.extra["preferences"]["side"].as_str(), Some("right"));
        current.profile = profile;
        current.link = Some(link);
        current.extra.insert(
            "state".to_owned(),
            toml::from_str("selected = \"local-task\"").unwrap(),
        );
        repository.save_config(&current).unwrap();
        let persisted = Repository::load_config_at(&repository.paths.config_file()).unwrap();
        assert_eq!(persisted.profile.name, "Course 2026");
        assert_eq!(persisted.profile.language, "py");
        assert_eq!(
            persisted.extra["preferences"]["side"].as_str(),
            Some("right")
        );
        assert_eq!(
            persisted.extra["state"]["selected"].as_str(),
            Some("local-task")
        );
        assert_eq!(persisted.link.unwrap().uri, uri);
    }

    #[test]
    fn invalid_refresh_keeps_the_last_valid_configuration() {
        let folder = tempfile::tempdir().unwrap();
        let repository = Repository::init(folder.path()).unwrap();
        let mut config = RepositoryConfig {
            profile: crate::repository::RepositoryProfile {
                name: "Last valid".to_owned(),
                ..Default::default()
            },
            link: Some(ProfileLink {
                uri: "not-a-github-url".to_owned(),
                refresh_minutes: 1,
                updated_at: "2000-01-01T00:00:00Z".to_owned(),
                revision: "old-revision".to_owned(),
                content_hash: String::new(),
            }),
            ..Default::default()
        };
        let before = config.clone();
        assert!(!refresh_if_due(&repository, &mut config, false).unwrap());
        assert_eq!(config, before);
    }
}
