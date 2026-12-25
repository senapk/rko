use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    process::Command,
};
use tko::{
    application::toml::{Failure, extract},
    parser::toml,
};

#[test]
fn all_46_toml_scenarios_match_python() {
    let result = Command::new(env!("CARGO_BIN_EXE_rko"))
        .args([
            "debug",
            "compat-toml",
            "tests/compat/fixtures/toml/manifest.json",
        ])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(result.stderr.is_empty());
    let actual: Value = serde_json::from_slice(&result.stdout).unwrap();
    let expected: Value = serde_json::from_str(include_str!("compat/toml.expected.json")).unwrap();
    assert_eq!(actual["empty_template"], expected["empty_template"]);
    let scenarios = actual["scenarios"].as_array().unwrap();
    let oracle = expected["scenarios"].as_array().unwrap();
    assert_eq!(scenarios.len(), 46);
    assert_eq!(scenarios.len(), oracle.len());
    for (actual, expected) in scenarios.iter().zip(oracle) {
        assert_eq!(actual, expected, "scenario {}", expected["id"]);
    }
}

#[test]
fn includes_are_processed_first_and_cycles_stop_with_injected_reader() {
    let mut reads = 0;
    let mut loader = |_origin: &Path, _target: &str| -> Result<(PathBuf, String), Failure> {
        reads += 1;
        Ok((PathBuf::from("/root.toml"), "tests=[]".into()))
    };
    let report = extract(
        "load='root.toml'\n[[tests]]\ninput='x'\noutput='y'",
        Path::new("/root.toml"),
        &mut loader,
    );
    assert!(report.error.is_none());
    assert_eq!(report.units.len(), 1);
    assert_eq!(reads, 1); // O Python lê o arquivo antes de verificar visited.
}

#[test]
fn invalid_document_does_not_call_reader() {
    let report = extract(
        "load=[invalid",
        Path::new("/root.toml"),
        &mut |_origin, _target| panic!("TOML inválido não deve resolver load"),
    );
    assert!(report.error.is_none());
    assert!(report.units.is_empty());
}

#[test]
fn warnings_survive_later_invalid_case_without_partial_units() {
    let report = extract(
        "tests=[{label='sem'},7]",
        Path::new("/root.toml"),
        &mut |_origin, _target| panic!("sem load"),
    );
    assert!(matches!(report.error, Some(Failure::InvalidCase(2))));
    assert_eq!(report.warnings.len(), 1);
    assert!(report.units.is_empty());
}

#[test]
fn export_keeps_reference_empty_string_behavior() {
    let unit = toml::Unit {
        label: toml::Value::String(String::new()),
        input: String::new(),
        expected: String::new(),
    };
    assert_eq!(
        toml::export(&unit),
        "[[tests]]\ninput = '''\n\n'''\noutput = '''\n\n'''\n"
    );
}
