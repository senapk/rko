use tko::{
    application::run::{ReportedCase, RunReport},
    executor::{CaseExecution, CaseStatus, Execution},
    presentation,
    styled_text::RenderMode,
};

fn case(status: CaseStatus) -> ReportedCase {
    ReportedCase {
        name: "example".to_owned(),
        source: "example.in".to_owned(),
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
    }
}

#[test]
fn presentation_is_derived_without_changing_the_report() {
    let report = RunReport {
        total: 3,
        passed: 1,
        percent: 33,
        untested: 0,
        compile_error: None,
        cases: vec![
            case(CaseStatus::Success),
            case(CaseStatus::WrongOutput),
            case(CaseStatus::ExecutionError),
        ],
    };

    let lines = presentation::run_report(&report);

    assert_eq!(lines[0].plain_text(), "=> ✓ ω ϵ");
    assert_eq!(lines[1].plain_text(), "1 / 3 passed (33%)");
    let colors = lines[0]
        .runs
        .iter()
        .filter_map(|run| run.style.foreground)
        .collect::<Vec<_>>();
    assert_eq!(colors, vec!['g', 'r', 'y']);
    assert_eq!(report.passed, 1);

    let ansi = presentation::render_run_report(&report, RenderMode::Color).join("\n");
    assert!(ansi.contains("\x1b[32m✓\x1b[0m"));
    assert!(ansi.contains("\x1b[31mω\x1b[0m"));
    assert!(ansi.contains("\x1b[33mϵ\x1b[0m"));

    let plain = presentation::render_run_report(&report, RenderMode::Plain).join("\n");
    assert!(!plain.contains('\x1b'));
    assert_eq!(plain, "=> ✓ ω ϵ\n1 / 3 passed (33%)");
}

#[test]
fn compilation_error_is_presented_as_a_styled_diagnostic() {
    let report = RunReport {
        total: 1,
        passed: 0,
        percent: 0,
        untested: 1,
        compile_error: Some("missing semicolon".to_owned()),
        cases: Vec::new(),
    };

    let lines = presentation::run_report(&report);

    assert_eq!(
        lines[0].plain_text(),
        "c compilation error: missing semicolon"
    );
    assert_eq!(lines[0].runs[1].style.foreground, Some('r'));
}
