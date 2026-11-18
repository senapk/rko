//! Parsing/exportação VPL; compatibilidade com VplParser e CaseData da referência.
use super::integer::{IntegerError, parse_python_integer};
use super::python_repr::python_repr;
use crate::case::Case;
use regex::Regex;
use std::{error::Error, fmt, path::Path, sync::LazyLock};

static HEADER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)[cC]ase *= *([ \S]*) *\n *[iI]nput *=([\s\S]*?)^ *[oO]utput *=").unwrap()
});
static BOUNDARY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^ *[cC]ase *=").unwrap());
static GRADE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\A([\s\S]*) *[Gg]rade [rR]eduction *= *(.*)%").unwrap());

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidGrade {
    pub literal: String,
    pub too_many_digits: Option<usize>,
}

impl fmt::Display for InvalidGrade {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(count) = self.too_many_digits {
            return write!(
                formatter,
                "Exceeds the limit (4300 digits) for integer string conversion: value has {count} digits; use sys.set_int_max_str_digits() to increase the limit"
            );
        }
        write!(
            formatter,
            "invalid literal for int() with base 10: {}",
            python_repr(&self.literal)
                .chars()
                .take(200)
                .collect::<String>()
        )
    }
}
impl Error for InvalidGrade {}

fn finish(text: &str) -> String {
    if text.ends_with('\n') {
        text.to_owned()
    } else {
        format!("{text}\n")
    }
}

fn unwrap_output(text: &str) -> String {
    let text = text.trim_end_matches('\n');
    let text = if text.starts_with('"') && text.ends_with('"') {
        if text.len() == 1 {
            ""
        } else {
            &text[1..text.len() - 1]
        }
    } else {
        text
    };
    finish(text)
}

/// Erro em qualquer percentual invalida a operação toda, sem devolver casos parciais.
pub fn parse(text: &str, source: &Path) -> Result<Vec<Case>, InvalidGrade> {
    let mut cursor = 0;
    let mut cases = Vec::new();
    while let Some(header) = HEADER.captures_at(text, cursor) {
        let output_start = header.get(0).unwrap().end();
        // Não consumir a próxima fronteira: ela pode começar um caso ou ser incompleta.
        let end = BOUNDARY
            .find_at(text, output_start)
            .map_or(text.len(), |boundary| boundary.start());
        let output = &text[output_start..end];
        let (output, grade) = if let Some(grade) = GRADE.captures(output) {
            let number = parse_python_integer(&grade[2]).map_err(|error| InvalidGrade {
                literal: grade[2].to_owned(),
                too_many_digits: match error {
                    IntegerError::TooManyDigits(count) => Some(count),
                    IntegerError::Invalid => None,
                },
            })?;
            (grade[1].to_owned(), Some(number))
        } else {
            (output.to_owned(), None)
        };
        cases.push(Case {
            name: header[1].to_owned(),
            input: finish(&header[2]),
            expected: unwrap_output(&output),
            grade,
            source: source.to_owned(),
        });
        cursor = end;
    }
    Ok(cases)
}

/// Formato literal da referência, incluindo aspas e newline dentro das aspas.
pub fn export(case: &Case) -> String {
    let mut text = format!(
        "case={}\ninput={}output=\"{}\"\n",
        case.name, case.input, case.expected
    );
    if let Some(grade) = &case.grade {
        text.push_str(&format!("grade reduction={grade}%\n"));
    }
    text
}
