//! Preparação de soluções a partir da configuração de linguagens.
use crate::{
    case::Case,
    config::{LanguageSetup, LanguagesSettings},
    executor::{self, CaseExecution, CommandRunner, SystemRunner},
};
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Executable {
    pub command: Vec<String>,
    pub folder: PathBuf,
}

#[derive(Debug, Clone)]
pub struct SolverBuilder<R = SystemRunner> {
    files: Vec<PathBuf>,
    settings: LanguagesSettings,
    pub cache_dir: PathBuf,
    executable: Option<Executable>,
    compile_error: Option<String>,
    runner: R,
}

impl SolverBuilder<SystemRunner> {
    pub fn new(files: Vec<PathBuf>, settings: LanguagesSettings) -> io::Result<Self> {
        Self::with_runner(files, settings, SystemRunner)
    }
}

impl<R: CommandRunner> SolverBuilder<R> {
    pub fn with_runner(
        files: Vec<PathBuf>,
        settings: LanguagesSettings,
        runner: R,
    ) -> io::Result<Self> {
        let cache_dir = files.first().and_then(|file| file.parent()).map_or_else(
            || std::env::temp_dir().join("tko-build"),
            |parent| parent.join(".build"),
        );
        let builder = Self {
            files,
            settings,
            cache_dir,
            executable: None,
            compile_error: None,
            runner,
        };
        builder.clear_cache()?;
        Ok(builder)
    }

    pub fn prepare(&mut self) -> io::Result<()> {
        self.executable = None;
        self.compile_error = None;
        self.clear_cache()?;
        let Some(first) = self.files.first().cloned() else {
            return Ok(());
        };
        let extension = first
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or_default();
        if let Some(language) = self.settings.get(extension).cloned() {
            self.prepare_language(&language, &first)
        } else {
            self.executable = Some(Executable {
                command: self
                    .files
                    .iter()
                    .map(|file| file.to_string_lossy().into_owned())
                    .collect(),
                folder: first
                    .parent()
                    .filter(|path| !path.as_os_str().is_empty())
                    .unwrap_or(Path::new("."))
                    .to_owned(),
            });
            Ok(())
        }
    }

    pub fn executable(&self) -> Option<&Executable> {
        self.executable.as_ref()
    }
    pub fn compile_error(&self) -> Option<&str> {
        self.compile_error.as_deref()
    }

    pub fn run_case(&self, case: &Case, timeout: Option<Duration>) -> io::Result<CaseExecution> {
        let executable = self
            .executable
            .as_ref()
            .ok_or_else(|| io::Error::other("solver not prepared"))?;
        executor::run_case_with(
            &self.runner,
            case,
            &executable.command,
            Some(&executable.folder),
            timeout,
        )
    }

    fn prepare_language(&mut self, language: &LanguageSetup, first: &Path) -> io::Result<()> {
        let parent = first
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let build = expand(
            &language.build_cmd,
            &self.files,
            parent,
            &self.cache_dir,
            first,
        );
        if !build.is_empty() {
            let result = self.runner.run(&build, "", Some(parent), None)?;
            if result.return_code != 0 {
                self.compile_error = Some(format!("{}{}", result.stdout, result.stderr));
                return Ok(());
            }
        }
        let run = expand(
            &language.run_cmd,
            &self.files,
            parent,
            &self.cache_dir,
            first,
        );
        self.executable = Some(Executable {
            command: run,
            folder: parent.to_owned(),
        });
        Ok(())
    }

    fn clear_cache(&self) -> io::Result<()> {
        if self.cache_dir.exists() {
            fs::remove_dir_all(&self.cache_dir)?;
        }
        fs::create_dir_all(&self.cache_dir)
    }
}

fn expand(
    command: &[String],
    files: &[PathBuf],
    parent: &Path,
    cache: &Path,
    first: &Path,
) -> Vec<String> {
    let output = cache.join(if cfg!(windows) { "a.out.exe" } else { "a.out" });
    let entry = cache.join("main.js");
    let main = first
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or_default();
    let file_names: Vec<String> = files
        .iter()
        .map(|file| relative_name(file, parent))
        .collect();
    command
        .iter()
        .flat_map(|part| {
            if part == "{files}" {
                return file_names.clone();
            }
            vec![
                part.replace("{output}", &output.to_string_lossy())
                    .replace("{main}", main)
                    .replace("{cache}", &cache.to_string_lossy())
                    .replace("{entry}", &entry.to_string_lossy()),
            ]
        })
        .collect()
}

fn relative_name(file: &Path, parent: &Path) -> String {
    file.strip_prefix(parent)
        .unwrap_or(file)
        .to_string_lossy()
        .replace(std::path::MAIN_SEPARATOR, "/")
}

pub fn timeout_seconds(value: u64) -> Option<Duration> {
    (value != 0).then(|| Duration::from_secs(value))
}
