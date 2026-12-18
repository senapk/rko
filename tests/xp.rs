use tko::{catalog::Catalog, xp::XpConfig};

#[test]
fn evaluates_declared_variables_and_python_operator_precedence() {
    let config = XpConfig::parse("---\nargs: [g, l, s]\nexpr: \"g * l * s\"\n---\n").unwrap();
    assert_eq!(
        config
            .calculate(&["g=2", "l=3", "s=1", "eval=diff"])
            .unwrap(),
        6.0
    );
    let config = XpConfig::parse("---\nargs:\n  - x\nexpr: '-2 ** 2 + x / 2'\n---\n").unwrap();
    assert_eq!(config.calculate(&["x=3"]).unwrap(), -2.5);
}

#[test]
fn rejects_invalid_formulas_and_values() {
    for index in [
        "---\nargs: [x]\n---",
        "---\nargs: [x, x]\nexpr: x\n---",
        "---\nargs: [x]\nexpr: 'x + y'\n---",
        "---\nargs: [x]\nexpr: 'system(x)'\n---",
    ] {
        assert!(XpConfig::parse(index).is_err(), "{index}");
    }
    let config = XpConfig::parse("---\nargs: [x]\nexpr: '1 / x'\n---").unwrap();
    assert!(config.calculate(&[]).is_err());
    assert!(config.calculate(&["x=0"]).is_err());
    assert!(config.calculate(&["x=NaN"]).is_err());
}

#[test]
fn catalog_applies_xp_and_keeps_none_at_zero() {
    let index = "---\nargs: [value, depth]\nexpr: 'value * depth'\n---\n## Intro\n- [ ] `value=3 depth=2 eval=diff` [Task](task/README.md)\n- [ ] `eval=none` [Read](read/README.md)\n- [ ] `value=2 eval=self` [Review](review/README.md)\n";
    let catalog = Catalog::try_parse("labs", index, false).unwrap();
    let tasks = &catalog.quests[0].tasks;
    assert_eq!(tasks[0].xp, 6.0);
    assert_eq!(tasks[1].xp, 0.0);
    assert_eq!(tasks[2].xp, 0.0);
}
