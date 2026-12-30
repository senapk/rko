//! Test discovery, conversion and expected-output maintenance.
use serde::Serialize;
use std::{
    collections::BTreeSet,
    fs, io,
    path::{Path, PathBuf},
};

use crate::{
    case::Case,
    config::LanguagesSettings,
    executor::{CommandRunner, SystemRunner},
    loader::{self, PatternLoader},
    parser::{self, toml::Value},
    solver::{SolverBuilder, timeout_seconds},
};

#[derive(Debug, Clone)]
pub struct ConvertOptions {
    pub read_pattern: String,
    pub write_pattern: String,
    pub sort_by_input_length: bool,
    pub unlabel: bool,
    pub number: bool,
}

impl Default for ConvertOptions {
    fn default() -> Self {
        Self {
            read_pattern: loader::DEFAULT_DIRECTORY_PATTERN.to_owned(),
            write_pattern: loader::DEFAULT_DIRECTORY_PATTERN.to_owned(),
            sort_by_input_length: false,
            unlabel: false,
            number: false,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct OutputChange {
    pub label: String,
    pub old: String,
    pub new: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateReport {
    pub changes: Vec<OutputChange>,
    pub written: bool,
}

pub fn list(target: &Path) -> Result<Vec<loader::DiscoveredCase>, Box<dyn std::error::Error>> {
    loader::discover(target, loader::DEFAULT_DIRECTORY_PATTERN)
}

pub fn convert(
    origins: &[PathBuf],
    target: Option<&Path>,
    options: &ConvertOptions,
) -> Result<Option<String>, Box<dyn std::error::Error>> {
    if origins.is_empty() {
        return Err(invalid("provide at least one test source"));
    }
    if let Some(target) = target
        && target.is_dir()
    {
        PatternLoader::new(&options.write_pattern).map_err(invalid)?;
    }

    let mut cases = Vec::new();
    let mut seen_inputs = BTreeSet::new();
    for origin in origins {
        for case in loader::parse_source(origin, &options.read_pattern)? {
            if case.input.is_empty() && case.expected.is_empty() {
                continue;
            }
            if seen_inputs.insert(case.input.clone()) {
                cases.push(case);
            }
        }
    }
    if options.sort_by_input_length {
        cases.sort_by_key(|case| case.input.chars().count());
    }
    for (index, case) in cases.iter_mut().enumerate() {
        if options.unlabel {
            case.name.clear();
        }
        if options.number {
            case.name = format_label(&case.name, index);
        }
    }

    match target {
        None => Ok(Some(render_toml(&cases))),
        Some(target) if target.is_dir() => {
            write_directory(target, &cases, &options.write_pattern)?;
            Ok(None)
        }
        Some(target) => {
            let extension = target.extension().and_then(|value| value.to_str());
            let content = match extension {
                Some("toml") => render_toml(&cases),
                Some("tio") => cases.iter().map(render_tio).collect::<String>(),
                Some("vpl" | "cases") => render_vpl(&cases),
                _ => return Err(invalid("output must be a .toml, .tio, .vpl or .cases file")),
            };
            write_if_changed(target, &content)?;
            Ok(None)
        }
    }
}

fn render_vpl(cases: &[Case]) -> String {
    cases
        .iter()
        .map(|case| {
            let mut rendered = parser::vpl::export(case);
            // Python's Writer.to_vpl adds a blank line to cases without a
            // grade, then joins all rendered cases with one more newline.
            if case.grade.is_none() {
                rendered.push('\n');
            }
            rendered
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn update_outputs(
    test_file: &Path,
    solver_file: &Path,
    language: &str,
    timeout: u64,
    write: bool,
    settings: LanguagesSettings,
) -> Result<UpdateReport, Box<dyn std::error::Error>> {
    update_outputs_with_runner(
        test_file,
        solver_file,
        language,
        timeout,
        write,
        settings,
        SystemRunner,
    )
}

pub fn update_outputs_with_runner<R: CommandRunner>(
    test_file: &Path,
    solver_file: &Path,
    language: &str,
    timeout: u64,
    write: bool,
    settings: LanguagesSettings,
    runner: R,
) -> Result<UpdateReport, Box<dyn std::error::Error>> {
    if solver_file
        .extension()
        .and_then(|extension| extension.to_str())
        != Some(language)
    {
        return Err(invalid("--lang must match the solver file extension"));
    }
    let source = fs::read_to_string(test_file)?;
    let mut document: toml_edit::Document = source
        .parse()
        .map_err(|error| invalid(format!("invalid TOML: {error}")))?;
    if document.get("load").is_some() {
        return Err(invalid("files using `load` cannot be updated directly"));
    }
    let tables = document
        .get("tests")
        .and_then(toml_edit::Item::as_array_of_tables)
        .ok_or_else(|| invalid("the file must contain at least one [[tests]] case"))?;
    if tables.is_empty() {
        return Err(invalid("the file must contain at least one [[tests]] case"));
    }
    let cases = tables
        .iter()
        .enumerate()
        .map(|(index, table)| {
            let input = table
                .get("input")
                .and_then(toml_edit::Item::as_str)
                .ok_or_else(|| invalid(format!("case {} needs a string input", index + 1)))?;
            let expected = table
                .get("output")
                .and_then(toml_edit::Item::as_str)
                .ok_or_else(|| invalid(format!("case {} needs a string output", index + 1)))?;
            let label = table
                .get("label")
                .and_then(toml_edit::Item::as_str)
                .map(str::to_owned)
                .unwrap_or_else(|| format!("case {}", index + 1));
            Ok((input.to_owned(), expected.to_owned(), label))
        })
        .collect::<Result<Vec<_>, Box<dyn std::error::Error>>>()?;

    let mut builder = SolverBuilder::with_runner(vec![solver_file.to_owned()], settings, runner)?;
    builder.prepare()?;
    if let Some(error) = builder.compile_error() {
        return Err(invalid(format!("compilation failed: {error}")));
    }
    let timeout = timeout_seconds(timeout);
    let mut changes = Vec::new();
    let mut new_outputs = Vec::with_capacity(cases.len());
    for (index, (input, expected, label)) in cases.iter().enumerate() {
        let input = finish_line(input);
        let expected = finish_line(expected);
        let case = Case {
            name: label.clone(),
            input,
            expected: expected.clone(),
            grade: None,
            source: test_file.to_owned(),
        };
        let result = builder.run_case(&case, timeout)?;
        if result.execution.return_code != 0 || result.execution.timed_out {
            return Err(invalid(format!(
                "case {} execution failed (exit {}):\n{}",
                index + 1,
                result.execution.return_code,
                if result.execution.stderr.is_empty() {
                    result.execution.stdout
                } else {
                    result.execution.stderr
                }
            )));
        }
        if result.execution.stdout != expected {
            changes.push(OutputChange {
                label: label.clone(),
                old: expected,
                new: result.execution.stdout.clone(),
            });
        }
        new_outputs.push(result.execution.stdout);
    }

    if !changes.is_empty() && write {
        let tables = document["tests"]
            .as_array_of_tables_mut()
            .ok_or_else(|| invalid("test tables changed during update"))?;
        for (table, output) in tables.iter_mut().zip(new_outputs) {
            table["output"] = toml_edit::value(output);
        }
        write_atomic(test_file, &document.to_string())?;
    }
    let written = write && !changes.is_empty();
    Ok(UpdateReport { changes, written })
}

fn write_directory(target: &Path, cases: &[Case], pattern: &str) -> io::Result<()> {
    fs::create_dir_all(target)?;
    let pattern = PatternLoader::new(pattern)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
    for (index, case) in cases.iter().enumerate() {
        let source = pattern.file_source(&format!("{index:02}"));
        fs::write(target.join(source.input_file), &case.input)?;
        fs::write(target.join(source.output_file), &case.expected)?;
    }
    Ok(())
}

fn render_toml(cases: &[Case]) -> String {
    cases
        .iter()
        .map(|case| {
            parser::toml::export(&parser::toml::Unit {
                label: Value::String(case.name.clone()),
                input: case.input.clone(),
                expected: case.expected.clone(),
            })
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn render_tio(case: &Case) -> String {
    let mut output = String::from(">>>>>>>> INSERT");
    if !case.name.is_empty() {
        output.push(' ');
        output.push_str(&case.name);
    }
    if let Some(grade) = &case.grade {
        output.push(' ');
        output.push_str(&grade.to_string());
        output.push('%');
    }
    output.push('\n');
    output.push_str(&case.input);
    output.push_str("======== EXPECT\n");
    output.push_str(&case.expected);
    if !case.expected.is_empty() && !case.expected.ends_with('\n') {
        output.push('\n');
    }
    output.push_str("<<<<<<<< FINISH\n\n");
    output
}

fn format_label(label: &str, index: usize) -> String {
    let mut words = label.split_whitespace();
    let first = words.next().unwrap_or_default();
    let rest = if first.parse::<num_bigint::BigInt>().is_ok() {
        words.collect::<Vec<_>>().join(" ")
    } else {
        label.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    if rest.is_empty() {
        format!("{index:02}")
    } else {
        format!("{index:02} {rest}")
    }
}

fn finish_line(value: &str) -> String {
    if value.is_empty() || value.ends_with('\n') {
        value.to_owned()
    } else {
        format!("{value}\n")
    }
}

fn write_if_changed(path: &Path, content: &str) -> io::Result<()> {
    if path.is_file() && fs::read_to_string(path)? == content {
        return Ok(());
    }
    write_atomic(path, content)
}

fn write_atomic(path: &Path, content: &str) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    io::Write::write_all(&mut temporary, content.as_bytes())?;
    temporary
        .persist(path)
        .map(|_| ())
        .map_err(|error| error.error)
}

fn invalid(message: impl Into<String>) -> Box<dyn std::error::Error> {
    io::Error::new(io::ErrorKind::InvalidInput, message.into()).into()
}
