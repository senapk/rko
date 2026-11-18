use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
use tko::loader::{self, PatternLoader};

fn temp_dir() -> PathBuf {
    let suffix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("tko-loader-{suffix}"));
    fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn pattern_loader_pairs_and_reports_odds() {
    let loader = PatternLoader::new("input-@.txt output-@.txt").unwrap();
    let files = vec![
        "input-01.txt".into(),
        "output-01.txt".into(),
        "input-02.txt".into(),
    ];
    assert_eq!(loader.file_sources(&files)[0].label, "01");
    assert_eq!(loader.odd_files(&files), vec!["input-02.txt"]);
}

#[test]
fn directory_parser_is_utf8_strict_and_adds_terminal_newlines() {
    let dir = temp_dir();
    fs::write(dir.join("00.in"), "entrada").unwrap();
    fs::write(dir.join("00.sol"), "saída").unwrap();
    let cases = loader::parse_directory(&dir, loader::DEFAULT_DIRECTORY_PATTERN).unwrap();
    assert_eq!(cases[0].input, "entrada\n");
    assert_eq!(cases[0].expected, "saída\n");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn discovery_ignores_metadata_and_deduplicates_inputs() {
    let dir = temp_dir();
    fs::create_dir_all(dir.join(".git")).unwrap();
    fs::write(
        dir.join("a.tio"),
        "> INSERT x\nmesma\n= EXPECT\nresposta\n< FINISH\n",
    )
    .unwrap();
    fs::write(
        dir.join("b.tio"),
        "> INSERT y\nmesma\n= EXPECT\noutro\n< FINISH\n",
    )
    .unwrap();
    fs::write(
        dir.join(".git/ignored.tio"),
        "> INSERT z\na\n= EXPECT\nb\n< FINISH\n",
    )
    .unwrap();
    let cases = loader::discover(&dir, loader::DEFAULT_DIRECTORY_PATTERN).unwrap();
    assert_eq!(cases.len(), 1);
    assert_eq!(cases[0].index, 0);
    assert_eq!(cases[0].case.input, "mesma\n");
    fs::remove_dir_all(dir).unwrap();
}
