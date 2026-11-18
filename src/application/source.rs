//! Casos de uso de fontes para CLI e futuras interfaces.
use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::file_io::read_utf8;
use crate::{
    case::Case,
    error::{ErrorKind, TkoError},
    loader,
    remote::SourceResolver,
    repository::{Repository, Source},
};

#[derive(Debug, Clone)]
pub struct SourceService {
    pub repository: Repository,
}

impl SourceService {
    pub fn new(repository: Repository) -> Self {
        Self { repository }
    }

    fn source(&self, label: &str) -> Result<Source, TkoError> {
        self.repository
            .load_config()?
            .profile
            .sources
            .remove(label)
            .ok_or_else(|| TkoError::new(ErrorKind::NotFound, format!("source not found: {label}")))
    }

    fn resolver(&self) -> SourceResolver {
        SourceResolver::new(self.repository.paths.root_dir.clone())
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

    pub fn element(&self, label: &str, element: &str, refresh: bool) -> Result<PathBuf, TkoError> {
        let index = self.index(label, refresh)?;
        let relative = Path::new(element);
        if relative.is_absolute()
            || relative
                .components()
                .any(|part| part == std::path::Component::ParentDir)
        {
            return Err(TkoError::new(
                ErrorKind::InvalidInput,
                "invalid element path",
            ));
        }
        let target = index.parent().unwrap_or(Path::new(".")).join(relative);
        target
            .is_file()
            .then_some(target)
            .ok_or_else(|| TkoError::new(ErrorKind::NotFound, "element not found"))
    }

    pub fn materialize(
        &self,
        label: &str,
        element: Option<&str>,
        destination: Option<&Path>,
        refresh: bool,
    ) -> Result<PathBuf, TkoError> {
        let file = match element {
            Some(value) => self.element(label, value, refresh)?,
            None => self.index(label, refresh)?,
        };
        let target = destination.map(Path::to_owned).unwrap_or_else(|| {
            self.repository
                .paths
                .root_dir
                .join(label)
                .join(file.file_name().unwrap_or_default())
        });
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&file, &target).map_err(TkoError::from)?;
        Ok(target)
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
