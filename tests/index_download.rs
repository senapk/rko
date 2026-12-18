use std::{fs, io, path::Path};
use tko::{
    application::index_download::{download, plan},
    remote::{GitCache, GitClient, SourceResolver},
};

struct FakeGit;
impl GitClient for FakeGit {
    fn clone_repository(&self, _: &str, _: Option<&str>, destination: &Path) -> io::Result<()> {
        fs::create_dir_all(destination.join(".git"))?;
        fs::create_dir_all(destination.join("labs/task"))?;
        fs::write(destination.join("labs/task/README.md"), "# Task\n")?;
        fs::write(destination.join("labs/task/input.in"), "42\n")
    }
}

#[test]
fn downloads_task_and_assets_and_rewrites_index() {
    let root = std::env::temp_dir().join(format!("tko-index-download-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let index = root.join("README.md");
    let url = "https://github.com/example/course/blob/main/labs/task/README.md";
    fs::write(&index, format!("- [ ] `eval=diff` [Task]({url})\n")).unwrap();
    let resolver = SourceResolver {
        root: root.clone(),
        cache: GitCache::with_client(root.join("cache"), FakeGit),
    };
    assert_eq!(download(&index, &[], false, &resolver).unwrap(), 1);
    assert_eq!(
        fs::read_to_string(root.join("labs/task/input.in")).unwrap(),
        "42\n"
    );
    assert!(
        fs::read_to_string(&index)
            .unwrap()
            .contains(&format!("(labs/task/README.md) <!-- source={url} -->"))
    );
    assert_eq!(download(&index, &[], false, &resolver).unwrap(), 0);
    fs::write(root.join("labs/task/input.in"), "local\n").unwrap();
    assert_eq!(download(&index, &[], true, &resolver).unwrap(), 1);
    assert_eq!(
        fs::read_to_string(root.join("labs/task/input.in")).unwrap(),
        "42\n"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn rejects_traversal_and_duplicate_destinations() {
    let bad = "- [ ] `eval=diff` [Task](https://github.com/a/b/blob/main/../README.md)\n";
    assert!(plan(bad, &[]).is_err());
    let line = "- [ ] `eval=diff` [Task](https://github.com/a/b/blob/main/labs/task/README.md)\n";
    assert!(plan(&line.repeat(2), &[]).is_err());
}

#[test]
fn accepts_legacy_source_comments() {
    let line = "- [ ] `eval=diff` [Task](labs/task/README.md) <!-- source: https://github.com/a/b/blob/main/labs/task/README.md -->\n";
    let items = plan(line, &[]).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].folder, Path::new("labs/task"));
}

#[test]
fn completed_downloads_remain_recorded_after_later_failure() {
    let root = std::env::temp_dir().join(format!("tko-index-batch-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let index = root.join("README.md");
    let first = "https://github.com/a/b/blob/main/labs/task/README.md";
    let second = "https://github.com/a/b/blob/main/labs/missing/README.md";
    fs::write(
        &index,
        format!("- [ ] `eval=diff` [First]({first})\n- [ ] `eval=diff` [Second]({second})\n"),
    )
    .unwrap();
    let resolver = SourceResolver {
        root: root.clone(),
        cache: GitCache::with_client(root.join("cache"), FakeGit),
    };
    assert!(download(&index, &[], false, &resolver).is_err());
    assert!(
        fs::read_to_string(index)
            .unwrap()
            .contains("(labs/task/README.md)")
    );
    fs::remove_dir_all(root).unwrap();
}
