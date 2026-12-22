//! Repository-wide language selection shared by the terminal and browser.
use std::{fs, io, path::Path};

use toml_edit::{Document, Item, Table, value};

use crate::{
    application::workspace::{Workspace, WorkspaceService},
    config::LanguagesSettings,
    repository::Repository,
};

fn document(repository: &Repository) -> io::Result<Document> {
    fs::read_to_string(repository.paths.config_file())?
        .parse()
        .map_err(io::Error::other)
}

pub fn current(repository: &Repository) -> io::Result<String> {
    let config = document(repository)?;
    Ok(config
        .get("profile")
        .and_then(|item| item.get("language"))
        .and_then(Item::as_str)
        .filter(|name| !name.is_empty())
        .or_else(|| {
            config
                .get("preferences")
                .and_then(|item| item.get("lang"))
                .and_then(Item::as_str)
        })
        .unwrap_or_default()
        .to_owned())
}

pub fn options(global_languages: &Path) -> Vec<String> {
    LanguagesSettings::load(global_languages)
        .languages()
        .keys()
        .filter(|language| {
            !language.is_empty() && language.bytes().all(|byte| byte.is_ascii_alphanumeric())
        })
        .cloned()
        .collect()
}

pub fn label(language: &str) -> String {
    let name = match language {
        "py" => "Python",
        "js" => "JavaScript",
        "ts" => "TypeScript",
        "cpp" => "C++",
        "c" => "C",
        "rust" => "Rust",
        "go" => "Go",
        "java" => "Java",
        "kt" => "Kotlin",
        "hs" => "Haskell",
        other => other,
    };
    format!("{name} (.{language})")
}

pub fn select(
    repository: &Repository,
    global_languages: &Path,
    language: &str,
) -> io::Result<Workspace> {
    if !options(global_languages)
        .iter()
        .any(|option| option == language)
    {
        return Err(io::Error::other("Linguagem não configurada no RKO."));
    }
    let workspace = WorkspaceService::new(repository.clone())
        .load_for_language(false, language)
        .map_err(io::Error::other)?;
    let mut config = document(repository)?;
    if let Some(profile) = config.get_mut("profile").and_then(Item::as_table_like_mut)
        && profile.contains_key("language")
    {
        profile.insert("language", value(language));
    }
    if !config.contains_key("preferences") {
        config.insert("preferences", Item::Table(Table::new()));
    }
    let preferences = config
        .get_mut("preferences")
        .and_then(Item::as_table_like_mut)
        .ok_or_else(|| io::Error::other("Preferências do repositório inválidas."))?;
    preferences.insert("lang", value(language));
    let path = repository.paths.config_file();
    let staging = path.with_extension(format!("lang-{}.tmp", std::process::id()));
    fs::write(&staging, config.to_string())?;
    if let Err(error) = fs::rename(&staging, &path) {
        let _ = fs::remove_file(&staging);
        return Err(error);
    }
    Ok(workspace)
}
