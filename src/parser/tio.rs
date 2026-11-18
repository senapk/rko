//! Compatibilidade com TioParser.parse_tio do TKO Python 12.6.0.
use super::integer::python_integer;
use crate::case::Case;
use num_bigint::BigInt;
use regex::Regex;
use std::{path::Path, sync::LazyLock};

static CURRENT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?ms)^[ ]*[>]+ ?INSERT[ ]*([^\n]*?)\n([\s\S]*?)^[ ]*[=]+ ?EXPECT[ ]*\n([\s\S]*?)^[ ]*[<]+ ?FINISH[ ]*$")
        .expect("regex TIO estática válida")
});
static LEGACY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?ms)^>>>>>>>> *(.*?)\n(.*?)^======== *\n(.*?)^<<<<<<<<")
        .expect("regex TIO legada estática válida")
});

/// Preserva texto, ordem e fallback global; não acessa disco nem console.
pub fn parse(text: &str, source: &Path) -> Vec<Case> {
    let mut cases = extract(&CURRENT, text, source);
    if cases.is_empty() {
        cases = extract(&LEGACY, text, source);
    }
    cases
}

fn extract(pattern: &Regex, text: &str, source: &Path) -> Vec<Case> {
    pattern
        .captures_iter(text)
        .map(|capture| {
            let (name, grade) = parse_grade(&capture[1]);
            Case {
                name,
                input: capture[2].to_owned(),
                expected: capture[3].to_owned(),
                grade,
                source: source.to_owned(),
            }
        })
        .collect()
}

fn parse_grade(label: &str) -> (String, Option<BigInt>) {
    if let Some(without_percent) = label.strip_suffix('%') {
        let (name, value) = without_percent
            .rsplit_once(' ')
            .unwrap_or(("", without_percent));
        if let Some(grade) = python_integer(value) {
            return (name.to_owned(), Some(grade));
        }
    }
    (label.to_owned(), None)
}
