//! Cache e resolução de fontes remotas sem acoplar o domínio ao `git`.
use std::{
    fs,
    io::{self, IsTerminal},
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Stdio},
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    time::{Duration, Instant, SystemTime},
};

use crate::repository::Source;

pub trait GitClient {
    fn clone_repository(
        &self,
        url: &str,
        branch: Option<&str>,
        destination: &Path,
    ) -> io::Result<()>;

    fn clone_repository_with_cancel(
        &self,
        url: &str,
        branch: Option<&str>,
        destination: &Path,
        _allow_cancel: bool,
    ) -> io::Result<()> {
        self.clone_repository(url, branch, destination)
    }
}

static NEXT_STAGING_DIR: AtomicU64 = AtomicU64::new(0);
static FORCE_OFFLINE: AtomicBool = AtomicBool::new(false);

/// Set the process-wide offline policy used by CLI-created Git caches.
pub fn set_force_offline(offline: bool) {
    FORCE_OFFLINE.store(offline, Ordering::Release);
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SystemGit;

impl GitClient for SystemGit {
    fn clone_repository(
        &self,
        url: &str,
        branch: Option<&str>,
        destination: &Path,
    ) -> io::Result<()> {
        self.clone_repository_with_cancel(url, branch, destination, false)
    }

    fn clone_repository_with_cancel(
        &self,
        url: &str,
        branch: Option<&str>,
        destination: &Path,
        allow_cancel: bool,
    ) -> io::Result<()> {
        eprintln!("Refreshing remote Git cache from {url}…");
        let mut command = Command::new("git");
        command.args([
            "-c",
            "http.connectTimeout=15",
            "-c",
            "http.lowSpeedLimit=1024",
            "-c",
            "http.lowSpeedTime=30",
            "clone",
            "--depth",
            "1",
            "--progress",
        ]);
        if let Some(branch) = branch {
            command.args(["--branch", branch]);
        }
        command.arg(url).arg(destination);
        run_git_clone(command, allow_cancel)
    }
}

fn run_git_clone(mut command: Command, allow_cancel: bool) -> io::Result<()> {
    // Inherit Git's stderr so network and checkout progress remains visible
    // while `rko tui` is loading remote catalogs.
    let interactive_cancel = allow_cancel && io::stdin().is_terminal();
    if !interactive_cancel {
        return status_result(command.status()?);
    }

    eprintln!("Press Esc to cancel the update and use the existing cache.");
    crossterm::terminal::enable_raw_mode()?;
    let _raw_mode = RawModeGuard;
    command.stdin(Stdio::null());
    let mut child = command.spawn()?;
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return status_result(status);
        }
        if crossterm::event::poll(Duration::from_millis(100))?
            && let crossterm::event::Event::Key(key) = crossterm::event::read()?
            && key.kind == crossterm::event::KeyEventKind::Press
            && key.code == crossterm::event::KeyCode::Esc
        {
            child.kill()?;
            let _ = child.wait();
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                format!(
                    "Git update cancelled after {}s",
                    started.elapsed().as_secs()
                ),
            ));
        }
    }
}

struct RawModeGuard;

impl Drop for RawModeGuard {
    fn drop(&mut self) {
        let _ = crossterm::terminal::disable_raw_mode();
    }
}

fn status_result(status: ExitStatus) -> io::Result<()> {
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("git clone exited with {status}")))
    }
}

#[derive(Debug, Clone)]
pub struct GitCache<C = SystemGit> {
    pub root: PathBuf,
    pub client: C,
    max_age: Duration,
}

impl GitCache<SystemGit> {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            client: SystemGit,
            max_age: Duration::from_secs(3600),
        }
    }
}

impl<C: GitClient> GitCache<C> {
    pub fn with_client(root: PathBuf, client: C) -> Self {
        Self {
            root,
            client,
            max_age: Duration::from_secs(3600),
        }
    }

    pub fn repository_dir(&self, url: &str, branch: Option<&str>) -> PathBuf {
        self.root
            .join(stable_key(&format!("{}#{}", url, branch.unwrap_or("main"))))
    }

    pub fn get_repository_dir(
        &self,
        url: &str,
        branch: Option<&str>,
        refresh: bool,
    ) -> io::Result<Option<PathBuf>> {
        let destination = self.repository_dir(url, branch);
        let valid = destination.join(".git").is_dir();
        if FORCE_OFFLINE.load(Ordering::Acquire) {
            return if valid {
                Ok(Some(destination))
            } else {
                Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("offline mode: no cached repository for {url}"),
                ))
            };
        }
        let fresh = destination
            .join(".tko-fetch")
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| SystemTime::now().duration_since(t).ok())
            .is_some_and(|age| age < self.max_age);
        if valid && !refresh && fresh {
            return Ok(Some(destination));
        }
        fs::create_dir_all(&self.root)?;
        let staging = self.root.join(format!(
            ".rko-clone-{}-{}",
            std::process::id(),
            NEXT_STAGING_DIR.fetch_add(1, Ordering::Relaxed)
        ));
        if let Err(error) = self
            .client
            .clone_repository_with_cancel(url, branch, &staging, valid)
        {
            let _ = fs::remove_dir_all(&staging);
            if valid {
                eprintln!(
                    "rko: remote update failed; using the cached repository at {}: {error}",
                    destination.display()
                );
                return Ok(Some(destination));
            }
            return Err(error);
        }
        fs::write(staging.join(".tko-fetch"), b"ok")?;
        if destination.exists() {
            let backup = self.root.join(format!(
                ".rko-cache-backup-{}-{}",
                std::process::id(),
                NEXT_STAGING_DIR.fetch_add(1, Ordering::Relaxed)
            ));
            fs::rename(&destination, &backup)?;
            if let Err(error) = fs::rename(&staging, &destination) {
                let _ = fs::rename(&backup, &destination);
                let _ = fs::remove_dir_all(&staging);
                return Err(error);
            }
            fs::remove_dir_all(backup)?;
        } else {
            fs::rename(&staging, &destination)?;
        }
        Ok(Some(destination))
    }
}

#[derive(Debug, Clone)]
pub struct SourceResolver<C = SystemGit> {
    pub root: PathBuf,
    pub cache: GitCache<C>,
}

impl SourceResolver<SystemGit> {
    pub fn new(root: PathBuf) -> Self {
        let cache = GitCache::new(root.join(".tko/cache"));
        Self { root, cache }
    }
}

impl<C: GitClient> SourceResolver<C> {
    pub fn resolve_local(&self, uri: &str) -> PathBuf {
        let path = Path::new(uri);
        if path.is_absolute() {
            path.to_owned()
        } else {
            self.root.join(path)
        }
    }

    pub fn resolve_index(&self, source: &Source, refresh: bool) -> io::Result<Option<PathBuf>> {
        if source.r#type == crate::repository::SourceType::Local {
            return Ok(self
                .resolve_local(&source.uri)
                .is_file()
                .then(|| self.resolve_local(&source.uri)));
        }
        let (repo, branch, relative) = parse_blob_url(&source.uri).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "invalid GitHub source URL")
        })?;
        let folder = self
            .cache
            .get_repository_dir(&repo, branch.as_deref(), refresh)?
            .unwrap();
        let index = folder.join(relative);
        Ok(index.is_file().then_some(index))
    }

    pub fn list_elements(&self, source: &Source, refresh: bool) -> io::Result<Vec<String>> {
        let index = self
            .resolve_index(source, refresh)?
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "source index not found"))?;
        let base = index.parent().unwrap_or(Path::new("."));
        let mut files = Vec::new();
        collect_files(base, base, &mut files)?;
        files.sort();
        Ok(files)
    }

    pub fn resolve_element(
        &self,
        source: &Source,
        element: &str,
        refresh: bool,
    ) -> io::Result<PathBuf> {
        let index = self
            .resolve_index(source, refresh)?
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "source index not found"))?;
        let relative = Path::new(element);
        if relative.is_absolute()
            || relative
                .components()
                .any(|part| part == std::path::Component::ParentDir)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid element path",
            ));
        }
        let target = index.parent().unwrap_or(Path::new(".")).join(relative);
        target
            .is_file()
            .then_some(target)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "element not found"))
    }

    /// Copies one validated source element to a local destination.
    ///
    /// Keeping this operation beside resolution makes the remote path usable
    /// by terminal, web, and future batch interfaces without duplicating path
    /// validation or directory creation.
    pub fn materialize_element(
        &self,
        source: &Source,
        element: &str,
        destination: &Path,
        refresh: bool,
    ) -> io::Result<PathBuf> {
        let file = self.resolve_element(source, element, refresh)?;
        self.materialize_file(&file, destination)
    }

    pub fn materialize_file(&self, file: &Path, destination: &Path) -> io::Result<PathBuf> {
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(file, destination)?;
        Ok(destination.to_owned())
    }
}

fn collect_files(base: &Path, folder: &Path, output: &mut Vec<String>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.file_name().is_some_and(|name| {
            name == ".git" || name == ".tko" || name.to_string_lossy().starts_with('.')
        }) {
            continue;
        }
        if path.is_dir() {
            collect_files(base, &path, output)?;
        } else if path.is_file() {
            output.push(
                path.strip_prefix(base)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace(std::path::MAIN_SEPARATOR, "/"),
            );
        }
    }
    Ok(())
}

fn parse_blob_url(uri: &str) -> Option<(String, Option<String>, String)> {
    let marker = "https://github.com/";
    let rest = uri.strip_prefix(marker)?;
    let mut parts = rest.split('/');
    let owner = parts.next()?;
    let name = parts.next()?;
    if parts.next()? != "blob" {
        return None;
    }
    let branch = parts.next()?.to_owned();
    let relative = parts.collect::<Vec<_>>().join("/");
    if relative.is_empty() {
        return None;
    }
    Some((
        format!("https://github.com/{owner}/{name}.git"),
        (branch != "main").then_some(branch),
        relative,
    ))
}

fn stable_key(value: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in value.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}
