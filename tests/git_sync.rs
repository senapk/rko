use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

fn git(folder: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(folder)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {} failed in {}:\n{}",
        args.join(" "),
        folder.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn repository(root: &Path) -> (PathBuf, PathBuf) {
    fs::create_dir_all(root).unwrap();
    let remote = root.join("remote.git");
    let seed = root.join("seed");
    fs::create_dir_all(&seed).unwrap();
    git(
        root,
        &[
            "init",
            "--bare",
            "--initial-branch=main",
            remote.to_str().unwrap(),
        ],
    );
    git(&seed, &["init", "--initial-branch=main"]);
    git(&seed, &["config", "user.name", "Teacher"]);
    git(&seed, &["config", "user.email", "teacher@example.test"]);
    fs::write(seed.join("alpha.txt"), "alpha initial\n").unwrap();
    fs::write(seed.join("beta.txt"), "beta initial\n").unwrap();
    git(&seed, &["add", "-A"]);
    git(&seed, &["commit", "-m", "initial"]);
    git(
        &seed,
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    git(&seed, &["push", "-u", "origin", "main"]);
    let student = root.join("student");
    git(
        root,
        &["clone", remote.to_str().unwrap(), student.to_str().unwrap()],
    );
    git(&student, &["config", "user.name", "Student"]);
    git(&student, &["config", "user.email", "student@example.test"]);
    (student, remote)
}

fn sync(student: &Path, config: &Path, input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rko"))
        .args(["git", "sync"])
        .current_dir(student)
        .env("TKO_CONFIG_DIR", config)
        .env("GIT_CONFIG_GLOBAL", config.join("global-git-config"))
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

#[test]
fn sync_commits_local_changes_and_pushes_them() {
    let root = tempfile::tempdir().unwrap();
    let (student, remote) = repository(root.path());
    fs::write(student.join("alpha.txt"), "student work\n").unwrap();

    let result = sync(&student, &root.path().join("config"), "\nstudent work\n");

    assert!(result.status.success(), "{}", text(&result));
    assert_eq!(git(&student, &["log", "-1", "--format=%s"]), "student work");
    assert_eq!(
        git(&remote, &["log", "-1", "--format=%s", "main"]),
        "student work"
    );
    assert_eq!(git(&student, &["status", "--porcelain"]), "");
    assert!(text(&result).contains("Save your current changes before syncing? [Y/n]:"));
    assert!(text(&result).contains("Sync complete."));
    assert_eq!(
        fs::read_dir(root.path().join("config/git-sync/logs"))
            .unwrap()
            .count(),
        1
    );
}

#[test]
fn sync_receives_remote_fast_forward_without_creating_a_local_commit() {
    let root = tempfile::tempdir().unwrap();
    let (student, remote) = repository(root.path());
    let teacher = root.path().join("teacher");
    git(
        root.path(),
        &["clone", remote.to_str().unwrap(), teacher.to_str().unwrap()],
    );
    git(&teacher, &["config", "user.name", "Teacher"]);
    git(&teacher, &["config", "user.email", "teacher@example.test"]);
    fs::write(teacher.join("new-task.md"), "new course task\n").unwrap();
    git(&teacher, &["add", "-A"]);
    git(&teacher, &["commit", "-m", "add task"]);
    git(&teacher, &["push"]);

    let result = sync(&student, &root.path().join("config"), "");

    assert!(result.status.success(), "{}", text(&result));
    assert_eq!(
        fs::read_to_string(student.join("new-task.md")).unwrap(),
        "new course task\n"
    );
    assert_eq!(git(&student, &["status", "--porcelain"]), "");
}

#[test]
fn sync_merges_non_conflicting_local_and_remote_commits_then_pushes() {
    let root = tempfile::tempdir().unwrap();
    let (student, remote) = repository(root.path());
    fs::write(student.join("alpha.txt"), "student alpha\n").unwrap();
    git(&student, &["add", "-A"]);
    git(&student, &["commit", "-m", "student alpha"]);

    let teacher = root.path().join("teacher");
    git(
        root.path(),
        &["clone", remote.to_str().unwrap(), teacher.to_str().unwrap()],
    );
    git(&teacher, &["config", "user.name", "Teacher"]);
    git(&teacher, &["config", "user.email", "teacher@example.test"]);
    fs::write(teacher.join("beta.txt"), "course beta\n").unwrap();
    git(&teacher, &["add", "-A"]);
    git(&teacher, &["commit", "-m", "course beta"]);
    git(&teacher, &["push"]);

    let result = sync(&student, &root.path().join("config"), "");

    assert!(result.status.success(), "{}", text(&result));
    assert_eq!(
        fs::read_to_string(student.join("alpha.txt")).unwrap(),
        "student alpha\n"
    );
    assert_eq!(
        fs::read_to_string(student.join("beta.txt")).unwrap(),
        "course beta\n"
    );
    assert_eq!(git(&remote, &["show", "main:alpha.txt"]), "student alpha");
    assert_eq!(git(&remote, &["show", "main:beta.txt"]), "course beta");
    assert_eq!(git(&student, &["status", "--porcelain"]), "");
}

#[test]
fn declining_commit_stops_before_fetching_or_pushing() {
    let root = tempfile::tempdir().unwrap();
    let (student, remote) = repository(root.path());
    fs::write(student.join("alpha.txt"), "unsaved work\n").unwrap();

    let result = sync(&student, &root.path().join("config"), "n\n");

    assert!(result.status.success(), "{}", text(&result));
    assert_eq!(git(&student, &["status", "--porcelain"]), "M alpha.txt");
    assert_eq!(
        git(&remote, &["log", "-1", "--format=%s", "main"]),
        "initial"
    );
    let output = text(&result);
    assert!(output.contains(" M alpha.txt"), "{output}");
    assert!(output.contains("Sync stopped. Your files were left unchanged."));
}

#[test]
fn sync_requests_missing_git_identity_before_creating_commits() {
    let root = tempfile::tempdir().unwrap();
    let (student, _) = repository(root.path());
    git(&student, &["config", "--unset", "user.name"]);
    git(&student, &["config", "--unset", "user.email"]);

    let result = sync(
        &student,
        &root.path().join("config"),
        "Student Example\nstudent@example.test\n",
    );

    assert!(result.status.success(), "{}", text(&result));
    assert!(text(&result).contains("Enter your name:"));
    assert!(text(&result).contains("Enter your email:"));
    assert_eq!(
        git(&student, &["config", "--get", "user.name"]),
        "Student Example"
    );
    assert_eq!(
        git(&student, &["config", "--get", "user.email"]),
        "student@example.test"
    );
}

#[test]
fn sync_reports_non_repository_missing_origin_and_wrong_branch() {
    let root = tempfile::tempdir().unwrap();
    let non_repository = root.path().join("not-git");
    fs::create_dir_all(&non_repository).unwrap();
    let not_git = sync(&non_repository, &root.path().join("config-not-git"), "");
    assert!(!not_git.status.success());
    assert!(text(&not_git).contains("This folder is not a Git repository."));

    let (without_origin, _) = repository(&root.path().join("without-origin"));
    git(&without_origin, &["remote", "remove", "origin"]);
    let missing_origin = sync(&without_origin, &root.path().join("config-no-origin"), "");
    assert!(!missing_origin.status.success());
    assert!(text(&missing_origin).contains("The course remote 'origin' is not configured."));

    let (wrong_branch, _) = repository(&root.path().join("wrong-branch"));
    git(&wrong_branch, &["switch", "-c", "exercise"]);
    let branch = sync(&wrong_branch, &root.path().join("config-wrong-branch"), "");
    assert!(!branch.status.success());
    assert!(text(&branch).contains("Switch to 'main' before syncing."));
}

#[test]
fn sync_reports_all_remaining_conflicts_before_finishing_merge() {
    let root = tempfile::tempdir().unwrap();
    let (student, remote) = repository(root.path());
    fs::write(student.join("alpha.txt"), "student alpha\n").unwrap();
    fs::write(student.join("beta.txt"), "student beta\n").unwrap();
    git(&student, &["add", "-A"]);
    git(&student, &["commit", "-m", "student edits"]);

    let teacher = root.path().join("teacher");
    git(
        root.path(),
        &["clone", remote.to_str().unwrap(), teacher.to_str().unwrap()],
    );
    git(&teacher, &["config", "user.name", "Teacher"]);
    git(&teacher, &["config", "user.email", "teacher@example.test"]);
    fs::write(teacher.join("alpha.txt"), "course alpha\n").unwrap();
    fs::write(teacher.join("beta.txt"), "course beta\n").unwrap();
    git(&teacher, &["add", "-A"]);
    git(&teacher, &["commit", "-m", "course edits"]);
    git(&teacher, &["push"]);

    let config = root.path().join("config");
    let first = sync(&student, &config, "");
    assert!(first.status.success(), "{}", text(&first));
    let first_text = text(&first);
    assert!(first_text.contains("alpha.txt"), "{first_text}");
    assert!(first_text.contains("beta.txt"), "{first_text}");
    assert!(student.join(".git/MERGE_HEAD").is_file());

    // Staging conflicted files can clear Git's unmerged index entries while
    // the conflict markers are still in the content. RKO must catch that too.
    git(&student, &["add", "-A"]);
    let staged_markers = sync(&student, &config, "");
    assert!(staged_markers.status.success(), "{}", text(&staged_markers));
    let staged_text = text(&staged_markers);
    assert!(staged_text.contains("alpha.txt"), "{staged_text}");
    assert!(staged_text.contains("beta.txt"), "{staged_text}");
    assert!(student.join(".git/MERGE_HEAD").is_file());

    fs::write(student.join("alpha.txt"), "student's chosen alpha\n").unwrap();
    let second = sync(&student, &config, "");
    assert!(second.status.success(), "{}", text(&second));
    let second_text = text(&second);
    assert!(second_text.contains("beta.txt"), "{second_text}");
    assert!(!second_text.contains("  - alpha.txt"), "{second_text}");
    assert!(student.join(".git/MERGE_HEAD").is_file());

    fs::write(student.join("beta.txt"), "student's chosen beta\n").unwrap();
    let third = sync(&student, &config, "");
    assert!(third.status.success(), "{}", text(&third));
    assert!(!student.join(".git/MERGE_HEAD").exists());
    assert!(text(&third).contains("Run `rko git sync` again"));

    let fourth = sync(&student, &config, "");
    assert!(fourth.status.success(), "{}", text(&fourth));
    assert_eq!(
        git(&remote, &["show", "main:alpha.txt"]),
        "student's chosen alpha"
    );
    assert_eq!(
        git(&remote, &["show", "main:beta.txt"]),
        "student's chosen beta"
    );
}

#[test]
fn sync_recovers_after_fetch_failure_without_losing_saved_commit() {
    let root = tempfile::tempdir().unwrap();
    let (student, remote) = repository(root.path());
    let broken_remote = root.path().join("temporarily-unavailable.git");
    git(
        &student,
        &[
            "remote",
            "set-url",
            "origin",
            broken_remote.to_str().unwrap(),
        ],
    );
    fs::write(student.join("alpha.txt"), "saved before fetch failure\n").unwrap();

    let failed = sync(
        &student,
        &root.path().join("config"),
        "\nsaved before fetch failure\n",
    );
    assert!(!failed.status.success());
    assert!(text(&failed).contains("Could not download course updates."));
    assert_eq!(
        git(&student, &["log", "-1", "--format=%s"]),
        "saved before fetch failure"
    );
    assert_eq!(git(&student, &["status", "--porcelain"]), "");

    git(
        &student,
        &["remote", "set-url", "origin", remote.to_str().unwrap()],
    );
    let recovered = sync(&student, &root.path().join("config"), "");
    assert!(recovered.status.success(), "{}", text(&recovered));
    assert_eq!(
        git(&remote, &["log", "-1", "--format=%s", "main"]),
        "saved before fetch failure"
    );
    assert!(text(&recovered).contains("Sync complete."));
}
