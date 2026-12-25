//! Guided Git operations for students who do not use Git directly.

use std::{
    fs::{self, OpenOptions},
    io::{self, BufRead, Write},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    thread,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResetResult {
    pub path: PathBuf,
    pub success: bool,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncOutcome {
    Complete,
    Cancelled,
    MergeNeedsResolution,
    MergeFinished,
}

pub struct SyncSession<R, W> {
    root: PathBuf,
    log_path: PathBuf,
    input: R,
    output: W,
    log: fs::File,
}

impl<R: BufRead, W: Write> SyncSession<R, W> {
    pub fn new(root: &Path, input: R, output: W, log_path: &Path) -> io::Result<Self> {
        if let Some(parent) = log_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(log_path)?;
        Ok(Self {
            root: root.to_owned(),
            log_path: log_path.to_owned(),
            input,
            output,
            log,
        })
    }

    fn say(&mut self, message: &str) -> io::Result<()> {
        writeln!(self.output, "{message}")?;
        self.output.flush()?;
        writeln!(self.log, "{message}")
    }

    fn step(&mut self, message: &str) -> io::Result<()> {
        self.say(&format!("\n==> {message}"))
    }

    fn command(&mut self, args: &[&str], inherit: bool) -> io::Result<Output> {
        let display = format!("git {}", args.join(" "));
        self.say(&format!("-> {display}"))?;
        let mut command = Command::new("git");
        command.current_dir(&self.root).arg("--no-pager").args(args);
        if inherit {
            command.stdin(Stdio::inherit());
            command.stdout(Stdio::inherit());
            command.stderr(Stdio::inherit());
            let status = command.status()?;
            return Ok(Output {
                status,
                stdout: Vec::new(),
                stderr: Vec::new(),
            });
        }
        command.output()
    }

    fn checked(&mut self, args: &[&str]) -> io::Result<Output> {
        let output = self.command(args, false)?;
        self.show_output(&output)?;
        if output.status.success() {
            Ok(output)
        } else {
            Err(git_error(args, &output))
        }
    }

    fn succeeds(&mut self, args: &[&str]) -> io::Result<bool> {
        Ok(self.command(args, false)?.status.success())
    }

    fn text(&mut self, args: &[&str]) -> io::Result<String> {
        let output = self.checked(args)?;
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }

    fn config_value(&self, key: &str) -> io::Result<String> {
        let output = Command::new("git")
            .current_dir(&self.root)
            .arg("--no-pager")
            .args(["config", "--get", key])
            .output()?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
        } else {
            Ok(String::new())
        }
    }

    fn show_output(&mut self, output: &Output) -> io::Result<()> {
        for bytes in [&output.stdout, &output.stderr] {
            if !bytes.is_empty() {
                let text = String::from_utf8_lossy(bytes);
                self.say(text.trim_end())?;
            }
        }
        Ok(())
    }

    fn ask(&mut self, prompt: &str) -> io::Result<String> {
        write!(self.output, "{prompt}")?;
        self.output.flush()?;
        write!(self.log, "{prompt}")?;
        self.log.flush()?;
        let mut answer = String::new();
        if self.input.read_line(&mut answer)? == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "input ended before the Git sync prompt was answered",
            ));
        }
        writeln!(self.log, "{}", answer.trim_end())?;
        Ok(answer.trim().to_owned())
    }

    fn confirm(&mut self, prompt: &str) -> io::Result<bool> {
        loop {
            let answer = self.ask(&format!("{prompt} [Y/n]: "))?;
            match answer.to_ascii_lowercase().as_str() {
                "" => return Ok(true),
                "y" | "yes" | "s" | "sim" => return Ok(true),
                "n" | "no" | "nao" | "não" => return Ok(false),
                _ => self.say("Please answer y or n.")?,
            }
        }
    }

    pub fn run(&mut self) -> io::Result<SyncOutcome> {
        self.say("GIT SYNC · Guided repository synchronization")?;
        self.step("Checking this folder")?;
        if !self.succeeds(&["rev-parse", "--is-inside-work-tree"])? {
            return Err(io::Error::other("This folder is not a Git repository."));
        }
        self.say("[OK] Git repository found")?;

        self.step("Checking the course connection")?;
        if !self.succeeds(&["remote", "get-url", "origin"])? {
            return Err(io::Error::other(
                "The course remote 'origin' is not configured.",
            ));
        }
        self.say("[OK] Course remote found")?;

        if self.succeeds(&["rev-parse", "-q", "--verify", "MERGE_HEAD"])? {
            self.step("Finishing a merge from the previous sync")?;
            self.checked(&["add", "-A"])?;
            let mut conflicts = self.conflicted_files()?;
            for file in self.staged_conflict_marker_files()? {
                if !conflicts.lines().any(|existing| existing == file) {
                    if !conflicts.is_empty() {
                        conflicts.push('\n');
                    }
                    conflicts.push_str(&file);
                }
            }
            if !conflicts.is_empty() {
                self.show_conflicts(&conflicts)?;
                return Ok(SyncOutcome::MergeNeedsResolution);
            }
            self.checked(&["commit", "--no-edit"])?;
            self.say("[OK] Merge saved. Run `rko git sync` again to finish sending it.")?;
            return Ok(SyncOutcome::MergeFinished);
        }

        self.step("Checking your Git identity")?;
        if self.config_value("user.name")?.is_empty() {
            let name = loop {
                let name = self.ask("Enter your name: ")?;
                if !name.is_empty() {
                    break name;
                }
                self.say("Your name cannot be empty.")?;
            };
            self.checked(&["config", "user.name", &name])?;
        }
        if self.config_value("user.email")?.is_empty() {
            let email = loop {
                let email = self.ask("Enter your email: ")?;
                if !email.is_empty() {
                    break email;
                }
                self.say("Your email cannot be empty.")?;
            };
            self.checked(&["config", "user.email", &email])?;
        }
        self.say("[OK] Git identity configured")?;

        let branch = self.text(&["rev-parse", "--abbrev-ref", "HEAD"])?;
        if branch != "main" {
            return Err(io::Error::other(format!(
                "This repository is on branch '{branch}'. Switch to 'main' before syncing."
            )));
        }
        self.show_status()?;
        self.step("Checking your changes")?;
        let has_changes = !self
            .text(&["status", "--porcelain", "--untracked-files=all"])?
            .is_empty();
        if has_changes {
            if !self.confirm("Save your current changes before syncing?")? {
                self.say("Sync stopped. Your files were left unchanged.")?;
                return Ok(SyncOutcome::Cancelled);
            }
            self.checked(&["add", "-A"])?;
            if !self.succeeds(&["diff", "--cached", "--quiet"])? {
                let conflict_markers = self.staged_conflict_marker_files()?;
                if !conflict_markers.is_empty() {
                    return Err(io::Error::other(format!(
                        "Conflict markers remain in staged files:\n{}",
                        conflict_markers
                            .iter()
                            .map(|file| format!("  - {file}"))
                            .collect::<Vec<_>>()
                            .join("\n")
                    )));
                }
                self.step("Review the change summary")?;
                self.checked(&["diff", "--cached", "--stat"])?;
                let message = loop {
                    let message = self.ask("Short description of your changes: ")?;
                    if !message.is_empty() {
                        break message;
                    }
                    self.say("Please enter a short description.")?;
                };
                self.checked(&["commit", "-m", &message])?;
                self.say("[OK] Your changes are saved")?;
            }
        } else {
            self.say("[OK] No local changes to save")?;
        }

        self.step("Checking for course updates")?;
        let fetch = self.command(&["fetch", "origin"], true)?;
        if !fetch.status.success() {
            return Err(io::Error::other("Could not download course updates."));
        }
        let counts = self.text(&["rev-list", "--left-right", "--count", "HEAD...origin/main"])?;
        let remote_ahead = counts
            .split_whitespace()
            .nth(1)
            .and_then(|count| count.parse::<usize>().ok())
            .ok_or_else(|| {
                io::Error::other("Could not compare this folder with the course remote.")
            })?;
        if remote_ahead > 0 {
            self.say("New course updates are available.")?;
            let fast_forward = self.command(&["merge", "--ff-only", "origin/main"], false)?;
            self.show_output(&fast_forward)?;
            if !fast_forward.status.success() {
                self.say(
                    "Your changes and course updates need to be combined. Trying to merge them…",
                )?;
                let merge = self.command(&["merge", "--no-edit", "origin/main"], false)?;
                self.show_output(&merge)?;
                if !merge.status.success() {
                    let conflicts = self.text(&["diff", "--name-only", "--diff-filter=U"])?;
                    if !conflicts.is_empty() {
                        self.show_conflicts(&conflicts)?;
                        return Ok(SyncOutcome::MergeNeedsResolution);
                    }
                    return Err(git_error(&["merge", "--no-edit", "origin/main"], &merge));
                }
            }
            self.say("[OK] Course updates received")?;
        } else {
            self.say("[OK] This folder already has the latest course updates")?;
        }

        self.step("Sending your saved changes")?;
        let has_upstream =
            self.succeeds(&["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"])?;
        let has_commits = if has_upstream {
            self.text(&["rev-list", "--count", "@{u}..HEAD"])?
                .parse::<usize>()
                .unwrap_or(0)
                > 0
        } else {
            true
        };
        if has_commits {
            let push = if has_upstream {
                self.command(&["push"], true)?
            } else {
                self.command(&["push", "-u", "origin", "main"], true)?
            };
            if !push.status.success() {
                return Err(io::Error::other(
                    "Could not send your changes to the course remote.",
                ));
            }
            self.say("[OK] Your changes were sent")?;
        } else {
            self.say("[OK] No new saved changes to send")?;
        }
        self.step("Final summary")?;
        self.say("✓ changes committed")?;
        self.say("✓ repository updated")?;
        self.say("✓ changes pushed")?;
        self.say(&format!("Log saved to: {}", self.log_path.display()))?;
        self.say("Sync complete.")?;
        Ok(SyncOutcome::Complete)
    }

    fn show_status(&mut self) -> io::Result<()> {
        self.step("Checking your saved and unsaved files")?;
        let output = self.command(&["status", "--short", "--untracked-files=all"], false)?;
        let status = String::from_utf8_lossy(&output.stdout);
        if status.trim().is_empty() {
            self.say("No local changes.")
        } else {
            self.say(status.trim_end())
        }
    }

    fn conflicted_files(&mut self) -> io::Result<String> {
        self.text(&["diff", "--name-only", "--diff-filter=U"])
    }

    fn staged_conflict_marker_files(&mut self) -> io::Result<Vec<String>> {
        let output = self.command(
            &["grep", "--cached", "-l", "-E", "^(<<<<<<<|>>>>>>>)"],
            false,
        )?;
        if output.status.success() {
            return Ok(String::from_utf8_lossy(&output.stdout)
                .lines()
                .map(str::to_owned)
                .filter(|file| !file.is_empty())
                .collect());
        }
        if output.status.code() == Some(1) {
            return Ok(Vec::new());
        }
        Err(git_error(
            &["grep", "--cached", "-l", "-E", "^(<<<<<<<|>>>>>>>)"],
            &output,
        ))
    }

    fn show_conflicts(&mut self, files: &str) -> io::Result<()> {
        self.step("Some files need your attention")?;
        self.say("Sync is paused. These files still have unresolved conflicts:")?;
        for file in files.lines() {
            self.say(&format!("  - {file}"))?;
        }
        self.say("Open each listed file, choose the correct content, and remove the conflict markers (`<<<<<<<`, `=======`, `>>>>>>>`).")?;
        self.say("After saving, run `rko git sync` again. RKO will check the remaining files before it finishes the merge.")?;
        self.say("To choose your local copy for every conflicted file, run `git checkout --ours -- .`; to choose the course copy, run `git checkout --theirs -- .`.")
    }
}

pub fn reset_to_remote(path: &Path) -> ResetResult {
    let path = path.to_owned();
    if !path.is_dir() {
        return ResetResult {
            path,
            success: false,
            message: "Folder not found.".to_owned(),
        };
    }
    let check = git_output(&path, &["rev-parse", "--is-inside-work-tree"]);
    if !check
        .as_ref()
        .is_ok_and(|out| out.status.success() && out.stdout == b"true\n")
    {
        return ResetResult {
            path,
            success: false,
            message: "This folder is not a Git repository.".to_owned(),
        };
    }
    let default_branch = git_output(
        &path,
        &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"],
    )
    .ok()
    .filter(|out| out.status.success())
    .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
    .and_then(|reference| reference.rsplit('/').next().map(str::to_owned))
    .filter(|branch| !branch.is_empty())
    .unwrap_or_else(|| "main".to_owned());
    let fetch = match git_output(
        &path,
        &[
            "fetch",
            "--prune",
            "--filter=blob:none",
            "--tags",
            "origin",
            &default_branch,
        ],
    ) {
        Ok(output) => output,
        Err(error) => return reset_failure(path, format!("Fetch failed: {error}")),
    };
    if !fetch.status.success() {
        return reset_failure(path.clone(), output_error("Fetch failed", &fetch));
    }
    for (args, label) in [
        (&["clean", "-ffdx"][..], "Could not remove local files"),
        (
            &["reset", "--hard", "FETCH_HEAD"][..],
            "Could not replace local files",
        ),
    ] {
        match git_output(&path, args) {
            Ok(output) if output.status.success() => {}
            Ok(output) => return reset_failure(path.clone(), output_error(label, &output)),
            Err(error) => return reset_failure(path.clone(), format!("{label}: {error}")),
        }
    }
    ResetResult {
        path,
        success: true,
        message: format!("Local files replaced with origin/{default_branch}."),
    }
}

pub fn reset_many(paths: &[PathBuf], workers: usize) -> Vec<ResetResult> {
    if paths.is_empty() {
        return Vec::new();
    }
    let paths = Arc::new(paths.to_vec());
    let next = Arc::new(AtomicUsize::new(0));
    let (sender, receiver) = mpsc::channel();
    let count = workers.max(1).min(paths.len());
    thread::scope(|scope| {
        for _ in 0..count {
            let paths = Arc::clone(&paths);
            let next = Arc::clone(&next);
            let sender = sender.clone();
            scope.spawn(move || {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(path) = paths.get(index) else {
                        break;
                    };
                    if sender.send((index, reset_to_remote(path))).is_err() {
                        break;
                    }
                }
            });
        }
        drop(sender);
        let mut results = Vec::with_capacity(paths.len());
        for (index, result) in receiver {
            results.push((index, result));
        }
        results.sort_by_key(|(index, _)| *index);
        results.into_iter().map(|(_, result)| result).collect()
    })
}

fn git_output(directory: &Path, args: &[&str]) -> io::Result<Output> {
    Command::new("git")
        .current_dir(directory)
        .arg("--no-pager")
        .args(args)
        .output()
}

fn git_error(args: &[&str], output: &Output) -> io::Error {
    let detail = output_error("Git command failed", output);
    io::Error::other(format!("git {}: {detail}", args.join(" ")))
}

fn output_error(label: &str, output: &Output) -> String {
    let detail = String::from_utf8_lossy(if output.stderr.is_empty() {
        &output.stdout
    } else {
        &output.stderr
    })
    .trim()
    .to_owned();
    if detail.is_empty() {
        format!("{label} (exit status {})", output.status)
    } else {
        format!("{label}: {detail}")
    }
}

fn reset_failure(path: PathBuf, message: String) -> ResetResult {
    ResetResult {
        path,
        success: false,
        message,
    }
}
