use serde_json::Value;
use std::process::Command;

fn run(command: &str, manifest: &str) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_rko"))
        .args(["debug", command, manifest])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn cio_corpus_matches_python_oracle() {
    let actual = run("compat-cio", "tests/compat/fixtures/cio/manifest.json");
    let expected: Value =
        serde_json::from_str(include_str!("compat/cio-markdown.expected.json")).unwrap();
    assert_eq!(actual["cio"], expected["cio"]);
}

#[test]
fn markdown_loader_matches_python_oracle() {
    let actual = run(
        "compat-markdown",
        "tests/compat/fixtures/markdown/manifest.json",
    );
    let expected: Value =
        serde_json::from_str(include_str!("compat/cio-markdown.expected.json")).unwrap();
    assert_eq!(actual["markdown"], expected["markdown"]);
}

#[test]
fn cio_uses_only_fenced_blocks() {
    let actual = run("compat-cio", "tests/compat/fixtures/cio/manifest.json");
    assert_eq!(actual["cio"][0]["cases"].as_array().unwrap().len(), 0);
    assert_eq!(actual["cio"][1]["cases"][0]["name"], "cercado");
}
