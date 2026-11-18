use std::{fs, path::PathBuf, process::Command};

fn temp_dir(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("tko-cli-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn invoke(args: &[&str], cwd: &PathBuf) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_tko"))
        .args(args)
        .current_dir(cwd)
        .output()
        .unwrap()
}

#[test]
fn help_remains_successful() {
    let root = temp_dir("help");
    let output = invoke(&["--help"], &root);
    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stdout).contains("run"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn invalid_command_remains_operational_failure() {
    let root = temp_dir("invalid");
    let output = invoke(&["not-a-command"], &root);
    assert_eq!(output.status.code(), Some(1));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn json_flag_serializes_operational_errors() {
    let root = temp_dir("json-error");
    let output = invoke(&["--json", "not-a-command"], &root);
    assert_eq!(output.status.code(), Some(1));
    let payload: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(payload["kind"], "invalid_input");
    assert_eq!(payload["code"], 1);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn json_flag_preserves_typed_not_found_errors() {
    let root = temp_dir("json-not-found");
    let output = invoke(&["source", "list", "--json"], &root);
    assert_eq!(output.status.code(), Some(1));
    let payload: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(payload["kind"], "not_found");
    assert_eq!(payload["code"], 1);
    assert!(
        payload["message"]
            .as_str()
            .unwrap()
            .contains("no TKO repository")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn init_and_open_form_repository_lifecycle() {
    let root = temp_dir("lifecycle");
    let project = root.join("project");
    let init = invoke(&["init", "project"], &root);
    assert_eq!(init.status.code(), Some(0));
    assert!(project.join(".tko/repository.toml").is_file());
    let nested = project.join("src");
    fs::create_dir_all(&nested).unwrap();
    let open = invoke(&["open", "src"], &project);
    assert_eq!(open.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&open.stdout).contains("project"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn source_set_updates_uri_and_authoring_source() {
    let root = temp_dir("source-set");
    let init = invoke(&["init", "project"], &root);
    assert_eq!(init.status.code(), Some(0));
    let project = root.join("project");
    let add = invoke(&["source", "add", "labs", "./old", "--authoring"], &project);
    assert_eq!(add.status.code(), Some(0));
    let set = invoke(
        &["source", "set", "labs", "--uri", "./new", "--authoring"],
        &project,
    );
    assert_eq!(set.status.code(), Some(0));
    let list = invoke(&["source", "list"], &project);
    assert_eq!(list.status.code(), Some(0));
    let text = String::from_utf8_lossy(&list.stdout);
    assert!(text.contains("* labs"));
    assert!(text.contains("./new"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn source_commands_list_select_and_download_local_elements() {
    let root = temp_dir("source-elements");
    let project = root.join("project");
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join("index.tio"), "index\n").unwrap();
    fs::write(project.join("extra.tio"), "extra\n").unwrap();
    let init = invoke(&["init", "."], &project);
    assert_eq!(init.status.code(), Some(0));
    let add = invoke(
        &["source", "add", "labs", "index.tio", "--authoring"],
        &project,
    );
    assert_eq!(add.status.code(), Some(0));
    let elements = invoke(&["source", "elements", "labs"], &project);
    assert_eq!(elements.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&elements.stdout).contains("extra.tio"));
    let selected = invoke(&["source", "select", "labs", "extra"], &project);
    assert_eq!(selected.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&selected.stdout).trim(),
        "extra.tio"
    );
    let destination = project.join("downloaded.tio");
    let destination_text = destination.to_string_lossy().to_string();
    let downloaded = invoke(
        &["source", "download", "labs", "extra.tio", &destination_text],
        &project,
    );
    assert_eq!(downloaded.status.code(), Some(0));
    assert_eq!(fs::read_to_string(destination).unwrap(), "extra\n");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn repo_list_lists_elements_with_source_references() {
    let root = temp_dir("repo-list");
    let project = root.join("project");
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join("index.tio"), "index\n").unwrap();
    fs::write(project.join("extra.tio"), "extra\n").unwrap();
    assert_eq!(invoke(&["init", "."], &project).status.code(), Some(0));
    assert_eq!(
        invoke(
            &["source", "add", "labs", "index.tio", "--authoring"],
            &project
        )
        .status
        .code(),
        Some(0)
    );
    let listed = invoke(&["repo", "list"], &project);
    assert_eq!(listed.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&listed.stdout).contains("labs@extra.tio"));
    let downloaded = invoke(&["source", "download", "labs", "extra.tio"], &project);
    assert_eq!(downloaded.status.code(), Some(0));
    let only_downloaded = invoke(&["repo", "list", "--downloaded"], &project);
    assert_eq!(only_downloaded.status.code(), Some(0));
    let downloaded_text = String::from_utf8_lossy(&only_downloaded.stdout);
    assert!(downloaded_text.contains("labs@extra.tio"));
    assert!(!downloaded_text.contains("labs@index.tio"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn history_migrate_supports_dry_run_and_json_report() {
    let root = temp_dir("history-migrate");
    let project = root.join("project");
    fs::create_dir_all(&project).unwrap();
    assert_eq!(invoke(&["init", "."], &project).status.code(), Some(0));
    let legacy_dir = project.join(".tko/history/labs/task");
    fs::create_dir_all(&legacy_dir).unwrap();
    let legacy = legacy_dir.join("run.json");
    fs::write(&legacy, r#"{"legacy":true}"#).unwrap();
    let dry = invoke(
        &["--json", "history", "migrate", "labs@task", "--dry-run"],
        &project,
    );
    assert_eq!(dry.status.code(), Some(0));
    let dry_report: serde_json::Value = serde_json::from_slice(&dry.stdout).unwrap();
    assert_eq!(dry_report["status"], "would_migrate");
    assert!(!legacy_dir.join("events").exists());
    let migrate = invoke(&["--json", "history", "migrate", "labs@task"], &project);
    assert_eq!(migrate.status.code(), Some(0));
    let report: serde_json::Value = serde_json::from_slice(&migrate.stdout).unwrap();
    assert_eq!(report["status"], "migrated");
    assert!(legacy.is_file());
    assert!(legacy_dir.join("events").is_dir());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn history_migrate_converts_legacy_track_jsonl() {
    let root = temp_dir("history-track-migrate");
    let project = root.join("project");
    fs::create_dir_all(&project).unwrap();
    assert_eq!(invoke(&["init", "."], &project).status.code(), Some(0));
    let track_dir = project.join(".tko/track/labs/task");
    fs::create_dir_all(&track_dir).unwrap();
    fs::write(
        track_dir.join("track.jsonl"),
        r#"{"timestamp":"2026-11-17_12-30-45","result":"ok","files":["answer.tio"]}
"#,
    )
    .unwrap();

    let migrate = invoke(&["--json", "history", "migrate", "labs@task"], &project);
    assert_eq!(migrate.status.code(), Some(0));
    let report: serde_json::Value = serde_json::from_slice(&migrate.stdout).unwrap();
    assert_eq!(report["status"], "migrated");
    let events = project.join(".tko/history/labs/task/events");
    let event_file = fs::read_dir(events)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .next()
        .unwrap();
    let line = fs::read_to_string(event_file).unwrap();
    let event: serde_json::Value = serde_json::from_str(line.trim()).unwrap();
    assert_eq!(event["type"], "track");
    assert_eq!(event["timestamp"], "2026-11-17T12:30:45.000Z");
    assert_eq!(event["legacy_timestamp"], "2026-11-17_12-30-45");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn history_migrate_legacy_converts_csv_and_daily_logs() {
    let root = temp_dir("history-legacy-migrate");
    let project = root.join("project");
    fs::create_dir_all(&project).unwrap();
    assert_eq!(invoke(&["init", "."], &project).status.code(), Some(0));
    fs::write(
        project.join(".tko/history.csv"),
        "hash,2026-09-14 10:00:00,SELF,labs@csv-task,value\n",
    )
    .unwrap();
    fs::create_dir_all(project.join(".tko/log")).unwrap();
    fs::write(
        project.join(".tko/log/2026-09-14.log"),
        "2026-09-14 10:01:00, EXEC, v:1, k:labs@log-task, mode:FULL\n",
    )
    .unwrap();
    let migrate = invoke(&["--json", "history", "migrate-legacy"], &project);
    assert_eq!(migrate.status.code(), Some(0));
    let report: serde_json::Value = serde_json::from_slice(&migrate.stdout).unwrap();
    assert_eq!(report["status"], "migrated");
    assert_eq!(report["migrated_events"], 2);
    assert!(project.join(".tko/history/labs/csv-task/events").is_dir());
    assert!(project.join(".tko/history/labs/log-task/events").is_dir());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn task_show_and_check_inspect_activity_structure() {
    let root = temp_dir("task-inspect");
    let activity = root.join("activity");
    fs::create_dir_all(activity.join("src/python")).unwrap();
    fs::write(activity.join("src/python/solution.py"), "print(1)\n").unwrap();
    let show = invoke(
        &["--json", "task", "show", &activity.to_string_lossy()],
        &root,
    );
    assert_eq!(show.status.code(), Some(0));
    let summary: serde_json::Value = serde_json::from_slice(&show.stdout).unwrap();
    assert_eq!(summary["languages"][0], "python");
    assert_eq!(summary["cases"], 0);
    let check = invoke(
        &["--json", "task", "check", &activity.to_string_lossy()],
        &root,
    );
    assert_eq!(check.status.code(), Some(0));
    let checked: serde_json::Value = serde_json::from_slice(&check.stdout).unwrap();
    assert_eq!(checked[0]["languages"][0], "python");
    fs::remove_dir_all(root).unwrap();
}
