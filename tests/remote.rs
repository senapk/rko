use std::{
    fs, io,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};
use tko::{
    remote::{GitCache, GitClient, SourceResolver},
    repository::Source,
};

#[derive(Clone, Copy)]
struct FakeGit;

impl GitClient for FakeGit {
    fn clone_repository(
        &self,
        _url: &str,
        _branch: Option<&str>,
        destination: &Path,
    ) -> io::Result<()> {
        fs::create_dir_all(destination.join(".git"))?;
        fs::write(destination.join("README.md"), "remote\n")?;
        fs::create_dir_all(destination.join("tasks"))?;
        fs::write(destination.join("tasks/one.md"), "one\n")
    }
}

#[derive(Clone)]
struct CountingGit(Arc<AtomicUsize>);

impl GitClient for CountingGit {
    fn clone_repository(
        &self,
        _url: &str,
        _branch: Option<&str>,
        destination: &Path,
    ) -> io::Result<()> {
        self.0.fetch_add(1, Ordering::SeqCst);
        fs::create_dir_all(destination.join(".git"))
    }
}

#[test]
fn cache_materializes_repository_once_and_resolves_index() {
    let root = std::env::temp_dir().join(format!("tko-remote-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let cache = GitCache::with_client(root.join("cache"), FakeGit);
    let folder = cache
        .get_repository_dir("https://github.com/example/course.git", None, true)
        .unwrap()
        .unwrap();
    assert!(folder.join("README.md").is_file());
    let resolver = SourceResolver {
        root: root.clone(),
        cache,
    };
    let source = Source::git("https://github.com/example/course/blob/main/README.md");
    assert_eq!(
        resolver.resolve_index(&source, false).unwrap().unwrap(),
        folder.join("README.md")
    );
    assert_eq!(
        resolver.list_elements(&source, false).unwrap(),
        vec!["README.md", "tasks/one.md"]
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn local_source_resolution_does_not_require_git() {
    let root = std::env::temp_dir().join(format!("tko-local-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("README.md"), "local\n").unwrap();
    let resolver = SourceResolver {
        root: root.clone(),
        cache: GitCache::with_client(root.join("cache"), FakeGit),
    };
    let source = Source::local("README.md", true);
    assert!(resolver.resolve_index(&source, false).unwrap().is_some());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn refresh_forces_a_new_clone_even_when_cache_is_fresh() {
    let root = std::env::temp_dir().join(format!("tko-refresh-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let calls = Arc::new(AtomicUsize::new(0));
    let cache = GitCache::with_client(root.join("cache"), CountingGit(calls.clone()));
    cache
        .get_repository_dir("https://github.com/example/course.git", None, false)
        .unwrap();
    cache
        .get_repository_dir("https://github.com/example/course.git", None, true)
        .unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    fs::remove_dir_all(root).unwrap();
}
