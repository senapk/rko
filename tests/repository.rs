use std::{fs, path::PathBuf};
use tko::{
    history::{HistoryQuery, HistorySource},
    repository::{Repository, RepositoryPaths, Source, SourceType},
};

fn temp_dir() -> PathBuf {
    let suffix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("tko-repository-{suffix}"));
    fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn finds_repository_from_nested_directory() {
    let root = temp_dir();
    let repo = Repository::init(&root).unwrap();
    let nested = root.join("src/tasks");
    fs::create_dir_all(&nested).unwrap();
    assert_eq!(
        Repository::open(&nested).unwrap().paths.root_dir,
        repo.paths.root_dir
    );
    assert_eq!(
        RepositoryPaths::find_parent(&nested).unwrap(),
        repo.paths.root_dir
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn finds_nested_repositories_without_entering_metadata() {
    let root = temp_dir();
    let first = root.join("one");
    let second = root.join("two");
    Repository::init(&first).unwrap();
    Repository::init(&second).unwrap();
    fs::create_dir_all(root.join(".git/fake")).unwrap();
    assert_eq!(
        RepositoryPaths::find_nested(&root).unwrap(),
        vec![first, second]
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn exposes_repository_storage_paths() {
    let root = PathBuf::from("/tmp/example");
    let paths = RepositoryPaths::new(root.clone());
    assert_eq!(paths.config_file(), root.join(".tko/repository.toml"));
    assert_eq!(
        paths.task_history_folder("track", "fup@intro").unwrap(),
        root.join(".tko/track/fup/intro")
    );
    assert!(paths.task_history_folder("track", "invalid").is_none());
}

#[test]
fn init_persists_default_profile_and_roundtrips_sources() {
    let root = temp_dir();
    let repo = Repository::init(&root).unwrap();
    let config = repo.load_config().unwrap();
    assert_eq!(config.profile.authoring_source, "labs");
    assert_eq!(config.profile.sources["labs"].uri, "README.md");

    repo.set_source(
        "fup",
        Source::git("https://github.com/qxcodefup/arcade/blob/main/README.md"),
    )
    .unwrap();
    let loaded = repo.load_config().unwrap();
    assert_eq!(loaded.profile.sources["fup"].r#type, SourceType::Git);
    assert!(repo.remove_source("fup").unwrap());
    assert!(
        !repo
            .load_config()
            .unwrap()
            .profile
            .sources
            .contains_key("fup")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn init_preserves_an_existing_readme_index() {
    let root = temp_dir();
    let original = "# Existing course index\n\n";
    fs::write(root.join("README.md"), original).unwrap();

    Repository::init(&root).unwrap();

    assert_eq!(
        fs::read_to_string(root.join("README.md")).unwrap(),
        original
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn infers_github_source_type_from_uri_when_type_is_omitted() {
    let config = r#"
version = "0.3"
[profile]
authoring_source = "labs"
[profile.sources.labs]
uri = "README.md"
writeable = true
[profile.sources.poo]
uri = "https://github.com/qxcodepoo/arcade/blob/main/README.md"
"#;

    let loaded: tko::repository::RepositoryConfig = toml::from_str(config).unwrap();
    assert_eq!(loaded.profile.sources["labs"].r#type, SourceType::Local);
    assert!(loaded.profile.sources["labs"].writeable);
    assert_eq!(loaded.profile.sources["poo"].r#type, SourceType::Git);
}

#[test]
fn explicit_source_type_overrides_uri_inference() {
    let config = r#"
uri = "https://github.com/qxcodepoo/arcade/blob/main/README.md"
type = "local"
"#;

    let source: Source = toml::from_str(config).unwrap();
    assert_eq!(source.r#type, SourceType::Local);
}

#[test]
fn authoring_source_requires_writeable_local_source() {
    let root = temp_dir();
    let repo = Repository::init(&root).unwrap();
    repo.set_source(
        "remote",
        Source::git("https://example.test/repo/blob/main/README.md"),
    )
    .unwrap();
    assert!(repo.set_authoring_source("remote").is_err());
    assert!(repo.remove_source("labs").is_err());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn invalid_utf8_repository_config_is_rejected() {
    let root = temp_dir();
    let repo = Repository::init(&root).unwrap();
    fs::write(repo.paths.config_file(), [0xff, 0xfe]).unwrap();
    let error = repo.load_config().unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn saves_history_under_stable_source_task_path() {
    let root = temp_dir();
    let repo = Repository::init(&root).unwrap();
    let path = repo
        .save_history("labs@tasks/intro", &serde_json::json!({"ok": true}))
        .unwrap();
    assert_eq!(path, root.join(".tko/history/labs/tasks/intro/run.json"));
    assert!(path.is_file());
    assert!(
        repo.save_history("labs@../escape", &serde_json::json!({}))
            .is_err()
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn appends_history_events_as_jsonl_without_overwriting() {
    let root = temp_dir();
    let repo = Repository::init(&root).unwrap();
    let first = repo
        .append_history("labs@tasks/intro", &serde_json::json!({"run": 1}))
        .unwrap();
    let second = repo
        .append_history("labs@tasks/intro", &serde_json::json!({"run": 2}))
        .unwrap();
    assert_eq!(first, second);
    let lines: Vec<_> = fs::read_to_string(second)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&lines[0]).unwrap()["run"],
        1
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&lines[1]).unwrap()["run"],
        2
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn execution_and_audit_can_append_to_the_same_file_concurrently() {
    let root = temp_dir();
    let repo = Repository::init(&root).unwrap();
    let reference = "labs@task";
    std::thread::scope(|scope| {
        for kind in ["execution", "audit"] {
            let repo = &repo;
            scope.spawn(move || {
                for index in 0..16 {
                    repo.append_history(
                        reference,
                        &serde_json::json!({
                            "schema_version": 1, "timestamp": "2026-12-21T01:02:03Z",
                            "type": kind, "reference": reference, "index": index
                        }),
                    )
                    .unwrap();
                }
            });
        }
    });
    let events = repo.load_history_events(reference).unwrap();
    assert_eq!(events.len(), 32);
    for kind in ["execution", "audit"] {
        let indices: Vec<_> = events
            .iter()
            .filter(|event| event.kind() == kind)
            .map(|event| event.payload["index"].as_u64().unwrap())
            .collect();
        assert_eq!(indices, (0..16).collect::<Vec<_>>());
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn loads_jsonl_history_and_falls_back_to_legacy_json() {
    let root = temp_dir();
    let repo = Repository::init(&root).unwrap();
    repo.append_history("labs@tasks/intro", &serde_json::json!({"run": 1}))
        .unwrap();
    repo.append_history("labs@tasks/intro", &serde_json::json!({"run": 2}))
        .unwrap();
    let events: Vec<serde_json::Value> = repo.load_history("labs@tasks/intro").unwrap();
    assert_eq!(events.len(), 2);
    assert_eq!(events[1]["run"], 2);

    let legacy = root.join(".tko/history/labs/legacy");
    fs::create_dir_all(&legacy).unwrap();
    fs::write(legacy.join("run.json"), r#"{"legacy":true}"#).unwrap();
    let records: Vec<serde_json::Value> = repo.load_history("labs@legacy").unwrap();
    assert_eq!(records, vec![serde_json::json!({"legacy": true})]);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn migrates_legacy_history_without_removing_the_original() {
    let root = temp_dir();
    let repo = Repository::init(&root).unwrap();
    let folder = root.join(".tko/history/labs/legacy");
    fs::create_dir_all(&folder).unwrap();
    let legacy = folder.join("run.json");
    fs::write(&legacy, r#"{"legacy":true}"#).unwrap();
    let migrated = repo
        .migrate_history::<serde_json::Value>("labs@legacy")
        .unwrap()
        .unwrap();
    assert!(migrated.is_file());
    assert!(legacy.is_file());
    assert_eq!(
        repo.migrate_history::<serde_json::Value>("labs@legacy")
            .unwrap(),
        None
    );
    let records: Vec<serde_json::Value> = repo.load_history("labs@legacy").unwrap();
    assert_eq!(records, vec![serde_json::json!({"legacy": true})]);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn migrates_track_jsonl_to_unified_events_with_standard_timestamp() {
    let root = temp_dir();
    let repo = Repository::init(&root).unwrap();
    let track_dir = root.join(".tko/track/labs/task");
    fs::create_dir_all(&track_dir).unwrap();
    fs::write(
        track_dir.join("track.jsonl"),
        r#"{"timestamp":"2026-11-17_12-30-00","result":"100","files":["main.py"]}
"#,
    )
    .unwrap();
    let events = repo.migrate_track_history("labs@task").unwrap().unwrap();
    let records: Vec<serde_json::Value> = repo.load_history("labs@task").unwrap();
    assert!(events.is_file());
    assert_eq!(records[0]["type"], "track");
    assert_eq!(records[0]["legacy_timestamp"], "2026-11-17_12-30-00");
    assert!(
        chrono::DateTime::parse_from_rfc3339(records[0]["timestamp"].as_str().unwrap()).is_ok()
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn migrates_legacy_track_csv_and_preserves_source_idempotently() {
    let root = temp_dir();
    let repo = Repository::init(&root).unwrap();
    let track_dir = root.join(".tko/track/labs/plan/task");
    fs::create_dir_all(&track_dir).unwrap();
    let track = track_dir.join("track.csv");
    fs::write(
        &track,
        concat!(
            "2026-11-17_12-30-00,75%,src/py/main.py:2026-11-17_12-29-59;README.md:2026-11-17_12-20-00\n",
            "2026-11-17_12-40-00,100%,\n",
        ),
    )
    .unwrap();

    assert_eq!(repo.migrate_track_csv("labs@plan/task").unwrap(), 2);
    assert!(track.is_file());
    let records: Vec<serde_json::Value> = repo.load_history("labs@plan/task").unwrap();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0]["type"], "execution");
    assert_eq!(records[0]["timestamp"], "2026-11-17T12:30:00.000Z");
    assert_eq!(records[0]["legacy_timestamp"], "2026-11-17_12-30-00");
    assert_eq!(records[0]["result"], "75%");
    assert_eq!(
        records[0]["files"],
        serde_json::json!(["src/py/main.py", "README.md"])
    );
    assert_eq!(
        records[0]["file_stamps"],
        serde_json::json!([
            "src/py/main.py:2026-11-17_12-29-59",
            "README.md:2026-11-17_12-20-00"
        ])
    );
    assert_eq!(repo.migrate_track_csv("labs@plan/task").unwrap(), 0);
    assert_eq!(
        repo.load_history::<serde_json::Value>("labs@plan/task")
            .unwrap()
            .len(),
        2
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn track_csv_migration_merges_with_existing_events_without_duplicates() {
    let root = temp_dir();
    let repo = Repository::init(&root).unwrap();
    let track_dir = root.join(".tko/track/labs/task");
    fs::create_dir_all(&track_dir).unwrap();
    let events = repo.history_paths("labs@task").unwrap().1;
    fs::create_dir_all(events.parent().unwrap()).unwrap();
    fs::write(
        events,
        concat!(
            "{\"schema_version\":1,\"timestamp\":\"2026-11-17T12:30:00.000Z\",\"type\":\"execution\",\"reference\":\"labs@task\",\"result\":\"75%\",\"files\":[\"main.py\"]}\n",
        ),
    )
    .unwrap();
    fs::write(
        track_dir.join("track.csv"),
        concat!(
            "2026-11-17_12-30-00,75%,main.py:2026-11-17_12-29-59\n",
            "2026-11-17_12-40-00,100%,main.py:2026-11-17_12-39-59\n",
        ),
    )
    .unwrap();

    assert_eq!(repo.migrate_track_csv("labs@task").unwrap(), 1);
    let records: Vec<serde_json::Value> = repo.load_history("labs@task").unwrap();
    assert_eq!(records.len(), 2);
    assert_eq!(records[1]["result"], "100%");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn concurrent_track_csv_migrations_append_each_record_once() {
    let root = temp_dir();
    let repo = Repository::init(&root).unwrap();
    let track_dir = root.join(".tko/track/labs/task");
    fs::create_dir_all(&track_dir).unwrap();
    fs::write(
        track_dir.join("track.csv"),
        "2026-11-17_12-30-00,75%,main.py:stamp\n2026-11-17_12-40-00,100%,main.py:stamp\n",
    )
    .unwrap();

    let first = repo.clone();
    let second = repo.clone();
    let first = std::thread::spawn(move || first.migrate_track_csv("labs@task").unwrap());
    let second = std::thread::spawn(move || second.migrate_track_csv("labs@task").unwrap());
    assert_eq!(first.join().unwrap() + second.join().unwrap(), 2);
    assert_eq!(
        repo.load_history::<serde_json::Value>("labs@task")
            .unwrap()
            .len(),
        2
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn invalid_track_csv_does_not_append_partial_history() {
    let root = temp_dir();
    let repo = Repository::init(&root).unwrap();
    let track_dir = root.join(".tko/track/labs/task");
    fs::create_dir_all(&track_dir).unwrap();
    let track = track_dir.join("track.csv");
    fs::write(
        &track,
        "2026-11-17_12-30-00,75%,main.py:stamp\ninvalid,100%,main.py:stamp\n",
    )
    .unwrap();

    let error = repo.migrate_track_csv("labs@task").unwrap_err();
    assert!(error.to_string().contains("track.csv:2"));
    assert!(
        repo.load_history::<serde_json::Value>("labs@task")
            .unwrap()
            .is_empty()
    );
    assert!(track.is_file());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn migrates_legacy_history_csv_preserving_all_columns() {
    let root = temp_dir();
    let repo = Repository::init(&root).unwrap();
    fs::write(
        repo.legacy_history_csv_path(),
        "hash,2026-09-14 10:00:00,SELF,labs@task,\"{c: 50, a: 1}\"\n",
    )
    .unwrap();
    assert_eq!(repo.migrate_legacy_history_csv().unwrap(), 1);
    let records: Vec<serde_json::Value> = repo.load_history("labs@task").unwrap();
    assert_eq!(records[0]["type"], "legacy_history");
    assert_eq!(records[0]["columns"]["column_4"], "{c: 50, a: 1}");
    assert_eq!(records[0]["timestamp"], "2026-09-14T10:00:00.000Z");
    assert_eq!(repo.migrate_legacy_history_csv().unwrap(), 0);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn migrates_legacy_logs_preserving_unknown_key_values() {
    let root = temp_dir();
    let repo = Repository::init(&root).unwrap();
    fs::create_dir_all(repo.legacy_log_folder()).unwrap();
    fs::write(
        repo.legacy_log_folder().join("2026-09-14.log"),
        "2026-09-14 10:00:00, EXEC, v:1, k:labs@task, mode:FULL, custom:value:with:colon\n",
    )
    .unwrap();
    assert_eq!(repo.migrate_legacy_logs().unwrap(), 1);
    let records: Vec<serde_json::Value> = repo.load_history("labs@task").unwrap();
    assert_eq!(records[0]["type"], "legacy_log");
    assert_eq!(records[0]["fields"]["custom"], "value:with:colon");
    assert_eq!(records[0]["log_type"], "EXEC");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn legacy_log_migration_keeps_all_events_for_each_task_and_is_repeatable() {
    let root = temp_dir();
    let repo = Repository::init(&root).unwrap();
    fs::create_dir_all(repo.legacy_log_folder()).unwrap();
    fs::write(
        repo.legacy_log_folder().join("2026-09-14.log"),
        "2026-09-14 10:00:00, MOVE, v:1, k:labs@task, mode:PICK\n2026-09-14 10:10:00, EXEC, v:1, k:labs@task, rate:75\n2026-09-14 10:15:00, SELF, v:1, k:labs@task, self:1\n",
    ).unwrap();
    assert_eq!(repo.migrate_legacy_logs().unwrap(), 3);
    assert_eq!(repo.migrate_legacy_logs().unwrap(), 0);
    let records: Vec<serde_json::Value> = repo.load_history("labs@task").unwrap();
    assert_eq!(records.len(), 3);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn loads_all_history_formats_through_typed_event_envelope() {
    let root = temp_dir();
    let repo = Repository::init(&root).unwrap();
    repo.append_history(
        "labs@task",
        &serde_json::json!({
            "schema_version": 1,
            "timestamp": "2026-09-14T10:00:00.000Z",
            "reference": "labs@task",
            "report": {"total": 0, "passed": 0, "percent": 0, "untested": 0, "compile_error": null, "cases": []}
        }),
    )
    .unwrap();
    repo.append_history(
        "labs@task",
        &serde_json::json!({
            "schema_version": 1,
            "timestamp": "2026-09-14T10:01:00.000Z",
            "type": "track",
            "reference": "labs@task",
            "result": "100",
            "files": []
        }),
    )
    .unwrap();
    let events = repo.load_history_events("labs@task").unwrap();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].kind(), "execution");
    assert_eq!(events[1].kind(), "track");
    assert_eq!(events[1].payload["result"], "100");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn typed_history_reader_rejects_invalid_contract_fields() {
    let root = temp_dir();
    let repo = Repository::init(&root).unwrap();
    repo.append_history(
        "labs@task",
        &serde_json::json!({
            "schema_version": 2,
            "timestamp": "not-a-timestamp",
            "type": "execution",
            "reference": "labs@other"
        }),
    )
    .unwrap();
    let error = repo.load_history_events("labs@task").unwrap_err();
    assert!(
        error
            .to_string()
            .contains("unsupported history schema version")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn history_query_is_independent_from_repository_storage() {
    struct MemoryHistory(Vec<tko::history::HistoryEvent>);

    impl HistorySource for MemoryHistory {
        fn read_events(
            &self,
            _reference: &str,
        ) -> std::io::Result<Vec<tko::history::HistoryEvent>> {
            Ok(self.0.clone())
        }
    }

    let event = |timestamp: &str, kind: &str| tko::history::HistoryEvent {
        schema_version: 1,
        timestamp: timestamp.to_owned(),
        event_type: kind.to_owned(),
        reference: "labs@task".to_owned(),
        payload: serde_json::Map::new(),
    };
    let query = HistoryQuery::new(MemoryHistory(vec![
        event("2026-11-18T10:00:00.000Z", "track"),
        event("2026-11-18T11:00:00.000Z", "execution"),
    ]));
    assert_eq!(query.by_kind("labs@task", "track").unwrap().len(), 1);
    assert_eq!(
        query.latest("labs@task").unwrap().unwrap().kind(),
        "execution"
    );
}
