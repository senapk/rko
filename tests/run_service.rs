use std::{io, path::PathBuf};
use tko::{
    application::{
        run::{ReportedCase, RunReport, exit_code},
        source::SourceService,
    },
    executor::{CaseExecution, CaseStatus, CommandRunner, Execution},
    repository::{Repository, Source},
};

fn report(status: Option<CaseStatus>, compile_error: Option<&str>) -> RunReport {
    let cases = status
        .map(|status| ReportedCase {
            name: "case".into(),
            source: PathBuf::from("case.tio").display().to_string(),
            execution: CaseExecution {
                status,
                received: String::new(),
                execution: Execution {
                    return_code: 0,
                    stdout: String::new(),
                    stderr: String::new(),
                    timed_out: false,
                },
            },
        })
        .into_iter()
        .collect();
    RunReport {
        total: usize::from(status.is_some()),
        passed: usize::from(status == Some(CaseStatus::Success)),
        percent: 0,
        untested: 0,
        compile_error: compile_error.map(str::to_owned),
        cases,
    }
}

#[test]
fn exit_codes_distinguish_success_wrong_runtime_and_compile() {
    assert_eq!(exit_code(&report(Some(CaseStatus::Success), None)), 0);
    assert_eq!(exit_code(&report(Some(CaseStatus::WrongOutput), None)), 1);
    assert_eq!(
        exit_code(&report(Some(CaseStatus::ExecutionError), None)),
        3
    );
    assert_eq!(exit_code(&report(None, Some("compiler failed"))), 2);
}

#[test]
fn run_report_is_json_ready_for_cli_consumers() {
    let value = serde_json::to_value(report(Some(CaseStatus::WrongOutput), None)).unwrap();
    assert_eq!(value["total"], 1);
    assert_eq!(value["passed"], 0);
    assert_eq!(value["compile_error"], serde_json::Value::Null);
    assert_eq!(value["cases"][0]["execution"]["status"], "WRONG_OUTPUT");
}

#[derive(Clone)]
struct CompileFailureRunner;

impl CommandRunner for CompileFailureRunner {
    fn run(
        &self,
        _command: &[String],
        _input: &str,
        _folder: Option<&std::path::Path>,
        _timeout: Option<std::time::Duration>,
    ) -> io::Result<Execution> {
        Ok(Execution {
            return_code: 1,
            stdout: String::new(),
            stderr: "compiler failed".into(),
            timed_out: false,
        })
    }
}

#[test]
fn execute_solution_accepts_an_injected_runner() {
    let directory = std::env::temp_dir().join(format!("tko-runner-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    let solution = directory.join("main.rust");
    std::fs::write(&solution, "not valid rust").unwrap();
    let report = tko::application::run::execute_solution_with_runner(
        &solution,
        &[],
        0,
        CompileFailureRunner,
    )
    .unwrap();
    assert_eq!(exit_code(&report), 2);
    assert_eq!(report.compile_error.as_deref(), Some("compiler failed"));
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn execute_source_accepts_an_injected_runner() {
    let directory = std::env::temp_dir().join(format!("tko-source-runner-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(
        directory.join("cases.tio"),
        ">>>>>>>> INSERT case\ninput\n======== EXPECT\noutput\n<<<<<<<< FINISH\n",
    )
    .unwrap();
    let solution = directory.join("main.rust");
    std::fs::write(&solution, "not valid rust").unwrap();
    let repository = Repository::init(&directory).unwrap();
    repository
        .set_source("labs", Source::local("cases.tio", true))
        .unwrap();
    let service = SourceService::new(repository.clone());
    let (report, history) = tko::application::run::execute_source_with_runner(
        &repository,
        &service,
        "labs",
        &solution,
        None,
        0,
        false,
        CompileFailureRunner,
    )
    .unwrap();
    assert_eq!(report.total, 1);
    assert_eq!(exit_code(&report), 2);
    assert!(history.is_none());
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn execute_source_element_saves_history_with_injected_runner() {
    let directory = std::env::temp_dir().join(format!("tko-element-runner-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(
        directory.join("element.tio"),
        ">>>>>>>> INSERT case\ninput\n======== EXPECT\noutput\n<<<<<<<< FINISH\n",
    )
    .unwrap();
    let solution = directory.join("main.rust");
    std::fs::write(&solution, "not valid rust").unwrap();
    let repository = Repository::init(&directory).unwrap();
    repository
        .set_source("labs", Source::local("element.tio", true))
        .unwrap();
    let service = SourceService::new(repository.clone());
    let (report, history) = tko::application::run::execute_source_with_runner(
        &repository,
        &service,
        "labs",
        &solution,
        Some("element.tio"),
        0,
        false,
        CompileFailureRunner,
    )
    .unwrap();
    assert_eq!(exit_code(&report), 2);
    let history = history.expect("element execution must save history");
    assert!(history.is_file());
    assert!(history.starts_with(repository.paths.history_folder()));
    let history_json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&history).unwrap()).unwrap();
    assert_eq!(history_json["schema_version"], 1);
    assert_eq!(history_json["reference"], "labs@element.tio");
    assert_eq!(history_json["report"]["compile_error"], "compiler failed");
    assert!(
        chrono::DateTime::parse_from_rfc3339(history_json["timestamp"].as_str().unwrap()).is_ok()
    );
    std::fs::remove_dir_all(directory).unwrap();
}
