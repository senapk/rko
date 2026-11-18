use serde_json::{Value, json};
use std::{
    error::Error,
    fs,
    path::{Component, Path, PathBuf},
};
use tko::{
    application::toml::{self as application, Failure},
    file_io,
    parser::toml,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn resolve(origin: &Path, target: &str) -> PathBuf {
    let path = Path::new(target);
    if path.is_absolute() {
        return path.to_owned();
    }
    let path = origin.parent().unwrap_or(Path::new(".")).join(path);
    path.canonicalize().unwrap_or_else(|_| {
        let mut clean = PathBuf::new();
        for part in path.components() {
            match part {
                Component::ParentDir => {
                    clean.pop();
                }
                Component::CurDir => {}
                part => clean.push(part.as_os_str()),
            }
        }
        clean
    })
}

fn read(origin: &Path, target: &str) -> std::result::Result<(PathBuf, String), Failure> {
    let path = resolve(origin, target);
    let text = file_io::read_utf8(&path).map_err(|error| {
        let (kind, message) = if error.kind() == std::io::ErrorKind::NotFound {
            (
                "FileNotFoundError",
                format!(
                    "[Errno 2] No such file or directory: {}",
                    toml::python_value(
                        &toml::Value::String(path.to_string_lossy().into_owned()),
                        true
                    )
                ),
            )
        } else {
            ("OSError", error.to_string())
        };
        Failure::Read {
            kind: kind.into(),
            message,
        }
    })?;
    Ok((path, text))
}

fn scenario(content: &str, origin: &Path, root: &Path) -> Result<Value> {
    let report = application::extract(content, origin, &mut read);
    let stdout: String = report
        .warnings
        .iter()
        .map(|warning| {
            format!(
                "aviso: caso {} inválido: {}\n",
                warning.index,
                toml::python_value(&warning.case, true)
            )
        })
        .collect();
    let error = report.error.map(|error| match error {
        Failure::InvalidCase(index) => json!({"type":"ValueError","message":format!("caso {index} inválido")}),
        Failure::Read {kind,message} => json!({"type":kind,"message":message.replace(&root.to_string_lossy().to_string(),"{ROOT}")}),
    });
    let cases: Vec<Value> = report.units.iter().map(|unit| -> Result<Value> {
        Ok(json!({"name":toml::to_json(&unit.label),"input":unit.input,"expected":unit.expected,"toml":toml::export(unit)}))
    }).collect::<Result<_>>()?;
    Ok(json!({"cases":cases,"stdout":stdout,"stderr":"","error":error}))
}

pub fn parse(file: &Path) -> Result<Value> {
    let origin = file.canonicalize()?;
    scenario(
        &fs::read_to_string(&origin)?,
        &origin,
        origin.parent().unwrap(),
    )
}

pub fn corpus(manifest: &Path) -> Result<Value> {
    let entries: Vec<super::Fixture> = serde_json::from_slice(&fs::read(manifest)?)?;
    let root = manifest.parent().unwrap_or(Path::new(".")).canonicalize()?;
    let mut seen = std::collections::HashSet::new();
    let mut scenarios = Vec::new();
    for entry in entries {
        if !seen.insert(entry.id.clone()) {
            return Err(format!("ID duplicado: {}", entry.id).into());
        }
        let path = root.join(entry.file).canonicalize()?;
        if !path.starts_with(&root) {
            return Err("Caminho fora do corpus".into());
        }
        let content = fs::read_to_string(&path)?.replace("{ROOT}", &root.to_string_lossy());
        let mut result = scenario(&content, &path, &root)?;
        result
            .as_object_mut()
            .unwrap()
            .insert("id".into(), Value::String(entry.id));
        scenarios.push(result);
    }
    Ok(json!({"schema_version":1,"empty_template":toml::empty_template(),"scenarios":scenarios}))
}
