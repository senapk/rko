//! CLI de validação da migração; não substitui ainda a CLI pública Python.
#[path = "../markdown_cli.rs"]
mod markdown_cli;
mod toml_cli;

use clap::error::ErrorKind as ClapErrorKind;
use clap::{Parser, Subcommand};
use serde::{Deserialize, Serialize};
use serde_json::Number;
use std::{
    collections::HashSet,
    env,
    error::Error,
    fs,
    io::{self, IsTerminal, Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    str::FromStr,
};
use tko::{
    application::run as application_run,
    application::source::SourceService,
    case::Case,
    config::LanguagesSettings,
    error::{ErrorKind, TkoError},
    executor, loader,
    parser::{tio, vpl},
    presentation,
    remote::SourceResolver,
    repository::{Repository, Source},
    selector::{FzfSelector, Selector, filter},
    styled_text::RenderMode,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const NO_REPOSITORY: &str = "no TKO repository found in the current directory or its parents";
const SOURCE_ADDED: &str = "source added";
const SOURCE_REMOVED: &str = "source removed";
const SOURCE_NOT_FOUND: &str = "source not found";
const HISTORY_LABEL: &str = "history";

#[derive(Debug)]
struct CliExit(u8);

impl std::fmt::Display for CliExit {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "execution finished with status {}", self.0)
    }
}

impl Error for CliExit {}

#[derive(Deserialize)]
struct Fixture {
    id: String,
    file: PathBuf,
}

#[derive(Serialize)]
struct JsonCase {
    name: String,
    input: String,
    expected: String,
    grade: Option<Number>,
    source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    vpl: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    index: Option<usize>,
}

impl TryFrom<Case> for JsonCase {
    type Error = serde_json::Error;

    fn try_from(case: Case) -> std::result::Result<Self, Self::Error> {
        Ok(Self {
            vpl: None,
            index: None,
            name: case.name,
            input: case.input,
            expected: case.expected,
            grade: case
                .grade
                .map(|value| Number::from_str(&value.to_string()))
                .transpose()?,
            source: case
                .source
                .to_string_lossy()
                .replace(std::path::MAIN_SEPARATOR, "/"),
        })
    }
}

#[derive(Serialize)]
struct Scenario {
    id: String,
    cases: Vec<JsonCase>,
    stdout: String,
    stderr: String,
    error: Option<ParseError>,
}

#[derive(Serialize)]
struct ParseError {
    r#type: String,
    message: String,
}

#[derive(Serialize)]
struct Envelope {
    schema_version: u32,
    scenarios: Vec<Scenario>,
}

#[derive(Debug, Parser)]
#[command(name = "tko", version, disable_help_subcommand = true)]
struct Cli {
    /// Emit operational errors as JSON.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Serialize)]
struct MigrationReport {
    reference: String,
    status: String,
    legacy: String,
    events: String,
}

#[derive(Debug, Serialize)]
struct LegacyMigrationReport {
    status: String,
    history_csv: String,
    log_folder: String,
    migrated_events: usize,
}

#[derive(Debug, Serialize)]
struct TaskSummary {
    path: String,
    files: Vec<String>,
    languages: Vec<String>,
    cases: usize,
}

#[derive(Debug, Subcommand)]
enum Command {
    ParseTio {
        file: PathBuf,
        #[arg(long)]
        source: Option<PathBuf>,
    },
    CompatTio {
        manifest: PathBuf,
    },
    ParseVpl {
        file: PathBuf,
    },
    CompatVpl {
        manifest: PathBuf,
    },
    ParseToml {
        file: PathBuf,
    },
    CompatToml {
        manifest: PathBuf,
    },
    ParseMarkdown {
        file: PathBuf,
    },
    ParseSource {
        file: PathBuf,
    },
    Discover {
        file: PathBuf,
    },
    CompatCio {
        manifest: PathBuf,
    },
    CompatMarkdown {
        manifest: PathBuf,
    },
    Init {
        folder: PathBuf,
    },
    Open {
        folder: Option<PathBuf>,
    },
    #[command(name = "run-command")]
    Execute {
        timeout: u64,
        #[arg(required = true, trailing_var_arg = true)]
        command_args: Vec<String>,
    },
    Run {
        solution: PathBuf,
        target: PathBuf,
        timeout: Option<u64>,
    },
    Source {
        #[command(subcommand)]
        command: SourceCommand,
    },
    Repo {
        #[command(subcommand)]
        command: RepoCommand,
    },
    Task {
        #[command(subcommand)]
        command: TaskCommand,
    },
    History {
        #[command(subcommand)]
        command: HistoryCommand,
    },
}

#[derive(Debug, Subcommand)]
enum RepoCommand {
    /// List elements available through all configured sources.
    List {
        #[arg(long, short)]
        all: bool,
        #[arg(long)]
        downloaded: bool,
        #[arg(long, short)]
        quest: bool,
        #[arg(long)]
        refresh: bool,
    },
}

#[derive(Debug, Subcommand)]
enum TaskCommand {
    Show {
        path: Option<PathBuf>,
        #[arg(long, short, default_value_t = 100)]
        width: usize,
        #[arg(long, default_value_t = 12)]
        height: usize,
        #[arg(long)]
        graph_only: bool,
    },
    Check {
        targets: Vec<PathBuf>,
    },
}

#[derive(Debug, Subcommand)]
enum HistoryCommand {
    Migrate {
        reference: String,
        #[arg(long)]
        dry_run: bool,
    },
    MigrateLegacy {
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Debug, Subcommand)]
enum SourceCommand {
    List,
    Add {
        label: String,
        uri: String,
        #[arg(long)]
        authoring: bool,
    },
    Set {
        label: String,
        #[arg(long)]
        uri: Option<String>,
        #[arg(long)]
        authoring: bool,
    },
    Remove {
        label: String,
    },
    Elements {
        label: String,
        #[arg(long)]
        refresh: bool,
    },
    Cases {
        label: String,
        #[arg(long)]
        refresh: bool,
    },
    Select {
        label: String,
        query: Option<String>,
        #[arg(long)]
        fzf: bool,
    },
    Download {
        label: String,
        element: Option<String>,
        destination: Option<String>,
        #[arg(long)]
        refresh: bool,
    },
    Run {
        label: String,
        solution: PathBuf,
        #[arg(long)]
        element: Option<String>,
        #[arg(long, default_value_t = 0)]
        timeout: u64,
        #[arg(long)]
        refresh: bool,
    },
}

fn parse_file(file: &Path, source: &Path) -> Result<Vec<JsonCase>> {
    // read_to_string preserva CRLF; Decoder ainda não faz parte deste contrato.
    let text = fs::read_to_string(file)?;
    tio::parse(&text, source)
        .into_iter()
        .map(|case| JsonCase::try_from(case).map_err(Into::into))
        .collect()
}

fn parse_vpl_file(file: &Path, source: &Path) -> Result<Vec<JsonCase>> {
    vpl::parse(&fs::read_to_string(file)?, source)?
        .into_iter()
        .map(|case| {
            let exported = vpl::export(&case);
            let mut json = JsonCase::try_from(case)?;
            json.vpl = Some(exported);
            Ok(json)
        })
        .collect()
}

fn corpus(manifest: &Path, format: &str) -> Result<Envelope> {
    let fixtures: Vec<Fixture> = serde_json::from_slice(&fs::read(manifest)?)?;
    let directory = manifest.parent().unwrap_or(Path::new(".")).canonicalize()?;
    let mut seen = HashSet::new();
    let mut scenarios = Vec::new();
    for fixture in fixtures {
        if !seen.insert(fixture.id.clone()) {
            return Err(format!("ID duplicado: {}", fixture.id).into());
        }
        let file = directory.join(&fixture.file).canonicalize()?;
        if !file.starts_with(&directory) {
            return Err(format!("Caminho fora do corpus: {}", file.display()).into());
        }
        let source = Path::new("fixtures").join(format).join(fixture.file);
        let (cases, error) = if format == "vpl" {
            match parse_vpl_file(&file, &source) {
                Ok(cases) => (cases, None),
                Err(error) => match error.downcast_ref::<vpl::InvalidGrade>() {
                    Some(error) => (
                        Vec::new(),
                        Some(ParseError {
                            r#type: "ValueError".into(),
                            message: error.to_string(),
                        }),
                    ),
                    None => return Err(error),
                },
            }
        } else {
            (parse_file(&file, &source)?, None)
        };
        scenarios.push(Scenario {
            id: fixture.id,
            cases,
            stdout: String::new(),
            stderr: String::new(),
            error,
        });
    }
    Ok(Envelope {
        schema_version: 1,
        scenarios,
    })
}

fn output(value: &impl Serialize) -> Result<()> {
    let mut stdout = io::stdout().lock();
    serde_json::to_writer_pretty(&mut stdout, value)?;
    writeln!(stdout)?;
    Ok(())
}

fn run() -> Result<()> {
    let cli = Cli::try_parse()?;
    let json = cli.json;
    match cli.command {
        Command::ParseTio { file, source } => {
            output(&parse_file(&file, source.as_deref().unwrap_or(&file))?)
        }
        Command::CompatTio { manifest } => output(&corpus(&manifest, "tio")?),
        Command::ParseVpl { file } => output(&parse_vpl_file(&file, &file)?),
        Command::CompatVpl { manifest } => output(&corpus(&manifest, "vpl")?),
        Command::ParseToml { file } => output(&toml_cli::parse(&file)?),
        Command::CompatToml { manifest } => output(&toml_cli::corpus(&manifest)?),
        Command::ParseMarkdown { file } => output(&markdown_cli::parse(&file)?),
        Command::ParseSource { file } => {
            let cases = loader::parse_source(&file, loader::DEFAULT_DIRECTORY_PATTERN)?
                .into_iter()
                .map(JsonCase::try_from)
                .collect::<std::result::Result<Vec<_>, _>>()?;
            output(&cases)
        }
        Command::Discover { file } => {
            let cases = loader::discover(&file, loader::DEFAULT_DIRECTORY_PATTERN)?
                .into_iter()
                .map(|item| {
                    let mut json = JsonCase::try_from(item.case)?;
                    json.index = Some(item.index);
                    Ok(json)
                })
                .collect::<std::result::Result<Vec<_>, serde_json::Error>>()?;
            output(&cases)
        }
        Command::CompatCio { manifest } => output(&markdown_cli::cio_corpus(&manifest)?),
        Command::CompatMarkdown { manifest } => output(&markdown_cli::markdown_corpus(&manifest)?),
        Command::Init { folder } => {
            let repository = Repository::init(&folder)?;
            println!("{}", repository.paths.root_dir.display());
            Ok(())
        }
        Command::Open { folder: None } => {
            println!("{}", current_repository()?.paths.root_dir.display());
            Ok(())
        }
        Command::Open {
            folder: Some(folder),
        } => {
            let repository = Repository::open(&folder).ok_or_else(|| {
                TkoError::new(
                    ErrorKind::NotFound,
                    format!("no repository found: {}", folder.display()),
                )
            })?;
            println!("{}", repository.paths.root_dir.display());
            Ok(())
        }
        Command::Execute {
            timeout,
            command_args,
        } => {
            let mut input = String::new();
            io::stdin().read_to_string(&mut input)?;
            output(&executor::run(
                &command_args,
                &input,
                None,
                Some(std::time::Duration::from_millis(timeout)),
            )?)
        }
        Command::Run {
            solution,
            target,
            timeout,
        } => output_report(
            run_solution(&solution, &target, timeout.unwrap_or(0))?,
            json,
        ),
        Command::Source { command } => match command {
            SourceCommand::List => Ok(source_list()?),
            SourceCommand::Add {
                label,
                uri,
                authoring,
            } => Ok(source_add(&label, &uri, authoring)?),
            SourceCommand::Set {
                label,
                uri,
                authoring,
            } => Ok(source_set(&label, uri.as_deref(), authoring)?),
            SourceCommand::Remove { label } => Ok(source_remove(&label)?),
            SourceCommand::Elements { label, refresh } => Ok(source_elements(&label, refresh)?),
            SourceCommand::Cases { label, refresh } => source_cases(&label, refresh),
            SourceCommand::Select { label, query, fzf } => {
                Ok(source_select(&label, query.as_deref(), fzf)?)
            }
            SourceCommand::Download {
                label,
                element,
                destination,
                refresh,
            } => Ok(source_download(
                &label,
                destination.as_deref(),
                element.as_deref(),
                refresh,
            )?),
            SourceCommand::Run {
                label,
                solution,
                element,
                timeout,
                refresh,
            } => match element {
                Some(element) => {
                    source_run_element(&label, &element, &solution, timeout, refresh, json)
                }
                None => source_run(&label, &solution, timeout, refresh, json),
            },
        },
        Command::Repo { command } => match command {
            RepoCommand::List {
                all,
                downloaded,
                quest,
                refresh,
            } => repo_list(all, downloaded, quest, refresh),
        },
        Command::Task { command } => match command {
            TaskCommand::Show {
                path,
                width,
                height,
                graph_only,
            } => task_show(path.as_deref(), width, height, graph_only, json),
            TaskCommand::Check { targets } => task_check(&targets, json),
        },
        Command::History { command } => match command {
            HistoryCommand::Migrate { reference, dry_run } => {
                history_migrate(&reference, dry_run, json)
            }
            HistoryCommand::MigrateLegacy { dry_run } => history_migrate_legacy(dry_run, json),
        },
    }
}

fn repo_list(all: bool, downloaded: bool, quest: bool, refresh: bool) -> Result<()> {
    let repository = current_repository()?;
    let root = repository.paths.root_dir.clone();
    let config = repository.load_config()?;
    let service = SourceService::new(repository);
    let _ = all;
    for label in config.profile.sources.keys() {
        if quest {
            for quest in service.quests(label, refresh)? {
                println!("{quest}");
            }
            continue;
        }
        for element in service.elements(label, refresh)? {
            if downloaded {
                let local_name = Path::new(&element).file_name().ok_or_else(|| {
                    TkoError::new(ErrorKind::InvalidInput, "invalid element name")
                })?;
                if !root.join(label).join(local_name).is_file() {
                    continue;
                }
            }
            println!("{label}@{element}");
        }
    }
    Ok(())
}

fn task_show(
    path: Option<&Path>,
    width: usize,
    height: usize,
    graph_only: bool,
    json: bool,
) -> Result<()> {
    if graph_only {
        return Err(Box::new(TkoError::new(
            ErrorKind::InvalidInput,
            "--graph-only is not available until the task graph is migrated",
        )));
    }
    let _ = (width, height);
    let folder = path.unwrap_or(Path::new("."));
    let folder = folder.canonicalize().map_err(TkoError::from)?;
    if !folder.is_dir() {
        return Err(Box::new(TkoError::new(
            ErrorKind::InvalidInput,
            format!("task path is not a directory: {}", folder.display()),
        )));
    }
    let files = collect_task_files(&folder)?;
    let languages = task_languages(&folder);
    let cases = loader::discover(&folder, loader::DEFAULT_DIRECTORY_PATTERN)
        .map(|items| items.len())
        .unwrap_or(0);
    let summary = TaskSummary {
        path: folder.display().to_string(),
        files,
        languages,
        cases,
    };
    if json {
        output(&summary)?;
    } else {
        println!("task: {}", summary.path);
        println!("languages: {}", summary.languages.join(", "));
        println!("cases: {}", summary.cases);
        for file in summary.files {
            println!("file: {file}");
        }
    }
    Ok(())
}

fn task_check(targets: &[PathBuf], json: bool) -> Result<()> {
    let targets = if targets.is_empty() {
        vec![PathBuf::from(".")]
    } else {
        targets.to_vec()
    };
    let mut summaries = Vec::new();
    for target in targets {
        let folder = target.canonicalize().map_err(TkoError::from)?;
        if !folder.is_dir() {
            return Err(Box::new(TkoError::new(
                ErrorKind::InvalidInput,
                format!("task path is not a directory: {}", folder.display()),
            )));
        }
        let languages = task_languages(&folder);
        if languages.is_empty() {
            return Err(Box::new(TkoError::new(
                ErrorKind::InvalidInput,
                format!(
                    "no language directories found under {}/src",
                    folder.display()
                ),
            )));
        }
        let cases = loader::discover(&folder, loader::DEFAULT_DIRECTORY_PATTERN)
            .map_err(|error| TkoError::new(ErrorKind::InvalidInput, error.to_string()))?;
        summaries.push(TaskSummary {
            path: folder.display().to_string(),
            files: collect_task_files(&folder)?,
            languages,
            cases: cases.len(),
        });
    }
    if json {
        output(&summaries)?;
    } else {
        for summary in summaries {
            println!(
                "{}: valid ({} languages, {} cases)",
                summary.path,
                summary.languages.len(),
                summary.cases
            );
        }
    }
    Ok(())
}

fn task_languages(folder: &Path) -> Vec<String> {
    let mut languages = fs::read_dir(folder.join("src"))
        .ok()
        .into_iter()
        .flatten()
        .filter_map(std::result::Result::ok)
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect::<Vec<_>>();
    languages.sort();
    languages
}

fn collect_task_files(folder: &Path) -> Result<Vec<String>> {
    let mut files = Vec::new();
    collect_task_files_inner(folder, folder, &mut files)?;
    files.sort();
    Ok(files)
}

fn collect_task_files_inner(root: &Path, folder: &Path, files: &mut Vec<String>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.file_name().is_some_and(|name| {
            name == ".tko" || name == ".git" || name.to_string_lossy().starts_with('.')
        }) {
            continue;
        }
        if path.is_dir() {
            collect_task_files_inner(root, &path, files)?;
        } else if path.is_file() {
            files.push(
                path.strip_prefix(root)
                    .unwrap_or(&path)
                    .display()
                    .to_string(),
            );
        }
    }
    Ok(())
}

#[allow(dead_code)]
fn current_repository() -> std::result::Result<Repository, TkoError> {
    Repository::open(Path::new("."))
        .ok_or_else(|| TkoError::new(ErrorKind::NotFound, NO_REPOSITORY))
}

fn history_migrate(reference: &str, dry_run: bool, json: bool) -> Result<()> {
    let repository = current_repository()?;
    let (legacy, events) = repository.history_paths(reference)?;
    let events_folder = repository.history_events_folder(reference)?;
    let track = repository.track_history_path(reference)?;
    let status = if repository.has_history_events(reference)? {
        "already_migrated"
    } else if !legacy.is_file() && !track.is_file() {
        "not_found"
    } else if dry_run {
        "would_migrate"
    } else {
        if legacy.is_file() {
            repository.migrate_history::<serde_json::Value>(reference)?;
        } else {
            repository.migrate_track_history(reference)?;
        }
        "migrated"
    };
    let report = MigrationReport {
        reference: reference.to_owned(),
        status: status.to_owned(),
        legacy: if legacy.is_file() {
            legacy.display().to_string()
        } else {
            track.display().to_string()
        },
        events: if events_folder.exists() {
            events_folder.display().to_string()
        } else {
            events.display().to_string()
        },
    };
    if json {
        output(&report)?;
    } else {
        println!("history {}: {}", report.status, report.reference);
        println!("legacy: {}", report.legacy);
        println!("events: {}", report.events);
    }
    Ok(())
}

fn history_migrate_legacy(dry_run: bool, json: bool) -> Result<()> {
    let repository = current_repository()?;
    let csv = repository.legacy_history_csv_path();
    let logs = repository.legacy_log_folder();
    let has_legacy = csv.is_file() || logs.is_dir();
    let (status, migrated_events) = if !has_legacy {
        ("not_found", 0)
    } else if dry_run {
        ("would_migrate", 0)
    } else {
        let count = repository.migrate_legacy_history_csv()? + repository.migrate_legacy_logs()?;
        ("migrated", count)
    };
    let report = LegacyMigrationReport {
        status: status.to_owned(),
        history_csv: csv.display().to_string(),
        log_folder: logs.display().to_string(),
        migrated_events,
    };
    if json {
        output(&report)?;
    } else {
        println!("legacy history {}", report.status);
        println!("history.csv: {}", report.history_csv);
        println!("log folder: {}", report.log_folder);
        println!("migrated events: {}", report.migrated_events);
    }
    Ok(())
}

fn source_list() -> std::result::Result<(), TkoError> {
    let repo = current_repository()?;
    let config = repo.load_config()?;
    for (label, source) in config.profile.sources {
        let marker = if label == config.profile.authoring_source {
            "*"
        } else {
            " "
        };
        println!("{marker} {label}\t{:?}\t{}", source.r#type, source.uri);
    }
    Ok(())
}

fn source_add(label: &str, uri: &str, authoring: bool) -> std::result::Result<(), TkoError> {
    let repo = current_repository()?;
    let source = if uri.starts_with("https://github.com/") {
        Source::git(uri)
    } else {
        Source::local(uri, authoring)
    };
    repo.set_source(label, source)?;
    if authoring {
        repo.set_authoring_source(label)?;
    }
    println!("{SOURCE_ADDED}: {label}");
    Ok(())
}

fn source_set(
    label: &str,
    uri: Option<&str>,
    authoring: bool,
) -> std::result::Result<(), TkoError> {
    if uri.is_none() && !authoring {
        return Err(TkoError::new(
            ErrorKind::InvalidInput,
            "specify --uri or --authoring",
        ));
    }
    let repo = current_repository()?;
    if let Some(uri) = uri {
        let source = if uri.starts_with("https://github.com/") {
            Source::git(uri)
        } else {
            Source::local(uri, authoring)
        };
        repo.set_source(label, source)?;
    }
    if authoring {
        repo.set_authoring_source(label)?;
    }
    println!("source updated: {label}");
    Ok(())
}

fn source_remove(label: &str) -> std::result::Result<(), TkoError> {
    let repo = current_repository()?;
    if repo.remove_source(label)? {
        println!("{SOURCE_REMOVED}: {label}");
    } else {
        println!("{SOURCE_NOT_FOUND}: {label}");
    }
    Ok(())
}

fn source_elements(label: &str, refresh: bool) -> std::result::Result<(), TkoError> {
    let repo = current_repository()?;
    let service = SourceService::new(repo);
    for element in service.elements(label, refresh)? {
        println!("{element}");
    }
    Ok(())
}

fn source_cases(label: &str, refresh: bool) -> Result<()> {
    let repo = current_repository()?;
    let service = SourceService::new(repo);
    let cases = service
        .cases(label, refresh)?
        .into_iter()
        .map(JsonCase::try_from)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    output(&cases)
}

fn source_run(label: &str, solution: &Path, timeout: u64, refresh: bool, json: bool) -> Result<()> {
    let repo = current_repository()?;
    let service = SourceService::new(repo.clone());
    let (report, _) =
        application_run::execute_source(&repo, &service, label, solution, None, timeout, refresh)?;
    output_report(report, json)
}

fn source_run_element(
    label: &str,
    element: &str,
    solution: &Path,
    timeout: u64,
    refresh: bool,
    json: bool,
) -> Result<()> {
    let repo = current_repository()?;
    let service = SourceService::new(repo.clone());
    let (report, history) = application_run::execute_source(
        &repo,
        &service,
        label,
        solution,
        Some(element),
        timeout,
        refresh,
    )?;
    output_report(report, json)?;
    if let Some(history) = history {
        eprintln!("{HISTORY_LABEL}: {}", history.display());
    }
    Ok(())
}

fn source_select(
    label: &str,
    query: Option<&str>,
    use_fzf: bool,
) -> std::result::Result<(), TkoError> {
    let repo = current_repository()?;
    let config = repo.load_config()?;
    let source = config.profile.sources.get(label).ok_or_else(|| {
        TkoError::new(ErrorKind::NotFound, format!("{SOURCE_NOT_FOUND}: {label}"))
    })?;
    let resolver = SourceResolver::new(repo.paths.root_dir.clone());
    let elements = resolver.list_elements(source, false)?;
    let selected = if use_fzf {
        FzfSelector.select(&elements)?
    } else {
        filter(&elements, query.unwrap_or("")).into_iter().next()
    };
    if let Some(value) = selected {
        println!("{value}");
    }
    Ok(())
}

fn source_download(
    label: &str,
    destination: Option<&str>,
    element: Option<&str>,
    refresh: bool,
) -> std::result::Result<(), TkoError> {
    let repo = current_repository()?;
    let service = SourceService::new(repo);
    let target = service.materialize(label, element, destination.map(Path::new), refresh)?;
    println!("{}", target.display());
    Ok(())
}

fn run_solution(
    solution: &Path,
    target: &Path,
    timeout_seconds: u64,
) -> std::result::Result<application_run::RunReport, TkoError> {
    let parent = solution.parent().unwrap_or(Path::new("."));
    let settings = LanguagesSettings::load(&parent.join("programming-languages.toml"));
    let mut solver = tko::solver::SolverBuilder::new(vec![solution.to_owned()], settings)
        .map_err(TkoError::from)?;
    solver.prepare().map_err(TkoError::from)?;
    let cases = loader::discover(target, loader::DEFAULT_DIRECTORY_PATTERN)
        .map_err(|error| TkoError::new(ErrorKind::InvalidInput, error.to_string()))?
        .into_iter()
        .map(|item| item.case)
        .collect::<Vec<_>>();
    application_run::execute(
        &solver,
        &cases,
        tko::solver::timeout_seconds(timeout_seconds),
        false,
    )
    .map_err(TkoError::from)
}

fn output_report(report: application_run::RunReport, json: bool) -> Result<()> {
    let code = application_run::exit_code(&report);
    if json {
        output(&report)?;
    } else {
        let mode = if io::stdout().is_terminal() && env::var_os("NO_COLOR").is_none() {
            RenderMode::Color
        } else {
            RenderMode::Plain
        };
        for line in presentation::render_run_report(&report, mode) {
            println!("{line}");
        }
    }
    if code != 0 {
        return Err(Box::new(CliExit(code)));
    }
    Ok(())
}

fn main() -> ExitCode {
    let json_errors = env::args().any(|argument| argument == "--json");
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            if let Some(exit) = error.downcast_ref::<CliExit>() {
                return ExitCode::from(exit.0);
            }
            if let Some(clap_error) = error.downcast_ref::<clap::Error>()
                && matches!(
                    clap_error.kind(),
                    ClapErrorKind::DisplayHelp | ClapErrorKind::DisplayVersion
                )
            {
                print!("{clap_error}");
                return ExitCode::SUCCESS;
            }
            if let Some(error) = error.downcast_ref::<TkoError>() {
                if json_errors {
                    if let Ok(payload) = serde_json::to_string(&error.payload()) {
                        println!("{payload}");
                    }
                } else {
                    eprintln!("tko: {error}");
                }
                return ExitCode::from(error.code());
            }
            if json_errors {
                let payload = TkoError::new(ErrorKind::InvalidInput, error.to_string()).payload();
                if let Ok(serialized) = serde_json::to_string(&payload) {
                    println!("{serialized}");
                }
            } else {
                eprintln!("tko: {error}");
            }
            ExitCode::FAILURE
        }
    }
}
