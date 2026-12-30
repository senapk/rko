use std::fs;

use serde_json::json;
use tko::{
    application::{collect, workspace::Workspace},
    catalog::{Catalog, CatalogQuest, CatalogTask, EvalMode},
    repository::Repository,
};

#[test]
fn collect_repo_returns_selected_resume_history_log_and_game_data() {
    let fixture = tempfile::tempdir().unwrap();
    let repository = Repository::init(fixture.path()).unwrap();
    let task_folder = fixture.path().join("echo");
    fs::create_dir_all(&task_folder).unwrap();
    fs::write(task_folder.join("draft.py"), "print(1)\n").unwrap();
    let reference = "labs@echo";
    for event in [
        json!({
            "schema_version": 1,
            "timestamp": "2026-12-29T10:00:00Z",
            "type": "execution",
            "reference": reference,
            "report": { "percent": 25.0 }
        }),
        json!({
            "schema_version": 1,
            "timestamp": "2026-12-29T10:20:00Z",
            "type": "execution",
            "reference": reference,
            "report": { "percent": 87.5 }
        }),
        json!({
            "schema_version": 1,
            "timestamp": "2026-12-29T10:50:00Z",
            "type": "execution",
            "reference": reference,
            "report": { "percent": 87.5 }
        }),
        json!({
            "schema_version": 1,
            "timestamp": "2026-12-29T10:51:00Z",
            "type": "self",
            "reference": reference,
            "info": { "rate": 90, "study": 12, "boss": true, "self": true }
        }),
    ] {
        repository.append_history(reference, &event).unwrap();
    }

    let workspace = Workspace {
        catalogs: vec![Catalog {
            quests: vec![CatalogQuest {
                source: "labs".into(),
                key: "basics".into(),
                title: "Basics".into(),
                skill: Some("basics".into()),
                xp_goal: 4.0,
                active: true,
                languages: vec!["py".into()],
                tasks: vec![CatalogTask {
                    source: "labs".into(),
                    key: "echo".into(),
                    title: "Echo".into(),
                    quest: "basics".into(),
                    evaluation: EvalMode::Diff,
                    external: false,
                    origin_url: None,
                    downloaded: true,
                    available_locally: true,
                    xp: 3.0,
                    percent: 87.5,
                    feedback: false,
                    assessment_solo: false,
                    minutes: 0,
                    execution_versions: 0,
                    audit_versions: 0,
                }],
            }],
        }],
    };

    let report = collect::repo(
        &repository,
        &workspace,
        collect::RepoOptions {
            resume: true,
            history: true,
            log: true,
            game: true,
            daily: true,
            width: 100,
            height: 10,
        },
    )
    .unwrap();
    let task = &report["resume"][reference];
    assert_eq!(task["executions"], 3);
    assert_eq!(task["progress"], 87.5);
    assert_eq!(task["duration"], 21.0);
    assert_eq!(task["events"], 2);
    assert_eq!(task["mode"], "Leet");
    assert_eq!(task["feedback"], true);
    assert_eq!(task["assessment"], "Solo");
    assert_eq!(task["rate"], 90);
    assert_eq!(task["study"], 12);
    assert_eq!(report["history"].as_array().unwrap().len(), 1);
    assert_eq!(report["log"].as_array().unwrap().len(), 4);
    assert_eq!(report["quests"][0]["tasks"][0]["key"], reference);
    assert_eq!(report["quests"][0]["tasks"][0]["leet"], true);
    assert!(!report["graph"].as_str().unwrap().is_empty());
    let skills = collect::skills(&workspace);
    assert_eq!(skills["basics"]["available"], 3.0);
    assert_eq!(skills["basics"]["target100"], 4.0);
    assert_eq!(skills["basics"]["obtained"], 2.625);
}

#[test]
fn collect_tasks_writes_one_tsv_row_per_student_task() {
    use tko::application::collect;

    let fixture = tempfile::tempdir().unwrap();
    let mut roots = Vec::new();
    for (folder_name, progress) in [("student-a", 50), ("student-b", 75)] {
        let root = fixture.path().join(folder_name);
        let repository = Repository::init(&root).unwrap();
        fs::write(
            root.join("README.md"),
            "- [ ] `eval=diff` [Echo](echo/README.md)\n",
        )
        .unwrap();
        fs::create_dir_all(root.join("echo/src/py")).unwrap();
        fs::write(root.join("echo/README.md"), "# Echo\n").unwrap();
        fs::write(root.join("echo/src/py/draft.py"), "print(1)\n").unwrap();
        repository
            .append_history(
                "labs@echo",
                &json!({
                    "schema_version": 1,
                    "timestamp": "2026-12-29T10:00:00Z",
                    "type": "execution",
                    "reference": "labs@echo",
                    "report": { "percent": progress }
                }),
            )
            .unwrap();
        roots.push(root);
    }
    let output = fixture.path().join("reports/tasks.tsv");
    let report = collect::tasks(&roots, &output).unwrap();
    assert_eq!(report.rows, 2);
    assert!(report.skipped.is_empty());
    let content = fs::read_to_string(output).unwrap();
    let lines = content.lines().collect::<Vec<_>>();
    assert_eq!(lines.len(), 3);
    assert!(lines[0].starts_with("username\tremote\tkey\tquest\t"));
    assert!(lines[1].starts_with("a\tlabs\techo\t"), "{}", lines[1]);
    assert!(lines[2].starts_with("b\tlabs\techo\t"), "{}", lines[2]);
    assert!(lines[1].ends_with("50.0\tfalse\tFarm"), "{}", lines[1]);
    assert!(lines[2].ends_with("75.0\tfalse\tFarm"), "{}", lines[2]);
}

#[test]
fn collect_tasks_reports_folders_without_student_repositories() {
    use tko::application::collect;

    let fixture = tempfile::tempdir().unwrap();
    let output = fixture.path().join("empty.tsv");
    let report = collect::tasks(&[fixture.path().join("missing")], &output).unwrap();
    assert_eq!(report.rows, 0);
    assert_eq!(report.skipped.len(), 1);
    assert!(report.skipped[0].contains("no TKO repository found"));
    assert!(
        fs::read_to_string(output)
            .unwrap()
            .starts_with("username\tremote\tkey")
    );
}
