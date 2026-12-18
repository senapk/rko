use std::{
    fs, io,
    path::{Path, PathBuf},
};
use tko::{
    application::source::SourceService,
    remote::{GitCache, GitClient, SourceResolver},
    repository::{Repository, Source},
};

#[derive(Clone, Copy)]
struct FakeGit;

impl GitClient for FakeGit {
    fn clone_repository(&self, _: &str, _: Option<&str>, destination: &Path) -> io::Result<()> {
        fs::create_dir_all(destination.join(".git"))?;
        fs::create_dir_all(destination.join("tasks"))?;
        fs::write(destination.join("README.md"), "index\n")?;
        fs::write(destination.join("tasks/one.md"), "remote task\n")
    }
}

fn root() -> PathBuf {
    let suffix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("tko-source-service-{suffix}"));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn service_resolves_elements_and_cases_without_cli() {
    let root = root();
    fs::write(root.join("cases.tio"), "@case\ninput\n---\noutput\n").unwrap();
    let repo = Repository::init(&root).unwrap();
    repo.set_source("labs", Source::local("cases.tio", true))
        .unwrap();
    let service = SourceService::new(repo);
    assert_eq!(service.elements("labs", false).unwrap(), vec!["cases.tio"]);
    assert!(service.cases("labs", false).unwrap().is_empty());
    assert!(service.element("labs", "../README.md", false).is_err());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn service_extracts_quest_keys_and_titles_from_markdown_index() {
    let root = root();
    fs::write(
        root.join("index.md"),
        "# Course\n\n## First Quest <!-- @first lang=python -->\n\n### Second Quest key=second active=1\n",
    )
    .unwrap();
    let repo = Repository::init(&root).unwrap();
    repo.set_source("labs", Source::local("index.md", true))
        .unwrap();
    let service = SourceService::new(repo);
    assert_eq!(
        service.quests("labs", false).unwrap(),
        vec![
            "labs@first\tFirst Quest".to_owned(),
            "labs@second\tSecond Quest".to_owned()
        ]
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn service_materializes_configured_git_element_without_network() {
    let root = root();
    let repo = Repository::init(&root).unwrap();
    repo.set_source(
        "remote",
        Source::git("https://github.com/example/course/blob/main/README.md"),
    )
    .unwrap();
    let resolver = SourceResolver {
        root: root.clone(),
        cache: GitCache::with_client(root.join("cache"), FakeGit),
    };
    let service = SourceService::with_resolver(repo, resolver);
    let destination = root.join("downloads/one.md");

    let materialized = service
        .materialize("remote", Some("tasks/one.md"), Some(&destination), true)
        .unwrap();

    assert_eq!(materialized, destination);
    assert_eq!(fs::read_to_string(destination).unwrap(), "remote task\n");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn catalog_uses_latest_applicable_results_and_tracks_elapsed_time() {
    use serde_json::json;

    let root = root();
    fs::write(
        root.join("index.md"),
        "## Basics\n- [ ] `eval=diff` [Code](code/README.md)\n- [ ] `eval=self` [Read](read/README.md)\n- [ ] `eval=none` [Notes](notes/README.md)\n",
    )
    .unwrap();
    let repo = Repository::init(&root).unwrap();
    repo.set_source("labs", Source::local("index.md", true))
        .unwrap();
    for event in [
        json!({"timestamp":"2026-12-18T10:00:00Z","type":"move","reference":"labs@code"}),
        json!({"timestamp":"2026-12-18T10:10:00Z","type":"execution","reference":"labs@code","report":{"percent":75}}),
        json!({"timestamp":"2026-12-18T10:11:00Z","type":"self","reference":"labs@code","info":{"rate":10,"self":"1"}}),
        json!({"timestamp":"2026-12-18T11:00:00Z","type":"legacy_log","log_type":"SELF","reference":"labs@read","fields":{"rate":"90","self":"1"}}),
        json!({"timestamp":"2026-12-18T11:01:00Z","type":"self","reference":"labs@notes","info":{"rate":100,"self":true}}),
    ] {
        let mut event = event;
        event["schema_version"] = json!(1);
        repo.append_history(event["reference"].as_str().unwrap(), &event)
            .unwrap();
    }
    let catalog = SourceService::new(repo).catalog("labs", false).unwrap();
    let tasks = &catalog.quests[0].tasks;
    assert_eq!(tasks[0].percent, 75.0);
    assert!(tasks[0].feedback);
    assert_eq!(tasks[0].minutes, 11);
    assert_eq!(tasks[1].percent, 90.0);
    assert!(tasks[1].feedback);
    assert_eq!(tasks[2].percent, 0.0);
    assert!(!tasks[2].feedback);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn catalog_reads_legacy_logs_alongside_current_history_without_migrating_them() {
    use serde_json::json;

    let root = root();
    fs::write(
        root.join("index.md"),
        "## Basics\n- [ ] `eval=diff` [Code](code/README.md)\n",
    )
    .unwrap();
    let repo = Repository::init(&root).unwrap();
    repo.set_source("labs", Source::local("index.md", true))
        .unwrap();
    repo.append_history(
        "labs@code",
        &json!({
            "schema_version": 1,
            "timestamp": "2026-12-18T09:00:00Z",
            "type": "execution",
            "reference": "labs@code",
            "report": {"percent": 10}
        }),
    )
    .unwrap();
    let log_folder = root.join(".tko/log");
    fs::create_dir_all(&log_folder).unwrap();
    fs::write(
        log_folder.join("2026-12-18.log"),
        concat!(
            "2026-12-18 09:10:00, MOVE, v:1, k:labs@code, mode:PICK\n",
            "2026-12-18 09:20:00, EXEC, v:1, k:labs@code, mode:FULL, rate:75\n",
            "2026-12-18 09:30:00, MOVE, v:1, k:labs@code, mode:BACK\n",
        ),
    )
    .unwrap();

    let catalog = SourceService::new(repo).catalog("labs", false).unwrap();
    let task = &catalog.quests[0].tasks[0];
    assert_eq!(task.percent, 75.0);
    assert_eq!(task.minutes, 30);
    let events_folder = root.join(".tko/history/labs/code/events");
    let history = fs::read_dir(events_folder)
        .unwrap()
        .map(|entry| fs::read_to_string(entry.unwrap().path()).unwrap())
        .collect::<String>();
    assert!(!history.contains("legacy_log"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn catalog_does_not_count_time_between_different_tasks() {
    use serde_json::json;

    let root = root();
    fs::write(
        root.join("README.md"),
        "## Work\n- [ ] [A](a/README.md)\n- [ ] [B](b/README.md)\n",
    )
    .unwrap();
    let repo = Repository::init(&root).unwrap();
    for (task, minute) in [
        ("a", "00"),
        ("a", "10"),
        ("b", "12"),
        ("a", "20"),
        ("a", "23"),
    ] {
        let reference = format!("labs@{task}");
        repo.append_history(
            &reference,
            &json!({
                "schema_version": 1, "type": "move", "reference": reference,
                "timestamp": format!("2026-12-18T10:{minute}:00Z")
            }),
        )
        .unwrap();
    }
    let catalog = SourceService::new(repo).catalog("labs", false).unwrap();
    assert_eq!(catalog.quests[0].tasks[0].minutes, 13);
    assert_eq!(catalog.quests[0].tasks[1].minutes, 0);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn profile_language_overrides_preferences() {
    let root = root();
    fs::write(root.join("README.md"), "## C <!-- lang=c -->\n- [ ] [A](a/README.md)\n## Python <!-- lang=py -->\n- [ ] [B](b/README.md)\n").unwrap();
    let repo = Repository::init(&root).unwrap();
    let path = repo.paths.config_file();
    let config = fs::read_to_string(&path).unwrap();
    fs::write(
        path,
        config.replace("[profile]", "[profile]\nlanguage = \"c\"")
            + "\n[preferences]\nlang = \"py\"\n",
    )
    .unwrap();
    let catalog = SourceService::new(repo).catalog("labs", false).unwrap();
    assert_eq!(catalog.quests.len(), 1);
    assert_eq!(catalog.quests[0].title, "C");
    fs::remove_dir_all(root).unwrap();
}
