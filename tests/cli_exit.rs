use std::{fs, path::PathBuf, process::Command};
use tko::repository::{Repository, Source};

fn temp_dir(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("tko-cli-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn invoke(args: &[&str], cwd: &PathBuf) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_rko"))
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
    let help = String::from_utf8_lossy(&output.stdout);
    assert!(help.contains("run"));
    assert!(help.contains("collect"));
    assert!(help.contains("app"));
    assert!(!help.lines().any(|line| line.starts_with("  history ")));
    assert!(!help.lines().any(|line| line.starts_with("  play ")));
    assert_eq!(invoke(&["play"], &root).status.code(), Some(1));
    let debug = invoke(&["debug", "--help"], &root);
    assert_eq!(debug.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&debug.stdout).contains("history"));
    let collect = invoke(&["collect", "--help"], &root);
    assert_eq!(collect.status.code(), Some(0));
    let collect_help = String::from_utf8_lossy(&collect.stdout);
    assert!(collect_help.contains("tasks"));
    assert!(collect_help.contains("skills"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn uninstall_refuses_to_remove_an_unmanaged_binary() {
    let root = temp_dir("uninstall-unmanaged");
    let output = invoke(&["app", "uninstall", "--yes"], &root);
    assert_ne!(output.status.code(), Some(0));
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("This RKO is not managed by the RKO installer.")
    );
    assert!(PathBuf::from(env!("CARGO_BIN_EXE_rko")).is_file());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn build_index_syncs_sources_and_supports_json_report() {
    let root = temp_dir("build-index");
    let labs = root.join("labs").join("new");
    fs::create_dir_all(&labs).unwrap();
    fs::write(labs.join("README.md"), "# New task\n").unwrap();
    fs::write(root.join("README.md"), "# Activities\n").unwrap();
    let output = invoke(
        &[
            "--json",
            "build",
            "index",
            "README.md",
            "--from",
            "labs",
            "--no-align",
        ],
        &root,
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["added"], 1);
    assert_eq!(value["changed"], true);
    assert!(
        fs::read_to_string(root.join("README.md"))
            .unwrap()
            .contains("[New task]")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn build_index_yes_removes_missing_local_entries() {
    let root = temp_dir("build-index-remove");
    fs::create_dir_all(root.join("labs")).unwrap();
    fs::write(
        root.join("README.md"),
        "- [ ] `eval=diff` [Missing](labs/missing/README.md)\n",
    )
    .unwrap();
    let output = invoke(
        &["build", "index", "README.md", "--from", "labs", "--yes"],
        &root,
    );
    assert_eq!(output.status.code(), Some(0));
    assert!(
        !fs::read_to_string(root.join("README.md"))
            .unwrap()
            .contains("Missing")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn config_show_reads_repository_toml_in_plain_and_json_modes() {
    let root = temp_dir("config-show");
    assert_eq!(invoke(&["init", "."], &root).status.code(), Some(0));
    let plain = invoke(&["config", "show"], &root);
    assert_eq!(plain.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&plain.stdout).contains("authoring_source"));
    let json = invoke(&["--json", "config", "show"], &root);
    assert_eq!(json.status.code(), Some(0));
    let value: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(value["profile"]["authoring_source"], "labs");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn init_creates_the_empty_default_index_so_repo_list_opens() {
    let root = temp_dir("init-empty-index");
    assert_eq!(invoke(&["init", "."], &root).status.code(), Some(0));
    assert_eq!(
        fs::read_to_string(root.join("README.md")).unwrap(),
        "# labs\n\n"
    );

    let listed = invoke(&["--offline", "repo", "list"], &root);
    assert_eq!(
        listed.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&listed.stderr)
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn source_add_and_set_resolve_builtin_github_aliases() {
    let root = temp_dir("source-aliases");
    assert_eq!(invoke(&["init", "."], &root).status.code(), Some(0));

    for (label, alias, expected) in [
        (
            "fup",
            "@fup",
            "https://github.com/qxcodefup/arcade/blob/main/README.md",
        ),
        (
            "ed",
            "@ed",
            "https://github.com/qxcodeed/arcade/blob/main/README.md",
        ),
        (
            "poo",
            "@poo",
            "https://github.com/qxcodepoo/arcade/blob/main/README.md",
        ),
    ] {
        let output = invoke(&["--offline", "repo", "source", "add", label, alias], &root);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let repository = Repository::open(&root).unwrap();
        assert_eq!(
            repository.load_config().unwrap().profile.sources[label].uri,
            expected
        );
    }

    let set = invoke(
        &["--offline", "repo", "source", "set", "fup", "--uri", "@poo"],
        &root,
    );
    assert_eq!(
        set.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&set.stderr)
    );
    let repository = Repository::open(&root).unwrap();
    assert_eq!(
        repository.load_config().unwrap().profile.sources["fup"].uri,
        "https://github.com/qxcodepoo/arcade/blob/main/README.md"
    );

    let unknown = invoke(
        &["--offline", "repo", "source", "add", "other", "@unknown"],
        &root,
    );
    assert_ne!(unknown.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("source alias not found: @unknown"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn config_set_and_reset_use_injected_global_directory() {
    let root = temp_dir("config-global");
    let settings = root.join("settings");
    let settings_text = settings.to_string_lossy().to_string();
    let set = Command::new(env!("CARGO_BIN_EXE_rko"))
        .args(["--json", "config", "set", "--side", "--timeout", "9"])
        .env("TKO_CONFIG_DIR", &settings_text)
        .current_dir(&root)
        .output()
        .unwrap();
    assert_eq!(set.status.code(), Some(0));
    let value: serde_json::Value = serde_json::from_slice(&set.stdout).unwrap();
    assert_eq!(value["diff_mode"], "side");
    assert_eq!(value["timeout"], 9);
    assert!(settings.join("settings.toml").is_file());
    let reset = Command::new(env!("CARGO_BIN_EXE_rko"))
        .args(["config", "reset", "settings"])
        .env("TKO_CONFIG_DIR", &settings_text)
        .current_dir(&root)
        .output()
        .unwrap();
    assert_eq!(reset.status.code(), Some(0));
    let text = fs::read_to_string(settings.join("settings.toml")).unwrap();
    assert!(text.contains("timeout = 2"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn run_help_exposes_width_diff_mode_and_all_options() {
    let root = temp_dir("run-help-options");
    let output = invoke(&["run", "--help"], &root);
    assert_eq!(output.status.code(), Some(0));
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("-w, --width"));
    assert!(text.contains("--all"));
    assert!(text.contains("--none"));
    assert!(text.contains("--index"));
    assert!(text.contains("--language"));
    assert!(text.contains("--filter"));
    assert!(text.contains("--eval"));
    assert!(text.contains("--compact"));
    assert!(text.contains("--side"));
    assert!(text.contains("--down"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn run_rejects_simultaneous_side_and_down_modes() {
    let root = temp_dir("run-conflicting-modes");
    let output = invoke(
        &["run", "solution.py", "cases.tio", "--side", "--down"],
        &root,
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("cannot be used with"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn run_accepts_solution_without_parent_component() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/run_snapshot");
    let output = Command::new(env!("CARGO_BIN_EXE_rko"))
        .args(["--json", "run", "solver.py", "cases.tio"])
        .current_dir(fixture)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["cases"][0]["execution"]["status"], "WRONG_OUTPUT");
}

#[test]
fn run_accepts_legacy_cases_then_solution_order() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/run_snapshot");
    let output = Command::new(env!("CARGO_BIN_EXE_rko"))
        .args(["--json", "run", "cases.tio", "solver.py"])
        .current_dir(fixture)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["total"], 1);
    assert_eq!(report["cases"][0]["execution"]["status"], "WRONG_OUTPUT");
}

#[test]
fn run_keeps_empty_input_cases_from_explicit_case_files() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/run_snapshot");
    let output = Command::new(env!("CARGO_BIN_EXE_rko"))
        .args(["--json", "run", "solver.py", "empty_cases.tio"])
        .current_dir(fixture)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["total"], 1);
    assert_eq!(report["cases"][0]["execution"]["status"], "WRONG_OUTPUT");
}

#[test]
fn task_graph_only_renders_case_metric_without_task_details() {
    let root = temp_dir("task-graph");
    fs::write(root.join("01.in"), "input\n").unwrap();
    fs::write(root.join("01.sol"), "expected\n").unwrap();
    let output = invoke(
        &["task", "show", root.to_str().unwrap(), "--graph-only"],
        &root,
    );
    assert_eq!(output.status.code(), Some(0));
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Task graph:"));
    assert!(text.contains("expected lines per case"));
    assert!(!text.contains("languages:"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn task_graph_reference_reads_execution_history_from_repository() {
    let root = temp_dir("task-history-graph");
    let repository = Repository::init(&root).unwrap();
    for (timestamp, percent) in [("2026-11-18T10:00:00Z", 25), ("2026-11-18T11:00:00Z", 75)] {
        repository
            .append_history(
                "labs@task",
                &serde_json::json!({
                    "schema_version": 1,
                    "timestamp": timestamp,
                    "type": "execution",
                    "reference": "labs@task",
                    "report": {
                        "total": 4,
                        "passed": percent / 25,
                        "percent": percent,
                        "untested": 0,
                        "compile_error": null,
                        "cases": []
                    }
                }),
            )
            .unwrap();
    }
    let json_output = invoke(
        &[
            "--json",
            "task",
            "show",
            ".",
            "--graph-only",
            "--reference",
            "labs@task",
        ],
        &root,
    );
    assert_eq!(json_output.status.code(), Some(0));
    let report: serde_json::Value = serde_json::from_slice(&json_output.stdout).unwrap();
    assert_eq!(report["metric"], "execution_percent");
    assert_eq!(report["points"][0]["percent"], 25.0);
    assert_eq!(report["points"][1]["percent"], 75.0);

    let text_output = invoke(
        &[
            "task",
            "show",
            ".",
            "--graph-only",
            "--reference",
            "labs@task",
            "--width",
            "40",
            "--height",
            "5",
        ],
        &root,
    );
    assert_eq!(text_output.status.code(), Some(0));
    let text = String::from_utf8_lossy(&text_output.stdout);
    assert!(text.contains("Task history graph: labs@task"));
    assert!(text.contains("Progress"));
    assert!(text.contains("Active time"));
    assert!(text.contains("Linhas"));
    assert!(text.contains("Progress points"));
    assert!(text.contains("100┤"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn task_graph_infers_reference_from_local_source() {
    let root = temp_dir("task-inferred-history-graph");
    let source_folder = root.join("tasks");
    let task_folder = source_folder.join("intro");
    fs::create_dir_all(&task_folder).unwrap();
    fs::write(task_folder.join("01.in"), "input\n").unwrap();
    fs::write(task_folder.join("01.sol"), "expected\n").unwrap();
    let repository = Repository::init(&root).unwrap();
    repository
        .set_source("labs", Source::local("tasks", true))
        .unwrap();
    repository
        .append_history(
            "labs@intro",
            &serde_json::json!({
                "schema_version": 1,
                "timestamp": "2026-11-18T10:00:00Z",
                "type": "execution",
                "reference": "labs@intro",
                "report": {
                    "total": 1,
                    "passed": 1,
                    "percent": 100,
                    "untested": 0,
                    "compile_error": null,
                    "cases": []
                }
            }),
        )
        .unwrap();

    let output = invoke(
        &[
            "task",
            "show",
            task_folder.to_str().unwrap(),
            "--graph-only",
            "--width",
            "40",
            "--height",
            "5",
        ],
        &root,
    );
    assert_eq!(output.status.code(), Some(0));
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Task history graph: labs@intro"));
    assert!(text.contains("100┤"));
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
    let output = invoke(&["repo", "source", "list", "--json"], &root);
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
fn init_and_tui_form_repository_lifecycle() {
    let root = temp_dir("lifecycle");
    let project = root.join("project");
    let init = invoke(&["init", "project"], &root);
    assert_eq!(init.status.code(), Some(0));
    assert!(project.join(".tko/repository.toml").is_file());
    fs::write(project.join("README.md"), "# Course\n").unwrap();
    let nested = project.join("src");
    fs::create_dir_all(&nested).unwrap();
    let tui = invoke(&["tui", "src"], &project);
    assert_eq!(tui.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&tui.stderr).contains("interactive terminal"));
    assert_eq!(invoke(&["open"], &project).status.code(), Some(1));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn source_set_updates_uri_and_authoring_source() {
    let root = temp_dir("source-set");
    let init = invoke(&["init", "project"], &root);
    assert_eq!(init.status.code(), Some(0));
    let project = root.join("project");
    let add = invoke(
        &["repo", "source", "add", "labs", "./old", "--authoring"],
        &project,
    );
    assert_eq!(add.status.code(), Some(0));
    let set = invoke(
        &[
            "repo",
            "source",
            "set",
            "labs",
            "--uri",
            "./new",
            "--authoring",
        ],
        &project,
    );
    assert_eq!(set.status.code(), Some(0));
    let list = invoke(&["repo", "source", "list"], &project);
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
        &["repo", "source", "add", "labs", "index.tio", "--authoring"],
        &project,
    );
    assert_eq!(add.status.code(), Some(0));
    let elements = invoke(&["repo", "source", "elements", "labs"], &project);
    assert_eq!(elements.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&elements.stdout).contains("extra.tio"));
    let selected = invoke(&["repo", "source", "select", "labs", "extra"], &project);
    assert_eq!(selected.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&selected.stdout).trim(),
        "extra.tio"
    );
    let destination = project.join("downloaded.tio");
    let destination_text = destination.to_string_lossy().to_string();
    let downloaded = invoke(
        &[
            "repo",
            "source",
            "download",
            "labs",
            "extra.tio",
            &destination_text,
        ],
        &project,
    );
    assert_eq!(downloaded.status.code(), Some(0));
    assert_eq!(fs::read_to_string(destination).unwrap(), "extra\n");
    let task_destination = project.join("task-downloaded.tio");
    let task_destination_text = task_destination.to_string_lossy().to_string();
    let task_down = invoke(
        &[
            "task",
            "down",
            "labs@extra.tio",
            &task_destination_text,
            "--refresh",
        ],
        &project,
    );
    assert_eq!(task_down.status.code(), Some(0));
    assert_eq!(fs::read_to_string(task_destination).unwrap(), "extra\n");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn task_down_rejects_malformed_reference() {
    let root = temp_dir("task-down-invalid");
    let output = invoke(&["task", "down", "missing-at-sign"], &root);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("source@element"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn task_down_reports_missing_element() {
    let root = temp_dir("task-down-missing-element");
    fs::write(root.join("index.tio"), "index\n").unwrap();
    assert_eq!(invoke(&["init", "."], &root).status.code(), Some(0));
    assert_eq!(
        invoke(
            &["repo", "source", "add", "labs", "index.tio", "--authoring"],
            &root
        )
        .status
        .code(),
        Some(0)
    );
    let output = invoke(&["task", "down", "labs@missing.tio"], &root);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("element not found"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn repo_list_uses_index_tasks_and_filters_downloaded() {
    let root = temp_dir("repo-list");
    let project = root.join("project");
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join("index.md"), "## Basics <!-- @basics -->\n- [ ] `eval=diff` [Sum](sum/README.md)\n- [ ] `eval=none` [Notes](notes/README.md)\n").unwrap();
    fs::create_dir_all(project.join("sum")).unwrap();
    fs::write(project.join("sum/README.md"), "# Sum\n").unwrap();
    fs::create_dir_all(project.join("sum/src/c")).unwrap();
    fs::write(project.join("sum/src/c/main.c"), "int main(void) {}\n").unwrap();
    fs::write(project.join("unrelated.tio"), "extra\n").unwrap();
    assert_eq!(invoke(&["init", "."], &project).status.code(), Some(0));
    assert_eq!(
        invoke(
            &["repo", "source", "add", "labs", "index.md", "--authoring"],
            &project
        )
        .status
        .code(),
        Some(0)
    );
    let config_path = project.join(".tko/repository.toml");
    let config = fs::read_to_string(&config_path).unwrap();
    fs::write(
        config_path,
        format!("{config}\n[preferences]\nlang = \"c\"\n"),
    )
    .unwrap();
    let listed = invoke(&["repo", "list", "--refresh"], &project);
    assert_eq!(listed.status.code(), Some(0));
    let text = String::from_utf8_lossy(&listed.stdout);
    assert!(text.contains("labs@sum"));
    assert!(text.contains("labs@notes"));
    assert!(!text.contains("unrelated"));
    let only_downloaded = invoke(&["repo", "list", "--downloaded"], &project);
    assert_eq!(only_downloaded.status.code(), Some(0));
    let downloaded_text = String::from_utf8_lossy(&only_downloaded.stdout);
    assert!(downloaded_text.contains("labs@sum"));
    assert!(!downloaded_text.contains("labs@notes"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn audit_capture_shares_history_with_execution_and_only_stores_changes() {
    let root = temp_dir("audit-capture");
    let repo = Repository::init(&root).unwrap();
    let reference = "labs@echo";
    fs::write(
        root.join("README.md"),
        "- [ ] `eval=diff` [Echo](echo/README.md)\n",
    )
    .unwrap();
    let source = root.join("echo/src/py");
    fs::create_dir_all(&source).unwrap();
    fs::write(root.join("echo/README.md"), "# Echo\n").unwrap();
    fs::write(source.join("draft.py"), "print(1)\n").unwrap();
    let (_, events) = repo.history_paths(reference).unwrap();
    let shards = repo.history_events_folder(reference).unwrap();
    fs::create_dir_all(&shards).unwrap();
    let historic = serde_json::json!({
        "schema_version": 1, "timestamp": "2024-01-01T00:00:00Z",
        "type": "execution", "reference": reference, "report": {"percent": 20}
    });
    fs::write(shards.join("2024-01-01-00.jsonl"), format!("{historic}\n")).unwrap();
    let recorded = serde_json::json!({
        "schema_version": 1, "timestamp": "2024-01-02T00:00:00Z",
        "type": "execution", "reference": reference, "report": {"percent": 80}
    });
    assert_eq!(repo.append_history(reference, &recorded).unwrap(), events);

    let capture = || {
        let output = invoke(
            &[
                "--json",
                "debug",
                "audit",
                "capture",
                reference,
                "src/py/draft.py",
            ],
            &root,
        );
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    assert_eq!(capture()["files"], serde_json::json!(["src/py/draft.py"]));
    assert_eq!(capture()["files"], serde_json::json!([]));
    fs::write(source.join("draft.py"), "print(2)\n").unwrap();
    assert_eq!(capture()["files"], serde_json::json!(["src/py/draft.py"]));
    let snapshot_path = events.with_file_name("files").join("src/py/draft.py.jsonl");
    let versions = fs::read_to_string(snapshot_path).unwrap();
    let versions: Vec<serde_json::Value> = versions
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[0]["mode"], "full");
    assert!(versions[0]["content"].as_str().unwrap().starts_with("H4sI"));
    assert_eq!(versions[1]["mode"], "diff");
    assert!(
        versions[1]["ops"]
            .as_array()
            .is_some_and(|ops| !ops.is_empty())
    );
    let unpacked = root.join("unpacked");
    let (_, files) = tko::application::audit::unpack(
        &events.with_file_name("files/src/py/draft.py.jsonl"),
        Some(&unpacked),
    )
    .unwrap();
    assert_eq!(fs::read(&files[0]).unwrap(), b"print(1)\n");
    assert_eq!(fs::read(&files[1]).unwrap(), b"print(2)\n");
    assert_eq!(fs::read_to_string(&events).unwrap().lines().count(), 3);
    let history = repo.load_history_events(reference).unwrap();
    assert_eq!(
        history.iter().map(|event| event.kind()).collect::<Vec<_>>(),
        ["execution", "execution", "audit", "audit"]
    );
    assert_eq!(
        history[3].payload["files"],
        serde_json::json!(["src/py/draft.py"])
    );
    let rejected = invoke(
        &["debug", "audit", "capture", reference, "../README.md"],
        &root,
    );
    assert!(!rejected.status.success());
    assert_eq!(fs::read_to_string(events).unwrap().lines().count(), 3);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn audit_on_off_and_status_persist_repository_settings() {
    let root = temp_dir("audit-settings");
    Repository::init(&root).unwrap();

    let enabled = invoke(&["repo", "audit", "on", "--interval", "7"], &root);
    assert!(enabled.status.success());
    let status = invoke(&["--json", "repo", "audit", "status"], &root);
    assert!(status.status.success());
    let status: serde_json::Value = serde_json::from_slice(&status.stdout).unwrap();
    assert_eq!(status["enabled"], true);
    assert_eq!(status["interval_seconds"], 7);

    let disabled = invoke(&["repo", "audit", "off"], &root);
    assert!(disabled.status.success());
    let status = invoke(&["--json", "repo", "audit", "status"], &root);
    let status: serde_json::Value = serde_json::from_slice(&status.stdout).unwrap();
    assert_eq!(status["enabled"], false);
    assert_eq!(status["interval_seconds"], 7);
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
        &[
            "--json",
            "debug",
            "history",
            "migrate",
            "labs@task",
            "--dry-run",
        ],
        &project,
    );
    assert_eq!(dry.status.code(), Some(0));
    let dry_report: serde_json::Value = serde_json::from_slice(&dry.stdout).unwrap();
    assert_eq!(dry_report["status"], "would_migrate");
    assert!(!legacy_dir.join("events.jsonl").exists());
    let migrate = invoke(
        &["--json", "debug", "history", "migrate", "labs@task"],
        &project,
    );
    assert_eq!(migrate.status.code(), Some(0));
    let report: serde_json::Value = serde_json::from_slice(&migrate.stdout).unwrap();
    assert_eq!(report["status"], "migrated");
    assert!(legacy.is_file());
    assert!(legacy_dir.join("events.jsonl").is_file());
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

    let migrate = invoke(
        &["--json", "debug", "history", "migrate", "labs@task"],
        &project,
    );
    assert_eq!(migrate.status.code(), Some(0));
    let report: serde_json::Value = serde_json::from_slice(&migrate.stdout).unwrap();
    assert_eq!(report["status"], "migrated");
    let event_file = project.join(".tko/history/labs/task/events.jsonl");
    let line = fs::read_to_string(event_file).unwrap();
    let event: serde_json::Value = serde_json::from_str(line.trim()).unwrap();
    assert_eq!(event["type"], "track");
    assert_eq!(event["timestamp"], "2026-11-17T12:30:45.000Z");
    assert_eq!(event["legacy_timestamp"], "2026-11-17_12-30-45");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn history_migrate_imports_per_task_track_csv_without_deleting_source() {
    let root = temp_dir("history-track-csv-migrate");
    let project = root.join("project");
    fs::create_dir_all(&project).unwrap();
    assert_eq!(invoke(&["init", "."], &project).status.code(), Some(0));
    let track_dir = project.join(".tko/track/labs/plan/task");
    fs::create_dir_all(&track_dir).unwrap();
    let track = track_dir.join("track.csv");
    fs::write(
        &track,
        "2026-11-17_12-30-45,75%,src/py/main.py:2026-11-17_12-30-40\n",
    )
    .unwrap();

    let dry_run = invoke(
        &[
            "--json",
            "debug",
            "history",
            "migrate",
            "labs@plan/task",
            "--dry-run",
        ],
        &project,
    );
    assert_eq!(dry_run.status.code(), Some(0));
    let dry_report: serde_json::Value = serde_json::from_slice(&dry_run.stdout).unwrap();
    assert_eq!(dry_report["status"], "would_migrate");
    assert!(
        !project
            .join(".tko/history/labs/plan/task/events.jsonl")
            .exists()
    );

    let migrate = invoke(
        &["--json", "debug", "history", "migrate", "labs@plan/task"],
        &project,
    );
    assert_eq!(migrate.status.code(), Some(0));
    let report: serde_json::Value = serde_json::from_slice(&migrate.stdout).unwrap();
    assert_eq!(report["status"], "migrated");
    let event_file = project.join(".tko/history/labs/plan/task/events.jsonl");
    let event: serde_json::Value =
        serde_json::from_str(fs::read_to_string(&event_file).unwrap().trim()).unwrap();
    assert_eq!(event["type"], "execution");
    assert_eq!(event["timestamp"], "2026-11-17T12:30:45.000Z");
    assert_eq!(event["result"], "75%");
    assert_eq!(event["files"], serde_json::json!(["src/py/main.py"]));
    assert_eq!(
        event["file_stamps"],
        serde_json::json!(["src/py/main.py:2026-11-17_12-30-40"])
    );
    assert!(track.is_file());

    let repeated = invoke(
        &["--json", "debug", "history", "migrate", "labs@plan/task"],
        &project,
    );
    assert_eq!(repeated.status.code(), Some(0));
    let repeated_report: serde_json::Value = serde_json::from_slice(&repeated.stdout).unwrap();
    assert_eq!(repeated_report["status"], "already_migrated");
    assert_eq!(fs::read_to_string(event_file).unwrap().lines().count(), 1);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn invalid_track_csv_migration_fails_without_partial_events() {
    let root = temp_dir("history-track-csv-invalid");
    let project = root.join("project");
    fs::create_dir_all(&project).unwrap();
    assert_eq!(invoke(&["init", "."], &project).status.code(), Some(0));
    let track_dir = project.join(".tko/track/labs/task");
    fs::create_dir_all(&track_dir).unwrap();
    let track = track_dir.join("track.csv");
    fs::write(
        &track,
        "2026-11-17_12-30-45,75%,main.py:stamp\nnot-a-timestamp,100%,main.py:stamp\n",
    )
    .unwrap();

    let migrate = invoke(
        &["--json", "debug", "history", "migrate", "labs@task"],
        &project,
    );
    assert_ne!(migrate.status.code(), Some(0));
    let error_output = format!(
        "{}{}",
        String::from_utf8_lossy(&migrate.stdout),
        String::from_utf8_lossy(&migrate.stderr)
    );
    assert!(error_output.contains("track.csv:2"), "{error_output}");
    assert!(!project.join(".tko/history/labs/task/events.jsonl").exists());
    assert!(track.is_file());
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
    let migrate = invoke(&["--json", "debug", "history", "migrate-legacy"], &project);
    assert_eq!(migrate.status.code(), Some(0));
    let report: serde_json::Value = serde_json::from_slice(&migrate.stdout).unwrap();
    assert_eq!(report["status"], "migrated");
    assert_eq!(report["migrated_events"], 2);
    assert!(
        project
            .join(".tko/history/labs/csv-task/events.jsonl")
            .is_file()
    );
    assert!(
        project
            .join(".tko/history/labs/log-task/events.jsonl")
            .is_file()
    );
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
