use std::{fs, io, path::Path, time::Duration};
use tko::{
    application::{
        run::{RunObserver, RunReport},
        session::{SessionState, SessionView},
        source::SourceService,
        task::TaskService,
        workspace::WorkspaceService,
    },
    config::LanguagesSettings,
    executor::{CommandRunner, Execution},
    remote::{GitCache, GitClient, SourceResolver},
    repository::{Repository, Source},
};

struct FakeGit;
impl GitClient for FakeGit {
    fn clone_repository(&self, _: &str, _: Option<&str>, destination: &Path) -> io::Result<()> {
        fs::create_dir_all(destination.join(".git"))?;
        fs::create_dir_all(destination.join("labs/sum"))?;
        fs::write(
            destination.join("README.md"),
            "## Basics\n- [ ] [Sum](labs/sum/README.md)\n",
        )?;
        fs::write(
            destination.join("labs/sum/README.md"),
            "# Sum\n\n[Asset](asset.txt)\n",
        )?;
        fs::write(destination.join("labs/sum/asset.txt"), "asset")
    }
}

#[test]
fn downloads_external_task_with_assets_using_injected_git() {
    let root = std::env::temp_dir().join(format!("tko-workspace-download-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("README.md"), "# Local\n").unwrap();
    let repo = Repository::init(&root).unwrap();
    repo.set_source(
        "course",
        Source::git("https://github.com/example/course/blob/main/README.md"),
    )
    .unwrap();
    let resolver = SourceResolver {
        root: root.clone(),
        cache: GitCache::with_client(root.join(".tko/cache"), FakeGit),
    };
    let tasks = TaskService::new(WorkspaceService::with_sources(
        SourceService::with_resolver(repo, resolver),
    ));
    let folder = tasks.download("course@labs/sum", false).unwrap();
    assert_eq!(folder, root.join("course/labs/sum"));
    assert_eq!(
        fs::read_to_string(folder.join("asset.txt")).unwrap(),
        "asset"
    );
    let html = fs::read_to_string(folder.join(".cache/README.html")).unwrap();
    assert!(html.contains("<title>Sum</title>"));
    assert!(html.contains("data:text/plain;base64,YXNzZXQ="));
    fs::create_dir_all(folder.join("src/py")).unwrap();
    fs::write(folder.join("src/py/draft.py"), "print('student')\n").unwrap();
    fs::write(folder.join(".cache/README.html"), "stale").unwrap();
    tasks.update_download("course@labs/sum").unwrap();
    let html = fs::read_to_string(folder.join(".cache/README.html")).unwrap();
    assert!(html.contains("rko-markdown-html-v2"));
    assert_eq!(
        fs::read_to_string(folder.join("src/py/draft.py")).unwrap(),
        "print('student')\n"
    );
    assert_eq!(tasks.download("course@labs/sum", false).unwrap(), folder);
    fs::remove_dir_all(root).unwrap();
}

struct Runner;
impl CommandRunner for Runner {
    fn run(
        &self,
        _: &[String],
        input: &str,
        _: Option<&Path>,
        _: Option<Duration>,
    ) -> io::Result<Execution> {
        Ok(Execution {
            return_code: 0,
            stdout: input.to_owned(),
            stderr: String::new(),
            timed_out: false,
        })
    }
}

#[derive(Default)]
struct Observer(usize);
impl RunObserver for Observer {
    fn case_finished(&mut self, _: &tko::application::run::ReportedCase) {
        self.0 += 1;
    }
}

#[test]
fn workspace_session_and_task_execution_share_the_same_identity() {
    let root = std::env::temp_dir().join(format!("tko-workspace-session-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("sum")).unwrap();
    fs::write(
        root.join("README.md"),
        "## Basics\n- [ ] [Sum](sum/README.md)\n",
    )
    .unwrap();
    fs::write(root.join("sum/README.md"), "# Sum\n").unwrap();
    fs::write(
        root.join("sum/cases.tio"),
        ">>>>>>>> INSERT case\nhello\n======== EXPECT\nhello\n<<<<<<<< FINISH\n",
    )
    .unwrap();
    fs::write(root.join("main.py"), "").unwrap();
    let repo = Repository::init(&root).unwrap();
    let workspace = WorkspaceService::new(repo.clone());
    let catalog = workspace.load(false).unwrap();
    let mut session = SessionState::default();
    assert!(session.open_task(&catalog, "labs@missing").is_err());
    session.open_task(&catalog, "labs@sum").unwrap();
    assert_eq!(session.view, SessionView::Task("labs@sum".into()));
    let tasks = TaskService::new(workspace);
    assert_eq!(tasks.folder("labs@sum").unwrap(), root.join("sum"));
    let mut observer = Observer::default();
    assert_eq!(session.active_task(&catalog).unwrap().title, "Sum");
    let report = session
        .run_active(
            &tasks,
            &root.join("main.py"),
            0,
            Runner,
            LanguagesSettings::defaults(),
            &mut observer,
        )
        .unwrap();
    assert_eq!(report.passed, 1);
    assert_eq!(observer.0, 1);
    assert_eq!(repo.load_history_events("labs@sum").unwrap().len(), 1);
    assert_eq!(session.last_report.as_ref().unwrap().passed, 1);
    session.back();
    assert!(session.last_report.is_none());
    assert!(session.active_task(&catalog).is_err());
    assert!(
        session
            .run_active(
                &tasks,
                &root.join("main.py"),
                0,
                Runner,
                LanguagesSettings::defaults(),
                &mut observer
            )
            .is_err()
    );
    assert!(
        session
            .record_report(
                "labs@sum",
                RunReport {
                    total: 0,
                    passed: 0,
                    percent: 0,
                    untested: 0,
                    compile_error: None,
                    cases: vec![]
                }
            )
            .is_err()
    );
    fs::write(root.join("README.md"), "## Empty\n").unwrap();
    session.reconcile(&tasks.workspace.load(false).unwrap());
    assert!(session.selected.is_none());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn workspace_loads_multiple_sources_and_rejects_unknown_tasks() {
    let root = std::env::temp_dir().join(format!("tko-workspace-sources-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("README.md"), "## A\n- [ ] [One](one/README.md)\n").unwrap();
    fs::write(root.join("second.md"), "## B\n- [ ] [Two](two/README.md)\n").unwrap();
    let repo = Repository::init(&root).unwrap();
    repo.set_source("second", Source::local("second.md", false))
        .unwrap();
    let catalog = WorkspaceService::new(repo).load(false).unwrap();
    assert_eq!(catalog.catalogs.len(), 2);
    assert_eq!(catalog.task("second@two").unwrap().title, "Two");
    assert!(catalog.task("labs@two").is_err());
    fs::remove_dir_all(root).unwrap();
}
