use serde::Deserialize;
use serde_json::json;
use std::{fs, path::Path};
use tko::{application::markdown, parser::cio};

#[derive(Deserialize)]
struct Fixture {
    id: String,
    file: String,
}

fn case_json(case: tko::case::Case) -> serde_json::Value {
    json!({
        "name": case.name,
        "input": case.input,
        "expected": case.expected,
        "grade": case.grade.map(|value| value.to_string()),
        "source": case.source.to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/"),
    })
}

pub fn parse(file: &Path) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let source = file.canonicalize()?;
    let cases = markdown::extract(&fs::read_to_string(&source)?, &source)?;
    Ok(json!({"cases": cases.into_iter().map(case_json).collect::<Vec<_>>() }))
}

pub fn cio_corpus(manifest: &Path) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let entries: Vec<Fixture> = serde_json::from_slice(&fs::read(manifest)?)?;
    let root = manifest.parent().unwrap_or(Path::new(".")).canonicalize()?;
    let scenarios = entries.into_iter().map(|fixture| {
        let path = root.join(&fixture.file);
        let content = fs::read_to_string(&path)?;
        let source = Path::new("fixtures/cio").join(&fixture.file);
        Ok::<serde_json::Value, Box<dyn std::error::Error>>(json!({"id": fixture.id, "cases": cio::parse(&content, &source).into_iter().map(case_json).collect::<Vec<_>>() }))
    }).collect::<Result<Vec<_>, _>>()?;
    Ok(json!({"schema_version": 1, "cio": scenarios}))
}

pub fn markdown_corpus(manifest: &Path) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let entries: Vec<Fixture> = serde_json::from_slice(&fs::read(manifest)?)?;
    let root = manifest.parent().unwrap_or(Path::new(".")).canonicalize()?;
    let scenarios = entries.into_iter().map(|fixture| {
        let path = root.join(&fixture.file);
        let content = fs::read_to_string(&path)?;
        let source = Path::new("fixtures/markdown").join(&fixture.file);
        Ok::<serde_json::Value, Box<dyn std::error::Error>>(json!({"id": fixture.id, "cases": markdown::extract(&content, &source)?.into_iter().map(case_json).collect::<Vec<_>>() }))
    }).collect::<Result<Vec<_>, _>>()?;
    Ok(json!({"schema_version": 1, "markdown": scenarios}))
}
