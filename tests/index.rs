use std::{fs, path::PathBuf};
use tko::application::index::{IndexBuildOptions, build_index};
use tko::index::{
    IndexDocument, IndexLine, IndexTask, aligned_fields_width, discover_source, discover_sources,
    render,
};

fn directory() -> PathBuf {
    let suffix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("tko-index-{suffix}"));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn discovers_sorted_tasks_and_reads_markdown_titles() {
    let root = directory();
    fs::create_dir_all(root.join("b/task")).unwrap();
    fs::create_dir_all(root.join("a/task")).unwrap();
    fs::write(root.join("b/task/README.md"), "# Beta\n").unwrap();
    fs::write(root.join("a/task/README.md"), "# Alpha\n").unwrap();
    let entries = discover_source("labs", &root).unwrap();
    assert_eq!(entries[0].relative_path, PathBuf::from("a/task"));
    assert_eq!(entries[0].title, "Alpha");
    assert_eq!(entries[1].title, "Beta");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn renders_index_sections_and_relative_readme_links() {
    let root = directory();
    fs::create_dir_all(root.join("labs/task")).unwrap();
    fs::write(root.join("labs/task/README.md"), "# Task\n").unwrap();
    let entries = discover_source("labs", &root.join("labs")).unwrap();
    let text = render(&entries, false);
    assert!(text.contains("## labs"));
    assert!(text.contains("`@task` [Task] (labs/task/README.md)"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn discovers_multiple_sources_in_stable_source_then_path_order() {
    let root = directory();
    fs::create_dir_all(root.join("z/second")).unwrap();
    fs::create_dir_all(root.join("a/first")).unwrap();
    fs::write(root.join("z/second/README.md"), "# Second\n").unwrap();
    fs::write(root.join("a/first/README.md"), "# First\n").unwrap();

    let entries = discover_sources([("z", root.join("z")), ("a", root.join("a"))]).unwrap();

    assert_eq!(
        entries
            .iter()
            .map(|entry| (entry.source.as_str(), entry.relative_path.as_path()))
            .collect::<Vec<_>>(),
        vec![
            ("a", std::path::Path::new("first")),
            ("z", std::path::Path::new("second"))
        ]
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn renders_python_compatible_task_fields_with_optional_alignment() {
    let tasks = vec![
        IndexTask {
            checked: false,
            fields: vec!["eval=diff".to_owned()],
            title: "A".to_owned(),
            link: "labs/a/README.md".into(),
        },
        IndexTask {
            checked: true,
            fields: vec!["eval=diff".to_owned(), "gcs=32".to_owned()],
            title: "B".to_owned(),
            link: "labs/b/README.md".into(),
        },
    ];
    let width = aligned_fields_width(&tasks, true);
    assert_eq!(width, "eval=diff gcs=32".len());
    assert_eq!(
        tasks[0].render(width),
        "- [ ] `eval=diff       ` [A](labs/a/README.md)"
    );
    assert_eq!(
        tasks[0].render(aligned_fields_width(&tasks, false)),
        "- [ ] `eval=diff` [A](labs/a/README.md)"
    );
    assert!(
        tasks[1]
            .render(width)
            .starts_with("- [x] `eval=diff gcs=32`")
    );
}

#[test]
fn parses_tasks_while_preserving_unknown_markdown_lines() {
    let text = "# Activities\n\n## labs\n- [ ] `eval=diff` [A](labs/a/README.md)\ntext\n";
    let document = IndexDocument::parse(text);
    assert_eq!(document.lines.len(), 5);
    assert!(matches!(document.lines[0], IndexLine::Raw(ref line) if line == "# Activities"));
    let IndexLine::Task { task, .. } = &document.lines[3] else {
        panic!("expected task line");
    };
    assert!(!task.checked);
    assert_eq!(task.fields, ["eval=diff"]);
    assert_eq!(task.title, "A");
    assert_eq!(task.link, std::path::Path::new("labs/a/README.md"));
    assert_eq!(document.to_text(), text);
}

#[test]
fn removes_only_broken_local_tasks_and_merges_discovered_sources() {
    let root = directory();
    fs::create_dir_all(root.join("labs/new")).unwrap();
    fs::write(root.join("labs/new/README.md"), "# New task\n").unwrap();
    let mut document = IndexDocument::parse(
        "# Activities\n- [ ] `eval=diff` [Missing](labs/missing/README.md)\n- [ ] `eval=diff` [Remote](https://example.com/task/README.md)\n",
    );

    assert_eq!(document.remove_missing_local_tasks(&root), 1);
    let entries = discover_sources([("labs", root.join("labs"))]).unwrap();
    assert_eq!(document.merge_discovered(&entries, false), 1);
    let text = document.to_text();
    assert!(!text.contains("Missing"));
    assert!(text.contains("[Remote](https://example.com/task/README.md)"));
    assert!(text.contains("## labs\n- [ ] `eval=diff` [New task](labs/new/README.md)"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn counts_only_missing_local_tasks() {
    let root = directory();
    fs::create_dir_all(root.join("labs/ok")).unwrap();
    fs::write(root.join("labs/ok/README.md"), "# OK\n").unwrap();
    let document = IndexDocument::parse(
        "- [ ] `eval=diff` [Missing](labs/no/README.md)\n- [ ] `eval=diff` [OK](labs/ok/README.md)\n- [ ] `eval=diff` [Remote](https://example.com/README.md)\n",
    );
    assert_eq!(document.missing_local_tasks(&root), 1);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn application_build_index_validates_sources_and_writes_after_merge() {
    let root = directory();
    fs::create_dir_all(root.join("labs/new")).unwrap();
    fs::write(root.join("labs/new/README.md"), "# New task\n").unwrap();
    let index = root.join("README.md");
    fs::write(&index, "# Activities\n").unwrap();
    let report = build_index(&IndexBuildOptions {
        index: index.clone(),
        sources: vec![PathBuf::from("labs")],
        remove_missing: false,
        align: false,
        save_titles: false,
        load_titles: false,
    })
    .unwrap();
    assert_eq!(
        (
            report.added,
            report.removed,
            report.title_changes,
            report.changed
        ),
        (1, 0, 0, true)
    );
    assert!(
        fs::read_to_string(&index)
            .unwrap()
            .contains("[New task](labs/new/README.md)")
    );
    let error = build_index(&IndexBuildOptions {
        index,
        sources: vec![PathBuf::from("missing")],
        remove_missing: false,
        align: false,
        save_titles: false,
        load_titles: false,
    })
    .unwrap_err();
    assert!(error.to_string().contains("source directory not found"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn application_build_index_saves_and_loads_local_titles() {
    let root = directory();
    let task = root.join("labs/task");
    fs::create_dir_all(&task).unwrap();
    fs::write(task.join("README.md"), "# README title\n").unwrap();
    let index = root.join("README.md");
    fs::write(
        &index,
        "- [ ] `eval=diff` [Index title](labs/task/README.md)\n",
    )
    .unwrap();
    let load = build_index(&IndexBuildOptions {
        index: index.clone(),
        sources: vec![PathBuf::from("labs")],
        remove_missing: false,
        align: false,
        save_titles: false,
        load_titles: true,
    })
    .unwrap();
    assert_eq!(load.title_changes, 1);
    assert!(
        fs::read_to_string(&index)
            .unwrap()
            .contains("[README title]")
    );
    fs::write(
        &index,
        "- [ ] `eval=diff` [Saved title](labs/task/README.md)\n",
    )
    .unwrap();
    let save = build_index(&IndexBuildOptions {
        index,
        sources: vec![PathBuf::from("labs")],
        remove_missing: false,
        align: false,
        save_titles: true,
        load_titles: false,
    })
    .unwrap();
    assert_eq!(save.title_changes, 1);
    assert!(
        fs::read_to_string(task.join("README.md"))
            .unwrap()
            .contains("# Saved title")
    );
    fs::remove_dir_all(root).unwrap();
}
