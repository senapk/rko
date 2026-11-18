use std::{fs, path::PathBuf};
use tko::{
    application::source::SourceService,
    repository::{Repository, Source},
};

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
