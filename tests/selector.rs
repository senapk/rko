use tko::selector::filter;

#[test]
fn filter_is_case_insensitive_and_preserves_order() {
    let values = vec![
        "intro/README.md".into(),
        "tasks/Loops.TIO".into(),
        "tasks/maps.md".into(),
    ];
    assert_eq!(
        filter(&values, "TASK"),
        vec!["tasks/Loops.TIO", "tasks/maps.md"]
    );
}

#[test]
fn empty_filter_returns_all_candidates() {
    let values = vec!["a".into(), "b".into()];
    assert_eq!(filter(&values, ""), values);
}
