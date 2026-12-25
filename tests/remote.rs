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

#[derive(Clone, Copy)]
struct FailingGit;

impl GitClient for FailingGit {
    fn clone_repository(
        &self,
        _url: &str,
        _branch: Option<&str>,
        destination: &Path,
    ) -> io::Result<()> {
        fs::create_dir_all(destination.join(".git"))?;
        fs::write(destination.join("partial.md"), "partial\n")?;
        Err(io::Error::other("clone failed"))
    }
}

#[derive(Clone, Copy)]
struct CancelledGit;

impl GitClient for CancelledGit {
    fn clone_repository(
        &self,
        _url: &str,
        _branch: Option<&str>,
        _destination: &Path,
    ) -> io::Result<()> {
        Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "cancelled by user",
        ))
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
    assert_eq!(
        resolver
            .resolve_element(&source, "tasks/one.md", false)
            .unwrap(),
        folder.join("tasks/one.md")
    );
    assert!(
        resolver
            .resolve_element(&source, "../README.md", false)
            .is_err()
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn remote_element_materializes_into_nested_destination() {
    let root = std::env::temp_dir().join(format!("tko-materialize-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let cache = GitCache::with_client(root.join("cache"), FakeGit);
    let resolver = SourceResolver {
        root: root.clone(),
        cache,
    };
    let source = Source::git("https://github.com/example/course/blob/main/README.md");
    let destination = root.join("downloads/session/tasks/one.md");

    let result = resolver
        .materialize_element(&source, "tasks/one.md", &destination, true)
        .unwrap();

    assert_eq!(result, destination);
    assert_eq!(fs::read_to_string(destination).unwrap(), "one\n");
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

#[test]
fn sequential_refresh_operations_each_clone_once() {
    let root = std::env::temp_dir().join(format!("tko-refresh-sequence-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let calls = Arc::new(AtomicUsize::new(0));
    let cache = GitCache::with_client(root.join("cache"), CountingGit(calls.clone()));
    let url = "https://github.com/example/course.git";

    cache.get_repository_dir(url, None, true).unwrap();
    cache.get_repository_dir(url, None, true).unwrap();

    assert_eq!(calls.load(Ordering::SeqCst), 2);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn failed_clone_removes_partial_cache_directory() {
    let root = std::env::temp_dir().join(format!("tko-refresh-failure-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let cache = GitCache::with_client(root.join("cache"), FailingGit);

    let result = cache.get_repository_dir("https://github.com/example/course.git", None, true);

    assert!(result.is_err());
    assert!(
        !cache
            .repository_dir("https://github.com/example/course.git", None)
            .exists()
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn failed_refresh_keeps_the_previous_cached_repository_usable() {
    let root = std::env::temp_dir().join(format!("tko-offline-cache-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let url = "https://github.com/example/course.git";
    let initial = GitCache::with_client(root.join("cache"), FakeGit);
    let cached = initial
        .get_repository_dir(url, None, false)
        .unwrap()
        .unwrap();
    fs::remove_file(cached.join(".tko-fetch")).unwrap();

    let offline = GitCache::with_client(root.join("cache"), FailingGit);
    let resolved = offline
        .get_repository_dir(url, None, false)
        .unwrap()
        .unwrap();

    assert_eq!(resolved, cached);
    assert_eq!(
        fs::read_to_string(resolved.join("README.md")).unwrap(),
        "remote\n"
    );
    assert!(!resolved.join("partial.md").exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn cancelled_refresh_uses_the_previous_cached_repository() {
    let root = std::env::temp_dir().join(format!("tko-cancel-cache-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let url = "https://github.com/example/course.git";
    let initial = GitCache::with_client(root.join("cache"), FakeGit);
    let cached = initial
        .get_repository_dir(url, None, false)
        .unwrap()
        .unwrap();
    fs::remove_file(cached.join(".tko-fetch")).unwrap();

    let cancelled = GitCache::with_client(root.join("cache"), CancelledGit);
    let resolved = cancelled
        .get_repository_dir(url, None, false)
        .unwrap()
        .unwrap();

    assert_eq!(resolved, cached);
    assert_eq!(
        fs::read_to_string(resolved.join("README.md")).unwrap(),
        "remote\n"
    );
    fs::remove_dir_all(root).unwrap();
}
