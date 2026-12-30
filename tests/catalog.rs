use tko::catalog::{Catalog, EvalMode, TreeFormat};

#[test]
fn language_filters_quests_with_explicit_and_legacy_tags() {
    let index = "## General\n- [ ] [A](a/README.md)\n## C <!-- lang=c lang=cpp -->\n- [ ] [B](b/README.md)\n## Python <!-- =py -->\n- [ ] [C](c/README.md)\n";
    let mut catalog = Catalog::parse("labs", index, false);
    catalog.filter_language("c");
    assert_eq!(catalog.quests.len(), 2);
    assert_eq!(catalog.quests[1].languages, ["c", "cpp"]);
    let mut catalog = Catalog::parse("labs", index, false);
    catalog.filter_language("");
    assert_eq!(catalog.quests.len(), 1);
}

#[test]
fn remote_links_use_explicit_keys_and_render_materialization() {
    let mut catalog = Catalog::parse(
        "course",
        "## Remote <!-- @remote -->\n- [ ] `@sum eval=diff` [Sum](https://github.com/example/course/blob/main/labs/sum/README.md)\n",
        false,
    );
    let task = &mut catalog.quests[0].tasks[0];
    assert_eq!(task.key, "sum");
    assert!(task.external);
    let format = TreeFormat::default();
    assert!(format.task(task, 4, 6).plain_text().contains("○ D"));
    task.downloaded = true;
    assert!(format.task(task, 4, 6).plain_text().contains("● D"));
}

#[test]
fn draft_search_uses_selected_language_and_python_locations() {
    let folder = std::env::temp_dir().join(format!("tko-draft-test-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("src/c")).unwrap();
    std::fs::write(folder.join("src/c/main.c"), "").unwrap();
    assert!(tko::catalog::has_draft(&folder, "c"));
    assert!(!tko::catalog::has_draft(&folder, "py"));
    assert!(!tko::catalog::has_draft(&folder, "../c"));
    std::fs::remove_dir_all(folder).unwrap();
}

const INDEX: &str = "# Course\n\n## Basics <!-- @basics -->\n\n- [ ] `eval=diff` [Sum](sum/README.md)\n- [ ] `eval=none` [Notes](notes/README.md)\n\n## Advanced <!-- @advanced -->\n- [ ] `eval=self` [Review](review/README.md)\n";

#[test]
fn matches_python_cli_snapshots_for_basic_index() {
    let catalog = Catalog::parse("labs", include_str!("fixtures/catalog/README.md"), false);
    for (quests, expected) in [
        (false, include_str!("fixtures/catalog/tasks.txt")),
        (true, include_str!("fixtures/catalog/quests.txt")),
    ] {
        let format = TreeFormat {
            full_key: !quests,
            quest_keys: !quests,
            ..TreeFormat::default()
        };
        let actual = format
            .list(std::slice::from_ref(&catalog), quests, false)
            .iter()
            .map(|line| line.plain_text() + "\n")
            .collect::<String>();
        let trimmed = |text: &str| {
            text.lines()
                .map(str::trim_end)
                .collect::<Vec<_>>()
                .join("\n")
        };
        assert_eq!(trimmed(&actual), trimmed(expected));
    }
}

#[test]
fn parses_tasks_and_quests_in_index_order() {
    let catalog = Catalog::parse("labs", INDEX, false);
    assert_eq!(catalog.quests.len(), 2);
    assert_eq!(catalog.quests[0].key, "basics");
    assert_eq!(catalog.quests[0].tasks[0].key, "sum");
    assert_eq!(catalog.quests[0].tasks[0].evaluation, EvalMode::Diff);
    assert_eq!(catalog.quests[0].tasks[1].xp, 0.0);
    assert_eq!(
        catalog.quests[1].tasks[0].evaluation,
        EvalMode::SelfAssessment
    );
}

#[test]
fn parses_skill_and_xp_goal_for_collection_reports() {
    let catalog = Catalog::parse(
        "labs",
        "## Vectors <!-- key=vec tag=math xpgoal=12.5 -->\n- [ ] [Sum](sum/README.md)\n",
        false,
    );
    assert_eq!(catalog.quests[0].skill.as_deref(), Some("math"));
    assert_eq!(catalog.quests[0].xp_goal, 12.5);
    assert_eq!(catalog.quests[0].tasks[0].xp, 1.0);
}

#[test]
fn renders_python_style_for_cli_and_tree() {
    let catalog = Catalog::parse("labs", INDEX, false);
    let format = TreeFormat {
        full_key: true,
        quest_keys: true,
        ..TreeFormat::default()
    };
    let lines = format.list(std::slice::from_ref(&catalog), false, false);
    assert_eq!(
        lines[0].plain_text().trim_end(),
        "1.0   ----- ---- G D ✗  #basics   labs@sum     Sum"
    );
    assert!(lines[0].ansi().contains("\x1b[36mG\x1b[0m"));
    assert!(lines[0].ansi().contains("\x1b[35mD\x1b[0m"));
    let lines = TreeFormat::default().list(&[catalog], true, false);
    assert_eq!(
        lines[0].plain_text().trim_end(),
        "00/02 ----- labs:Basics +basics"
    );
    assert!(lines[1].plain_text().contains("@sum    Sum"));
}

#[test]
fn filters_inactive_empty_and_unsafe_entries() {
    let catalog = Catalog::parse(
        "labs",
        "## Hidden active=0\n- [ ] [A](a/README.md)\n## Empty\n## Visible\n- [ ] [Bad](../outside/README.md)\n- [ ] [Good](good/README.md)\n",
        false,
    );
    assert_eq!(catalog.quests.len(), 1);
    assert_eq!(catalog.quests[0].tasks.len(), 1);
    assert_eq!(catalog.quests[0].tasks[0].key, "good");
}

#[test]
fn downloaded_filter_and_progress_are_shared_with_rendering() {
    let mut catalog = Catalog::parse("labs", INDEX, true);
    catalog.quests[0].tasks[0].downloaded = true;
    catalog.quests[0].tasks[0].percent = 80.0;
    let lines = TreeFormat::default().list(&[catalog], true, true);
    assert_eq!(lines.len(), 3);
    assert!(lines[0].plain_text().starts_with("01/02"));
    assert!(lines[1].plain_text().contains(" 80% ● D"));
}
