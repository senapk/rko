use serde_json::Value;
use std::process::{Command, Output};

fn cli(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rko"))
        .args(arguments)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap()
}

#[test]
fn all_34_vpl_scenarios_match_python_including_exports_and_errors() {
    let result = cli(&[
        "debug",
        "compat-vpl",
        "tests/compat/fixtures/vpl/manifest.json",
    ]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let actual: Value = serde_json::from_slice(&result.stdout).unwrap();
    let expected: Value = serde_json::from_str(include_str!("compat/vpl.expected.json")).unwrap();
    assert_eq!(actual["schema_version"], expected["schema_version"]);
    let actual = actual["scenarios"].as_array().unwrap();
    let expected = expected["scenarios"].as_array().unwrap();
    assert_eq!(actual.len(), 34);
    assert_eq!(actual.len(), expected.len());
    for (actual, expected) in actual.iter().zip(expected) {
        assert_eq!(actual, expected, "scenario {}", expected["id"]);
    }
}

#[test]
fn invalid_grade_fails_cli_without_partial_cases() {
    let result = cli(&[
        "debug",
        "parse-vpl",
        "tests/compat/fixtures/vpl/grade-invalid-second.cases",
    ]);
    assert_eq!(result.status.code(), Some(1));
    assert!(result.stdout.is_empty());
    assert!(String::from_utf8_lossy(&result.stderr).contains("invalid literal for int()"));
}

#[test]
fn single_file_exports_vpl_with_literal_quotes() {
    let result = cli(&[
        "debug",
        "parse-vpl",
        "tests/compat/fixtures/vpl/basic.cases",
    ]);
    assert!(result.status.success());
    let cases: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(cases[0]["vpl"], "case=soma\ninput=1 2\noutput=\"3\n\"\n");
}
