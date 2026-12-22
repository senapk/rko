//! Operações sobre uma tarefa identificada pela chave do catálogo.
use crate::{
    application::{
        audit,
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
            return Ok(destination);
        }
        // Direct Git links need their own origin; the source index alone cannot resolve them.
        let index = self.workspace.sources.index(&task.source, false)?;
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
            resolver.resolve_git_index(url, false)?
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
        copy_task_directory(
            origin
                .parent()
                .ok_or_else(|| TkoError::new(ErrorKind::InvalidInput, "invalid task origin"))?,
            &destination,
        )?;
        Ok(destination)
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
