//! Estado de navegação independente do adaptador visual.
use crate::{
    application::{
        run::{RunObserver, RunReport},
        task::TaskService,
        workspace::Workspace,
    },
    catalog::CatalogTask,
    config::LanguagesSettings,
    error::{ErrorKind, TkoError},
    executor::CommandRunner,
    remote::GitClient,
};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SessionView {
    #[default]
    Catalog,
    Task(String),
}

#[derive(Debug, Clone, Default)]
pub struct SessionState {
    pub view: SessionView,
    pub selected: Option<String>,
    pub last_report: Option<RunReport>,
}

impl SessionState {
    pub fn active_task<'a>(&self, workspace: &'a Workspace) -> Result<&'a CatalogTask, TkoError> {
        match &self.view {
            SessionView::Task(reference) => workspace.task(reference),
            SessionView::Catalog => Err(TkoError::new(ErrorKind::InvalidInput, "no active task")),
        }
    }

    pub fn run_active<C: GitClient, R: CommandRunner, O: RunObserver>(
        &mut self,
        tasks: &TaskService<C>,
        solution: &Path,
        timeout: u64,
        runner: R,
        settings: LanguagesSettings,
        observer: &mut O,
    ) -> Result<&RunReport, TkoError> {
        let reference = match &self.view {
            SessionView::Task(reference) => reference.clone(),
            SessionView::Catalog => {
                return Err(TkoError::new(ErrorKind::InvalidInput, "no active task"));
            }
        };
        self.last_report = None;
        let report = tasks.run(&reference, solution, timeout, runner, settings, observer)?;
        self.record_report(&reference, report)?;
        Ok(self.last_report.as_ref().expect("report recorded"))
    }

    pub fn select(&mut self, workspace: &Workspace, reference: &str) -> Result<(), TkoError> {
        workspace.task(reference)?;
        self.selected = Some(reference.to_owned());
        Ok(())
    }

    pub fn open_task(&mut self, workspace: &Workspace, reference: &str) -> Result<(), TkoError> {
        self.select(workspace, reference)?;
        self.view = SessionView::Task(reference.to_owned());
        self.last_report = None;
        Ok(())
    }

    pub fn back(&mut self) {
        self.view = SessionView::Catalog;
        self.last_report = None;
    }

    pub fn record_report(&mut self, reference: &str, report: RunReport) -> Result<(), TkoError> {
        if !matches!(&self.view, SessionView::Task(key) if key == reference) {
            return Err(TkoError::new(
                crate::error::ErrorKind::InvalidInput,
                "task is no longer active",
            ));
        }
        self.last_report = Some(report);
        Ok(())
    }

    pub fn reconcile(&mut self, workspace: &Workspace) {
        if self
            .selected
            .as_deref()
            .is_some_and(|key| workspace.task(key).is_err())
        {
            self.selected = None;
        }
        if let SessionView::Task(key) = &self.view
            && workspace.task(key).is_err()
        {
            self.back();
        }
    }
}
