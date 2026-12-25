//! CLI de validação da migração; não substitui ainda a CLI pública Python.
#[path = "../markdown_cli.rs"]
mod markdown_cli;
mod toml_cli;

use ansi_to_tui::IntoText;
use chrono::Utc;
use clap::error::ErrorKind as ClapErrorKind;
use clap::{Parser, Subcommand, ValueEnum};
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
    application::index::{IndexBuildOptions, build_index},
    application::index_download::download as download_index,
    application::run::{self as application_run, ReportedCase, RunObserver},
    application::{source::SourceService, task::TaskService, workspace::WorkspaceService},
    case::Case,
    catalog::TreeFormat,
    chart,
    config::LanguagesSettings,
    error::{ErrorKind, TkoError},
    executor, loader,
    parser::{tio, vpl},
    preferences, presentation,
    remote::SourceResolver,
    repository::{Repository, Source, SourceType},
    selector::filter,
    styled_text::{RenderMode, StyledText},
};

#[path = "../tui/mod.rs"]
mod tui;
#[path = "../web/mod.rs"]
mod web;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const NO_REPOSITORY: &str = "no TKO repository found in the current directory or its parents";
const SOURCE_NOT_FOUND: &str = "source not found";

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
#[command(name = "rko", version, disable_help_subcommand = true)]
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
    /// Developer diagnostics and migration compatibility tools.
    Debug {
        #[command(subcommand)]
        command: DebugCommand,
    },
    /// Create a repository configuration in a directory.
    Init { folder: PathBuf },
    /// Open the repository task tree in the terminal (TUI).
    Tui { folder: Option<PathBuf> },
    /// Serve the repository task tree in a local browser.
    Web {
        folder: Option<PathBuf>,
        /// Export a standalone HTML file instead of starting the server.
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Local HTTP port. Use 0 to choose an available port.
        #[arg(long, default_value_t = 8765)]
        port: u16,
    },
    /// Execute a solution against test cases and display the results.
    Run {
        solution: PathBuf,
        target: PathBuf,
        timeout: Option<u64>,
        /// Terminal width used by the diff presenter.
        #[arg(short = 'w', long)]
        width: Option<usize>,
        /// Show the diff for every failing case instead of only the first one.
        #[arg(long)]
        all: bool,
        /// Render expected and received output side by side.
        #[arg(long, conflicts_with = "down")]
        side: bool,
        /// Render expected and received output vertically (the default).
        #[arg(long, conflicts_with = "side")]
        down: bool,
    },
    /// Manage configured local and remote sources.
    Source {
        #[command(subcommand)]
        command: SourceCommand,
    },
    /// Synchronize student repositories with their course remote.
    Git {
        #[command(subcommand)]
        command: GitCommand,
    },
    /// List repository sources and manage continuous audit settings.
    Repo {
        #[command(subcommand)]
        command: RepoCommand,
    },
    /// Inspect, download, and validate an activity.
    Task {
        #[command(subcommand)]
        command: TaskCommand,
    },
    /// View and change global terminal preferences.
    Config {
        #[command(subcommand)]
        command: ConfigCommand,
    },
    /// Download activities or synchronize an activity index.
    Build {
        #[command(subcommand)]
        command: BuildCommand,
    },
    /// List, convert, or update expected test outputs.
    Tests {
        #[command(subcommand)]
        command: TestsCommand,
    },
    /// Inspect audit snapshots and browse file versions.
    Tool {
        #[command(subcommand)]
        command: ToolCommand,
    },
}

#[derive(Debug, Subcommand)]
enum DebugCommand {
    /// Capture task files once for audit diagnostics.
    Audit {
        #[command(subcommand)]
        command: DebugAuditCommand,
    },
    /// Inspect or migrate legacy repository history data.
    History {
        #[command(subcommand)]
        command: HistoryCommand,
    },
    /// Run a process with stdin, timeout, and captured JSON output.
    #[command(name = "run-command")]
    Execute {
        timeout: u64,
        #[arg(required = true, trailing_var_arg = true)]
        command_args: Vec<String>,
    },
    /// Parse one TIO file and print its normalized JSON cases.
    ParseTio {
        file: PathBuf,
        #[arg(long)]
        source: Option<PathBuf>,
    },
    /// Run the TIO compatibility fixture corpus and print its JSON report.
    CompatTio { manifest: PathBuf },
    /// Parse one VPL/cases file and print its normalized JSON cases.
    ParseVpl { file: PathBuf },
    /// Run the VPL compatibility fixture corpus and print its JSON report.
    CompatVpl { manifest: PathBuf },
    /// Parse one TOML test file and print its diagnostic report.
    ParseToml { file: PathBuf },
    /// Run the TOML compatibility fixture corpus and print its JSON report.
    CompatToml { manifest: PathBuf },
    /// Extract test cases from one Markdown activity.
    ParseMarkdown { file: PathBuf },
    /// Resolve one test source using the standard loader.
    ParseSource { file: PathBuf },
    /// Discover and deduplicate test cases under one path.
    Discover { file: PathBuf },
    /// Run the CIO compatibility fixture corpus and print its JSON report.
    CompatCio { manifest: PathBuf },
    /// Run the Markdown loader compatibility fixture corpus.
    CompatMarkdown { manifest: PathBuf },
}

#[derive(Debug, Subcommand)]
enum DebugAuditCommand {
    /// Capture changed text files and append an audit event.
    Capture {
        reference: String,
        #[arg(required = true)]
        files: Vec<PathBuf>,
    },
}

#[derive(Debug, Subcommand)]
enum ToolCommand {
    /// Extract all versions from an audit JSONL file.
    Unpack {
        source: PathBuf,
        /// Create this directory for the extracted files.
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Browse consecutive file versions and their diffs.
    Timeline { targets: Vec<PathBuf> },
}

#[derive(Debug, Subcommand)]
enum BuildCommand {
    /// Download activities referenced by a Markdown index.
    Download {
        index: PathBuf,
        paths: Vec<PathBuf>,
        #[arg(long)]
        replace: bool,
    },
    /// Synchronize a Markdown index with local task sources.
    Index {
        index: PathBuf,
        #[arg(long = "from", required = true)]
        sources: Vec<PathBuf>,
        /// Remove local task entries whose README.md no longer exists.
        #[arg(long, short = 'y')]
        yes: bool,
        /// Do not pad task fields to a common width.
        #[arg(long)]
        no_align: bool,
        /// Copy index titles into local task READMEs.
        #[arg(long, conflicts_with = "load")]
        save: bool,
        /// Load local README titles into the index.
        #[arg(long, conflicts_with = "save")]
        load: bool,
    },
}

#[derive(Debug, Subcommand)]
enum TestsCommand {
    /// List test cases without executing a solver.
    List {
        #[arg(required = true)]
        targets: Vec<PathBuf>,
    },
    /// Convert test cases to another supported format.
    Convert {
        #[arg(required = true)]
        origins: Vec<PathBuf>,
        #[arg(long, short)]
        output: Option<PathBuf>,
        #[arg(long, default_value = "@.in @.sol")]
        read_pattern: String,
        #[arg(long, default_value = "@.in @.sol")]
        write_pattern: String,
        #[arg(long, short)]
        unlabel: bool,
        #[arg(long, short)]
        number: bool,
        #[arg(long, short)]
        sort: bool,
    },
    /// Run a solver for TOML cases and optionally update expected outputs.
    UpdateOutputs {
        test_file: PathBuf,
        #[arg(long = "lang", visible_alias = "language", short = 'l')]
        language: String,
        #[arg(long)]
        solver: PathBuf,
        #[arg(long)]
        write: bool,
        /// Maximum runtime for each test, in seconds. Zero disables the timeout.
        #[arg(long)]
        timeout: Option<u64>,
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
    /// Capture versions of files in a local activity.
    Audit {
        #[command(subcommand)]
        command: AuditCommand,
    },
}

#[derive(Debug, Subcommand)]
enum AuditCommand {
    /// Enable continuous snapshots of changed local task files.
    On {
        /// Poll interval in seconds (default 20).
        #[arg(long, value_parser = clap::value_parser!(u64).range(1..))]
        interval: Option<u64>,
    },
    /// Disable continuous snapshots of local task files.
    Off,
    /// Show continuous audit settings.
    Status,
}

#[derive(Debug, Subcommand)]
enum TaskCommand {
    /// Display an activity summary, cases, and optional graph.
    Show {
        path: Option<PathBuf>,
        #[arg(long, short, default_value_t = 100)]
        width: usize,
        #[arg(long, default_value_t = 12)]
        height: usize,
        #[arg(long)]
        graph_only: bool,
        /// History reference in the form source@task.
        #[arg(long)]
        reference: Option<String>,
    },
    /// Download a task element identified as source@element.
    Down {
        pattern: String,
        destination: Option<PathBuf>,
        #[arg(long)]
        refresh: bool,
    },
    /// Validate activity files and report structural problems.
    Check { targets: Vec<PathBuf> },
}

#[derive(Debug, Subcommand)]
enum HistoryCommand {
    /// Migrate one activity's legacy history into the current event format.
    Migrate {
        reference: String,
        #[arg(long)]
        dry_run: bool,
    },
    /// Migrate legacy repository history and daily log files.
    MigrateLegacy {
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Debug, Subcommand)]
enum ConfigCommand {
    /// Show the current global preferences.
    Show,
    /// Set global terminal preferences.
    Set {
        #[arg(long, conflicts_with = "down")]
        side: bool,
        #[arg(long, conflicts_with = "side")]
        down: bool,
        #[arg(long)]
        editor: Option<String>,
        /// Enable images with 1 or disable them with 0.
        #[arg(long, value_parser = ["0", "1"])]
        images: Option<String>,
        #[arg(long, value_parser = clap::value_parser!(u64).range(1..))]
        timeout: Option<u64>,
    },
    /// Reset global preferences.
    Reset {
        #[arg(value_enum)]
        target: ConfigResetTarget,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum ConfigResetTarget {
    Settings,
    Languages,
    Cache,
}

#[derive(Debug, Subcommand)]
enum SourceCommand {
    /// List configured sources and their local or remote locations.
    List,
    /// Add a local path or GitHub index as a source.
    Add {
        label: String,
        uri: String,
        #[arg(long)]
        authoring: bool,
    },
    /// Change a source URI or select the authoring source.
    Set {
        label: String,
        #[arg(long)]
        uri: Option<String>,
        #[arg(long)]
        authoring: bool,
    },
    /// Remove a configured source.
    Remove { label: String },
    /// List files available from a source.
    Elements {
        label: String,
        #[arg(long)]
        refresh: bool,
    },
    /// Parse and list test cases available from a source.
    Cases {
        label: String,
        #[arg(long)]
        refresh: bool,
    },
    /// Search for an element interactively or by query.
    Select {
        label: String,
        query: Option<String>,
        #[arg(long)]
        interactive: bool,
    },
    /// Download a source element to a local folder.
    Download {
        label: String,
        element: Option<String>,
        destination: Option<String>,
        #[arg(long)]
        refresh: bool,
    },
    /// Run a source element against its test cases.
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

#[derive(Debug, Subcommand)]
enum GitCommand {
    /// Save changes, receive course updates, and send saved work.
    Sync,
    /// Delete local changes and untracked files, then restore remote versions.
    ResetToRemote {
        /// Repository folders to reset.
        #[arg(required = true)]
        paths: Vec<PathBuf>,
        /// Number of repositories to reset at once.
        #[arg(long, short = 't', default_value_t = 10)]
        threads: usize,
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
        Command::Debug { command } => match command {
            DebugCommand::Audit { command } => match command {
                DebugAuditCommand::Capture { reference, files } => {
                    let repository = current_repository()?;
                    let service = TaskService::new(WorkspaceService::new(repository.clone()));
                    let folder = service.folder(&reference)?;
                    let files =
                        tko::application::audit::capture(&repository, &reference, &folder, &files)?;
                    if json {
                        output(&serde_json::json!({ "reference": reference, "files": files }))
                    } else {
                        println!("{reference} · {} file(s) captured", files.len());
                        Ok(())
                    }
                }
            },
            DebugCommand::History { command } => match command {
                HistoryCommand::Migrate { reference, dry_run } => {
                    history_migrate(&reference, dry_run, json)
                }
                HistoryCommand::MigrateLegacy { dry_run } => history_migrate_legacy(dry_run, json),
            },
            DebugCommand::Execute {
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
            DebugCommand::ParseTio { file, source } => {
                output(&parse_file(&file, source.as_deref().unwrap_or(&file))?)
            }
            DebugCommand::CompatTio { manifest } => output(&corpus(&manifest, "tio")?),
            DebugCommand::ParseVpl { file } => output(&parse_vpl_file(&file, &file)?),
            DebugCommand::CompatVpl { manifest } => output(&corpus(&manifest, "vpl")?),
            DebugCommand::ParseToml { file } => output(&toml_cli::parse(&file)?),
            DebugCommand::CompatToml { manifest } => output(&toml_cli::corpus(&manifest)?),
            DebugCommand::ParseMarkdown { file } => output(&markdown_cli::parse(&file)?),
            DebugCommand::ParseSource { file } => {
                let cases = loader::parse_source(&file, loader::DEFAULT_DIRECTORY_PATTERN)?
                    .into_iter()
                    .map(JsonCase::try_from)
                    .collect::<std::result::Result<Vec<_>, _>>()?;
                output(&cases)
            }
            DebugCommand::Discover { file } => {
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
            DebugCommand::CompatCio { manifest } => output(&markdown_cli::cio_corpus(&manifest)?),
            DebugCommand::CompatMarkdown { manifest } => {
                output(&markdown_cli::markdown_corpus(&manifest)?)
            }
        },
        Command::Init { folder } => {
            let repository = Repository::init(&folder)?;
            print_styled_lines(vec![presentation::path_result(
                &repository.paths.root_dir.display().to_string(),
            )]);
            Ok(())
        }
        Command::Tui { folder } => {
            let repository = Repository::open(folder.as_deref().unwrap_or(Path::new(".")))
                .ok_or_else(|| TkoError::new(ErrorKind::NotFound, NO_REPOSITORY))?;
            let workspace = WorkspaceService::new(repository.clone()).load(false)?;
            tui::play(&workspace, repository, preferences_store())?;
            Ok(())
        }
        Command::Web {
            folder,
            output: file,
            port,
        } => {
            let repository = Repository::open(folder.as_deref().unwrap_or(Path::new(".")))
                .ok_or_else(|| TkoError::new(ErrorKind::NotFound, NO_REPOSITORY))?;
            let workspace = WorkspaceService::new(repository.clone()).load(false)?;
            let root = &repository.paths.root_dir;
            let name = root
                .file_name()
                .unwrap_or(root.as_os_str())
                .to_string_lossy()
                .into_owned();
            if let Some(file) = file {
                web::export(&workspace, &name, &file)?;
                print_styled_lines(vec![presentation::path_result(
                    &file.canonicalize()?.display().to_string(),
                )]);
            } else {
                web::serve(workspace, repository, name, port, preferences_store())?;
            }
            Ok(())
        }
        Command::Run {
            solution,
            target,
            timeout,
            width,
            all,
            side,
            down,
        } => {
            let (solution, target) = normalize_run_paths(solution, target);
            let global = preferences_store().load().unwrap_or_default();
            let (timeout, side) = effective_run_options(&global, timeout, side, down);
            if !json && io::stdout().is_terminal() {
                let mode = if side {
                    presentation::DiffMode::Side
                } else {
                    presentation::DiffMode::Down
                };
                run_solution_interactive(&solution, &target, timeout, width, mode, all)
            } else {
                output_report(run_solution(&solution, &target, timeout)?, json)
            }
        }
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
            SourceCommand::Select {
                label,
                query,
                interactive,
            } => Ok(source_select(&label, query.as_deref(), interactive)?),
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
        Command::Git { command } => match command {
            GitCommand::Sync => {
                if json {
                    return Err(io::Error::other(
                        "git sync is an interactive command and does not support --json",
                    )
                    .into());
                }
                let root = env::current_dir()?;
                let log_path = git_sync_log_path();
                let stdin = io::stdin();
                let stdout = io::stdout();
                let mut session = tko::application::git::SyncSession::new(
                    &root,
                    stdin.lock(),
                    stdout.lock(),
                    &log_path,
                )?;
                let _outcome = session.run()?;
                Ok(())
            }
            GitCommand::ResetToRemote { paths, threads } => {
                if threads == 0 {
                    return Err(io::Error::other("--threads must be greater than zero").into());
                }
                let results = tko::application::git::reset_many(&paths, threads);
                let failed = results.iter().any(|result| !result.success);
                if json {
                    output(&serde_json::json!({
                        "results": results.iter().map(|result| serde_json::json!({
                            "path": result.path,
                            "success": result.success,
                            "message": result.message,
                        })).collect::<Vec<_>>(),
                    }))?;
                } else {
                    println!(
                        "Resetting {} repository folder(s) with {threads} worker(s).",
                        results.len()
                    );
                    for result in &results {
                        let label = if result.success { "OK" } else { "ERROR" };
                        println!("{}: [{label}] {}", result.path.display(), result.message);
                    }
                }
                if failed {
                    Err(Box::new(CliExit(1)))
                } else {
                    Ok(())
                }
            }
        },
        Command::Repo { command } => match command {
            RepoCommand::List {
                all,
                downloaded,
                quest,
                refresh,
            } => repo_list(all, downloaded, quest, refresh),
            RepoCommand::Audit { command } => match command {
                AuditCommand::On { interval } => {
                    let repository = current_repository()?;
                    let mut config = repository.load_config()?;
                    config.profile.audit.enabled = true;
                    if let Some(interval) = interval {
                        config.profile.audit.interval_seconds = Some(interval);
                    }
                    repository.save_config(&config)?;
                    println!(
                        "Continuous audit enabled ({}s)",
                        config.profile.audit.interval_seconds.unwrap_or(20)
                    );
                    Ok(())
                }
                AuditCommand::Off => {
                    let repository = current_repository()?;
                    let mut config = repository.load_config()?;
                    config.profile.audit.enabled = false;
                    repository.save_config(&config)?;
                    println!("Continuous audit disabled");
                    Ok(())
                }
                AuditCommand::Status => {
                    let repository = current_repository()?;
                    let config = repository.load_config()?;
                    let status = if config.profile.audit.enabled {
                        "enabled"
                    } else {
                        "disabled"
                    };
                    let interval = config.profile.audit.interval_seconds.unwrap_or(20);
                    if json {
                        output(
                            &serde_json::json!({ "enabled": config.profile.audit.enabled, "interval_seconds": interval }),
                        )
                    } else {
                        println!("Continuous audit: {status} ({}s)", interval);
                        Ok(())
                    }
                }
            },
        },
        Command::Task { command } => match command {
            TaskCommand::Show {
                path,
                width,
                height,
                graph_only,
                reference,
            } => task_show(
                path.as_deref(),
                Some(width),
                height,
                graph_only,
                reference.as_deref(),
                json,
            ),
            TaskCommand::Down {
                pattern,
                destination,
                refresh,
            } => task_down(&pattern, destination.as_deref(), refresh),
            TaskCommand::Check { targets } => task_check(&targets, json),
        },
        Command::Tool {
            command:
                ToolCommand::Unpack {
                    source,
                    output: destination,
                },
        } => {
            let (directory, files) =
                tko::application::audit::unpack(&source, destination.as_deref())?;
            if json {
                output(&serde_json::json!({ "directory": directory, "files": files }))
            } else {
                println!("{}", directory.display());
                Ok(())
            }
        }
        Command::Tool {
            command: ToolCommand::Timeline { mut targets },
        } => {
            if targets.is_empty() {
                let repository = current_repository()?;
                targets.extend([
                    repository.paths.history_folder(),
                    repository.paths.audit_folder(),
                ]);
            }
            let timeline = tko::application::audit::timeline(&targets)?;
            tui::picker::pick(
                "Versions",
                &timeline.labels(),
                "",
                Some(&mut |index, width, mode| {
                    let mode = match mode {
                        tui::picker::PreviewMode::Diff => {
                            tko::application::audit::PreviewMode::Diff
                        }
                        tui::picker::PreviewMode::Full => {
                            tko::application::audit::PreviewMode::Full
                        }
                    };
                    let text = timeline.preview(index, width, mode)?;
                    text.into_text().map_err(io::Error::other)
                }),
            )?;
            Ok(())
        }
        Command::Config { command } => match command {
            ConfigCommand::Show => config_show(json),
            ConfigCommand::Set {
                side,
                down,
                editor,
                images,
                timeout,
            } => config_set(side, down, editor, images, timeout, json),
            ConfigCommand::Reset { target } => config_reset(target),
        },
        Command::Build { command } => match command {
            BuildCommand::Download {
                index,
                paths,
                replace,
            } => {
                let root = index
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .unwrap_or(Path::new("."));
                let resolver = SourceResolver::new(root.to_owned());
                let count = download_index(&index, &paths, replace, &resolver)?;
                if json {
                    output(&count)?;
                } else {
                    println!("Downloaded {count} activities");
                }
                Ok(())
            }
            BuildCommand::Index {
                index,
                sources,
                yes,
                no_align,
                save,
                load,
            } => build_index_command(&index, &sources, yes, !no_align, save, load, json),
        },
        Command::Tests { command } => match command {
            TestsCommand::List { targets } => tests_list_command(&targets, json),
            TestsCommand::Convert {
                origins,
                output: target,
                read_pattern,
                write_pattern,
                unlabel,
                number,
                sort,
            } => tests_convert_command(
                &origins,
                target.as_deref(),
                &tko::application::test_cases::ConvertOptions {
                    read_pattern,
                    write_pattern,
                    sort_by_input_length: sort,
                    unlabel,
                    number,
                },
                json,
            ),
            TestsCommand::UpdateOutputs {
                test_file,
                language,
                solver,
                write,
                timeout,
            } => tests_update_outputs_command(&test_file, &solver, &language, timeout, write, json),
        },
    }
}

fn tests_list_command(targets: &[PathBuf], json: bool) -> Result<()> {
    let mut result = Vec::new();
    for target in targets {
        let cases = tko::application::test_cases::list(target)?;
        if json {
            result.push(serde_json::json!({
                "target": target,
                "cases": cases.iter().map(|item| serde_json::json!({
                    "index": item.index,
                    "name": item.case.name,
                    "source": item.case.source,
                    "input": item.case.input,
                    "expected": item.case.expected,
                })).collect::<Vec<_>>(),
            }));
        } else {
            println!("{}: {} test(s)", target.display(), cases.len());
            for item in cases {
                let label = if item.case.name.is_empty() {
                    item.index.to_string()
                } else {
                    item.case.name
                };
                println!("  {label} ({})", item.case.source.display());
            }
        }
    }
    if json {
        output(&result)?;
    }
    Ok(())
}

fn tests_convert_command(
    origins: &[PathBuf],
    target: Option<&Path>,
    options: &tko::application::test_cases::ConvertOptions,
    json: bool,
) -> Result<()> {
    let content = tko::application::test_cases::convert(origins, target, options)?;
    if let Some(content) = content {
        if json {
            output(&serde_json::json!({"content": content}))?;
        } else {
            print!("{content}");
        }
    } else if json {
        output(&serde_json::json!({"output": target, "written": true}))?;
    } else if let Some(target) = target {
        println!("Converted tests to {}", target.display());
    }
    Ok(())
}

fn tests_update_outputs_command(
    test_file: &Path,
    solver: &Path,
    language: &str,
    timeout: Option<u64>,
    write: bool,
    json: bool,
) -> Result<()> {
    let preferences = preferences_store().load().unwrap_or_default();
    let timeout = timeout.unwrap_or(preferences.timeout);
    let settings = LanguagesSettings::load(&preferences_store().languages_path());
    let report = tko::application::test_cases::update_outputs(
        test_file, solver, language, timeout, write, settings,
    )?;
    if json {
        output(&report)?;
    } else if report.changes.is_empty() {
        println!("All outputs already match.");
    } else {
        for change in &report.changes {
            println!("Changed: {}", change.label);
            println!("  old: {:?}", change.old);
            println!("  new: {:?}", change.new);
        }
        if report.written {
            println!(
                "Updated {} output(s) in {}.",
                report.changes.len(),
                test_file.display()
            );
        } else {
            println!("Preview only. Rerun with --write to save these outputs.");
        }
    }
    Ok(())
}

fn build_index_command(
    index: &Path,
    sources: &[PathBuf],
    yes: bool,
    align: bool,
    save_titles: bool,
    load_titles: bool,
    json: bool,
) -> Result<()> {
    let remove_missing = if yes {
        true
    } else if io::stdin().is_terminal() {
        let root = index.parent().unwrap_or(Path::new("."));
        let missing = fs::read_to_string(index)
            .ok()
            .map(|text| tko::index::IndexDocument::parse(&text).missing_local_tasks(root))
            .unwrap_or(0);
        if missing == 0 {
            false
        } else {
            eprint!(
                "Remove {missing} invalid local task entr{}? [y/N] ",
                if missing == 1 { "y" } else { "ies" }
            );
            io::stderr().flush()?;
            let mut answer = String::new();
            io::stdin().read_line(&mut answer)?;
            matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes")
        }
    } else {
        false
    };
    let report = build_index(&IndexBuildOptions {
        index: index.to_owned(),
        sources: sources.to_vec(),
        remove_missing,
        align,
        save_titles,
        load_titles,
    })?;
    if json {
        output(&report)?;
    } else {
        println!(
            "build index: added {}, removed {}, title changes {}, changed {}",
            report.added, report.removed, report.title_changes, report.changed
        );
    }
    Ok(())
}

fn config_show(json: bool) -> Result<()> {
    let repository = current_repository()?;
    let config = repository.load_config()?;
    if json {
        output(&config)?;
    } else {
        print!("{}", toml::to_string_pretty(&config)?);
    }
    Ok(())
}

fn preferences_store() -> preferences::PreferencesStore {
    if let Some(directory) = std::env::var_os("TKO_CONFIG_DIR") {
        return preferences::PreferencesStore::new(directory);
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    preferences::PreferencesStore::new(base.join("tko"))
}

fn git_sync_log_path() -> PathBuf {
    preferences_store()
        .path()
        .parent()
        .unwrap_or(Path::new("."))
        .join("git-sync")
        .join("logs")
        .join(format!("{}.log", Utc::now().format("%Y-%m-%d_%H-%M-%S_%f")))
}

fn effective_run_options(
    global: &preferences::Preferences,
    timeout: Option<u64>,
    side: bool,
    down: bool,
) -> (u64, bool) {
    let effective_timeout = timeout.unwrap_or(global.timeout);
    let effective_side = if side || down {
        side
    } else {
        global.diff_mode == preferences::GlobalDiffMode::Side
    };
    (effective_timeout, effective_side)
}

fn config_set(
    side: bool,
    down: bool,
    editor: Option<String>,
    images: Option<String>,
    timeout: Option<u64>,
    json: bool,
) -> Result<()> {
    let store = preferences_store();
    let mut values = store.load()?;
    if side {
        values.diff_mode = preferences::GlobalDiffMode::Side;
    } else if down {
        values.diff_mode = preferences::GlobalDiffMode::Down;
    }
    if let Some(editor) = editor {
        values.editor = editor;
    }
    if let Some(images) = images {
        values.images = images == "1";
    }
    if let Some(timeout) = timeout {
        values.timeout = timeout;
    }
    store.save(&values)?;
    if json {
        output(&values)
    } else {
        println!("global preferences saved: {}", store.path().display());
        Ok(())
    }
}

fn config_reset(target: ConfigResetTarget) -> Result<()> {
    let store = preferences_store();
    match target {
        ConfigResetTarget::Settings => {
            let values = store.reset()?;
            println!("global preferences reset: {}", store.path().display());
            if values.timeout == 0 {
                return Err(Box::new(TkoError::new(
                    ErrorKind::Configuration,
                    "invalid default timeout",
                )));
            }
        }
        ConfigResetTarget::Languages => {
            store.reset_languages()?;
            println!(
                "global language settings reset: {}",
                store.languages_path().display()
            );
        }
        ConfigResetTarget::Cache => {
            store.reset_cache()?;
            println!("global cache reset: {}", store.cache_dir().display());
        }
    }
    Ok(())
}

fn normalize_run_paths(solution: PathBuf, target: PathBuf) -> (PathBuf, PathBuf) {
    if is_case_path(&solution) && !is_case_path(&target) {
        (target, solution)
    } else {
        (solution, target)
    }
}

fn is_case_path(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|extension| extension.to_str()),
        Some("tio" | "vpl" | "cases" | "toml")
    )
}

fn repo_list(_all: bool, downloaded: bool, quest: bool, refresh: bool) -> Result<()> {
    let repository = current_repository()?;
    let catalogs = WorkspaceService::new(repository).load(refresh)?.catalogs;
    let format = TreeFormat {
        width: 100,
        full_key: !quest,
        quest_keys: !quest,
        ..TreeFormat::default()
    };
    print_styled_lines(format.list(&catalogs, quest, downloaded));
    Ok(())
}

fn task_show(
    path: Option<&Path>,
    width: Option<usize>,
    height: usize,
    graph_only: bool,
    reference: Option<&str>,
    json: bool,
) -> Result<()> {
    let folder = path.unwrap_or(Path::new("."));
    let folder = folder.canonicalize().map_err(TkoError::from)?;
    if !folder.is_dir() {
        return Err(Box::new(TkoError::new(
            ErrorKind::InvalidInput,
            format!("task path is not a directory: {}", folder.display()),
        )));
    }
    if graph_only {
        let inferred_reference = reference.map(str::to_owned).or_else(|| {
            current_repository()
                .ok()
                .and_then(|repo| infer_local_reference(&repo, &folder).ok().flatten())
        });
        if let Some(reference) = inferred_reference {
            let repository = current_repository()?;
            let events = repository.load_history_events(&reference)?;
            let legacy_events = repository.load_legacy_log_events()?;
            let graph = chart::task_history_graph(&reference, &legacy_events, &events);
            if json {
                let elapsed_points = chart::execution_history_elapsed_points(&events);
                return output(&serde_json::json!({
                    "reference": reference,
                    "metric": "execution_percent",
                    "points": graph.progress.iter().skip(1).map(|(execution, percent)| serde_json::json!({
                        "execution": execution,
                        "percent": percent,
                    })).collect::<Vec<_>>(),
                    "elapsed_percent": elapsed_points.iter().map(|(execution, percent)| serde_json::json!({
                        "execution": execution,
                        "percent": percent,
                    })).collect::<Vec<_>>(),
                    "active_time_percent": graph.elapsed_percent.iter().skip(1).map(|(execution, percent)| serde_json::json!({
                        "execution": execution,
                        "percent": percent,
                    })).collect::<Vec<_>>(),
                    "lines_percent": graph.lines_percent.iter().skip(1).map(|(execution, percent)| serde_json::json!({
                        "execution": execution,
                        "percent": percent,
                    })).collect::<Vec<_>>(),
                    "summary": {
                        "total_percent": graph.actual_rate,
                        "elapsed_minutes": graph.total_elapsed_minutes,
                        "max_lines": graph.max_lines,
                        "versions": graph.versions,
                    },
                }));
            }
            if graph.progress.len() <= 1 {
                print_styled_lines(vec![presentation::task_history_graph_header(&reference)]);
                print_styled_lines(vec![presentation::task_history_graph_empty()]);
                return Ok(());
            }
            print_styled_lines(vec![presentation::task_history_graph_header(&reference)]);
            print_styled_lines(vec![presentation::task_history_graph_summary(
                graph.actual_rate,
                graph.total_elapsed_minutes,
                graph.max_lines,
                graph.versions,
            )]);
            print_styled_lines(vec![presentation::task_history_graph_legend()]);
            print_styled_lines(
                chart::TerminalChart::new(
                    width.unwrap_or(100),
                    height.saturating_sub(1),
                    graph.series(false),
                    0.0,
                    Some(100.0),
                )
                .render(),
            );
            return Ok(());
        }
        if json {
            return output(&task_graph_data(&folder)?);
        }
        let cases = loader::discover(&folder, loader::DEFAULT_DIRECTORY_PATTERN)
            .map_err(|error| TkoError::new(ErrorKind::InvalidInput, error.to_string()))?;
        let points = cases
            .iter()
            .map(|item| (item.index as f64, item.case.expected.lines().count() as f64))
            .collect::<Vec<_>>();
        let maximum = points.iter().map(|(_, value)| *value).fold(1.0, f64::max);
        print_styled_lines(vec![presentation::task_graph_header(
            &folder.display().to_string(),
        )]);
        print_styled_lines(
            chart::TerminalChart::new(
                width.unwrap_or(100),
                height,
                vec![chart::Series::new(points, "m")],
                0.0,
                Some(maximum),
            )
            .render(),
        );
        return Ok(());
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
        print_styled_lines(presentation::task_summary(
            &summary.path,
            &summary.languages,
            summary.cases,
            &summary.files,
        ));
    }
    Ok(())
}

fn infer_local_reference(repository: &Repository, folder: &Path) -> io::Result<Option<String>> {
    let config = repository.load_config()?;
    let folder = folder.canonicalize()?;
    for (label, source) in config.profile.sources {
        if source.r#type != SourceType::Local {
            continue;
        }
        let source_path = repository.paths.root_dir.join(source.uri);
        let Ok(source_path) = source_path.canonicalize() else {
            continue;
        };
        if !source_path.is_dir() {
            continue;
        }
        let Ok(relative) = folder.strip_prefix(&source_path) else {
            continue;
        };
        if relative.as_os_str().is_empty() {
            continue;
        }
        return Ok(Some(format!("{label}@{}", relative.display())));
    }
    Ok(None)
}

fn task_graph_data(folder: &Path) -> Result<serde_json::Value> {
    let cases = loader::discover(folder, loader::DEFAULT_DIRECTORY_PATTERN)
        .map_err(|error| TkoError::new(ErrorKind::InvalidInput, error.to_string()))?;
    Ok(serde_json::json!({
        "path": folder.display().to_string(),
        "metric": "expected_lines",
        "points": cases.iter().map(|item| serde_json::json!({
            "case": item.index,
            "value": item.case.expected.lines().count(),
        })).collect::<Vec<_>>(),
    }))
}

fn task_down(pattern: &str, destination: Option<&Path>, refresh: bool) -> Result<()> {
    let (label, element) = pattern.split_once('@').ok_or_else(|| {
        TkoError::new(
            ErrorKind::InvalidInput,
            "task key must have the form source@element",
        )
    })?;
    if label.is_empty() || element.is_empty() {
        return Err(Box::new(TkoError::new(
            ErrorKind::InvalidInput,
            "task key must have the form source@element",
        )));
    }
    let repository = current_repository()?;
    if destination.is_none() {
        let tasks = TaskService::new(WorkspaceService::new(repository.clone()));
        let workspace = tasks.workspace.load(refresh)?;
        if workspace.task(pattern).is_ok() {
            let path = tasks.download(pattern, false)?;
            print_styled_lines(vec![presentation::source_downloaded(
                &path.display().to_string(),
            )]);
            return Ok(());
        }
    }
    let service = SourceService::new(repository);
    let path = service.materialize(label, Some(element), destination, refresh)?;
    print_styled_lines(vec![presentation::source_downloaded(
        &path.display().to_string(),
    )]);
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
            print_styled_lines(vec![presentation::task_check(
                &summary.path,
                summary.languages.len(),
                summary.cases,
            )]);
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
        events: if events.exists() || !events_folder.exists() {
            events.display().to_string()
        } else {
            events_folder.display().to_string()
        },
    };
    if json {
        output(&report)?;
    } else {
        print_styled_lines(presentation::history_migration(
            &report.status,
            &report.reference,
            &report.legacy,
            &report.events,
        ));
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
        print_styled_lines(presentation::legacy_history_migration(
            &report.status,
            &report.history_csv,
            &report.log_folder,
            report.migrated_events,
        ));
    }
    Ok(())
}

fn source_list() -> std::result::Result<(), TkoError> {
    let repo = current_repository()?;
    let config = repo.load_config()?;
    let rows = config
        .profile
        .sources
        .iter()
        .map(|(label, source)| presentation::SourceRow {
            label: if *label == config.profile.authoring_source {
                format!("* {label}")
            } else {
                label.clone()
            },
            context: match source.r#type {
                SourceType::Git => "git".to_owned(),
                SourceType::Local if source.writeable => "managed".to_owned(),
                SourceType::Local => "local".to_owned(),
            },
            uri: source.uri.clone(),
            authoring: *label == config.profile.authoring_source,
        })
        .collect::<Vec<_>>();
    print_styled_lines(presentation::source_list(
        &repo.paths.config_file().display().to_string(),
        &rows,
    ));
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
    print_styled_lines(vec![presentation::source_added(label)]);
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
    print_styled_lines(vec![presentation::source_updated(label)]);
    Ok(())
}

fn source_remove(label: &str) -> std::result::Result<(), TkoError> {
    let repo = current_repository()?;
    if repo.remove_source(label)? {
        print_styled_lines(vec![presentation::source_removed(label)]);
    } else {
        print_styled_lines(vec![presentation::source_not_found(label)]);
    }
    Ok(())
}

fn print_styled_lines(lines: Vec<StyledText>) {
    let mode = if io::stdout().is_terminal() && env::var_os("NO_COLOR").is_none() {
        RenderMode::Color
    } else {
        RenderMode::Plain
    };
    for line in presentation::render_lines(&lines, mode) {
        println!("{line}");
    }
}

fn source_elements(label: &str, refresh: bool) -> std::result::Result<(), TkoError> {
    let repo = current_repository()?;
    let service = SourceService::new(repo);
    let elements = service.elements(label, refresh)?;
    print_styled_lines(presentation::source_elements(&elements));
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
    let settings = language_settings(solution);
    let (report, _) = application_run::execute_source_with_runner_and_settings(
        &repo,
        &service,
        label,
        solution,
        None,
        timeout,
        refresh,
        executor::SystemRunner,
        settings,
    )?;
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
    let settings = language_settings(solution);
    let (report, history) = application_run::execute_source_with_runner_and_settings(
        &repo,
        &service,
        label,
        solution,
        Some(element),
        timeout,
        refresh,
        executor::SystemRunner,
        settings,
    )?;
    output_report(report, json)?;
    if let Some(history) = history {
        eprintln!(
            "{}",
            presentation::history_saved(&history.display().to_string()).plain_text()
        );
    }
    Ok(())
}

fn source_select(
    label: &str,
    query: Option<&str>,
    interactive: bool,
) -> std::result::Result<(), TkoError> {
    let repo = current_repository()?;
    let config = repo.load_config()?;
    let source = config.profile.sources.get(label).ok_or_else(|| {
        TkoError::new(ErrorKind::NotFound, format!("{SOURCE_NOT_FOUND}: {label}"))
    })?;
    let resolver = SourceResolver::new(repo.paths.root_dir.clone());
    let elements = resolver.list_elements(source, false)?;
    let selected = if interactive {
        tui::picker::pick("Tasks", &elements, query.unwrap_or(""), None)?
            .map(|index| elements[index].clone())
    } else {
        filter(&elements, query.unwrap_or("")).into_iter().next()
    };
    if let Some(value) = selected {
        print_styled_lines(vec![presentation::source_selected(&value)]);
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
    print_styled_lines(vec![presentation::source_downloaded(
        &target.display().to_string(),
    )]);
    Ok(())
}

fn language_settings(solution: &Path) -> LanguagesSettings {
    let parent = solution.parent().unwrap_or(Path::new("."));
    LanguagesSettings::load_with_fallback(
        &preferences_store().languages_path(),
        &parent.join("programming-languages.toml"),
    )
}

fn run_solution(
    solution: &Path,
    target: &Path,
    timeout_seconds: u64,
) -> std::result::Result<application_run::RunReport, TkoError> {
    let mut observer = NoopRunObserver;
    run_solution_with_observer(solution, target, timeout_seconds, &mut observer)
}

fn run_solution_with_observer<O: RunObserver>(
    solution: &Path,
    target: &Path,
    timeout_seconds: u64,
    observer: &mut O,
) -> std::result::Result<application_run::RunReport, TkoError> {
    let settings = language_settings(solution);
    let mut solver = tko::solver::SolverBuilder::new(vec![solution.to_owned()], settings)
        .map_err(TkoError::from)?;
    solver.prepare().map_err(TkoError::from)?;
    let cases = if target.is_file() {
        loader::parse_source(target, loader::DEFAULT_DIRECTORY_PATTERN)
            .map_err(|error| TkoError::new(ErrorKind::InvalidInput, error.to_string()))?
    } else {
        loader::discover(target, loader::DEFAULT_DIRECTORY_PATTERN)
            .map_err(|error| TkoError::new(ErrorKind::InvalidInput, error.to_string()))?
            .into_iter()
            .map(|item| item.case)
            .collect()
    };
    application_run::execute_with_observer(
        &solver,
        &cases,
        tko::solver::timeout_seconds(timeout_seconds),
        false,
        observer,
    )
    .map_err(TkoError::from)
}

struct NoopRunObserver;

impl RunObserver for NoopRunObserver {}

struct TerminalProgressObserver {
    mode: RenderMode,
    width: usize,
    diff_mode: presentation::DiffMode,
    show_all: bool,
    diffs: Vec<(Case, ReportedCase)>,
}

impl TerminalProgressObserver {
    fn new(
        mode: RenderMode,
        width: usize,
        diff_mode: presentation::DiffMode,
        show_all: bool,
    ) -> Self {
        Self {
            mode,
            width,
            diff_mode,
            show_all,
            diffs: Vec::new(),
        }
    }

    fn print_diffs(&self) {
        let count = if self.show_all {
            self.diffs.len()
        } else {
            self.diffs.len().min(1)
        };
        for (input, case) in self.diffs.iter().take(count) {
            for line in
                presentation::output_diff_with_mode_width(input, case, self.diff_mode, self.width)
            {
                let rendered = presentation::render_lines(&[line], self.mode);
                println!("  {}", rendered[0]);
            }
        }
    }
}

impl RunObserver for TerminalProgressObserver {
    fn compilation_failed(&mut self, message: &str) {
        let mut presenter = presentation::ProgressPresenter::new();
        RunObserver::compilation_failed(&mut presenter, message);
        for rendered in presentation::render_lines(presenter.lines(), self.mode) {
            println!("{rendered}");
        }
    }

    fn case_finished(&mut self, _case: &ReportedCase) {}

    fn case_finished_with_input(&mut self, input: &Case, case: &ReportedCase) {
        self.case_finished(case);
        if case.execution.status == tko::executor::CaseStatus::WrongOutput {
            self.diffs.push((input.clone(), case.clone()));
        }
    }
}

fn run_solution_interactive(
    solution: &Path,
    target: &Path,
    timeout_seconds: u64,
    width: Option<usize>,
    diff_mode: presentation::DiffMode,
    show_all: bool,
) -> Result<()> {
    let mode = if env::var_os("NO_COLOR").is_none() {
        RenderMode::Color
    } else {
        RenderMode::Plain
    };
    let width = if let Some(width) = width {
        width
    } else {
        env::var("COLUMNS")
            .ok()
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(80)
    };
    let heading = presentation::run_heading(width);
    println!("{}", presentation::render_lines(&[heading], mode)[0]);
    let mut observer = TerminalProgressObserver::new(mode, width, diff_mode, show_all);
    let report = run_solution_with_observer(solution, target, timeout_seconds, &mut observer)?;
    let summary = presentation::run_summary(solution, target, &report);
    println!(
        "{}",
        presentation::render_lines(std::slice::from_ref(&summary), mode)[0]
    );
    for (index, case) in report.cases.iter().enumerate() {
        let line = presentation::case_detail(index, case);
        println!(
            "{}",
            presentation::render_lines(std::slice::from_ref(&line), mode)[0]
        );
    }
    observer.print_diffs();
    let code = application_run::exit_code(&report);
    if code != 0 {
        return Err(Box::new(CliExit(code)));
    }
    Ok(())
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
                    eprintln!("rko: {error}");
                }
                return ExitCode::from(error.code());
            }
            if json_errors {
                let payload = TkoError::new(ErrorKind::InvalidInput, error.to_string()).payload();
                if let Ok(serialized) = serde_json::to_string(&payload) {
                    println!("{serialized}");
                }
            } else {
                eprintln!("rko: {error}");
            }
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{effective_run_options, preferences};

    #[test]
    fn explicit_run_options_override_global_preferences() {
        let global = preferences::Preferences {
            diff_mode: preferences::GlobalDiffMode::Side,
            timeout: 9,
            ..preferences::Preferences::default()
        };
        assert_eq!(
            effective_run_options(&global, None, false, false),
            (9, true)
        );
        assert_eq!(
            effective_run_options(&global, Some(3), false, true),
            (3, false)
        );
        assert_eq!(
            effective_run_options(&global, Some(4), true, false),
            (4, true)
        );
    }
}
