//! Task activation and the interactive test results view.
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender, TryRecvError},
};
use tko::{
    application::{
        run::{ReportedCase, RunObserver, RunReport},
        task::TaskService,
        workspace::WorkspaceService,
    },
    catalog::{CatalogTask, EvalMode},
    config::LanguagesSettings,
    executor::{CaseStatus, SystemRunner},
    presentation::{self, DiffMode},
    repository::Repository,
    solver::SolverBuilder,
};

pub(super) enum Activation {
    Created(PathBuf),
    Preview,
    Tester(Tester),
}

enum Update {
    Case(tko::case::Case, ReportedCase),
    Finished(Result<RunReport, String>),
}

struct Observer(Sender<Update>);

impl RunObserver for Observer {
    fn case_finished_with_input(&mut self, input: &tko::case::Case, case: &ReportedCase) {
        let _ = self.0.send(Update::Case(input.clone(), case.clone()));
    }
}

pub(super) struct Tester {
    reference: String,
    solution: PathBuf,
    folder: PathBuf,
    report: RunReport,
    selected: usize,
    cases: Vec<tko::case::Case>,
    settings: LanguagesSettings,
    timeout: u64,
    locked: Option<usize>,
    run_case_index: Option<usize>,
    worker: Option<Receiver<Update>>,
    error: Option<String>,
    scroll: u16,
    diff_mode: DiffMode,
}

fn language(repository: &Repository) -> io::Result<String> {
    let text = fs::read_to_string(repository.paths.config_file())?;
    let config: toml::Value = toml::from_str(&text).map_err(io::Error::other)?;
    Ok(config
        .get("profile")
        .and_then(|v| v.get("language"))
        .and_then(toml::Value::as_str)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            config
                .get("preferences")
                .and_then(|v| v.get("lang"))
                .and_then(toml::Value::as_str)
        })
        .unwrap_or("")
        .to_owned())
}

fn solution(folder: &Path, lang: &str) -> Option<PathBuf> {
    if lang.is_empty() || !lang.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    for dir in [
        folder.to_owned(),
        folder.join(lang),
        folder.join("src").join(lang),
    ] {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        let mut files: Vec<_> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.is_file() && p.extension().and_then(|s| s.to_str()) == Some(lang))
            .collect();
        files.sort_by_key(|file| {
            (
                file.file_stem().is_none_or(|stem| stem != "draft"),
                file.clone(),
            )
        });
        if let Some(file) = files.into_iter().next() {
            return Some(file);
        }
    }
    None
}

fn create_draft(folder: &Path, lang: &str, settings: &LanguagesSettings) -> io::Result<PathBuf> {
    let setup = settings
        .get(lang)
        .ok_or_else(|| io::Error::other("Select a supported language first."))?;
    if !lang.chars().all(|c| c.is_ascii_alphanumeric()) || lang.is_empty() {
        return Err(io::Error::other("Invalid language extension."));
    }
    let directory = folder.join("src").join(lang);
    fs::create_dir_all(&directory)?;
    let path = directory.join(format!("draft.{lang}"));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    file.write_all(setup.draft.as_bytes())?;
    Ok(path)
}

pub(super) fn activate(
    repository: &Repository,
    task: &CatalogTask,
    global_languages: &Path,
    timeout: u64,
    diff_mode: DiffMode,
) -> Result<Activation, Box<dyn std::error::Error>> {
    let reference = format!("{}@{}", task.source, task.key);
    let service = TaskService::new(WorkspaceService::new(repository.clone()));
    let folder = service.resolve_folder(task)?;
    let folder = if task.external && !folder.join("README.md").is_file() {
        service.download(&reference, false)?
    } else {
        folder
    };
    if task.evaluation == EvalMode::None {
        return Ok(Activation::Preview);
    }
    let lang = language(repository)?;
    let settings = LanguagesSettings::load_with_fallback(
        global_languages,
        &folder.join("programming-languages.toml"),
    );
    let Some(solution) = solution(&folder, &lang) else {
        return Ok(Activation::Created(create_draft(
            &folder, &lang, &settings,
        )?));
    };
    let cases: Vec<_> = tko::loader::discover(&folder, tko::loader::DEFAULT_DIRECTORY_PATTERN)
        .map_err(|error| io::Error::other(error.to_string()))?
        .into_iter()
        .map(|item| item.case)
        .collect();
    let total = cases.len();
    let mut tester = Tester {
        reference,
        solution,
        folder,
        cases,
        settings,
        timeout,
        locked: None,
        run_case_index: None,
        worker: None,
        error: None,
        scroll: 0,
        diff_mode,
        report: RunReport {
            total,
            passed: 0,
            percent: 0,
            untested: 0,
            compile_error: None,
            cases: Vec::new(),
        },
        selected: 0,
    };
    if !tester.cases.is_empty() {
        tester.start(repository)?;
    }
    Ok(Activation::Tester(tester))
}

#[cfg(unix)]
static FREE_INTERRUPTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

// Ctrl+C reaches the entire foreground process group. Catch it in the
// parent while the child runs. exec restores caught signals to default.
#[cfg(unix)]
struct PreserveOnInterrupt(libc::sigaction);

#[cfg(unix)]
impl PreserveOnInterrupt {
    fn new() -> io::Result<Self> {
        extern "C" fn keep_parent_alive(_: libc::c_int) {
            FREE_INTERRUPTED.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        FREE_INTERRUPTED.store(false, std::sync::atomic::Ordering::Relaxed);
        // SAFETY: the structures are initialized before use and the handler has
        // the C signature required for SIGINT and only sets an atomic flag.
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            let mut previous: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = keep_parent_alive as *const () as libc::sighandler_t;
            libc::sigemptyset(&mut action.sa_mask);
            if libc::sigaction(libc::SIGINT, &action, &mut previous) == -1 {
                return Err(io::Error::last_os_error());
            }
            Ok(Self(previous))
        }
    }
}

#[cfg(unix)]
impl Drop for PreserveOnInterrupt {
    fn drop(&mut self) {
        // SAFETY: the saved disposition came from sigaction for this signal.
        unsafe {
            libc::sigaction(libc::SIGINT, &self.0, std::ptr::null_mut());
        }
    }
}

impl Tester {
    pub fn has_cases(&self) -> bool {
        !self.cases.is_empty()
    }

    pub fn open_files(&self, editor: &str) -> io::Result<()> {
        let command =
            shlex::split(editor).ok_or_else(|| io::Error::other("Comando do editor inválido."))?;
        let (program, args) = command
            .split_first()
            .ok_or_else(|| io::Error::other("Nenhum editor configurado."))?;
        let language = self
            .solution
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("");
        let source_dir = self.solution.parent().unwrap_or(&self.folder);
        let mut files = vec![self.solution.clone()];
        for entry in fs::read_dir(source_dir)? {
            let path = entry?.path();
            let extension = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
            let relevant = extension == language
                || extension == "md"
                || matches!((language, extension), ("c" | "cpp", "h") | ("cpp", "hpp"));
            if relevant
                && path.is_file()
                && !path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with('_'))
            {
                files.push(path);
            }
        }
        let readme = self.folder.join("README.md");
        if readme.is_file() {
            files.push(readme);
        }
        files.sort();
        files.dedup();
        let status = std::process::Command::new(program)
            .args(args)
            .args(files)
            .current_dir(&self.folder)
            .status()
            .map_err(|error| {
                io::Error::other(format!("Não foi possível abrir {program}: {error}"))
            })?;
        if !status.success() {
            return Err(io::Error::other(format!(
                "O editor {program} terminou com {status}."
            )));
        }
        Ok(())
    }

    pub fn run_free(&self, repository: &Repository) -> io::Result<()> {
        use crossterm::{
            event::{self, Event, KeyCode, KeyEventKind},
            terminal,
        };

        loop {
            let width = usize::from(terminal::size().map_or(80, |(width, _)| width));
            let border = "─".repeat(width);
            let solution = self
                .solution
                .file_name()
                .unwrap_or(self.solution.as_os_str());
            println!(
                "\n{border}\n Execução livre │ {} │ {}\n{border}",
                self.reference,
                solution.to_string_lossy()
            );

            if let Err(error) = self.run_free_once(repository) {
                eprintln!("{error}");
            }
            println!("\n{border}\n Enter recompilar e executar │ Esc voltar ao Tester");
            io::stdout().flush()?;

            terminal::enable_raw_mode()?;
            let again = loop {
                match event::read() {
                    Ok(Event::Key(key)) if key.kind == KeyEventKind::Press => match key.code {
                        KeyCode::Enter => break Ok(true),
                        KeyCode::Esc => break Ok(false),
                        _ => {}
                    },
                    Ok(_) => {}
                    Err(error) => break Err(error),
                }
            };
            terminal::disable_raw_mode()?;
            if !again? {
                return Ok(());
            }
        }
    }

    fn run_free_once(&self, repository: &Repository) -> io::Result<()> {
        #[cfg(unix)]
        let interrupt_guard = PreserveOnInterrupt::new()?;
        let mut solver = SolverBuilder::new(vec![self.solution.clone()], self.settings.clone())?;
        solver.prepare()?;
        if let Some(error) = solver.compile_error() {
            return Err(io::Error::other(error.to_owned()));
        }
        let executable = solver
            .executable()
            .ok_or_else(|| io::Error::other("Solução indisponível."))?;
        let (program, args) = executable
            .command
            .split_first()
            .ok_or_else(|| io::Error::other("Comando de execução vazio."))?;

        let mut process = std::process::Command::new(program)
            .args(args)
            .current_dir(&executable.folder)
            .spawn()?;
        #[cfg(unix)]
        let status = loop {
            if let Some(status) = process.try_wait()? {
                break status;
            }
            if FREE_INTERRUPTED.load(std::sync::atomic::Ordering::Relaxed) {
                let _ = process.kill();
                break process.wait()?;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        };
        #[cfg(not(unix))]
        let status = process.wait()?;
        #[cfg(unix)]
        let interrupted = FREE_INTERRUPTED.load(std::sync::atomic::Ordering::Relaxed);
        #[cfg(not(unix))]
        let interrupted = false;
        #[cfg(unix)]
        drop(interrupt_guard);
        if interrupted {
            println!("Execução interrompida.");
        } else if !status.success() {
            println!("A solução terminou com {status}.");
        }
        repository.append_history(
            &self.reference,
            &serde_json::json!({
                "schema_version": 1,
                "timestamp": chrono::Utc::now().to_rfc3339(),
                "type": "free_execution",
                "reference": self.reference,
                "solution": self.solution.file_name().map(|name| name.to_string_lossy()),
                "exit_code": status.code(),
                "success": status.success(),
                "interrupted": interrupted
            }),
        )?;
        Ok(())
    }

    pub fn is_running(&self) -> bool {
        self.worker.is_some()
    }

    pub fn toggle_lock(&mut self) {
        if !self.is_running() && self.selected < self.cases.len() {
            self.locked = if self.locked.is_some() {
                None
            } else {
                Some(self.selected)
            };
        }
    }

    pub fn cycle_timeout(&mut self) -> u64 {
        self.timeout = match self.timeout {
            0 => 1,
            1 => 2,
            2 => 4,
            _ => 0,
        };
        self.timeout
    }

    fn result_at(&self, index: usize) -> Option<&ReportedCase> {
        match self.run_case_index {
            Some(locked) if locked == index => self.report.cases.first(),
            Some(_) => None,
            None => self.report.cases.get(index),
        }
    }

    pub fn start(&mut self, repository: &Repository) -> io::Result<()> {
        if self.is_running() {
            return Ok(());
        }
        let reference = self.reference.clone();
        let solution = self.solution.clone();
        let settings = self.settings.clone();
        let repository = repository.clone();
        let timeout = self.timeout;
        let locked = self.locked.map(|index| (index, self.cases[index].clone()));
        let (send, receive) = mpsc::channel();
        std::thread::Builder::new()
            .name("rko-tester".into())
            .spawn(move || {
                let mut observer = Observer(send.clone());
                let result = if let Some((index, case)) = locked {
                    tko::application::run::execute_solution_with_settings(
                        &solution,
                        &[case],
                        timeout,
                        SystemRunner,
                        &mut observer,
                        settings,
                    )
                    .and_then(|report| {
                        repository.append_history(
                            &reference,
                            &serde_json::json!({
                                "schema_version": 1,
                                "timestamp": chrono::Utc::now().to_rfc3339(),
                                "type": "locked_execution",
                                "reference": reference,
                                "case_index": index + 1,
                                "report": report,
                            }),
                        )?;
                        Ok(report)
                    })
                    .map_err(|error| error.to_string())
                } else {
                    let service = TaskService::new(WorkspaceService::new(repository));
                    service
                        .run(
                            &reference,
                            &solution,
                            timeout,
                            SystemRunner,
                            settings,
                            &mut observer,
                        )
                        .map_err(|error| error.to_string())
                };
                let _ = send.send(Update::Finished(result));
            })?;
        self.run_case_index = self.locked;
        self.report.cases.clear();
        self.report.compile_error = None;
        self.report.passed = 0;
        self.error = None;
        self.scroll = 0;
        self.worker = Some(receive);
        Ok(())
    }

    pub fn poll(&mut self) {
        while let Some(worker) = &self.worker {
            match worker.try_recv() {
                Ok(Update::Case(input, reported)) => {
                    let index = self.run_case_index.unwrap_or(self.report.cases.len());
                    if let Some(case) = self.cases.get_mut(index) {
                        *case = input;
                    } else {
                        self.cases.push(input);
                    }
                    self.report.passed +=
                        usize::from(reported.execution.status == CaseStatus::Success);
                    self.report.cases.push(reported);
                }
                Ok(Update::Finished(result)) => {
                    self.worker = None;
                    match result {
                        Ok(report) => self.report = report,
                        Err(error) => self.error = Some(error),
                    }
                    if self.run_case_index.is_none()
                        && self.report.compile_error.is_none()
                        && self.error.is_none()
                    {
                        self.cases.truncate(self.report.total);
                    }
                    self.selected = self.selected.min(self.cases.len().saturating_sub(1));
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.worker = None;
                    self.error = Some("A execução foi interrompida.".into());
                }
            }
        }
    }

    pub fn show_error(&mut self, error: io::Error) {
        self.error = Some(error.to_string());
    }

    pub fn move_by(&mut self, delta: isize) {
        if self.locked.is_some() {
            return;
        }
        self.selected = self
            .selected
            .saturating_add_signed(delta)
            .min(self.cases.len().saturating_sub(1));
        self.scroll = 0;
    }

    pub fn scroll_by(&mut self, delta: i16) {
        self.scroll = self.scroll.saturating_add_signed(delta);
    }

    pub fn toggle_diff(&mut self) -> DiffMode {
        self.diff_mode = match self.diff_mode {
            DiffMode::Down => DiffMode::Side,
            DiffMode::Side => DiffMode::Down,
        };
        self.scroll = 0;
        self.diff_mode
    }

    fn header(&self, width: usize) -> Line<'static> {
        let failed = self.report.cases.len().saturating_sub(self.report.passed);
        let untested = self.cases.len().saturating_sub(self.report.cases.len());
        let mut spans = vec![
            Span::raw(" Tester  "),
            Span::styled(
                format!("✓ {}", self.report.passed),
                Style::default().fg(Color::Green),
            ),
            Span::raw("  "),
            Span::styled(format!("✗ {failed}"), Style::default().fg(Color::Red)),
        ];
        if untested > 0 {
            spans.push(Span::raw(format!("  · {untested}")));
        }
        let limit = if self.timeout == 0 {
            "sem limite".to_owned()
        } else {
            format!("{}s", self.timeout)
        };
        spans.push(Span::raw(format!("  Limite {limit}")));
        if let Some(index) = self.locked {
            spans.push(Span::styled(
                format!("  Fixado {:02}", index + 1),
                Style::default().fg(Color::Yellow),
            ));
        }
        spans.push(Span::raw("  "));
        let summary_width: usize = spans.iter().map(Span::width).sum();
        let count = self.cases.len();
        let token_width = count.to_string().len().max(2) + 2;
        let room = width.saturating_sub(summary_width + 4) / token_width;
        if room == 0 || count == 0 {
            return Line::from(spans);
        }
        let selected = self.selected.min(count - 1);
        let start = selected
            .saturating_sub(room / 2)
            .min(count.saturating_sub(room));
        let end = start.saturating_add(room).min(count);
        if start > 0 {
            spans.push(Span::raw("… "));
        }
        for index in start..end {
            let (mark, color) = match self.result_at(index).map(|case| case.execution.status) {
                Some(CaseStatus::Success) => ("✓", Color::Green),
                Some(CaseStatus::WrongOutput) => ("✗", Color::Red),
                Some(CaseStatus::ExecutionError) => ("!", Color::Yellow),
                None => ("·", Color::DarkGray),
            };
            let style = Style::default().fg(color);
            let style = if index == selected {
                style.add_modifier(ratatui::style::Modifier::REVERSED)
            } else {
                style
            };
            spans.push(Span::styled(format!("{:02}{mark}", index + 1), style));
            spans.push(Span::raw(" "));
        }
        if end < count {
            spans.push(Span::raw("…"));
        }
        Line::from(spans)
    }

    pub fn render(&mut self, frame: &mut Frame<'_>) {
        let [header, body, footer_area] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .areas(frame.area());
        frame.render_widget(self.header(usize::from(header.width)), header);
        let inner = Rect {
            width: body.width.saturating_sub(1),
            ..body
        };
        let lines = if let Some(error) = self.error.as_ref().or(self.report.compile_error.as_ref())
        {
            vec![Line::styled(
                error.clone(),
                Style::default().fg(Color::LightRed),
            )]
        } else if let Some((input, case)) = self
            .cases
            .get(self.selected)
            .zip(self.result_at(self.selected))
        {
            presentation::build_case_output(input, case, self.diff_mode, usize::from(inner.width))
                .into_iter()
                .map(|line| {
                    Line::from(
                        line.runs
                            .into_iter()
                            .map(|run| Span::styled(run.text, super::terminal_style(run.style)))
                            .collect::<Vec<_>>(),
                    )
                })
                .collect()
        } else {
            vec![Line::raw(if self.is_running() {
                "Executando testes…"
            } else if self.cases.is_empty() {
                "Nenhum caso de teste cadastrado. Pressione Enter ou e para executar livremente."
            } else {
                "Caso ainda não executado."
            })]
        };
        let paragraph = Paragraph::new(ratatui::text::Text::from(
            lines
                .into_iter()
                .flat_map(|line| {
                    if line.spans.len() == 1 && line.spans[0].content.contains('\n') {
                        let span = &line.spans[0];
                        span.content
                            .split('\n')
                            .map(|part| Line::styled(part.to_owned(), span.style))
                            .collect()
                    } else {
                        vec![line]
                    }
                })
                .collect::<Vec<_>>(),
        ))
        .wrap(Wrap { trim: false });
        let total = paragraph.line_count(inner.width);
        self.scroll =
            usize::from(self.scroll).min(total.saturating_sub(usize::from(inner.height))) as u16;
        frame.render_widget(paragraph.scroll((self.scroll, 0)), inner);
        super::render_scrollbar(frame, body, total, usize::from(self.scroll));
        let footer = if self.is_running() {
            "Executando…  ←/→ casos  ↑/↓ rolar"
        } else {
            "Enter testar  e executar livre  l limite  f fixar  d diff  v arquivos  Esc voltar"
        };
        let position = self
            .cases
            .get(self.selected)
            .zip(self.result_at(self.selected))
            .and_then(|(input, case)| presentation::first_case_difference(input, case));
        let footer = match position {
            Some((row, column)) => format!("Linha {row}, coluna {column}  │  {footer}"),
            None => footer.to_owned(),
        };
        frame.render_widget(Line::raw(footer), footer_area);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draft_is_never_overwritten_and_solution_is_detected() {
        let folder = std::env::temp_dir().join(format!("rko-tester-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let settings = LanguagesSettings::defaults();
        let draft = create_draft(&folder, "py", &settings).unwrap();
        fs::write(&draft, "student work").unwrap();
        assert!(create_draft(&folder, "py", &settings).is_err());
        assert_eq!(fs::read_to_string(&draft).unwrap(), "student work");
        assert_eq!(solution(&folder, "py"), Some(draft));
        assert!(create_draft(&folder, "../py", &settings).is_err());
        fs::remove_dir_all(folder).unwrap();
    }
}
