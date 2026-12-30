use std::{
    convert::Infallible,
    io,
    net::Ipv4Addr,
    sync::{Arc, Mutex},
    time::Duration,
};

use http_body_util::{BodyExt, Full, Limited};
use hyper::{
    Method, Request, Response, StatusCode,
    body::{Bytes, Incoming},
    header::{CACHE_CONTROL, CONTENT_TYPE, HOST, ORIGIN},
    server::conn::http1,
    service::service_fn,
};
use hyper_util::rt::{TokioIo, TokioTimer};
use serde::Deserialize;
use serde_json::{Value, json};
use tko::{
    application::{
        assessment::Assessment,
        language,
        task::TaskService,
        workspace::{Workspace, WorkspaceService},
    },
    preferences::PreferencesStore,
    repository::Repository,
};
use tokio::net::TcpListener;

use super::runner::{self, Job, RunControl, RunRequest};

struct CatalogServer {
    workspace: Workspace,
    repository: Repository,
    name: String,
    preferences: PreferencesStore,
    current_language: String,
    job: Option<Job>,
    next_job: u64,
}

#[derive(Deserialize)]
struct TaskRequest {
    reference: String,
}

#[derive(Deserialize)]
struct TimelineRequest {
    reference: String,
}

#[derive(Deserialize)]
struct TimelinePreviewRequest {
    reference: String,
    index: usize,
    width: u16,
    mode: String,
}

#[derive(Deserialize)]
struct AssessmentRequest {
    reference: String,
    rate: u8,
    study: u32,
    boss: bool,
    answers: [String; 4],
}

pub fn serve(
    workspace: Workspace,
    repository: Repository,
    name: String,
    port: u16,
    preferences: PreferencesStore,
) -> io::Result<()> {
    let _audit_monitor = tko::application::audit::AuditMonitor::start(&repository, &workspace)?;
    let current_language = language::current(&repository)?;
    let state = Arc::new(Mutex::new(CatalogServer {
        workspace,
        repository,
        name,
        preferences,
        current_language,
        job: None,
        next_job: 1,
    }));
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async move {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
            let address = listener.local_addr()?;
            let ip_host = address.to_string();
            let local_host = format!("localhost:{}", address.port());
            println!("RKO Web: http://{address}/");
            loop {
                let (stream, _) = listener.accept().await?;
                let (state, ip_host, local_host) =
                    (state.clone(), ip_host.clone(), local_host.clone());
                tokio::spawn(async move {
                    let service = service_fn(move |request| {
                        let (state, ip_host, local_host) =
                            (state.clone(), ip_host.clone(), local_host.clone());
                        async move {
                            Ok::<_, Infallible>(
                                respond(request, state, &ip_host, &local_host).await,
                            )
                        }
                    });
                    let _ = http1::Builder::new()
                        .keep_alive(false)
                        .timer(TokioTimer::new())
                        .header_read_timeout(Duration::from_secs(5))
                        .serve_connection(TokioIo::new(stream), service)
                        .await;
                });
            }
        })
}

async fn respond(
    request: Request<Incoming>,
    state: Arc<Mutex<CatalogServer>>,
    ip_host: &str,
    local_host: &str,
) -> Response<Full<Bytes>> {
    let forwarded_host = request
        .headers()
        .get("x-forwarded-host")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let forwarded_proto = request
        .headers()
        .get("x-forwarded-proto")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .map(str::trim)
        .filter(|value| matches!(*value, "http" | "https"));
    let proxied_origin = forwarded_host
        .zip(forwarded_proto)
        .map(|(host, proto)| format!("{proto}://{host}"));
    let Some(host) = request
        .headers()
        .get(HOST)
        .and_then(|value| value.to_str().ok())
        .filter(|host| {
            *host == ip_host || host.eq_ignore_ascii_case(local_host) || proxied_origin.is_some()
        })
    else {
        return error(
            StatusCode::FORBIDDEN,
            "Access is allowed only from the local address.",
        );
    };

    if matches!(*request.method(), Method::GET | Method::HEAD) && request.uri().path() == "/" {
        return match tokio::task::spawn_blocking(move || {
            let mut state = state
                .lock()
                .map_err(|_| io::Error::other("Task catalog unavailable."))?;
            state.render_catalog()
        })
        .await
        {
            Ok(Ok(html)) => response(StatusCode::OK, "text/html; charset=utf-8", html),
            _ => error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Task catalog unavailable.",
            ),
        };
    }

    if matches!(*request.method(), Method::GET | Method::HEAD) && request.uri().path() == "/tester"
    {
        return response(
            StatusCode::OK,
            "text/html; charset=utf-8",
            include_str!("tester.html").to_owned(),
        );
    }

    let path = request.uri().path().to_owned();
    if !matches!(
        path.as_str(),
        "/api/download"
            | "/api/language"
            | "/api/assessment/open"
            | "/api/assessment/save"
            | "/api/view"
            | "/api/update"
            | "/api/delete"
            | "/api/timeline/list"
            | "/api/timeline/preview"
            | "/api/tester/task"
            | "/api/tester/files"
            | "/api/tester/draft"
            | "/api/tester/start"
            | "/api/tester/status"
            | "/api/tester/input"
            | "/api/tester/stop"
    ) {
        return error(StatusCode::NOT_FOUND, "Page not found.");
    }
    if request.method() != Method::POST {
        return error(StatusCode::METHOD_NOT_ALLOWED, "Method not allowed.");
    }
    let origin_matches = request
        .headers()
        .get(ORIGIN)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|origin| {
            origin == format!("http://{host}")
                || origin == format!("https://{host}")
                || proxied_origin.as_deref() == Some(origin)
        });
    if !origin_matches {
        return error(
            StatusCode::FORBIDDEN,
            "Open this page from the local RKO server.",
        );
    }
    if request
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        != Some("application/json")
    {
        return error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "Send data as JSON.");
    }
    let body = match tokio::time::timeout(
        Duration::from_secs(5),
        Limited::new(request.into_body(), 64 * 1024).collect(),
    )
    .await
    {
        Ok(Ok(body)) => body.to_bytes(),
        Ok(Err(_)) => {
            return error(
                StatusCode::PAYLOAD_TOO_LARGE,
                "Missing or oversized request body.",
            );
        }
        Err(_) => return error(StatusCode::REQUEST_TIMEOUT, "Request timed out."),
    };
    match tokio::task::spawn_blocking(move || {
        let mut state = state
            .lock()
            .map_err(|_| io::Error::other("Task catalog unavailable."))?;
        state.apply(&path, &body)
    })
    .await
    {
        Ok(Ok(value)) => response(StatusCode::OK, "application/json", value.to_string()),
        Ok(Err(err)) => error(StatusCode::BAD_REQUEST, &err.to_string()),
        Err(_) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not complete the action.",
        ),
    }
}

impl CatalogServer {
    fn render_catalog(&mut self) -> io::Result<String> {
        let current = language::current(&self.repository)?;
        if current != self.current_language && !self.job.as_ref().is_some_and(Job::active) {
            self.workspace = WorkspaceService::new(self.repository.clone())
                .load(false)
                .map_err(io::Error::other)?;
            self.current_language = current;
        }
        let options = language::options(&self.preferences.languages_path());
        Ok(super::render(
            &self.workspace,
            &self.name,
            Some((&self.current_language, &options)),
            self.repository
                .load_config()
                .map_err(io::Error::other)?
                .profile
                .audit
                .enabled,
        ))
    }

    fn apply(&mut self, path: &str, body: &[u8]) -> io::Result<Value> {
        if path == "/api/view" {
            let input: TaskRequest = serde_json::from_slice(body).map_err(io::Error::other)?;
            let task = self
                .workspace
                .task(&input.reference)
                .map_err(io::Error::other)?;
            let service = TaskService::new(WorkspaceService::new(self.repository.clone()));
            let folder = service.resolve_folder(task).map_err(io::Error::other)?;
            let html = tko::application::activity_view::ensure_html(&folder)?;
            return Ok(json!({
                "html": std::fs::read_to_string(html)?,
            }));
        }
        if path == "/api/update" || path == "/api/delete" {
            let input: TaskRequest = serde_json::from_slice(body).map_err(io::Error::other)?;
            if self
                .job
                .as_ref()
                .is_some_and(|job| job.active() && job.reference == input.reference)
            {
                return Err(io::Error::other(
                    "Stop the current run before changing this task.",
                ));
            }
            let service = TaskService::new(WorkspaceService::new(self.repository.clone()));
            if path == "/api/update" {
                service
                    .update_download(&input.reference)
                    .map_err(io::Error::other)?;
            } else {
                service
                    .delete_download(&input.reference)
                    .map_err(io::Error::other)?;
            }
            self.workspace = WorkspaceService::new(self.repository.clone())
                .load(false)
                .map_err(io::Error::other)?;
            return Ok(json!({"updated": path == "/api/update"}));
        }
        if path == "/api/timeline/list" {
            let input: TimelineRequest = serde_json::from_slice(body).map_err(io::Error::other)?;
            let timeline =
                tko::application::audit::task_timeline(&self.repository, &input.reference)?;
            return Ok(json!({"versions": timeline.labels()}));
        }
        if path == "/api/timeline/preview" {
            let input: TimelinePreviewRequest =
                serde_json::from_slice(body).map_err(io::Error::other)?;
            let timeline =
                tko::application::audit::task_timeline(&self.repository, &input.reference)?;
            let mode = match input.mode.as_str() {
                "diff" => tko::application::audit::PreviewMode::Diff,
                "full" => tko::application::audit::PreviewMode::Full,
                _ => return Err(io::Error::other("Invalid timeline mode.")),
            };
            let width = input.width.clamp(40, 240);
            let preview = String::from_utf8(timeline.preview(input.index, width, mode)?)
                .map_err(io::Error::other)?;
            return Ok(json!({"preview": preview}));
        }
        if path == "/api/language" {
            #[derive(Deserialize)]
            struct LanguageRequest {
                language: String,
            }
            if self.job.as_ref().is_some_and(Job::active) {
                return Err(io::Error::other(
                    "Stop the current run before changing the language.",
                ));
            }
            let input: LanguageRequest = serde_json::from_slice(body).map_err(io::Error::other)?;
            self.workspace = language::select(
                &self.repository,
                &self.preferences.languages_path(),
                &input.language,
            )?;
            self.current_language = input.language;
            return Ok(json!({"language": self.current_language}));
        }
        if path.starts_with("/api/tester/") {
            return self.tester(path, body);
        }
        if path == "/api/assessment/save" {
            let input: AssessmentRequest =
                serde_json::from_slice(body).map_err(io::Error::other)?;
            let task = self
                .workspace
                .task(&input.reference)
                .map_err(io::Error::other)?;
            let mut assessment = Assessment::load(&self.repository, &input.reference, task)?;
            if assessment.editable_rate {
                assessment.rate = input.rate;
            }
            assessment.study = input.study;
            assessment.boss = input.boss;
            assessment.answers = input.answers;
            assessment.save(&self.repository)?;
            let task = self.task_mut(&input.reference)?;
            task.feedback = true;
            task.assessment_solo = assessment.boss;
            if assessment.editable_rate {
                task.percent = f64::from(assessment.rate);
            }
            return Ok(json!({
                "progress": format!("{:.0}%", task.percent),
                "assessment": if task.assessment_solo { "Solo" } else { "Farm" }
            }));
        }

        let input: TaskRequest = serde_json::from_slice(body).map_err(io::Error::other)?;
        let task = self
            .workspace
            .task(&input.reference)
            .map_err(io::Error::other)?;
        if path == "/api/download" {
            if !task.external {
                return Err(io::Error::other(
                    "The task already belongs to the local repository.",
                ));
            }
            let service = TaskService::new(WorkspaceService::new(self.repository.clone()));
            service
                .download(&input.reference, false)
                .map_err(io::Error::other)?;
            self.task_mut(&input.reference)?.available_locally = true;
            Ok(json!({"download": "Downloaded"}))
        } else {
            let draft = Assessment::load(&self.repository, &input.reference, task)?;
            Ok(json!({
                "rate": draft.rate, "study": draft.study, "boss": draft.boss,
                "editable_rate": draft.editable_rate, "answers": draft.answers
            }))
        }
    }

    fn tester(&mut self, path: &str, body: &[u8]) -> io::Result<Value> {
        match path {
            "/api/tester/task" | "/api/tester/draft" | "/api/tester/files" => {
                let request: TaskRequest =
                    serde_json::from_slice(body).map_err(io::Error::other)?;
                let task = self
                    .workspace
                    .task(&request.reference)
                    .map_err(io::Error::other)?;
                if path.ends_with("/files") {
                    runner::open_files(&self.repository, task, &self.preferences)?;
                    return Ok(json!({"opened": true}));
                }
                runner::describe(
                    &self.repository,
                    task,
                    &self.preferences,
                    path.ends_with("/draft"),
                )
            }
            "/api/tester/start" => {
                if self.job.as_ref().is_some_and(Job::active) {
                    return Err(io::Error::other("A run is already active on this server."));
                }
                let request: RunRequest = serde_json::from_slice(body).map_err(io::Error::other)?;
                let task = self
                    .workspace
                    .task(&request.reference)
                    .map_err(io::Error::other)?;
                let id = self.next_job;
                self.job = Some(Job::start(
                    id,
                    &self.repository,
                    task,
                    &self.preferences,
                    request,
                )?);
                self.next_job = self.next_job.wrapping_add(1);
                Ok(json!({"id": id}))
            }
            _ => {
                let request: RunControl = serde_json::from_slice(body).map_err(io::Error::other)?;
                let job = self
                    .job
                    .as_mut()
                    .filter(|job| job.id == request.id)
                    .ok_or_else(|| io::Error::other("Runner unavailable."))?;
                if path.ends_with("/stop") {
                    job.stop();
                    Ok(Value::Null)
                } else if path.ends_with("/input") {
                    job.write(
                        request
                            .input
                            .ok_or_else(|| io::Error::other("Input is missing."))?,
                    )?;
                    Ok(Value::Null)
                } else {
                    let value = job.status(&request)?;
                    let update = job
                        .passed_percent
                        .take()
                        .map(|percent| (job.reference.clone(), percent));
                    if let Some((reference, percent)) = update {
                        let task = self.task_mut(&reference)?;
                        if task.evaluation == tko::catalog::EvalMode::Diff {
                            task.percent = f64::from(percent);
                        }
                    }
                    Ok(value)
                }
            }
        }
    }

    fn task_mut(&mut self, reference: &str) -> io::Result<&mut tko::catalog::CatalogTask> {
        self.workspace
            .catalogs
            .iter_mut()
            .flat_map(|catalog| &mut catalog.quests)
            .flat_map(|quest| &mut quest.tasks)
            .find(|task| format!("{}@{}", task.source, task.key) == reference)
            .ok_or_else(|| io::Error::other("Task not found."))
    }
}

fn error(status: StatusCode, message: &str) -> Response<Full<Bytes>> {
    response(
        status,
        "application/json",
        json!({"error": message}).to_string(),
    )
}

fn response(status: StatusCode, content_type: &'static str, body: String) -> Response<Full<Bytes>> {
    let mut response = Response::new(Full::new(Bytes::from(body)));
    *response.status_mut() = status;
    response.headers_mut().insert(
        CONTENT_TYPE,
        hyper::header::HeaderValue::from_static(content_type),
    );
    response.headers_mut().insert(
        CACHE_CONTROL,
        hyper::header::HeaderValue::from_static("no-store"),
    );
    response
}
