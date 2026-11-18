//! Carregamento de fontes, pares de diretório e descoberta recursiva.
use crate::{
    application::markdown,
    case::Case,
    file_io,
    parser::{tio, toml, vpl},
};
use std::{
    collections::BTreeSet,
    error::Error,
    fs,
    path::{Path, PathBuf},
};

pub const DEFAULT_DIRECTORY_PATTERN: &str = "@.in @.sol";
const IGNORED: [&str; 4] = [".git", ".tko", ".cache", "__pycache__"];
const EXTENSIONS: [&str; 5] = [".toml", ".tio", ".vpl", ".cases", ".md"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileSource {
    pub label: String,
    pub input_file: String,
    pub output_file: String,
}

#[derive(Debug, Clone)]
pub struct DiscoveredCase {
    pub index: usize,
    pub case: Case,
}

#[derive(Debug, Clone)]
pub struct PatternLoader {
    input: String,
    output: String,
}

impl PatternLoader {
    pub fn new(pattern: &str) -> Result<Self, String> {
        let parts: Vec<_> = pattern.split_whitespace().collect();
        if parts.len() != 2 {
            return Err("pattern must contain input and output".into());
        }
        let (input, output) = (parts[0].to_owned(), parts[1].to_owned());
        for value in [&input, &output] {
            if value.matches('@').count() > 1 {
                return Err("pattern has too many wildcards".into());
            }
        }
        if input.contains('@') != output.contains('@') {
            return Err("input/output wildcard mismatch".into());
        }
        Ok(Self { input, output })
    }

    fn render(pattern: &str, label: &str) -> String {
        pattern.replace('@', label)
    }

    pub fn file_source(&self, label: &str) -> FileSource {
        FileSource {
            label: label.to_owned(),
            input_file: Self::render(&self.input, label),
            output_file: Self::render(&self.output, label),
        }
    }

    pub fn file_sources(&self, files: &[String]) -> Vec<FileSource> {
        let mut result = Vec::new();
        for file in files {
            let Some(label) = capture(&self.input, file) else {
                continue;
            };
            let source = self.file_source(&label);
            if files
                .iter()
                .any(|candidate| candidate == &source.output_file)
            {
                result.push(source);
            }
        }
        result
    }

    pub fn odd_files(&self, files: &[String]) -> Vec<String> {
        let matched: BTreeSet<_> = self
            .file_sources(files)
            .into_iter()
            .flat_map(|source| [source.input_file, source.output_file])
            .collect();
        files
            .iter()
            .filter(|file| !matched.contains(*file))
            .cloned()
            .collect()
    }
}

fn capture(pattern: &str, file: &str) -> Option<String> {
    let Some(index) = pattern.find('@') else {
        return (pattern == file).then(String::new);
    };
    let (prefix, suffix) = pattern.split_at(index);
    let suffix = &suffix[1..];
    if file.starts_with(prefix)
        && file.ends_with(suffix)
        && file.len() >= prefix.len() + suffix.len()
    {
        Some(file[prefix.len()..file.len() - suffix.len()].to_owned())
    } else {
        None
    }
}

fn finish(value: String) -> String {
    if value.ends_with('\n') {
        value
    } else {
        format!("{value}\n")
    }
}

pub fn parse_directory(folder: &Path, pattern: &str) -> Result<Vec<Case>, Box<dyn Error>> {
    let loader = PatternLoader::new(pattern)?;
    let mut files: Vec<String> = fs::read_dir(folder)?
        .filter_map(Result::ok)
        .filter_map(|entry| entry.file_name().to_str().map(str::to_owned))
        .collect();
    files.sort();
    let mut cases = Vec::new();
    for source in loader.file_sources(&files) {
        let input = finish(file_io::read_utf8(&folder.join(&source.input_file))?);
        let expected = finish(file_io::read_utf8(&folder.join(&source.output_file))?);
        cases.push(Case {
            name: String::new(),
            input,
            expected,
            grade: Some(100.into()),
            source: folder.join(source.label),
        });
    }
    Ok(cases)
}

pub fn parse_source(source: &Path, directory_pattern: &str) -> Result<Vec<Case>, Box<dyn Error>> {
    if source.is_dir() {
        return parse_directory(source, directory_pattern);
    }
    if !source.is_file() {
        return Err(format!("source not found: {}", source.display()).into());
    }
    let text = file_io::read_utf8(source)?;
    let extension = source
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| format!(".{value}"))
        .unwrap_or_default();
    match extension.as_str() {
        ".tio" => Ok(tio::parse(&text, source)),
        ".vpl" | ".cases" => Ok(vpl::parse(&text, source)?),
        ".toml" => parse_toml(&text, source),
        ".md" => markdown::extract(&text, source),
        _ => Err(format!("unsupported source format: {}", source.display()).into()),
    }
}

fn parse_toml(text: &str, source: &Path) -> Result<Vec<Case>, Box<dyn Error>> {
    let mut loader = |origin: &Path,
                      target: &str|
     -> Result<(PathBuf, String), crate::application::toml::Failure> {
        let path = if Path::new(target).is_absolute() {
            PathBuf::from(target)
        } else {
            origin.parent().unwrap_or(Path::new(".")).join(target)
        };
        file_io::read_utf8(&path)
            .map(|value| (path, value))
            .map_err(|error| crate::application::toml::Failure::Read {
                kind: "OSError".into(),
                message: error.to_string(),
            })
    };
    let report = crate::application::toml::extract(text, source, &mut loader);
    if let Some(error) = report.error {
        return Err(format!("{error:?}").into());
    }
    Ok(report
        .units
        .into_iter()
        .map(|unit| Case {
            name: toml::python_value(&unit.label, false),
            input: unit.input,
            expected: unit.expected,
            grade: None,
            source: source.to_owned(),
        })
        .collect())
}

pub fn sources(target: &Path) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    if target.is_file() {
        return Ok(if has_extension(target) {
            vec![target.to_owned()]
        } else {
            Vec::new()
        });
    }
    if !target.is_dir() {
        return Err(format!("source not found: {}", target.display()).into());
    }
    let mut files = Vec::new();
    let mut folders = BTreeSet::new();
    collect(target, &mut files, &mut folders)?;
    files.sort();
    files.extend(folders);
    Ok(files)
}

fn collect(
    path: &Path,
    files: &mut Vec<PathBuf>,
    folders: &mut BTreeSet<PathBuf>,
) -> Result<(), Box<dyn Error>> {
    if ignored(path) {
        return Ok(());
    }
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let child = entry.path();
        if ignored(&child) {
            continue;
        }
        if child.is_dir() {
            collect(&child, files, folders)?;
            continue;
        }
        if child.is_file() {
            if has_extension(&child) {
                files.push(child.clone());
            }
            if child
                .extension()
                .and_then(|v| v.to_str())
                .is_some_and(|v| v == "in" || v == "sol")
            {
                folders.insert(path.to_owned());
            }
        }
    }
    Ok(())
}

fn ignored(path: &Path) -> bool {
    path.components().any(|component| {
        component
            .as_os_str()
            .to_str()
            .is_some_and(|part| IGNORED.contains(&part))
    })
}
fn has_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|v| v.to_str())
        .is_some_and(|v| EXTENSIONS.contains(&format!(".{v}").as_str()))
}

pub fn discover(target: &Path, pattern: &str) -> Result<Vec<DiscoveredCase>, Box<dyn Error>> {
    let mut cases = Vec::new();
    let mut seen = BTreeSet::new();
    for source in sources(target)? {
        for case in parse_source(&source, pattern)? {
            if case.input.is_empty() || !seen.insert(case.input.clone()) {
                continue;
            }
            cases.push(case);
        }
    }
    Ok(cases
        .into_iter()
        .enumerate()
        .map(|(index, case)| DiscoveredCase { index, case })
        .collect())
}
