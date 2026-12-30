//! Preferências globais do adaptador terminal.
//!
//! Preferências não pertencem ao `repository.toml`: podem ser compartilhadas
//! por vários repositórios no mesmo usuário e são armazenadas separadamente.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GlobalDiffMode {
    #[default]
    Down,
    Side,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preferences {
    #[serde(default)]
    pub diff_mode: GlobalDiffMode,
    #[serde(default = "default_timeout")]
    pub timeout: u64,
    #[serde(default = "default_editor")]
    pub editor: String,
    #[serde(default = "default_images")]
    pub images: bool,
    #[serde(default)]
    pub update_check_at: Option<i64>,
    #[serde(default)]
    pub update_latest_version: Option<String>,
    #[serde(default)]
    pub update_skipped_version: Option<String>,
}

fn default_timeout() -> u64 {
    2
}
fn default_editor() -> String {
    "code".to_owned()
}
fn default_images() -> bool {
    true
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            diff_mode: GlobalDiffMode::default(),
            timeout: default_timeout(),
            editor: default_editor(),
            images: default_images(),
            update_check_at: None,
            update_latest_version: None,
            update_skipped_version: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreferencesStore {
    directory: PathBuf,
}

impl PreferencesStore {
    pub const FILE_NAME: &'static str = "settings.toml";

    pub fn new(directory: impl Into<PathBuf>) -> Self {
        Self {
            directory: directory.into(),
        }
    }

    pub fn path(&self) -> PathBuf {
        self.directory.join(Self::FILE_NAME)
    }

    pub fn languages_path(&self) -> PathBuf {
        self.directory.join("programming-languages.toml")
    }

    pub fn cache_dir(&self) -> PathBuf {
        self.directory.join("cache")
    }

    pub fn load(&self) -> io::Result<Preferences> {
        let path = self.path();
        if !path.is_file() {
            return Ok(Preferences::default());
        }
        let text = fs::read_to_string(path)?;
        toml::from_str(&text).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
    }

    pub fn save(&self, preferences: &Preferences) -> io::Result<()> {
        fs::create_dir_all(&self.directory)?;
        let text = toml::to_string_pretty(preferences)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        let temporary = self.path().with_extension("toml.tmp");
        fs::write(&temporary, text.as_bytes())?;
        fs::rename(temporary, self.path())
    }

    pub fn reset(&self) -> io::Result<Preferences> {
        let preferences = Preferences::default();
        self.save(&preferences)?;
        Ok(preferences)
    }

    pub fn reset_languages(&self) -> io::Result<()> {
        let path = self.languages_path();
        if path.exists() {
            fs::remove_file(path)?;
        }
        Ok(())
    }

    pub fn reset_cache(&self) -> io::Result<()> {
        let path = self.cache_dir();
        if path.exists() {
            fs::remove_dir_all(path)?;
        }
        Ok(())
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }
}
