use tko::{
    application::run::{ReportedCase, RunReport},
    executor::{CaseExecution, CaseStatus, Execution},
    presentation,
    styled_text::RenderMode,
};

fn case(status: CaseStatus) -> ReportedCase {
    ReportedCase {
        name: "example".to_owned(),
        source: "example.in".to_owned(),
        execution: CaseExecution {
            status,
            received: String::new(),
            execution: Execution {
                return_code: 0,
                stdout: String::new(),
                stderr: String::new(),
                timed_out: false,
            },
        },
    }
}

#[test]
fn presentation_is_derived_without_changing_the_report() {
    let report = RunReport {
        total: 3,
        passed: 1,
        percent: 33,
        untested: 0,
        compile_error: None,
        cases: vec![
            case(CaseStatus::Success),
            case(CaseStatus::WrongOutput),
            case(CaseStatus::ExecutionError),
        ],
    };

    let lines = presentation::run_report(&report);

    assert_eq!(lines[0].plain_text(), "=> ✓ ω ϵ");
    assert_eq!(lines[1].plain_text(), "1 / 3 passed (33%)");
    let colors = lines[0]
        .runs
        .iter()
        .filter_map(|run| run.style.foreground)
        .collect::<Vec<_>>();
    assert_eq!(colors, vec!['g', 'r', 'y']);
    assert_eq!(report.passed, 1);

    let ansi = presentation::render_run_report(&report, RenderMode::Color).join("\n");
    assert!(ansi.contains("\x1b[32m✓\x1b[0m"));
    assert!(ansi.contains("\x1b[31mω\x1b[0m"));
    assert!(ansi.contains("\x1b[33mϵ\x1b[0m"));

    let plain = presentation::render_run_report(&report, RenderMode::Plain).join("\n");
    assert!(!plain.contains('\x1b'));
    assert_eq!(plain, "=> ✓ ω ϵ\n1 / 3 passed (33%)");
}

#[test]
fn compilation_error_is_presented_as_a_styled_diagnostic() {
    let report = RunReport {
        total: 1,
        passed: 0,
        percent: 0,
        untested: 1,
        compile_error: Some("missing semicolon".to_owned()),
        cases: Vec::new(),
    };

    let lines = presentation::run_report(&report);

    assert_eq!(
        lines[0].plain_text(),
        "c compilation error: missing semicolon"
    );
    assert_eq!(lines[0].runs[1].style.foreground, Some('r'));
}

#[test]
fn source_list_is_structured_before_rendering() {
    let rows = vec![presentation::SourceRow {
        label: "labs".to_owned(),
        context: "managed".to_owned(),
        uri: "README.md".to_owned(),
        authoring: true,
    }];

    let lines = presentation::source_list(".tko/repository.toml", &rows);
    let plain = presentation::render_lines(&lines, RenderMode::Plain).join("\n");
    assert!(plain.contains("Configured sources:"));
    assert!(plain.contains("labs     managed  README.md  yes"));

    let color = presentation::render_lines(&lines, RenderMode::Color).join("\n");
    assert!(color.contains("\x1b[33m.tko/repository.toml\x1b[0m"));
}

#[test]
fn source_status_messages_keep_the_label_as_a_styled_run() {
    let added =
        presentation::render_lines(&[presentation::source_added("labs")], RenderMode::Color);
    let removed =
        presentation::render_lines(&[presentation::source_removed("labs")], RenderMode::Plain);
    let missing =
        presentation::render_lines(&[presentation::source_not_found("labs")], RenderMode::Color);

    assert!(added[0].contains("source added: \x1b[32mlabs\x1b[0m"));
    assert_eq!(removed[0], "source removed: labs");
    assert!(missing[0].contains("source not found: \x1b[31mlabs\x1b[0m"));
}

#[test]
fn task_and_history_presenters_keep_their_plain_contract() {
    let task = presentation::render_lines(
        &presentation::task_summary(
            "/tmp/task",
            &["rust".to_owned(), "python".to_owned()],
            2,
            &["README.md".to_owned()],
        ),
        RenderMode::Plain,
    );
    assert_eq!(
        task.join("\n"),
        "task: /tmp/task\nlanguages: rust, python\ncases: 2\nfile: README.md"
    );

    let history = presentation::render_lines(
        &presentation::history_migration("migrated", "labs@task", ".tko/run.json", ".tko/history"),
        RenderMode::Plain,
    );
    assert_eq!(
        history.join("\n"),
        "history migrated: labs@task\nlegacy: .tko/run.json\nevents: .tko/history"
    );
}

#[test]
fn source_selection_and_download_keep_path_only_contract() {
    let selected = presentation::render_lines(
        &[presentation::source_selected("extra.tio")],
        RenderMode::Plain,
    );
    let downloaded = presentation::render_lines(
        &[presentation::source_downloaded("/tmp/extra.tio")],
        RenderMode::Color,
    );

    assert_eq!(selected, vec!["extra.tio"]);
    assert!(downloaded[0].contains("\x1b[32m/tmp/extra.tio\x1b[0m"));
}

#[test]
fn incremental_progress_presenter_consumes_typed_execution_events() {
    let mut presenter = presentation::ProgressPresenter::new();
    tko::application::run::RunObserver::case_finished(&mut presenter, &case(CaseStatus::Success));
    tko::application::run::RunObserver::case_finished(
        &mut presenter,
        &case(CaseStatus::WrongOutput),
    );
    tko::application::run::RunObserver::compilation_failed(&mut presenter, "compiler failed");

    let lines = presentation::render_lines(presenter.lines(), RenderMode::Color);
    assert!(lines[0].contains("\x1b[32m✓\x1b[0m"));
    assert!(lines[1].contains("\x1b[31mω\x1b[0m"));
    assert!(lines[2].contains("c \x1b[31mcompilation error: compiler failed\x1b[0m"));
}

#[test]
fn case_detail_contains_index_status_source_and_name() {
    let mut reported = case(CaseStatus::WrongOutput);
    reported.name = "two roots".to_owned();
    reported.source = "cases.tio".to_owned();
    let plain = presentation::render_lines(
        &[presentation::case_detail(3, &reported)],
        RenderMode::Plain,
    );
    assert_eq!(plain, vec!["ω [03] wrong_output cases.tio (two roots)"]);
}

#[test]
fn run_heading_respects_requested_width() {
    let line = presentation::render_lines(&[presentation::run_heading(40)], RenderMode::Plain);
    assert_eq!(line[0].chars().count(), 40);
    assert!(line[0].contains("Testing code against test cases"));
}

#[test]
fn run_summary_contains_paths_count_sequence_and_percentage() {
    let report = RunReport {
        total: 2,
        passed: 1,
        percent: 50,
        untested: 0,
        compile_error: None,
        cases: vec![case(CaseStatus::Success), case(CaseStatus::WrongOutput)],
    };
    let line = presentation::render_lines(
        &[presentation::run_summary(
            std::path::Path::new("solver.py"),
            std::path::Path::new("cases.tio"),
            &report,
        )],
        RenderMode::Plain,
    );
    assert_eq!(
        line,
        vec!["=> Code:[solver.py] Tests:[cases.tio(02)] [✓ ω] 50%"]
    );
}

#[test]
fn history_graph_legend_names_each_series_without_color() {
    let plain = presentation::render_lines(
        &[presentation::task_history_graph_legend()],
        RenderMode::Plain,
    );
    assert_eq!(
        plain,
        vec!["■ Linhas  ■ Progress  ■ Active time  █ Progress points"]
    );
}

#[test]
fn empty_history_has_explicit_terminal_message() {
    assert_eq!(
        presentation::task_history_graph_empty().plain_text(),
        "No execution history found"
    );
}

#[test]
fn wrong_output_has_structured_expected_and_received_lines() {
    let input = tko::case::Case {
        name: "example".to_owned(),
        input: String::new(),
        expected: "expected value".to_owned(),
        grade: None,
        source: "example.tio".into(),
    };
    let result = case(CaseStatus::WrongOutput);
    let lines = presentation::render_lines(
        &presentation::output_diff(&input, &result),
        RenderMode::Plain,
    );

    assert_eq!(
        lines,
        vec![
            "╭──────────────────────────────────────────────────────────────────────────────╮",
            "│ ω wrong_output example.in (example)                                          │",
            "├───────────────────────────────────expected───────────────────────────────────┤",
            "│ expected value                                                               │",
            "├───────────────────────────────────received───────────────────────────────────┤",
            "│                                                                              │",
            "├──────────────────────────first difference: column 1──────────────────────────┤",
            "│ line 1: expected·value (expected)",
            "│ line 1:  (received)",
            "│ ↑ (first)",
            "╰──────────────────────────────────────────────────────────────────────────────╯"
        ]
    );

    let side = presentation::render_lines(
        &presentation::output_diff_with_mode(&input, &result, presentation::DiffMode::Side),
        RenderMode::Plain,
    );
    assert!(side.iter().any(|line| line.contains("expected | received")));
    assert!(side.iter().any(|line| line.contains("expected value")));
    assert!(
        side.iter()
            .any(|line| line.contains("first difference: column"))
    );

    let narrow = presentation::render_lines(
        &presentation::output_diff_with_mode_width(
            &input,
            &result,
            presentation::DiffMode::Down,
            24,
        ),
        RenderMode::Plain,
    );
    assert!(narrow.iter().any(|line| line.contains("first difference")));

    let colored = presentation::render_lines(
        &presentation::output_diff(&input, &result),
        RenderMode::Color,
    );
    assert!(colored.iter().any(|line| line.contains("\x1b[33;7m")));

    let multiple_input = tko::case::Case {
        expected: "abcXYZdef".to_owned(),
        ..input
    };
    let mut multiple_result = result;
    multiple_result.execution.received = "abc123def".to_owned();
    let multiple_colored = presentation::render_lines(
        &presentation::output_diff(&multiple_input, &multiple_result),
        RenderMode::Color,
    );
    let multiple_output = multiple_colored.join("\n");
    assert!(multiple_output.contains("\x1b[33;7mXYZ"));
    assert!(multiple_output.contains("\x1b[31;7m123"));
}

#[test]
fn down_diff_preserves_multiline_expected_and_extra_received_rows() {
    let input = tko::case::Case {
        name: "multiline".to_owned(),
        input: String::new(),
        expected: "alpha\nbeta\n".to_owned(),
        grade: None,
        source: "cases.tio".into(),
    };
    let mut result = case(CaseStatus::WrongOutput);
    result.execution.received = "alpha\ngamma\nextra\n".to_owned();

    let output = presentation::render_lines(
        &presentation::output_diff(&input, &result),
        RenderMode::Plain,
    )
    .join("\n");
    assert!(output.contains("alpha"));
    assert!(output.contains("beta"));
    assert!(output.contains("gamma"));
    assert!(output.contains("extra"));
    assert!(output.contains("first difference: column 7"));
    assert!(output.contains("beta↲"));
    assert!(output.contains("gamma↲"));
}

#[test]
fn down_diff_omits_empty_expected_section() {
    let input = tko::case::Case {
        name: "empty".to_owned(),
        input: String::new(),
        expected: String::new(),
        grade: None,
        source: "cases.tio".into(),
    };
    let mut result = case(CaseStatus::WrongOutput);
    result.execution.received = "unexpected\n".to_owned();

    let output = presentation::render_lines(
        &presentation::output_diff(&input, &result),
        RenderMode::Plain,
    )
    .join("\n");
    assert!(!output.contains("expected ─"));
    assert!(output.contains("received"));
    assert!(output.contains("unexpected"));
}

#[test]
fn side_diff_keeps_missing_and_extra_rows_visible() {
    let input = tko::case::Case {
        name: "side".to_owned(),
        input: String::new(),
        expected: "one\n".to_owned(),
        grade: None,
        source: "cases.tio".into(),
    };
    let mut result = case(CaseStatus::WrongOutput);
    result.execution.received = "one\ntwo\n".to_owned();

    let output = presentation::render_lines(
        &presentation::output_diff_with_mode(&input, &result, presentation::DiffMode::Side),
        RenderMode::Plain,
    )
    .join("\n");
    assert!(output.contains("one"));
    assert!(output.contains("two"));
    assert!(output.contains("expected | received"));
}

#[test]
fn first_difference_diagnostic_makes_spaces_and_newlines_visible() {
    let input = tko::case::Case {
        name: "visible".to_owned(),
        input: String::new(),
        expected: "a b\n".to_owned(),
        grade: None,
        source: "cases.tio".into(),
    };
    let mut result = case(CaseStatus::WrongOutput);
    result.execution.received = "a c\n".to_owned();

    let output = presentation::render_lines(
        &presentation::output_diff(&input, &result),
        RenderMode::Plain,
    )
    .join("\n");
    assert!(output.contains("a·b↲"));
    assert!(output.contains("a·c↲"));
}

#[test]
fn side_diff_pads_content_rows_to_requested_width() {
    let input = tko::case::Case {
        name: "width".to_owned(),
        input: String::new(),
        expected: "short\nlong expected".to_owned(),
        grade: None,
        source: "cases.tio".into(),
    };
    let mut result = case(CaseStatus::WrongOutput);
    result.execution.received = "received\nlong".to_owned();

    let rows = presentation::render_lines(
        &presentation::output_diff_with_mode_width(
            &input,
            &result,
            presentation::DiffMode::Side,
            24,
        ),
        RenderMode::Plain,
    );
    let content_rows = rows
        .iter()
        .filter(|line| line.starts_with("│ ") && line.contains(" | "))
        .collect::<Vec<_>>();
    assert!(!content_rows.is_empty());
    assert!(content_rows.iter().all(|line| line.chars().count() == 24));
}

#[test]
fn side_diff_presents_input_before_expected_and_received() {
    let input = tko::case::Case {
        name: "with-input".to_owned(),
        input: "3\n4".to_owned(),
        expected: "7".to_owned(),
        grade: None,
        source: "cases.tio".into(),
    };
    let mut result = case(CaseStatus::WrongOutput);
    result.execution.received = "8".to_owned();

    let rows = presentation::render_lines(
        &presentation::output_diff_with_mode_width(
            &input,
            &result,
            presentation::DiffMode::Side,
            32,
        ),
        RenderMode::Plain,
    );
    let input_header = rows.iter().position(|line| line.contains("input | input"));
    let expected_header = rows
        .iter()
        .position(|line| line.contains("expected | received"));
    assert!(input_header.is_some());
    assert!(expected_header.is_some());
    assert!(input_header < expected_header);
    assert!(rows.iter().any(|line| line.contains("3")));
    assert!(rows.iter().any(|line| line.contains("4")));
}

#[test]
fn tester_diff_matches_python_colors_after_a_later_line_diverges() {
    let input = tko::case::Case {
        name: "multiline".into(),
        input: String::new(),
        expected: "igual\nabcXz\n".into(),
        grade: None,
        source: "cases.tio".into(),
    };
    let mut result = case(CaseStatus::WrongOutput);
    result.execution.received = "igual\nabcYz\n".into();
    for mode in [presentation::DiffMode::Down, presentation::DiffMode::Side] {
        let output = presentation::build_case_output(&input, &result, mode, 80);
        assert_eq!(
            presentation::first_case_difference(&input, &result),
            Some((2, 4))
        );
        let colored: Vec<_> = output
            .iter()
            .flat_map(|line| &line.runs)
            .filter_map(|run| Some((run.text.as_str(), run.style.foreground?)))
            .collect();
        assert!(colored.contains(&("abc", 'g')));
        assert!(colored.contains(&("Xz", 'y')));
        assert!(colored.contains(&("Yz", 'r')));
    }
}

#[test]
fn tester_diff_matches_python_builder_fixtures() {
    #[derive(serde::Deserialize)]
    struct Fixture {
        name: String,
        mode: String,
        width: usize,
        input: String,
        expected: String,
        received: String,
        status: CaseStatus,
        rows: Vec<Vec<(String, Option<char>)>>,
    }
    let fixtures: Vec<Fixture> =
        serde_json::from_str(include_str!("fixtures/tester-diff/python.json")).unwrap();
    for fixture in fixtures {
        let input = tko::case::Case {
            name: "sample".into(),
            input: fixture.input,
            expected: fixture.expected,
            grade: None,
            source: "cases.tio".into(),
        };
        let mut result = case(fixture.status);
        result.execution.received = fixture.received;
        let mode = if fixture.mode == "side" {
            presentation::DiffMode::Side
        } else {
            presentation::DiffMode::Down
        };
        let actual = presentation::build_case_output(&input, &result, mode, fixture.width);
        assert_eq!(
            actual.len(),
            fixture.rows.len(),
            "{} {}",
            fixture.name,
            fixture.mode
        );
        for (index, (actual, expected)) in actual.iter().zip(fixture.rows).enumerate() {
            let text: String = expected.iter().map(|(text, _)| text.as_str()).collect();
            let colors: Vec<_> = expected
                .iter()
                .flat_map(|(text, color)| text.chars().map(|_| *color))
                .collect();
            let actual_colors: Vec<_> = actual
                .runs
                .iter()
                .flat_map(|run| run.text.chars().map(|_| run.style.foreground))
                .collect();
            assert_eq!(
                actual.plain_text(),
                text,
                "{} {} row {}",
                fixture.name,
                fixture.mode,
                index + 1
            );
            assert_eq!(
                actual_colors,
                colors,
                "{} {} row {}",
                fixture.name,
                fixture.mode,
                index + 1
            );
        }
    }
}
