use std::{fs, process::Command};

fn run(dir: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_rko"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

fn fixture() -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "rko-run-options-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

fn write_two_case_python(root: &std::path::Path) {
    fs::write(root.join("solver.py"), "print(input())\n").unwrap();
    fs::write(root.join("cases.tio"), ">>>>>>>> INSERT first\ninput\n======== EXPECT\ninput\n<<<<<<<< FINISH\n\n>>>>>>>> INSERT second\nother\n======== EXPECT\nother\n<<<<<<<< FINISH\n").unwrap();
}

#[test]
fn run_accepts_multiple_targets_and_uses_language_for_autoload() {
    let root = fixture();
    write_two_case_python(&root);
    let output = run(&root, &["--json", "run", "--language", "py", "."]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["total"], 2);
    assert_eq!(report["passed"], 2);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn run_directory_matches_python_autoload_precedence_and_scope() {
    let root = fixture();
    fs::write(root.join("solver.py"), "print(input())\n").unwrap();
    fs::create_dir_all(root.join("src/py")).unwrap();
    fs::write(root.join("src/py/draft.py"), "print('wrong solver')\n").unwrap();
    fs::write(
        root.join("top.tio"),
        ">>>>>>>> INSERT top\nhello\n======== EXPECT\nhello\n<<<<<<<< FINISH\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("nested")).unwrap();
    fs::write(
        root.join("nested/hidden.tio"),
        ">>>>>>>> INSERT nested\nwrong\n======== EXPECT\nwrong\n<<<<<<<< FINISH\n",
    )
    .unwrap();

    let output = run(&root, &["--json", "run", "--language", "py", "."]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["total"], 1);
    assert_eq!(report["passed"], 1);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn run_autoload_prefers_language_folder_to_src_language_and_skips_private_files() {
    let root = fixture();
    fs::write(
        root.join("cases.tio"),
        ">>>>>>>> INSERT first\nhello\n======== EXPECT\nhello\n<<<<<<<< FINISH\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("py")).unwrap();
    fs::write(root.join("py/solver.py"), "print(input())\n").unwrap();
    fs::create_dir_all(root.join("src/py")).unwrap();
    fs::write(root.join("src/py/solver.py"), "print('wrong solver')\n").unwrap();
    fs::write(
        root.join("py/_private.py"),
        "print('wrong private solver')\n",
    )
    .unwrap();

    let output = run(&root, &["--json", "run", "--language", "py", "."]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["passed"], 1);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn run_explicit_case_sources_follow_python_format_order() {
    let root = fixture();
    fs::write(root.join("solver.py"), "print(input())\n").unwrap();
    fs::write(
        root.join("a.tio"),
        ">>>>>>>> INSERT tio\ntio-input\n======== EXPECT\ntio-input\n<<<<<<<< FINISH\n",
    )
    .unwrap();
    fs::write(
        root.join("z.toml"),
        "[[tests]]\nlabel = 'toml'\ninput = 'toml-input'\noutput = 'toml-input'\n",
    )
    .unwrap();

    let output = run(&root, &["--json", "run", "solver.py", "a.tio", "z.toml"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["cases"][0]["name"], "toml");
    assert_eq!(report["cases"][1]["name"], "tio");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn run_without_test_sources_executes_one_free_run() {
    let root = fixture();
    fs::write(root.join("free.py"), "print('free output')\n").unwrap();
    let output = run(&root, &["run", "free.py"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        "free output"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn run_index_selects_one_zero_based_case_and_checks_bounds() {
    let root = fixture();
    write_two_case_python(&root);
    let output = run(
        &root,
        &["--json", "run", "--index", "1", "solver.py", "cases.tio"],
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["total"], 1);
    assert_eq!(report["passed"], 1);
    let positional_timeout = run(&root, &["--json", "run", "solver.py", "cases.tio", "0"]);
    let report: serde_json::Value = serde_json::from_slice(&positional_timeout.stdout).unwrap();
    assert_eq!(report["total"], 2);
    let invalid = run(&root, &["run", "--index", "2", "solver.py", "cases.tio"]);
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("index out of bounds"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn run_filter_eval_compact_none_and_all_are_exposed_and_operational() {
    let root = fixture();
    fs::write(
        root.join("solver.py"),
        "import sys\n# @DROP\nprint('hidden')\n# @KEEP\nprint(input())\n",
    )
    .unwrap();
    fs::write(root.join("cases.tio"),">>>>>>>> INSERT fail\none\n======== EXPECT\nwrong\n<<<<<<<< FINISH\n\n>>>>>>>> INSERT pass\nthree\n======== EXPECT\nthree\n<<<<<<<< FINISH\n").unwrap();
    let filtered = run(
        &root,
        &["run", "--filter", "--language", "py", "--eval", "."],
    );
    assert!(!filtered.status.success());
    assert!(String::from_utf8_lossy(&filtered.stdout).contains("50% passed (1/2 tests)"));
    let compact = run(
        &root,
        &["run", "--language", "py", "--compact", "--none", "."],
    );
    let compact_text = String::from_utf8_lossy(&compact.stdout);
    assert!(!compact_text.contains("wrong_output"));
    assert!(!compact_text.contains("EXPECTED"));
    let conflict = run(&root, &["run", "--all", "--none", "solver.py", "cases.tio"]);
    assert!(!conflict.status.success());
    fs::remove_dir_all(root).unwrap();
}
