//! Combina os formatos usados por Loader.parse_source para Markdown.
use crate::{
    application::toml::Failure,
    case::Case,
    file_io,
    parser::{cio, tio, toml::python_value},
};
use std::{
    error::Error,
    path::{Path, PathBuf},
};

pub fn extract(content: &str, source: &Path) -> Result<Vec<Case>, Box<dyn Error>> {
    let mut cases = tio::parse(content, source);
    cases.extend(cio::parse(content, source));
    let toml_content = extract_toml_fences(content);
    let mut loader = |origin: &Path, target: &str| -> Result<(PathBuf, String), Failure> {
        let path = if Path::new(target).is_absolute() {
            PathBuf::from(target)
        } else {
            origin.parent().unwrap_or(Path::new(".")).join(target)
        };
        file_io::read_utf8(&path)
            .map(|text| (path, text))
            .map_err(|error| Failure::Read {
                kind: "OSError".into(),
                message: error.to_string(),
            })
    };
    let report = crate::application::toml::extract(&toml_content, source, &mut loader);
    if let Some(error) = report.error {
        return Err(format!("{error:?}").into());
    }
    cases.extend(report.units.into_iter().map(|unit| Case {
        name: python_value(&unit.label, false),
        input: unit.input,
        expected: unit.expected,
        grade: None,
        source: source.to_owned(),
    }));
    Ok(cases)
}

pub fn extract_toml_fences(content: &str) -> String {
    let mut result = String::from("\n");
    let marker = "```toml\n";
    let mut cursor = 0;
    while let Some(relative) = content[cursor..].find(marker) {
        let start = cursor + relative + marker.len();
        let Some(end) = content[start..].find("```") else {
            break;
        };
        result.push_str(&content[start..start + end]);
        result.push('\n');
        cursor = start + end + 3;
    }
    result
}
