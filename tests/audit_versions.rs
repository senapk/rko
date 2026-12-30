use std::{fs, path::PathBuf, process::Command};

use serde_json::{Value, json};

#[test]
fn unpack_reconstructs_mixed_history_and_preserves_the_source() {
    let fixture = tempfile::tempdir().unwrap();
    let source = fixture.path().join("código.py.jsonl");
    let target = fixture.path().join("versions");
    // Python gzip.compress followed by base64.b64encode, with CRLF in the source.
    let records = [
        json!({
            "ts": 1_765_000_000, "mode": "full",
            "content": "H4sIAAAAAAAC/ysoysxNzSxK5OUqTk0vzUsBMkpSi5JBQgCS5Sr1GwAAAA=="
        }),
        json!({
            "ts": 1_765_000_001, "mode": "diff", "ops": [
                {"tag": "insert", "a1": 0, "a2": 0, "text": "cabeçalho\r\n"},
                {"tag": "replace", "a1": 1, "a2": 2, "text": "outra\r\n"},
                {"tag": "delete", "a1": 2, "a2": 3, "text": ""}
            ]
        }),
        json!({"ts": 1_765_000_002, "content": "versão antiga\n"}),
        json!({"ts": 1_765_000_003, "mode": "full", "content": "versão do Rust\n"}),
    ];
    let original = records
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(&source, &original).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rko"))
        .args(["--json", "tool", "unpack"])
        .arg(&source)
        .arg("--output")
        .arg(&target)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let files = report["files"].as_array().unwrap();
    let expected = [
        "primeira\r\nsegunda\r\nterceira",
        "cabeçalho\r\nprimeira\r\noutra\r\n",
        "versão antiga\n",
        "versão do Rust\n",
    ];
    assert_eq!(files.len(), expected.len());
    for (file, expected) in files.iter().zip(expected) {
        assert_eq!(
            fs::read(file.as_str().unwrap()).unwrap(),
            expected.as_bytes()
        );
    }
    let repeated = Command::new(env!("CARGO_BIN_EXE_rko"))
        .args(["tool", "unpack"])
        .arg(&source)
        .arg("-o")
        .arg(&target)
        .output()
        .unwrap();
    assert!(!repeated.status.success());
    assert_eq!(fs::read_to_string(&source).unwrap(), original);
    assert_eq!(fs::read_dir(target).unwrap().count(), expected.len());
}

#[test]
fn invalid_delta_reports_the_history_line_without_exporting_partial_versions() {
    let fixture = tempfile::tempdir().unwrap();
    let source = fixture.path().join("draft.py.jsonl");
    let target = fixture.path().join("versions");
    fs::write(
        &source,
        concat!(
            "{\"ts\":0,\"content\":\"one\\n\"}\n",
            "{\"ts\":1,\"mode\":\"diff\",\"ops\":[{\"tag\":\"delete\",\"a1\":0,\"a2\":2}]}\n",
        ),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rko"))
        .args(["tool", "unpack"])
        .arg(&source)
        .arg("-o")
        .arg(&target)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("draft.py.jsonl:2"));
    assert!(!target.exists());
}

#[test]
fn unpack_reconstructs_python_legacy_patch_history() {
    use tko::application::audit;

    let fixture = tempfile::tempdir().unwrap();
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("reference/tko-python/tests/tracker/expected1.json");
    let target = fixture.path().join("versions");
    let (_, files) = audit::unpack(&source, Some(&target)).unwrap();
    let reconstructed = files
        .iter()
        .map(fs::read_to_string)
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(
        reconstructed,
        [
            "hoje eh tempo de louvar a deus",
            "Hoje eh tempo de louvar a Deus",
            "Hoje eh tempo de louvar a Deus\nem nos habita seu espirito",
            "oje eh tempo de louvar a Deus\nem nos habita seu espirito",
            "oje eh tempo de louvar a Deus\numa linha no meio\nem nos habita seu espirito",
        ]
    );
}

#[test]
fn timeline_includes_python_legacy_patch_histories_and_labels() {
    use tko::application::audit::timeline;

    let fixture = tempfile::tempdir().unwrap();
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("reference/tko-python/tests/tracker/expected1.json");
    let history = fixture.path().join("legacy.json");
    fs::copy(source, &history).unwrap();
    let timeline = timeline(&[fixture.path().to_owned()]).unwrap();
    let labels = timeline.labels();
    assert_eq!(labels.len(), 5);
    assert!(labels[0].contains("primeira"), "{}", labels[0]);
    assert!(labels[4].contains("quinta"), "{}", labels[4]);
}

#[test]
fn timeline_compares_only_consecutive_versions_of_the_same_file() {
    use ansi_to_tui::IntoText;
    use tko::application::audit::{PreviewMode, timeline};

    let fixture = tempfile::tempdir().unwrap();
    fs::write(
        fixture.path().join("first.py.jsonl"),
        concat!(
            "{\"ts\":0,\"content\":\"print(1)\\n\"}\n",
            "{\"ts\":1,\"content\":\"print(2)\\n\"}\n",
        ),
    )
    .unwrap();
    fs::write(
        fixture.path().join("second.py.jsonl"),
        "{\"ts\":2,\"content\":\"another file\\n\"}\n",
    )
    .unwrap();
    let timeline = timeline(&[fixture.path().to_owned()]).unwrap();
    let labels = timeline.labels();
    assert_eq!(labels.len(), 3);
    assert!(labels[1].contains("first.py") && labels[1].contains("version 2"));
    let first = String::from_utf8(timeline.preview(0, 100, PreviewMode::Full).unwrap()).unwrap();
    assert!(first.contains("print(1)"));
    let other = String::from_utf8(timeline.preview(2, 100, PreviewMode::Full).unwrap()).unwrap();
    assert!(other.contains("another file"));
    let diff = timeline
        .preview(1, 100, PreviewMode::Diff)
        .unwrap()
        .into_text()
        .unwrap();
    let plain: String = diff
        .lines
        .iter()
        .flat_map(|line| &line.spans)
        .map(|span| span.content.as_ref())
        .collect();
    assert!(
        plain.contains("print(1)") && plain.contains("print(2)"),
        "{plain}"
    );
}

#[test]
fn capture_writes_line_diffs_and_periodic_full_snapshots() {
    use tko::{application::audit, repository::Repository};

    let fixture = tempfile::tempdir().unwrap();
    let repository = Repository::init(fixture.path()).unwrap();
    let task = fixture.path().join("echo");
    let source = task.join("src/py");
    fs::create_dir_all(&source).unwrap();
    let solution = source.join("draft.py");
    let reference = "labs@echo";
    let mut expected = Vec::new();

    for version in 0..13 {
        let content = format!(
            "# stable header\nvalue = {version}\n# stable middle\nresult = {}\n# stable footer\n",
            version * 2
        );
        fs::write(&solution, &content).unwrap();
        assert_eq!(
            audit::capture(&repository, reference, &task, &["src/py/draft.py".into()],).unwrap(),
            ["src/py/draft.py"]
        );
        if version == 5 {
            assert!(
                audit::capture(&repository, reference, &task, &["src/py/draft.py".into()],)
                    .unwrap()
                    .is_empty()
            );
        }
        expected.push(content);
    }

    let (_, events) = repository.history_paths(reference).unwrap();
    let history = events.with_file_name("files/src/py/draft.py.jsonl");
    let records = fs::read_to_string(&history)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(records.len(), expected.len());
    assert_eq!(records[0]["mode"], "full");
    assert!(records[1..11].iter().all(|record| record["mode"] == "diff"));
    assert_eq!(records[11]["mode"], "full");
    assert_eq!(records[12]["mode"], "diff");
    assert!(records.iter().all(|record| record["source"] == "audit"));
    assert_eq!(records[1]["ops"].as_array().unwrap().len(), 2);
    assert_eq!(
        audit::file_version_counts(
            &repository,
            reference,
            &repository.load_history_events(reference).unwrap()
        )
        .unwrap(),
        (0, 13)
    );

    let output = fixture.path().join("unpacked");
    let (_, files) = audit::unpack(&history, Some(&output)).unwrap();
    let reconstructed = files
        .iter()
        .map(fs::read_to_string)
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(reconstructed, expected);
}

#[test]
fn concurrent_captures_of_the_same_file_append_only_one_snapshot() {
    use std::process::{Command, Stdio};
    use tko::{application::audit, repository::Repository};

    let fixture = tempfile::tempdir().unwrap();
    let repository = Repository::init(fixture.path()).unwrap();
    let task = fixture.path().join("echo");
    let solution = task.join("src/py/draft.py");
    fs::create_dir_all(solution.parent().unwrap()).unwrap();
    let reference = "labs@echo";
    fs::write(
        fixture.path().join("README.md"),
        "- [ ] `eval=diff` [Echo](echo/README.md)\n",
    )
    .unwrap();
    fs::write(task.join("README.md"), "# Echo\n").unwrap();
    fs::write(&solution, "initial\n").unwrap();
    audit::capture(&repository, reference, &task, &["src/py/draft.py".into()]).unwrap();

    let next = "shared concurrent version\n";
    fs::write(&solution, next).unwrap();
    let children = (0..8)
        .map(|_| {
            Command::new(env!("CARGO_BIN_EXE_rko"))
                .args([
                    "--json",
                    "debug",
                    "audit",
                    "capture",
                    reference,
                    "src/py/draft.py",
                ])
                .current_dir(fixture.path())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect::<Vec<_>>();
    let outputs = children
        .into_iter()
        .map(|child| child.wait_with_output().unwrap())
        .collect::<Vec<_>>();

    let captured = outputs
        .iter()
        .map(|output| {
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            serde_json::from_slice::<Value>(&output.stdout).unwrap()["files"]
                .as_array()
                .unwrap()
                .len()
        })
        .sum::<usize>();
    assert_eq!(captured, 1);
    let journal = repository
        .history_paths(reference)
        .unwrap()
        .1
        .with_file_name("files/src/py/draft.py.jsonl");
    let records = fs::read_to_string(&journal)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(records.len(), 2);
    let checkpoint: Value =
        serde_json::from_slice(&fs::read(journal.with_extension("json")).unwrap()).unwrap();
    assert_eq!(checkpoint["content"], next);
    assert_eq!(records[1]["hash"], checkpoint["hash"]);
    assert_eq!(checkpoint["log_offset"], journal.metadata().unwrap().len());
}

#[test]
fn capture_rejects_oversized_binary_and_forbidden_paths_without_history() {
    use tko::{application::audit, repository::Repository};

    let fixture = tempfile::tempdir().unwrap();
    let repository = Repository::init(fixture.path()).unwrap();
    let task = fixture.path().join("echo");
    fs::create_dir_all(&task).unwrap();
    let reference = "labs@echo";

    let oversized = task.join("oversized.py");
    fs::write(&oversized, vec![b'x'; 1024 * 1024 + 1]).unwrap();
    let error =
        audit::capture(&repository, reference, &task, &["oversized.py".into()]).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    assert!(error.to_string().contains("no larger than 1 MiB"));

    let binary = task.join("binary.py");
    fs::write(&binary, b"print('ok')\n\0\xff").unwrap();
    let error = audit::capture(&repository, reference, &task, &["binary.py".into()]).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);

    for forbidden in [
        "../outside.py",
        ".git/config",
        ".tko/private",
        ".cache/item",
    ] {
        let error = audit::capture(&repository, reference, &task, &[forbidden.into()]).unwrap_err();
        assert_eq!(
            error.kind(),
            std::io::ErrorKind::InvalidInput,
            "{forbidden}"
        );
    }
    let outside = tempfile::tempdir().unwrap();
    let error = audit::capture(
        &repository,
        reference,
        outside.path(),
        &["missing.py".into()],
    )
    .unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);

    let history = repository
        .history_paths(reference)
        .unwrap()
        .1
        .with_file_name("files");
    assert!(!history.exists());
}

#[cfg(unix)]
#[test]
fn capture_rejects_symlinks_that_escape_the_task_folder() {
    use std::os::unix::fs::symlink;
    use tko::{application::audit, repository::Repository};

    let fixture = tempfile::tempdir().unwrap();
    let repository = Repository::init(fixture.path()).unwrap();
    let task = fixture.path().join("echo");
    fs::create_dir_all(&task).unwrap();
    let outside = fixture.path().join("outside.py");
    fs::write(&outside, "print('outside')\n").unwrap();
    symlink(&outside, task.join("linked.py")).unwrap();

    let error = audit::capture(&repository, "labs@echo", &task, &["linked.py".into()]).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    assert!(error.to_string().contains("Invalid file"));
}

#[test]
fn capture_and_version_count_report_corrupted_snapshot_jsonl() {
    use tko::{application::audit, repository::Repository};

    let fixture = tempfile::tempdir().unwrap();
    let repository = Repository::init(fixture.path()).unwrap();
    let task = fixture.path().join("echo");
    fs::create_dir_all(&task).unwrap();
    let solution = task.join("draft.py");
    fs::write(&solution, "print('new')\n").unwrap();
    let reference = "labs@echo";
    let history = repository
        .history_paths(reference)
        .unwrap()
        .1
        .with_file_name("files/draft.py.jsonl");
    fs::create_dir_all(history.parent().unwrap()).unwrap();
    let original = b"{not valid json}\n";
    fs::write(&history, original).unwrap();

    let error = audit::capture(&repository, reference, &task, &["draft.py".into()]).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    assert!(error.to_string().contains("draft.py.jsonl:1"));
    assert_eq!(fs::read(&history).unwrap(), original);
    let count_error = audit::file_version_counts(&repository, reference, &[]).unwrap_err();
    assert_eq!(count_error.kind(), std::io::ErrorKind::InvalidData);
}
