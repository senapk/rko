use std::{fs, path::Path, process::Command};

fn rko() -> Command {
    Command::new(env!("CARGO_BIN_EXE_rko"))
}

#[test]
fn newest_prints_the_latest_nested_file_and_older_is_rejected() {
    let root = tempfile::tempdir().unwrap();
    let nested = root.path().join("nested");
    fs::create_dir(&nested).unwrap();
    fs::write(root.path().join("first"), "one").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(10));
    let newest = nested.join("latest");
    fs::write(&newest, "two").unwrap();

    let output = rko()
        .args(["tool", "newest"])
        .arg(root.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        newest.to_string_lossy()
    );

    let legacy = rko()
        .args(["tool", "older"])
        .arg(root.path())
        .output()
        .unwrap();
    assert!(!legacy.status.success());
    assert!(String::from_utf8_lossy(&legacy.stderr).contains("unrecognized subcommand"));
}

#[test]
fn diff_file_mode_and_filter_update_work_through_cli() {
    let root = tempfile::tempdir().unwrap();
    let left = root.path().join("left.txt");
    let right = root.path().join("right.txt");
    fs::write(&left, "same\nold\n").unwrap();
    fs::write(&right, "same\nnew\n").unwrap();
    let output = rko()
        .args(["tool", "diff", "--input-type", "file"])
        .arg(&left)
        .arg(&right)
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("- old"));
    assert!(text.contains("+ new"));

    let code = root.path().join("answer.py");
    fs::write(&code, "shown = 1\n# @DROP\nhidden = 2\n").unwrap();
    let output = rko()
        .args(["tool", "filter", "--update"])
        .arg(&code)
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(fs::read_to_string(code).unwrap(), "shown = 1\n");
}

#[test]
fn mdpp_and_rebase_write_requested_files() {
    let root = tempfile::tempdir().unwrap();
    let readme = root.path().join("README.md");
    fs::write(
        &readme,
        "## Section\n[detail](detail.md)\n<!-- toc -->\nold\n<!-- end -->\n",
    )
    .unwrap();
    let output = rko().args(["tool", "mdpp"]).arg(&readme).output().unwrap();
    assert!(output.status.success());
    assert!(
        fs::read_to_string(&readme)
            .unwrap()
            .contains("- [Section](#section)")
    );

    let rebased = root.path().join("rebased.md");
    let output = rko()
        .args(["tool", "rebase", "--output"])
        .arg(&rebased)
        .arg(&readme)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result = fs::read_to_string(rebased).unwrap();
    assert!(result.contains("./detail.md"));
}

#[test]
fn newest_accepts_a_file_path_directly() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("single.txt");
    fs::write(&path, "one").unwrap();
    let output = rko().args(["tool", "newest"]).arg(&path).output().unwrap();
    assert!(output.status.success());
    assert_eq!(
        Path::new(String::from_utf8(output.stdout).unwrap().trim()),
        path
    );
}
