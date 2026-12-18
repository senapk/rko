//! Orquestração mínima de casos já carregados e um solver preparado.
use crate::{
    case::Case,
    executor::{CaseExecution, CaseStatus, CommandRunner, SystemRunner},
    solver::SolverBuilder,
};
use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use std::{io, path::Path, time::Duration};

use crate::{
    config::LanguagesSettings,
    error::{ErrorKind, TkoError},
    loader,
    repository::Repository,
    solver::timeout_seconds,
};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RunReport {
    pub total: usize,
    pub passed: usize,
    pub percent: u8,
    pub untested: usize,
    pub compile_error: Option<String>,
    pub cases: Vec<ReportedCase>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HistoryRecord {
    pub schema_version: u32,
    pub timestamp: String,
    #[serde(rename = "type", default = "default_history_type")]
    pub event_type: String,
    pub reference: String,
    pub report: RunReport,
}

fn default_history_type() -> String {
    "execution".to_owned()
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ReportedCase {
    pub name: String,
    pub source: String,
    pub execution: CaseExecution,
}

/// Observa a execução sem acoplar o serviço a terminal, TUI ou web.
pub trait RunObserver {
    fn compilation_failed(&mut self, _message: &str) {}
    fn case_finished(&mut self, _case: &ReportedCase) {}
    fn case_finished_with_input(&mut self, _input: &Case, case: &ReportedCase) {
        self.case_finished(case);
    }
}

struct NoopObserver;

impl RunObserver for NoopObserver {}

/// Código de processo estável para integração com shell e CI.
pub fn exit_code(report: &RunReport) -> u8 {
    if report.compile_error.is_some() {
        return 2;
    }
    if report
        .cases
        .iter()
        .any(|case| case.execution.status == CaseStatus::ExecutionError)
    {
        return 3;
    }
    if report.passed < report.total {
        return 1;
    }
    0
}

pub fn execute<R>(
    solver: &SolverBuilder<R>,
    cases: &[Case],
    timeout: Option<Duration>,
    abort_on_execution_error: bool,
) -> io::Result<RunReport>
where
    R: crate::executor::CommandRunner,
{
    let mut observer = NoopObserver;
    execute_with_observer(
        solver,
        cases,
        timeout,
        abort_on_execution_error,
        &mut observer,
    )
}

/// Executa casos e notifica um adaptador a cada evento observável.
pub fn execute_with_observer<R, O>(
    solver: &SolverBuilder<R>,
    cases: &[Case],
    timeout: Option<Duration>,
    abort_on_execution_error: bool,
    observer: &mut O,
) -> io::Result<RunReport>
where
    R: crate::executor::CommandRunner,
    O: RunObserver,
{
    if let Some(error) = solver.compile_error() {
        observer.compilation_failed(error);
        return Ok(RunReport {
            total: cases.len(),
            passed: 0,
            percent: 0,
            untested: cases.len(),
            compile_error: Some(error.to_owned()),
            cases: Vec::new(),
        });
    }
    let mut results = Vec::with_capacity(cases.len());
    for case in cases {
        let result = solver.run_case(case, timeout)?;
        let stop = abort_on_execution_error && result.status == CaseStatus::ExecutionError;
        let reported = ReportedCase {
            name: case.name.clone(),
            source: case.source.to_string_lossy().into_owned(),
            execution: result,
        };
        observer.case_finished_with_input(case, &reported);
        results.push(reported);
        if stop {
            break;
        }
    }
    let passed = results
        .iter()
        .filter(|result| result.execution.status == CaseStatus::Success)
        .count();
    let total = cases.len();
    Ok(RunReport {
        total,
        passed,
        percent: passed
            .checked_mul(100)
            .and_then(|value| value.checked_div(total))
            .unwrap_or(0) as u8,
        untested: total.saturating_sub(results.len()),
        compile_error: None,
        cases: results,
    })
}

pub fn execute_solution(solution: &Path, cases: &[Case], timeout: u64) -> io::Result<RunReport> {
    execute_solution_with_runner(solution, cases, timeout, SystemRunner)
}

/// Executa uma solução com um runner injetável, isolando a aplicação do sistema.
pub fn execute_solution_with_runner<R: CommandRunner>(
    solution: &Path,
    cases: &[Case],
    timeout: u64,
    runner: R,
) -> io::Result<RunReport> {
    let mut observer = NoopObserver;
    execute_solution_with_observer(solution, cases, timeout, runner, &mut observer)
}

/// Variante observável usada por presenters de progresso e adaptadores
/// interativos, sem fazer o serviço escrever diretamente na saída.
pub fn execute_solution_with_observer<R: CommandRunner, O: RunObserver>(
    solution: &Path,
    cases: &[Case],
    timeout: u64,
    runner: R,
    observer: &mut O,
) -> io::Result<RunReport> {
    let parent = solution.parent().unwrap_or(Path::new("."));
    let settings = LanguagesSettings::load(&parent.join("programming-languages.toml"));
    execute_solution_with_settings(solution, cases, timeout, runner, observer, settings)
}

pub fn execute_solution_with_settings<R: CommandRunner, O: RunObserver>(
    solution: &Path,
    cases: &[Case],
    timeout: u64,
    runner: R,
    observer: &mut O,
    settings: LanguagesSettings,
) -> io::Result<RunReport> {
    let mut solver =
        crate::solver::SolverBuilder::with_runner(vec![solution.to_owned()], settings, runner)?;
    solver.prepare()?;
    execute_with_observer(&solver, cases, timeout_seconds(timeout), false, observer)
}

pub fn execute_source<C: crate::remote::GitClient>(
    repository: &Repository,
    source: &crate::application::source::SourceService<C>,
    label: &str,
    solution: &Path,
    element: Option<&str>,
    timeout: u64,
    refresh: bool,
) -> Result<(RunReport, Option<std::path::PathBuf>), TkoError> {
    execute_source_with_runner(
        repository,
        source,
        label,
        solution,
        element,
        timeout,
        refresh,
        SystemRunner,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn execute_source_with_runner<C: crate::remote::GitClient, R: CommandRunner>(
    repository: &Repository,
    source: &crate::application::source::SourceService<C>,
    label: &str,
    solution: &Path,
    element: Option<&str>,
    timeout: u64,
    refresh: bool,
    runner: R,
) -> Result<(RunReport, Option<std::path::PathBuf>), TkoError> {
    let settings = LanguagesSettings::load(
        &solution
            .parent()
            .unwrap_or(Path::new("."))
            .join("programming-languages.toml"),
    );
    execute_source_with_runner_and_settings(
        repository, source, label, solution, element, timeout, refresh, runner, settings,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn execute_source_with_runner_and_settings<C: crate::remote::GitClient, R: CommandRunner>(
    repository: &Repository,
    source: &crate::application::source::SourceService<C>,
    label: &str,
    solution: &Path,
    element: Option<&str>,
    timeout: u64,
    refresh: bool,
    runner: R,
    settings: LanguagesSettings,
) -> Result<(RunReport, Option<std::path::PathBuf>), TkoError> {
    let cases = match element {
        Some(element) => {
            let path = source.element(label, element, refresh)?;
            (
                loader::parse_source(&path, loader::DEFAULT_DIRECTORY_PATTERN)
                    .map_err(|error| TkoError::new(ErrorKind::InvalidInput, error.to_string()))?,
                Some(path),
            )
        }
        None => (source.cases(label, refresh)?, None),
    };
    let mut observer = NoopObserver;
    let report = execute_solution_with_settings(
        solution,
        &cases.0,
        timeout,
        runner,
        &mut observer,
        settings,
    )
    .map_err(TkoError::from)?;
    if let Some(element) = element {
        let reference = format!("{label}@{element}");
        let record = HistoryRecord {
            schema_version: 1,
            timestamp: Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true),
            event_type: "execution".to_owned(),
            reference: reference.clone(),
            report: report.clone(),
        };
        let history = repository.append_history(&reference, &record)?;
        return Ok((report, Some(history)));
    }
    Ok((report, None))
}
