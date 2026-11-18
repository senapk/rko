//! Coordena inclusões com leitor injetado; mantém erros e avisos estruturados.
use crate::parser::toml::{self, Unit, Warning};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone)]
pub enum Failure {
    InvalidCase(usize),
    Read { kind: String, message: String },
}

pub struct Report {
    pub units: Vec<Unit>,
    pub warnings: Vec<Warning>,
    pub error: Option<Failure>,
}

pub fn extract<F>(content: &str, origin: &Path, load: &mut F) -> Report
where
    F: FnMut(&Path, &str) -> Result<(PathBuf, String), Failure>,
{
    let mut warnings = Vec::new();
    let result = visit(content, origin, load, &mut HashSet::new(), &mut warnings);
    match result {
        Ok(units) => Report {
            units,
            warnings,
            error: None,
        },
        Err(error) => Report {
            units: Vec::new(),
            warnings,
            error: Some(error),
        },
    }
}

fn visit<F>(
    content: &str,
    origin: &Path,
    load: &mut F,
    visited: &mut HashSet<PathBuf>,
    warnings: &mut Vec<Warning>,
) -> Result<Vec<Unit>, Failure>
where
    F: FnMut(&Path, &str) -> Result<(PathBuf, String), Failure>,
{
    if !visited.insert(origin.to_owned()) {
        return Ok(Vec::new());
    }
    let Some(document) = toml::document(content) else {
        return Ok(Vec::new());
    };
    let mut result = Vec::new();
    if let Some(target) = document.load() {
        let (path, text) = load(origin, target)?;
        result.extend(visit(&text, &path, load, visited, warnings)?);
    }
    result.extend(toml::units(&document, warnings).map_err(Failure::InvalidCase)?);
    Ok(result)
}
