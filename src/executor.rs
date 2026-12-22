//! Fronteira de subprocessos para execução de soluções.
use crate::case::Case;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CaseStatus {
    Success,
    WrongOutput,
    ExecutionError,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct CaseExecution {
    pub status: CaseStatus,
    pub received: String,
    pub execution: Execution,
}
use std::{
    io::{self, Read, Write},
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const COMMAND_NOT_FOUND: &str = "fail: command not found ({})";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Execution {
    pub return_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
}

/// Porta usada por componentes que precisam executar comandos.
pub trait CommandRunner {
    fn run(
        &self,
        command: &[String],
        input: &str,
        folder: Option<&Path>,
        timeout: Option<Duration>,
    ) -> io::Result<Execution>;
}

/// Implementação concreta que cria processos do sistema operacional.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemRunner;

impl CommandRunner for SystemRunner {
    fn run(
        &self,
        command: &[String],
        input: &str,
        folder: Option<&Path>,
        timeout: Option<Duration>,
    ) -> io::Result<Execution> {
        run(command.iter().map(String::as_str), input, folder, timeout)
    }
}

/// Executa um caso já carregado contra um comando direto.
pub fn run_case(
    case: &Case,
    command: &[String],
    folder: Option<&Path>,
    timeout: Option<Duration>,
) -> io::Result<CaseExecution> {
    run_case_with(&SystemRunner, case, command, folder, timeout)
}

pub fn run_case_with<R: CommandRunner>(
    runner: &R,
    case: &Case,
    command: &[String],
    folder: Option<&Path>,
    timeout: Option<Duration>,
) -> io::Result<CaseExecution> {
    let execution = runner.run(command, &case.input, folder, timeout)?;
    let received = if execution.return_code != 0 {
        format!(
            "Runtime Exception\nreturn code:{}\n{}\n{}",
            execution.return_code, execution.stdout, execution.stderr
        )
    } else {
        execution.stdout.clone()
    };
    let status = if execution.return_code != 0 {
        CaseStatus::ExecutionError
    } else if received == case.expected {
        CaseStatus::Success
    } else {
        CaseStatus::WrongOutput
    };
    Ok(CaseExecution {
        status,
        received,
        execution,
    })
}

/// Executa um comando direto, preservando a distinção entre argumentos e shell.
pub fn run<I, S>(
    command: I,
    input: &str,
    folder: Option<&Path>,
    timeout: Option<Duration>,
) -> io::Result<Execution>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let args: Vec<String> = command
        .into_iter()
        .map(|part| part.as_ref().to_owned())
        .collect();
    run_process(&args, input, folder, timeout, None)
}

pub fn run_cancellable(
    command: &[String],
    input: &str,
    folder: Option<&Path>,
    timeout: Option<Duration>,
    cancelled: &std::sync::atomic::AtomicBool,
) -> io::Result<Execution> {
    run_process(command, input, folder, timeout, Some(cancelled))
}

fn run_process(
    args: &[String],
    input: &str,
    folder: Option<&Path>,
    timeout: Option<Duration>,
    cancelled: Option<&std::sync::atomic::AtomicBool>,
) -> io::Result<Execution> {
    let Some(program) = args.first() else {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "empty command"));
    };
    let mut builder = Command::new(program);
    builder.args(&args[1..]);
    if let Some(folder) = folder {
        builder.current_dir(folder);
    }
    builder.env("NO_COLOR", "1").env("FORCE_COLOR", "0");
    builder
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    if cancelled.is_some() {
        use std::os::unix::process::CommandExt;
        builder.process_group(0);
    }
    execute(builder, input, timeout, cancelled)
}

/// Executa uma linha através do shell POSIX, equivalente ao comando textual Python.
pub fn run_shell(
    command: &str,
    input: &str,
    folder: Option<&Path>,
    timeout: Option<Duration>,
) -> io::Result<Execution> {
    run(["sh", "-c", command], input, folder, timeout)
}

fn execute(
    mut builder: Command,
    input: &str,
    timeout: Option<Duration>,
    cancelled: Option<&std::sync::atomic::AtomicBool>,
) -> io::Result<Execution> {
    use std::sync::atomic::Ordering;
    if cancelled.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
        return Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "Execução interrompida.",
        ));
    }
    let mut child = builder.spawn().map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            io::Error::new(
                io::ErrorKind::NotFound,
                COMMAND_NOT_FOUND.replace("{}", &builder.get_program().to_string_lossy()),
            )
        } else {
            error
        }
    })?;
    #[cfg(windows)]
    let mut job = (timeout.is_some() || cancelled.is_some())
        .then(|| windows_job::attach(&child).ok())
        .flatten();
    let stdin = child.stdin.take();
    let input = input.as_bytes().to_vec();
    let stdin_writer = thread::spawn(move || {
        if let Some(mut stdin) = stdin {
            match stdin.write_all(&input) {
                Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
                result => result,
            }
        } else {
            Ok(())
        }
    });
    let stdout = child.stdout.take().expect("stdout capturado");
    let stderr = child.stderr.take().expect("stderr capturado");
    let stdout_reader = thread::spawn(move || read_all(stdout));
    let stderr_reader = thread::spawn(move || read_all(stderr));
    let started = Instant::now();
    let mut timed_out = false;
    let mut interrupted = false;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        interrupted = cancelled.is_some_and(|flag| flag.load(Ordering::Relaxed));
        if interrupted || timeout.is_some_and(|limit| started.elapsed() >= limit) {
            timed_out = !interrupted;
            #[cfg(unix)]
            if cancelled.is_some() {
                // SAFETY: the child is the leader of its own process group.
                unsafe {
                    libc::kill(-(child.id() as libc::pid_t), libc::SIGKILL);
                }
            }
            #[cfg(windows)]
            drop(job.take());
            let _ = child.kill();
            break child.wait()?;
        }
        thread::sleep(Duration::from_millis(5));
    };
    #[cfg(windows)]
    drop(job);
    if interrupted {
        return Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "Execução interrompida.",
        ));
    }
    stdin_writer
        .join()
        .map_err(|_| io::Error::other("stdin writer failed"))??;
    let stdout = String::from_utf8(
        stdout_reader
            .join()
            .unwrap_or_else(|_| Err(io::Error::other("stdout reader failed")))?,
    )
    .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let stderr = String::from_utf8(
        stderr_reader
            .join()
            .unwrap_or_else(|_| Err(io::Error::other("stderr reader failed")))?,
    )
    .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let return_code = status.code().unwrap_or(1);
    let stderr = if timed_out {
        format!(
            "fail: processo abortado depois de {} segundos",
            timeout.map_or(0.0, |value| value.as_secs_f64())
        )
    } else {
        stderr
    };
    Ok(Execution {
        return_code,
        stdout,
        stderr,
        timed_out,
    })
}

#[cfg(windows)]
mod windows_job {
    use std::{
        io,
        os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::Child,
        ptr,
    };
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };

    pub(super) fn attach(child: &Child) -> io::Result<OwnedHandle> {
        // SAFETY: the unnamed job has default security attributes.
        let handle = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the successful call returned a handle owned by this process.
        let job = unsafe { OwnedHandle::from_raw_handle(handle) };
        // SAFETY: the structure contains C integer fields whose defaults are zero.
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY: the job and child handles are live and limits matches the information class.
        unsafe {
            if SetInformationJobObject(
                handle,
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                std::mem::size_of_val(&limits) as u32,
            ) == 0
                || AssignProcessToJobObject(handle, child.as_raw_handle()) == 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(job)
    }
}

fn read_all(mut stream: impl Read) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    stream.read_to_end(&mut bytes)?;
    Ok(bytes)
}
