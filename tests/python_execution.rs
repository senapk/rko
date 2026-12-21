use std::{
    fs,
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde::Deserialize;
use tko::{
    application::run::{self, ReportedCase},
    case::Case,
    config::LanguagesSettings,
    executor::{self, CaseStatus},
    parser::tio,
    presentation::{self, DiffMode},
    solver::SolverBuilder,
};

const FIXTURES: &str = "tests/fixtures/python-run";

#[derive(Deserialize)]
struct Scenario {
    name: String,
    folder: String,
    files: Vec<String>,
    cases: Vec<ExpectedCase>,
}

#[derive(Deserialize)]
struct ExpectedCase {
    name: String,
    status: CaseStatus,
    received: Option<String>,
}

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("rko-python-run-{}-{id}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn run_results_match_the_python_unit_runner() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(FIXTURES);
    let scenarios: Vec<Scenario> =
        serde_json::from_str(include_str!("fixtures/python-run/expected.json")).unwrap();
    let scratch = Scratch::new();
    for scenario in scenarios {
        let folder = scratch.0.join(&scenario.name);
        fs::create_dir(&folder).unwrap();
        for entry in fs::read_dir(fixtures.join(&scenario.folder)).unwrap() {
            let entry = entry.unwrap();
            fs::copy(entry.path(), folder.join(entry.file_name())).unwrap();
        }
        let path = folder.join("cases.tio");
        let cases = tio::parse(&fs::read_to_string(&path).unwrap(), &path);
        let settings = LanguagesSettings::load(&folder.join("programming-languages.toml"));
        let files = scenario
            .files
            .iter()
            .map(|file| folder.join(file))
            .collect();
        let mut solver = SolverBuilder::new(files, settings).unwrap();
        solver.prepare().unwrap();
        let report = run::execute(&solver, &cases, Some(Duration::from_secs(5)), false).unwrap();
        assert!(
            report.compile_error.is_none(),
            "{}: {:?}",
            scenario.name,
            report.compile_error
        );
        let total = scenario.cases.len();
        let passed = scenario
            .cases
            .iter()
            .filter(|case| case.status == CaseStatus::Success)
            .count();
        assert_eq!(
            (report.total, report.passed, report.percent, report.untested),
            (total, passed, (passed * 100 / total) as u8, 0),
            "{}",
            scenario.name
        );
        assert_eq!(report.cases.len(), total, "{}", scenario.name);
        for (index, (actual, expected)) in report.cases.iter().zip(&scenario.cases).enumerate() {
            assert_eq!(
                actual.name,
                expected.name,
                "{} case {}",
                scenario.name,
                index + 1
            );
            assert_eq!(
                actual.execution.status,
                expected.status,
                "{} case {}",
                scenario.name,
                index + 1
            );
            if let Some(received) = &expected.received {
                assert_eq!(
                    &actual.execution.received,
                    received,
                    "{} case {}",
                    scenario.name,
                    index + 1
                );
            } else {
                assert!(
                    actual
                        .execution
                        .received
                        .starts_with("Runtime Exception\nreturn code:")
                );
                assert!(!actual.execution.execution.timed_out);
            }
        }
        if let Some(first_error) = scenario
            .cases
            .iter()
            .position(|case| case.status == CaseStatus::ExecutionError)
        {
            let aborted =
                run::execute(&solver, &cases, Some(Duration::from_secs(5)), true).unwrap();
            assert_eq!(aborted.cases.len(), first_error + 1);
            assert_eq!(aborted.untested, total - first_error - 1);
        }
    }
}

#[test]
fn python_runtime_diagnostic_flows_from_execution_to_received_once() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(FIXTURES)
        .join("exception.py");
    let case = Case {
        name: "exception".into(),
        input: String::new(),
        expected: "ok\n".into(),
        grade: None,
        source: source.clone(),
    };
    let execution = executor::run_case(
        &case,
        &["python3".into(), source.display().to_string()],
        source.parent(),
        Some(Duration::from_secs(5)),
    )
    .unwrap();
    assert_eq!(execution.status, CaseStatus::ExecutionError);
    assert!(execution.execution.stderr.contains("Exception: Out"));
    assert_eq!(execution.received.matches("Exception: Out").count(), 1);
    let reported = ReportedCase {
        name: case.name.clone(),
        source: source.display().to_string(),
        execution,
    };
    for mode in [DiffMode::Down, DiffMode::Side] {
        let output = presentation::build_case_output(&case, &reported, mode, 160)
            .into_iter()
            .map(|line| line.plain_text())
            .collect::<Vec<_>>()
            .join("\n");
        let (_, received) = output.split_once("RECEBIDO").unwrap();
        assert_eq!(received.matches("Exception: Out").count(), 1);
        assert!(!output.contains("STDERR"));
    }
}
