use std::{path::Path, time::Duration};
use tko::{
    case::Case,
    executor::{CaseStatus, run, run_case},
};

#[test]
fn captures_stdin_stdout_stderr_and_exit_code() {
    let result = run(
        [
            "sh",
            "-c",
            "read value; printf 'out:%s' \"$value\"; printf 'err' >&2; exit 7",
        ],
        "entrada",
        None,
        None,
    )
    .unwrap();
    assert_eq!(result.return_code, 7);
    assert_eq!(result.stdout, "out:entrada");
    assert_eq!(result.stderr, "err");
    assert!(!result.timed_out);
}

#[test]
fn runs_in_requested_folder() {
    let result = run(["pwd"], "", Some(Path::new("/tmp")), None).unwrap();
    assert_eq!(result.stdout.trim_end(), "/tmp");
}

#[test]
fn timeout_kills_process_and_reports_failure() {
    let result = run(["sleep", "2"], "", None, Some(Duration::from_millis(30))).unwrap();
    assert_eq!(result.return_code, 1);
    assert!(result.timed_out);
    assert!(result.stderr.contains("processo abortado depois"));
}

#[test]
fn missing_command_is_reported_without_panicking() {
    let error = run(["tko-command-that-does-not-exist"], "", None, None).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    assert!(error.to_string().contains("command not found"));
}

#[test]
fn evaluates_case_success_and_wrong_output() {
    let case = Case {
        name: "x".into(),
        input: "abc\n".into(),
        expected: "abc\n".into(),
        grade: None,
        source: ".".into(),
    };
    let command = vec!["cat".into()];
    let result = run_case(&case, &command, None, None).unwrap();
    assert_eq!(result.status, CaseStatus::Success);
    let wrong = Case {
        expected: "different\n".into(),
        ..case
    };
    assert_eq!(
        run_case(&wrong, &command, None, None).unwrap().status,
        CaseStatus::WrongOutput
    );
}

#[test]
fn case_runtime_error_preserves_diagnostic_shape() {
    let case = Case {
        name: "x".into(),
        input: "".into(),
        expected: "".into(),
        grade: None,
        source: ".".into(),
    };
    let command = vec!["sh".into(), "-c".into(), "printf boom >&2; exit 3".into()];
    let result = run_case(&case, &command, None, None).unwrap();
    assert_eq!(result.status, CaseStatus::ExecutionError);
    assert!(result.received.contains("Runtime Exception\nreturn code:3"));
    assert!(result.received.contains("boom"));
}
