//! Operações sobre uma tarefa identificada pela chave do catálogo.
use crate::{
    application::{
        activity_view, audit,
        run::{self, RunObserver, RunReport},
        workspace::WorkspaceService,
    },
    catalog::{CatalogTask, task_folder},
    config::LanguagesSettings,
    error::{ErrorKind, TkoError},
    executor::CommandRunner,
    loader,
    remote::{GitClient, SystemGit},
};
use std::path::{Path, PathBuf};

pub struct TaskService<C = SystemGit> {
    pub workspace: WorkspaceService<C>,
}

impl<C: GitClient> TaskService<C> {
    pub fn new(workspace: WorkspaceService<C>) -> Self {
        Self { workspace }
    }

    pub fn folder(&self, reference: &str) -> Result<PathBuf, TkoError> {
        let workspace = self.workspace.load(false)?;
        let task = workspace.task(reference)?;
        self.resolve_folder(task)
    }

    pub fn resolve_folder(&self, task: &CatalogTask) -> Result<PathBuf, TkoError> {
        if task.key.is_empty()
            || !Path::new(&task.key)
                .components()
                .all(|part| matches!(part, std::path::Component::Normal(_)))
            || !Path::new(&task.source)
                .components()
                .all(|part| matches!(part, std::path::Component::Normal(_)))
            || task.source.contains(['/', '\\'])
        {
            return Err(TkoError::new(
                ErrorKind::InvalidInput,
                "invalid task reference",
            ));
        }
        let index = self.workspace.sources.index(&task.source, false)?;
        Ok(task_folder(
            &self.workspace.sources.repository.paths.root_dir,
            &index,
            task,
        ))
    }

    pub fn download(&self, reference: &str, refresh: bool) -> Result<PathBuf, TkoError> {
        let workspace = self.workspace.load(refresh)?;
        let task = workspace.task(reference)?;
        if !task.external {
            return self.resolve_folder(task);
        }
        let destination = self.resolve_folder(task)?;
        if destination.join("README.md").is_file() {
            activity_view::ensure_html(&destination)?;
            return Ok(destination);
        }
        if destination.exists() {
            return self.update_download(reference);
        }
        let origin = self.remote_origin(task, false)?;
        copy_task_directory(&origin, &destination)?;
        activity_view::generate_html(&destination)?;
        Ok(destination)
    }

    /// Refresh task instructions and tests while preserving all student files under `src`.
    pub fn update_download(&self, reference: &str) -> Result<PathBuf, TkoError> {
        let workspace = self.workspace.load(false)?;
        let task = workspace.task(reference)?;
        if !task.external {
            return Err(TkoError::new(
                ErrorKind::InvalidInput,
                "only downloaded tasks can be updated",
            ));
        }
        let destination = self.resolve_folder(task)?;
        if !destination.exists() {
            return self.download(reference, false);
        }
        if !destination.is_dir() {
            return Err(TkoError::new(
                ErrorKind::InvalidInput,
                "task destination is not a directory",
            ));
        }
        let origin = self.remote_origin(task, true)?;
        for entry in std::fs::read_dir(&destination)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_file()
                && entry
                    .path()
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .is_some_and(|extension| {
                        matches!(
                            extension.to_ascii_lowercase().as_str(),
                            "md" | "toml" | "tio"
                        )
                    })
            {
                std::fs::remove_file(entry.path())?;
            }
        }
        let local_assets = destination.join("assets");
        if let Ok(metadata) = std::fs::symlink_metadata(&local_assets) {
            if metadata.is_dir() && !metadata.file_type().is_symlink() {
                std::fs::remove_dir_all(&local_assets)?;
            } else {
                std::fs::remove_file(&local_assets)?;
            }
        }
        for entry in std::fs::read_dir(&origin)? {
            let entry = entry?;
            if !entry.file_type()?.is_file()
                || !entry
                    .path()
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .is_some_and(|extension| {
                        matches!(
                            extension.to_ascii_lowercase().as_str(),
                            "md" | "toml" | "tio"
                        )
                    })
            {
                continue;
            }
            std::fs::copy(entry.path(), destination.join(entry.file_name()))?;
        }
        let remote_assets = origin.join("assets");
        if remote_assets.is_dir() {
            let local_assets = destination.join("assets");
            std::fs::create_dir_all(&local_assets)?;
            for entry in std::fs::read_dir(remote_assets)? {
                let entry = entry?;
                if entry.file_type()?.is_file() {
                    std::fs::copy(entry.path(), local_assets.join(entry.file_name()))?;
                }
            }
        }
        activity_view::generate_html(&destination)?;
        Ok(destination)
    }

    /// Remove only the downloaded task folder; shared execution and audit history is retained.
    pub fn delete_download(&self, reference: &str) -> Result<PathBuf, TkoError> {
        let workspace = self.workspace.load(false)?;
        let task = workspace.task(reference)?;
        if !task.external {
            return Err(TkoError::new(
                ErrorKind::InvalidInput,
                "only downloaded tasks can be deleted",
            ));
        }
        let destination = self.resolve_folder(task)?;
        let metadata = std::fs::symlink_metadata(&destination)?;
        let root = self
            .workspace
            .sources
            .repository
            .paths
            .root_dir
            .canonicalize()?;
        let canonical = destination.canonicalize()?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() || !canonical.starts_with(root) {
            return Err(TkoError::new(
                ErrorKind::InvalidInput,
                "downloaded task path is not a local directory",
            ));
        }
        std::fs::remove_dir_all(&destination)?;
        Ok(destination)
    }

    fn remote_origin(&self, task: &CatalogTask, refresh: bool) -> Result<PathBuf, TkoError> {
        // Direct Git links need their own origin; the source index alone cannot resolve them.
        let index = self.workspace.sources.index(&task.source, refresh)?;
        let source = self
            .workspace
            .sources
            .repository
            .load_config()?
            .profile
            .sources
            .remove(&task.source)
            .ok_or_else(|| TkoError::new(ErrorKind::NotFound, "source not found"))?;
        let origin = if let Some(url) = &task.origin_url {
            let resolver = &self.workspace.sources;
            // Resolve the task's own GitHub README through the same cache.
            resolver.resolve_git_index(url, refresh)?
        } else if source.r#type == crate::repository::SourceType::Git {
            index
                .parent()
                .unwrap_or(Path::new("."))
                .join(&task.key)
                .join("README.md")
        } else {
            return Err(TkoError::new(
                ErrorKind::InvalidInput,
                "task has no remote origin",
            ));
        };
        origin
            .parent()
            .map(Path::to_owned)
            .ok_or_else(|| TkoError::new(ErrorKind::InvalidInput, "invalid task origin"))
    }

    pub fn run<R: CommandRunner, O: RunObserver>(
        &self,
        reference: &str,
        solution: &Path,
        timeout: u64,
        runner: R,
        settings: LanguagesSettings,
        observer: &mut O,
    ) -> Result<RunReport, TkoError> {
        let folder = self.folder(reference)?;
        if !folder.is_dir() {
            return Err(TkoError::new(
                ErrorKind::NotFound,
                "task is not available locally",
            ));
        }
        let cases = loader::discover(&folder, loader::DEFAULT_DIRECTORY_PATTERN)
            .map_err(|error| TkoError::new(ErrorKind::InvalidInput, error.to_string()))?
            .into_iter()
            .map(|item| item.case)
            .collect::<Vec<_>>();
        let report = run::execute_solution_with_settings(
            solution, &cases, timeout, runner, observer, settings,
        )?;
        let record = run::HistoryRecord {
            schema_version: 1,
            timestamp: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
            event_type: "execution".into(),
            reference: reference.into(),
            report: report.clone(),
        };
        audit::record_execution(
            &self.workspace.sources.repository,
            reference,
            &folder,
            solution,
            &record,
        )?;
        Ok(report)
    }
}

fn copy_task_directory(source: &Path, destination: &Path) -> Result<(), TkoError> {
    use std::fs;
    if destination.exists() {
        return Err(TkoError::new(
            ErrorKind::InvalidInput,
            "task destination already exists",
        ));
    }
    let parent = destination
        .parent()
        .ok_or_else(|| TkoError::new(ErrorKind::InvalidInput, "invalid task destination"))?;
    fs::create_dir_all(parent)?;
    let staging = destination.with_extension(format!("tko-stage-{}", std::process::id()));
    if staging.exists() {
        return Err(TkoError::new(
            ErrorKind::InvalidInput,
            "temporary destination already exists",
        ));
    }
    let result = crate::application::index_download::copy_folder(source, &staging)
        .and_then(|()| fs::rename(&staging, destination));
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result.map_err(Into::into)
}
