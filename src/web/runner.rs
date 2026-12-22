use std::{
    io,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

use serde::Deserialize;
use serde_json::{Value, json};
use tko::{
    application::{
        run::{self, ReportedCase, RunObserver},
        task::TaskService,
        workspace::WorkspaceService,
    },
    case::Case,
    catalog::{CatalogTask, EvalMode},
    config::LanguagesSettings,
    executor::{self, CommandRunner, Execution},
    preferences::PreferencesStore,
    presentation::{self, DiffMode},
    repository::Repository,
};

use crate::tui::tester::{create_draft, solution};

const MAX_TERMINAL_BYTES: usize = 256 * 1024;

#[derive(Deserialize)]
pub struct RunRequest {
    pub reference: String,
    #[serde(default)]
    pub free: bool,
    pub case: Option<usize>,
    pub timeout: Option<u64>,
}

#[derive(Deserialize)]
pub struct RunControl {
    pub id: u64,
    pub input: Option<String>,
    pub width: Option<usize>,
    pub case: Option<usize>,
    #[serde(default)]
    pub side: bool,
}

struct TaskFiles {
    folder: PathBuf,
    language: String,
    solution: Option<PathBuf>,
    settings: LanguagesSettings,
}

fn task_files(
    repository: &Repository,
    task: &CatalogTask,
    preferences: &PreferencesStore,
) -> io::Result<TaskFiles> {
    if task.evaluation == EvalMode::None {
        return Err(io::Error::other("Esta atividade é de leitura."));
    }
    let folder = TaskService::new(WorkspaceService::new(repository.clone()))
        .resolve_folder(task)
        .map_err(io::Error::other)?;
    if !folder.join("README.md").is_file() {
        return Err(io::Error::other("Baixe a atividade antes de executar."));
    }
    let language = tko::application::language::current(repository)?;
    let settings = LanguagesSettings::load_with_fallback(
        &preferences.languages_path(),
        &folder.join("programming-languages.toml"),
    );
    let solution = solution(&folder, &language);
    Ok(TaskFiles {
        folder,
        language,
        settings,
        solution,
    })
}

fn load_cases(folder: &Path) -> io::Result<Vec<Case>> {
    Ok(
        tko::loader::discover(folder, tko::loader::DEFAULT_DIRECTORY_PATTERN)
            .map_err(|error| io::Error::other(error.to_string()))?
            .into_iter()
            .map(|item| item.case)
            .collect(),
    )
}

pub fn open_files(
    repository: &Repository,
    task: &CatalogTask,
    preferences: &PreferencesStore,
) -> io::Result<()> {
    use std::process::Stdio;

    let files = task_files(repository, task, preferences)?;
    let editor = preferences.load()?.editor;
    let mut command =
        tko::application::editor::task_files(&editor, &files.folder, files.solution.as_deref())?;
    let program = command.get_program().to_string_lossy().into_owned();
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| io::Error::other(format!("Não foi possível abrir {program}: {error}")))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

pub fn describe(
    repository: &Repository,
    task: &CatalogTask,
    preferences: &PreferencesStore,
    draft: bool,
) -> io::Result<Value> {
    let mut files = task_files(repository, task, preferences)?;
    if draft && files.solution.is_none() {
        files.solution = Some(create_draft(
            &files.folder,
            &files.language,
            &files.settings,
        )?);
    }
    let cases = load_cases(&files.folder)?;
    Ok(json!({
        "title": task.title, "language": files.language,
        "solution": files.solution.as_ref().and_then(|path| path.file_name()).map(|name| name.to_string_lossy()),
        "cases": cases.iter().map(|case| &case.name).collect::<Vec<_>>(),
        "timeout": preferences.load()?.timeout,
    }))
}

#[derive(Default)]
struct Progress {
    results: Vec<(usize, Case, ReportedCase)>,
    terminal: Vec<u8>,
    terminal_ready: bool,
    exit_code: Option<i32>,
    error: Option<String>,
    status: Option<String>,
}

pub struct Job {
    pub id: u64,
    pub reference: String,
    pub full_suite: bool,
    pub free: bool,
    pub passed_percent: Option<u8>,
    total: usize,
    cancel: Arc<AtomicBool>,
    progress: Arc<Mutex<Progress>>,
    input: Option<mpsc::SyncSender<Vec<u8>>>,
}

struct Observer {
    progress: Arc<Mutex<Progress>>,
    indices: Vec<usize>,
}

impl RunObserver for Observer {
    fn case_finished_with_input(&mut self, input: &Case, case: &ReportedCase) {
        if let Ok(mut progress) = self.progress.lock() {
            let index = self.indices[progress.results.len()];
            progress.results.push((index, input.clone(), case.clone()));
        }
    }
}

struct BrowserRunner(Arc<AtomicBool>);

impl CommandRunner for BrowserRunner {
    fn run(
        &self,
        command: &[String],
        input: &str,
        folder: Option<&Path>,
        timeout: Option<Duration>,
    ) -> io::Result<Execution> {
        executor::run_cancellable(command, input, folder, timeout, &self.0)
    }
}

impl Job {
    pub fn start(
        id: u64,
        repository: &Repository,
        task: &CatalogTask,
        preferences: &PreferencesStore,
        request: RunRequest,
    ) -> io::Result<Self> {
        let files = task_files(repository, task, preferences)?;
        let solution = files
            .solution
            .ok_or_else(|| io::Error::other("Crie um rascunho antes de executar."))?;
        let cases = if request.free {
            Vec::new()
        } else {
            load_cases(&files.folder)?
        };
        if !request.free && cases.is_empty() {
            return Err(io::Error::other(
                "A atividade não tem casos. Use Execução livre.",
            ));
        }
        let indices: Vec<_> = match request.case {
            Some(index) if !request.free && index < cases.len() => vec![index],
            Some(_) => return Err(io::Error::other("Caso de teste inválido.")),
            None => (0..cases.len()).collect(),
        };
        let total = indices.len();
        let selected: Vec<_> = indices.iter().map(|&index| cases[index].clone()).collect();
        let full_suite = !request.free && request.case.is_none();
        let timeout = request.timeout.unwrap_or(preferences.load()?.timeout);
        if timeout > 3600 {
            return Err(io::Error::other("Limite de execução inválido."));
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(Mutex::new(Progress::default()));
        let (send, receive) = mpsc::sync_channel(64);
        let repository = repository.clone();
        let reference = request.reference.clone();
        let worker_cancel = cancel.clone();
        let worker_progress = progress.clone();
        std::thread::Builder::new().name("rko-web-run".into()).spawn(move || {
            let runner = BrowserRunner(worker_cancel.clone());
            let result = if request.free {
                free_run(&solution, files.settings, runner, receive, &worker_progress, &worker_cancel)
                    .and_then(|code| {
                        if let Ok(mut progress) = worker_progress.lock() {
                            progress.exit_code = code;
                        }
                        tko::application::audit::record_execution(&repository, &reference, &files.folder, &solution, &json!({
                            "schema_version": 1,
                            "timestamp": chrono::Utc::now().to_rfc3339(),
                            "type": "free_execution", "reference": reference, "exit_code": code,
                            "interrupted": worker_cancel.load(Ordering::Relaxed)
                        }))?;
                        Ok(None)
                    })
            } else {
                let mut observer = Observer { progress: worker_progress.clone(), indices };
                run::execute_solution_with_settings(
                    &solution, &selected, timeout, runner, &mut observer, files.settings,
                ).and_then(|report| {
                    if !worker_cancel.load(Ordering::Relaxed) {
                        tko::application::audit::record_execution(&repository, &reference, &files.folder, &solution, &json!({
                            "schema_version": 1,
                            "timestamp": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
                            "type": if full_suite { "execution" } else { "locked_execution" },
                            "reference": reference,
                            "case_index": request.case.map(|index| index + 1),
                            "report": report,
                        }))?;
                    }
                    if let Some(error) = report.compile_error {
                        return Err(io::Error::other(error));
                    }
                    Ok(full_suite.then_some(report.percent))
                })
            };
            if let Ok(mut progress) = worker_progress.lock() {
                let cancelled = worker_cancel.load(Ordering::Relaxed);
                progress.status = Some(if cancelled { "Interrompida" }
                    else if result.is_err() { "Falhou" } else { "Concluída" }.into());
                if request.free && !cancelled && result.is_ok() {
                    progress.status = Some(match progress.exit_code {
                        Some(0) => "Concluída".into(),
                        Some(code) => format!("Terminou com código {code}"),
                        None => "Processo encerrado por sinal".into(),
                    });
                }
                match result {
                    Ok(Some(percent)) if !cancelled => {
                        // The full-suite progress is returned separately from individual cases.
                        progress.status = Some(format!("Concluída · {percent}%"));
                    }
                    Err(error) if !cancelled => progress.error = Some(error.to_string()),
                    _ => {}
                }
            }
        })?;
        Ok(Self {
            id,
            reference: request.reference,
            full_suite,
            free: request.free,
            passed_percent: None,
            total,
            cancel,
            progress,
            input: request.free.then_some(send),
        })
    }

    pub fn active(&self) -> bool {
        self.progress
            .lock()
            .is_ok_and(|progress| progress.status.is_none())
    }

    pub fn stop(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn write(&self, input: String) -> io::Result<()> {
        if input.len() > 4096 {
            return Err(io::Error::other("Entrada longa demais."));
        }
        self.input
            .as_ref()
            .filter(|_| self.active())
            .ok_or_else(|| io::Error::other("O terminal não está ativo."))?
            .try_send(input.into_bytes())
            .map_err(io::Error::other)
    }

    pub fn status(&mut self, request: &RunControl) -> io::Result<Value> {
        let progress = self
            .progress
            .lock()
            .map_err(|_| io::Error::other("Execução indisponível."))?;
        let done = progress.status.is_some();
        let cases: Vec<_> = progress
            .results
            .iter()
            .map(|(index, _, result)| {
                json!({
                    "index": index, "status": result.execution.status,
                })
            })
            .collect();
        let passed = progress
            .results
            .iter()
            .filter(|(_, _, result)| result.execution.status == executor::CaseStatus::Success)
            .count();
        if done
            && self.full_suite
            && !self.cancel.load(Ordering::Relaxed)
            && progress.error.is_none()
            && self.total > 0
        {
            self.passed_percent = Some((passed * 100 / self.total) as u8);
        }
        let selected = request.case.and_then(|index| {
            progress
                .results
                .iter()
                .find(|(candidate, _, _)| *candidate == index)
        });
        let output = selected.map(|(_, input, result)| {
            presentation::build_case_output(
                input,
                result,
                if request.side {
                    DiffMode::Side
                } else {
                    DiffMode::Down
                },
                request.width.unwrap_or(80).clamp(24, 180),
            )
        });
        let difference = selected
            .and_then(|(_, input, result)| presentation::first_case_difference(input, result))
            .map(|(line, column)| json!({"line": line, "column": column}));
        Ok(json!({
            "done": done, "mode": if self.free { "free" } else { "tests" },
            "status": progress.status.as_deref().unwrap_or("Executando…"),
            "error": progress.error, "cases": cases, "passed": passed, "total": self.total,
            "terminal": String::from_utf8_lossy(&progress.terminal),
            "terminal_ready": progress.terminal_ready && !done,
            "output": output, "difference": difference,
        }))
    }
}

#[cfg(unix)]
fn free_run(
    solution: &Path,
    settings: LanguagesSettings,
    runner: BrowserRunner,
    input: mpsc::Receiver<Vec<u8>>,
    progress: &Arc<Mutex<Progress>>,
    cancel: &AtomicBool,
) -> io::Result<Option<i32>> {
    use std::{
        fs::File,
        io::{Read, Write},
        os::{
            fd::{AsRawFd, FromRawFd},
            unix::process::CommandExt,
        },
        process::{Command, Stdio},
    };
    let mut solver =
        tko::solver::SolverBuilder::with_runner(vec![solution.to_owned()], settings, runner)?;
    solver.prepare()?;
    if let Some(error) = solver.compile_error() {
        return Err(io::Error::other(error));
    }
    let executable = solver
        .executable()
        .ok_or_else(|| io::Error::other("Solução indisponível."))?;
    let (program, args) = executable
        .command
        .split_first()
        .ok_or_else(|| io::Error::other("Comando vazio."))?;

    let mut master = -1;
    let mut slave = -1;
    let mut size = libc::winsize {
        ws_row: 24,
        ws_col: 100,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: openpty initializes both descriptors on success, then File owns them.
    if unsafe {
        libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &raw mut size,
        )
    } < 0
    {
        return Err(io::Error::last_os_error());
    }
    let mut master = unsafe { File::from_raw_fd(master) };
    let slave = unsafe { File::from_raw_fd(slave) };
    // SAFETY: fcntl updates the valid master descriptor. Nonblocking writes keep cancellation responsive.
    if unsafe { libc::fcntl(master.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) } < 0 {
        return Err(io::Error::last_os_error());
    }
    let master_fd = master.as_raw_fd();
    let mut reader = master.try_clone()?;
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(&executable.folder)
        .env("TERM", "dumb")
        .stdin(Stdio::from(slave.try_clone()?))
        .stdout(Stdio::from(slave.try_clone()?))
        .stderr(Stdio::from(slave));
    // SAFETY: only async-signal-safe system calls run in the child before exec.
    unsafe {
        command.pre_exec(move || {
            if libc::setsid() < 0 || libc::ioctl(0, libc::TIOCSCTTY as _, 0) < 0 {
                return Err(io::Error::last_os_error());
            }
            libc::close(master_fd);
            #[cfg(target_os = "linux")]
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let mut child = command.spawn()?;
    drop(command);
    if let Ok(mut progress) = progress.lock() {
        progress.terminal_ready = true;
    }
    let mut pending: Vec<u8> = Vec::new();
    let mut bytes = [0; 4096];
    let mut status = None;
    loop {
        for _ in 0..16 {
            match reader.read(&mut bytes) {
                Ok(0) => break,
                Ok(n) => {
                    if let Ok(mut state) = progress.lock() {
                        state.terminal.extend_from_slice(&bytes[..n]);
                        let extra = state.terminal.len().saturating_sub(MAX_TERMINAL_BYTES);
                        state.terminal.drain(..extra);
                    }
                }
                Err(_) => break,
            }
        }
        if let Some(exit) = status {
            return Ok(std::process::ExitStatus::code(&exit));
        }
        status = child.try_wait()?;
        if status.is_none() && cancel.load(Ordering::Relaxed) {
            // SAFETY: setsid made this child the leader of its own process group.
            unsafe {
                libc::kill(-(child.id() as libc::pid_t), libc::SIGKILL);
            }
            status = Some(child.wait()?);
        }
        if pending.is_empty() {
            pending = input.try_recv().unwrap_or_default();
        }
        if !pending.is_empty()
            && let Ok(count) = master.write(&pending)
        {
            pending.drain(..count);
        }
        if status.is_none() {
            std::thread::sleep(Duration::from_millis(25));
        }
    }
}

#[cfg(windows)]
fn free_run(
    solution: &Path,
    settings: LanguagesSettings,
    runner: BrowserRunner,
    input: mpsc::Receiver<Vec<u8>>,
    progress: &Arc<Mutex<Progress>>,
    cancel: &AtomicBool,
) -> io::Result<Option<i32>> {
    let mut solver =
        tko::solver::SolverBuilder::with_runner(vec![solution.to_owned()], settings, runner)?;
    solver.prepare()?;
    if let Some(error) = solver.compile_error() {
        return Err(io::Error::other(error));
    }
    let executable = solver
        .executable()
        .ok_or_else(|| io::Error::other("Solução indisponível."))?;
    let (program, args) = executable
        .command
        .split_first()
        .ok_or_else(|| io::Error::other("Comando vazio."))?;
    let mut command = portable_pty::CommandBuilder::new(program);
    command.args(args);
    command.cwd(&executable.folder);
    run_conpty(command, input, progress, cancel)
}

#[cfg(windows)]
fn run_conpty(
    command: portable_pty::CommandBuilder,
    input: mpsc::Receiver<Vec<u8>>,
    progress: &Mutex<Progress>,
    cancel: &AtomicBool,
) -> io::Result<Option<i32>> {
    use std::io::{Read, Write};

    let pair = portable_pty::native_pty_system()
        .openpty(portable_pty::PtySize {
            rows: 24,
            cols: 100,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(io::Error::other)?;
    let mut reader = pair.master.try_clone_reader().map_err(io::Error::other)?;
    let mut writer = pair.master.take_writer().map_err(io::Error::other)?;
    let finished = AtomicBool::new(false);
    let started = AtomicBool::new(false);
    let cursor_requested = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let cursor_requested = &cursor_requested;
        // ConPTY uses synchronous pipes and may write while closing the console.
        // Drain output independently of both the input writer and process wait.
        scope.spawn(move || {
            let mut bytes = [0; 4096];
            while let Ok(count) = reader.read(&mut bytes) {
                if count == 0 {
                    break;
                }
                if let Ok(mut state) = progress.lock() {
                    let start = state.terminal.len().saturating_sub(3);
                    state.terminal.extend_from_slice(&bytes[..count]);
                    if state.terminal[start..]
                        .windows(4)
                        .any(|bytes| bytes == b"\x1b[6n")
                    {
                        cursor_requested.store(true, Ordering::Relaxed);
                    }
                    let extra = state.terminal.len().saturating_sub(MAX_TERMINAL_BYTES);
                    state.terminal.drain(..extra);
                }
            }
        });
        let finished = &finished;
        let started = &started;
        scope.spawn(move || {
            while !finished.load(Ordering::Relaxed) {
                // portable-pty enables cursor inheritance. The browser shows a
                // transcript, so report the top-left as the initial position.
                if cursor_requested.swap(false, Ordering::Relaxed)
                    && writer.write_all(b"\x1b[1;1R").is_err()
                {
                    break;
                }
                if !started.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(25));
                    continue;
                }
                match input.recv_timeout(Duration::from_millis(25)) {
                    Ok(bytes) => {
                        // The browser sends Unix terminal controls. Windows
                        // console input uses Enter after Ctrl+Z to request EOF.
                        let mut keys = Vec::with_capacity(bytes.len());
                        for byte in bytes {
                            match byte {
                                b'\n' => keys.push(b'\r'),
                                4 => keys.extend_from_slice(&[26, b'\r']),
                                127 => keys.push(8),
                                _ => keys.push(byte),
                            }
                        }
                        if writer.write_all(&keys).is_err() {
                            break;
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
        });
        let child = pair.slave.spawn_command(command).map_err(io::Error::other);
        drop(pair.slave);
        let status = child.and_then(|mut child| {
            started.store(true, Ordering::Relaxed);
            if let Ok(mut state) = progress.lock() {
                state.terminal_ready = true;
            }
            loop {
                match child.try_wait() {
                    Ok(Some(status)) => break Ok(Some(status.exit_code() as i32)),
                    Ok(None) if cancel.load(Ordering::Relaxed) => {
                        break child.kill().and_then(|()| child.wait().map(|_| None));
                    }
                    Ok(None) => std::thread::sleep(Duration::from_millis(25)),
                    Err(error) => break Err(error),
                }
            }
        });
        finished.store(true, Ordering::Relaxed);
        drop(pair.master);
        status
    })
}

#[cfg(not(any(unix, windows)))]
fn free_run(
    _: &Path,
    _: LanguagesSettings,
    _: BrowserRunner,
    _: mpsc::Receiver<Vec<u8>>,
    _: &Arc<Mutex<Progress>>,
    _: &AtomicBool,
) -> io::Result<Option<i32>> {
    Err(io::Error::other(
        "A execução livre no navegador requer um pseudoterminal compatível.",
    ))
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn conpty_accepts_input_and_collects_output() {
        let mut command = portable_pty::CommandBuilder::new("powershell.exe");
        command.args([
            "-NoLogo",
            "-NoProfile",
            "-Command",
            "$line = [Console]::ReadLine(); [Console]::WriteLine('recebido: ' + $line)",
        ]);
        let (send, input) = mpsc::channel();
        send.send(b"42\n".to_vec()).unwrap();
        let progress = Mutex::new(Progress::default());
        let cancelled = Arc::new(AtomicBool::new(false));
        let watchdog = cancelled.clone();
        let (done, finished) = mpsc::channel::<()>();
        let timer = std::thread::spawn(move || {
            if finished.recv_timeout(Duration::from_secs(20)).is_err() {
                watchdog.store(true, Ordering::Relaxed);
            }
        });
        let result = run_conpty(command, input, &progress, &cancelled);
        let _ = done.send(());
        timer.join().unwrap();
        assert_eq!(result.unwrap(), Some(0));
        let state = progress.into_inner().unwrap();
        let output = String::from_utf8_lossy(&state.terminal);
        assert!(output.contains("recebido: 42"), "{output:?}");
    }
}
