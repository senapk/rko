use serde_json::json;
use tko::chart::{Series, TerminalChart};
use tko::history::HistoryEvent;

#[test]
fn chart_renders_axes_ticks_and_colored_line() {
    let lines = TerminalChart::new(
        8,
        4,
        vec![Series::new(vec![(0.0, 0.0), (1.0, 100.0)], "g")],
        0.0,
        Some(100.0),
    )
    .render();
    assert_eq!(lines.len(), 4);
    assert!(
        lines
            .iter()
            .all(|line| line.plain_text().chars().count() == 8)
    );
    let image = lines
        .iter()
        .map(|line| line.plain_text())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(image.contains('▓'));
    assert!(image.contains("100┤"));
    assert!(image.contains("0┼"));
    assert!(image.contains('┬'));
}

#[test]
fn marker_series_overwrites_line_series() {
    let lines = TerminalChart::new(
        7,
        3,
        vec![
            Series::new(vec![(0.0, 50.0), (1.0, 50.0)], "g"),
            Series::markers(vec![(0.0, 50.0)], "r"),
        ],
        0.0,
        Some(100.0),
    )
    .render();
    assert!(
        lines
            .iter()
            .flat_map(|line| line.runs.iter())
            .any(|run| run.text.contains('█') && run.style.foreground == Some('r'))
    );
}

#[test]
fn chart_does_not_expand_narrow_panel() {
    let lines = TerminalChart::new(
        5,
        3,
        vec![Series::new(vec![(0.0, 0.0), (1.0, 100.0)], "g")],
        0.0,
        Some(100.0),
    )
    .render();
    assert!(
        lines
            .iter()
            .all(|line| line.plain_text().chars().count() == 5)
    );
}

#[test]
fn chart_keeps_fixed_size_with_one_point() {
    let lines = TerminalChart::new(
        9,
        4,
        vec![Series::new(vec![(1.0, 100.0)], "g")],
        0.0,
        Some(100.0),
    )
    .render();
    assert_eq!(lines.len(), 4);
    assert!(
        lines
            .iter()
            .all(|line| line.plain_text().chars().count() == 9)
    );
    assert!(lines.iter().any(|line| line.plain_text().contains('▓')));
}

#[test]
fn chart_handles_minimum_width_without_overlapping_axis() {
    let lines = TerminalChart::new(
        5,
        3,
        vec![Series::new(vec![(0.0, 0.0), (1.0, 100.0)], "g")],
        0.0,
        Some(100.0),
    )
    .render();
    assert!(
        lines
            .iter()
            .all(|line| line.plain_text().chars().count() == 5)
    );
    assert!(
        lines
            .last()
            .is_some_and(|line| line.plain_text().contains('0'))
    );
}

#[test]
fn chart_skips_overlapping_x_labels_in_tight_panel() {
    let lines = TerminalChart::new(
        6,
        3,
        vec![Series::new(vec![(0.0, 10.0), (1.0, 90.0)], "g")],
        0.0,
        Some(100.0),
    )
    .render();
    let axis = lines.last().unwrap().plain_text();
    assert_eq!(axis.chars().count(), 6);
    assert!(
        axis.chars()
            .all(|character| character.is_ascii_digit() || character == ' ' || character == '.')
    );
}

#[test]
fn execution_history_becomes_percent_points() {
    let events = vec![
        HistoryEvent {
            schema_version: 1,
            timestamp: "2026-11-18T10:00:00Z".to_owned(),
            event_type: "execution".to_owned(),
            reference: "labs@task".to_owned(),
            payload: serde_json::Map::from_iter([(String::from("report"), json!({"percent": 25}))]),
        },
        HistoryEvent {
            schema_version: 1,
            timestamp: "2026-11-18T11:00:00Z".to_owned(),
            event_type: "execution".to_owned(),
            reference: "labs@task".to_owned(),
            payload: serde_json::Map::from_iter([(String::from("report"), json!({"percent": 75}))]),
        },
    ];
    assert_eq!(
        tko::chart::execution_history_points(&events),
        vec![(1.0, 25.0), (2.0, 75.0)]
    );
    assert_eq!(
        tko::chart::execution_history_elapsed_points(&events),
        vec![(1.0, 0.0), (2.0, 100.0)]
    );
}
