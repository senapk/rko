use serde_json::Value;
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

fn cli(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rko"))
        .args(arguments)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("executar CLI Rust")
}

#[test]
fn all_31_scenarios_match_python_oracle() {
    let result = cli(&[
        "debug",
        "compat-tio",
        "tests/compat/fixtures/tio/manifest.json",
    ]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(result.stderr.is_empty());
    let actual: Value = serde_json::from_slice(&result.stdout).unwrap();
    let expected: Value = serde_json::from_str(include_str!("compat/tio.expected.json")).unwrap();
    assert_eq!(actual["schema_version"], expected["schema_version"]);
    let actual = actual["scenarios"].as_array().unwrap();
    let expected = expected["scenarios"].as_array().unwrap();
    assert_eq!(actual.len(), 31);
    assert_eq!(actual.len(), expected.len());
    for (actual, expected) in actual.iter().zip(expected) {
        assert_eq!(actual, expected, "scenario {}", expected["id"]);
    }
}

#[test]
fn single_file_uses_explicit_source_and_preserves_large_integer() {
    let result = cli(&[
        "debug",
        "parse-tio",
        "tests/compat/fixtures/tio/grade-large.tio",
        "--source",
        "logical.tio",
    ]);
    assert!(result.status.success());
    let cases: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(cases[0]["source"], "logical.tio");
    assert_eq!(
        cases[0]["grade"].to_string(),
        "123456789012345678901234567890"
    );
}

#[test]
fn missing_file_and_invalid_arguments_fail_without_json() {
    for arguments in [
        vec!["debug", "parse-tio", "not-a-real-file.tio"],
        vec!["unknown"],
        vec![],
    ] {
        let result = cli(&arguments);
        assert_eq!(result.status.code(), Some(1));
        assert!(result.stdout.is_empty());
        assert!(!result.stderr.is_empty());
    }
}

#[test]
fn help_is_available() {
    let result = cli(&["--help"]);
    assert!(result.status.success());
    let help = String::from_utf8_lossy(&result.stdout);
    assert!(help.contains("  debug"));
    assert!(!help.contains("parse-tio"));
    let debug = cli(&["debug", "--help"]);
    assert!(debug.status.success());
    let debug_help = String::from_utf8_lossy(&debug.stdout);
    assert!(debug_help.contains("parse-tio"));
    assert!(debug_help.contains("run-command"));
}

#[test]
fn corpus_rejects_escaping_path_and_duplicate_ids() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/tio-cli-negative-tests");
    fs::create_dir_all(&directory).unwrap();
    fs::write(directory.join("input.tio"), "").unwrap();
    for manifest in [
        r#"[{"id":"outside","file":"../../Cargo.toml"}]"#,
        r#"[{"id":"same","file":"input.tio"},{"id":"same","file":"input.tio"}]"#,
    ] {
        let path = directory.join("manifest.json");
        fs::write(&path, manifest).unwrap();
        let result = cli(&["debug", "compat-tio", path.to_str().unwrap()]);
        assert_eq!(result.status.code(), Some(1));
        assert!(result.stdout.is_empty());
    }
}
