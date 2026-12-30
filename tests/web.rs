use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpStream},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
use tko::{repository::Repository, styled_text::StyledText};

const REFLECTION: &str = "course@reflection";
const SOLUTION: &str = "course@echo";
const TIMEOUT: Duration = Duration::from_secs(10);

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "rko-web-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let fixture = Self(root);
        let repository = Repository::init(&fixture.0).unwrap();
        fs::write(
            repository.paths.config_file(),
            r#"
version = "0.3"
[profile]
authoring_source = "course"
[profile.sources.course]
uri = "index.md"
[preferences]
lang = "py"
"#,
        )
        .unwrap();
        fs::write(
            fixture.0.join("index.md"),
            concat!(
                "## Basics <!-- @basics -->\n",
                "- [ ] `eval=self` [Reflection & Practice](reflection/README.md)\n",
                "- [ ] `eval=diff` [Echo](echo/README.md)\n",
                "- [ ] `eval=none` [Reading](reading/README.md)\n",
            ),
        )
        .unwrap();
        for folder in ["reflection", "echo/src/py", "reading"] {
            fs::create_dir_all(fixture.0.join(folder)).unwrap();
        }
        for folder in ["reflection", "echo", "reading"] {
            fs::write(fixture.0.join(folder).join("README.md"), "# Activity\n").unwrap();
        }
        fs::write(
            fixture.0.join("echo/cases.tio"),
            concat!(
                ">>>>>>>> INSERT pass\nhello\n======== EXPECT\nhello\n<<<<<<<< FINISH\n",
                ">>>>>>>> INSERT fail\nworld\n======== EXPECT\nwrong\n<<<<<<<< FINISH\n",
            ),
        )
        .unwrap();
        fs::write(
            fixture.0.join("echo/src/py/draft.py"),
            concat!(
                "import sys\n",
                "text = input()\n",
                "if text == 'interactive':\n",
                "    text = 'received: ' + text\n",
                "sys.stdout.buffer.write(text.encode() + b'\\n')\n",
            ),
        )
        .unwrap();
        let python = if cfg!(windows) { "python" } else { "python3" };
        fs::write(
            fixture.0.join("echo/programming-languages.toml"),
            format!("py = {{ build_cmd = [], run_cmd = [\"{python}\", \"{{files}}\"] }}\n"),
        )
        .unwrap();
        fixture
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Server {
    child: Child,
    address: SocketAddr,
}

impl Server {
    fn start(fixture: &Fixture) -> Self {
        let child = Command::new(env!("CARGO_BIN_EXE_rko"))
            .args(["web", "--port", "0"])
            .current_dir(&fixture.0)
            .env("TKO_CONFIG_DIR", fixture.0.join("settings"))
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut server = Self {
            child,
            address: ([127, 0, 0, 1], 0).into(),
        };
        // Port zero lets the OS choose a port for each parallel fixture.
        let stdout = server.child.stdout.take().unwrap();
        let (send, receive) = mpsc::channel();
        thread::spawn(move || {
            let mut line = String::new();
            let result = BufReader::new(stdout).read_line(&mut line).map(|_| line);
            let _ = send.send(result);
        });
        let announcement = receive
            .recv_timeout(TIMEOUT)
            .expect("web startup timeout")
            .unwrap();
        server.address = announcement
            .trim()
            .strip_prefix("RKO Web: http://")
            .and_then(|url| url.strip_suffix('/'))
            .unwrap_or_else(|| panic!("unexpected startup message: {announcement:?}"))
            .parse()
            .unwrap();
        assert!(server.address.ip().is_loopback());
        server
    }

    fn request(
        &self,
        method: &str,
        path: &str,
        host: &str,
        origin: &str,
        content_type: &str,
        body: &str,
    ) -> (u16, String) {
        self.request_with_forwarded_headers(method, path, host, origin, content_type, body, "", "")
    }

    fn request_with_forwarded_headers(
        &self,
        method: &str,
        path: &str,
        host: &str,
        origin: &str,
        content_type: &str,
        body: &str,
        forwarded_host: &str,
        forwarded_proto: &str,
    ) -> (u16, String) {
        let mut stream = TcpStream::connect_timeout(&self.address, TIMEOUT).unwrap();
        stream.set_read_timeout(Some(TIMEOUT)).unwrap();
        stream.set_write_timeout(Some(TIMEOUT)).unwrap();
        write!(
            stream,
            "{method} {path} HTTP/1.1\r\nHost: {host}\r\nOrigin: {origin}\r\n\
             X-Forwarded-Host: {forwarded_host}\r\nX-Forwarded-Proto: {forwarded_proto}\r\n\
             Content-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len(),
        )
        .unwrap();
        let mut raw = String::new();
        stream.read_to_string(&mut raw).unwrap();
        let (headers, body) = raw.split_once("\r\n\r\n").expect("HTTP response");
        let status = headers.split_whitespace().nth(1).unwrap().parse().unwrap();
        (status, body.to_owned())
    }

    fn get(&self, path: &str) -> (u16, String) {
        self.request("GET", path, &self.address.to_string(), "", "", "")
    }

    fn post(&self, path: &str, body: Value) -> (u16, Value) {
        let (status, body) = self.request(
            "POST",
            path,
            &self.address.to_string(),
            &format!("http://{}", self.address),
            "application/json",
            &body.to_string(),
        );
        (status, serde_json::from_str(&body).unwrap())
    }

    fn post_ok(&self, path: &str, body: Value) -> Value {
        let (status, answer) = self.post(path, body);
        assert_eq!(status, 200, "{path}: {answer}");
        answer
    }

    fn wait_for_status(&self, request: Value, ready: impl Fn(&Value) -> bool) -> Value {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let status = self.post_ok("/api/tester/status", request.clone());
            if ready(&status) {
                return status;
            }
            assert!(Instant::now() < deadline, "{status}");
            thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn catalog_and_tester_pages_and_http_validation() {
    let fixture = Fixture::new();
    let server = Server::start(&fixture);
    let (status, catalog) = server.get("/");
    assert_eq!(status, 200);
    assert!(catalog.contains("Reflection &amp; Practice"));
    assert!(catalog.contains(REFLECTION));
    assert!(catalog.contains("data-state=\"pending-short\""));
    assert!(catalog.contains(">Feedback</button>"));
    assert!(catalog.contains("data-action=\"view\""));
    assert!(catalog.contains("Open rendered activity"));
    assert!(catalog.contains("data-reference=\"course@basics\""));
    assert!(catalog.contains("rko-web-expanded:"));
    assert!(catalog.contains("localStorage.setItem(expandedStorageKey"));
    let activity = server.post_ok("/api/view", json!({"reference": REFLECTION}));
    assert!(
        activity["html"]
            .as_str()
            .unwrap()
            .contains("<title>Activity</title>")
    );
    assert!(fixture.0.join("reflection/.cache/README.html").is_file());
    let (status, tester) = server.get("/tester");
    assert_eq!(status, 200);
    assert!(tester.contains("Free run"));
    assert_eq!(server.get("/missing").0, 404);
    let api = "/api/assessment/open";
    let host = server.address.to_string();
    let origin = format!("http://{host}");
    assert_eq!(server.get(api).0, 405);
    assert_eq!(server.request("GET", "/", "other.test", "", "", "").0, 403);
    assert_eq!(
        server
            .request(
                "POST",
                api,
                &host,
                "http://other.test",
                "application/json",
                "{}"
            )
            .0,
        403
    );
    assert_eq!(
        server
            .request("POST", api, &host, &origin, "text/plain", "{}")
            .0,
        415
    );
    assert_eq!(
        server
            .request("POST", api, &host, &origin, "application/json", "{")
            .0,
        400
    );
    assert_eq!(
        server
            .request(
                "POST",
                api,
                &host,
                &origin,
                "application/json",
                &" ".repeat(65_537)
            )
            .0,
        413
    );
    assert_eq!(
        server
            .post("/api/download", json!({"reference": SOLUTION}))
            .0,
        400
    );
}

#[test]
fn web_api_accepts_same_origin_https_requests_forwarded_by_codespaces() {
    let fixture = Fixture::new();
    let server = Server::start(&fixture);
    let public_host = "rko-3000.app.github.dev";
    let (status, body) = server.request_with_forwarded_headers(
        "POST",
        "/api/view",
        &server.address.to_string(),
        &format!("https://{public_host}"),
        "application/json",
        &json!({"reference": REFLECTION}).to_string(),
        public_host,
        "https",
    );
    assert_eq!(status, 200, "{body}");
    let value: Value = serde_json::from_str(&body).unwrap();
    assert!(
        value["html"]
            .as_str()
            .unwrap()
            .contains("<title>Activity</title>")
    );

    let (status, body) = server.request_with_forwarded_headers(
        "POST",
        "/api/view",
        &server.address.to_string(),
        "https://attacker.example",
        "application/json",
        &json!({"reference": REFLECTION}).to_string(),
        public_host,
        "https",
    );
    assert_eq!(status, 403, "{body}");
    assert!(body.contains("Open this page from the local RKO server."));
}

#[test]
fn web_timeline_matches_shared_file_version_order_and_previews() {
    use tko::application::audit::{PreviewMode, task_timeline};

    let fixture = Fixture::new();
    let repository = Repository::open(&fixture.0).unwrap();
    let history = repository
        .paths
        .task_history_folder("history", SOLUTION)
        .unwrap();
    let files = history.join("files/src/py");
    fs::create_dir_all(&files).unwrap();
    fs::write(
        files.join("alpha.py.jsonl"),
        concat!(
            "{\"ts\":1,\"content\":\"alpha v1\\n\"}\n",
            "{\"ts\":2,\"content\":\"alpha v2\\n\"}\n",
        ),
    )
    .unwrap();
    fs::write(
        files.join("zeta.py.jsonl"),
        "{\"ts\":3,\"content\":\"zeta v1\\n\"}\n",
    )
    .unwrap();
    // Task event history is not a file version and must never enter the timeline.
    fs::write(
        history.join("events.jsonl"),
        "{\"ts\":4,\"kind\":\"execution\",\"files\":[\"src/py/draft.py\"]}\n",
    )
    .unwrap();

    let expected_timeline = task_timeline(&repository, SOLUTION).unwrap();
    let expected_labels = expected_timeline.labels();
    assert_eq!(expected_labels.len(), 3);
    assert!(expected_labels[0].contains("alpha.py.jsonl · version 1"));
    assert!(expected_labels[1].contains("alpha.py.jsonl · version 2"));
    assert!(expected_labels[2].contains("zeta.py.jsonl · version 1"));

    let server = Server::start(&fixture);
    let listed = server.post_ok("/api/timeline/list", json!({"reference": SOLUTION}));
    assert_eq!(listed["versions"], json!(expected_labels));
    for index in 0..expected_labels.len() {
        for (mode_name, mode) in [("diff", PreviewMode::Diff), ("full", PreviewMode::Full)] {
            let expected =
                String::from_utf8(expected_timeline.preview(index, 100, mode).unwrap()).unwrap();
            let actual = server.post_ok(
                "/api/timeline/preview",
                json!({
                    "reference": SOLUTION,
                    "index": index,
                    "width": 100,
                    "mode": mode_name,
                }),
            );
            assert_eq!(
                actual["preview"], expected,
                "index={index}, mode={mode_name}"
            );
        }
    }

    // Without the per-file snapshots directory the TUI has no timeline; Web must agree.
    let legacy_history = repository
        .paths
        .task_history_folder("history", "course@no-files")
        .unwrap();
    fs::create_dir_all(&legacy_history).unwrap();
    fs::write(
        legacy_history.join("unrelated.jsonl"),
        "{\"ts\":5,\"content\":\"not a task file snapshot\\n\"}\n",
    )
    .unwrap();
    assert_eq!(
        server
            .post(
                "/api/timeline/list",
                json!({"reference": "course@no-files"})
            )
            .0,
        400
    );
}

#[test]
fn assessment_and_language_survive_server_restart() {
    let fixture = Fixture::new();
    let server = Server::start(&fixture);
    let task = json!({"reference": REFLECTION});
    let opened = server.post_ok("/api/assessment/open", task.clone());
    assert_eq!(opened["rate"], 0);
    assert_eq!(opened["editable_rate"], true);
    assert_eq!(
        server
            .post(
                "/api/assessment/open",
                json!({"reference": "course@reading"})
            )
            .0,
        400
    );
    let mut form = json!({
        "reference": REFLECTION, "rate": 70, "study": 20, "boss": false,
        "answers": ["finish validation", "read examples", "used an editor", ""],
    });
    assert_eq!(server.post("/api/assessment/save", form.clone()).0, 400);
    assert!(!fixture.0.join("reflection/src/feedback.toml").exists());
    form["answers"][3] = json!("learned to validate input");
    let saved = server.post_ok("/api/assessment/save", form.clone());
    assert_eq!(saved, json!({"progress": "70%", "assessment": "Farm"}));
    assert_eq!(
        server.post_ok("/api/language", json!({"language": "js"})),
        json!({"language": "js"})
    );
    drop(server);
    let server = Server::start(&fixture);
    let loaded = server.post_ok("/api/assessment/open", task);
    for field in ["rate", "study", "boss", "answers"] {
        assert_eq!(loaded[field], form[field], "{field}");
    }
    let catalog = server.get("/").1;
    assert!(catalog.contains("data-progress>70%"));
    assert!(catalog.contains("data-state=\"study\""));
    assert!(catalog.contains(">Farm</button>"));
    assert!(catalog.contains("value=\"js\" selected"));
}

#[test]
fn tester_runs_cases_returns_diff_and_records_progress() {
    let fixture = Fixture::new();
    let server = Server::start(&fixture);
    let task = server.post_ok("/api/tester/task", json!({"reference": SOLUTION}));
    assert_eq!(task["solution"], "draft.py");
    assert_eq!(task["cases"].as_array().unwrap().len(), 2);
    let run = server.post_ok(
        "/api/tester/start",
        json!({"reference": SOLUTION, "timeout": 5}),
    );
    let id = run["id"].as_u64().unwrap();
    let result = server.wait_for_status(json!({"id": id, "case": 1}), |status| {
        status["done"] == true
    });
    assert_eq!(result["error"], Value::Null);
    assert_eq!(result["total"], 2);
    assert_eq!(result["passed"], 1);
    assert_eq!(result["cases"][0]["status"], "SUCCESS");
    assert_eq!(result["cases"][1]["status"], "WRONG_OUTPUT");
    assert_eq!(result["difference"], json!({"line": 1, "column": 2}));
    let lines: Vec<StyledText> = serde_json::from_value(result["output"].clone()).unwrap();
    let output = lines
        .iter()
        .map(StyledText::plain_text)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        output.contains("wrong") && output.contains("world"),
        "{output}"
    );
    assert!(server.get("/").1.contains("data-progress>50%"));
    drop(server);
    let repository = Repository::open(&fixture.0).unwrap();
    let events = repository.load_history_events(SOLUTION).unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind(), "execution");
    assert_eq!(events[0].payload["files"], json!(["src/py/draft.py"]));
    let (_, events_file) = repository.history_paths(SOLUTION).unwrap();
    assert!(
        events_file
            .with_file_name("files")
            .join("src/py/draft.py.jsonl")
            .is_file()
    );
}

#[cfg(any(unix, windows))]
#[test]
fn free_execution_accepts_input_and_can_be_stopped() {
    let fixture = Fixture::new();
    let server = Server::start(&fixture);
    let start = json!({"reference": SOLUTION, "free": true});
    let first = server.post_ok("/api/tester/start", start.clone());
    let id = first["id"].as_u64().unwrap();
    let terminal_started =
        |status: &Value| status["terminal_ready"] == true || status["done"] == true;
    let state = server.wait_for_status(json!({"id": id}), terminal_started);
    assert_eq!(state["terminal_ready"], true, "{state}");
    assert_eq!(server.post("/api/tester/start", start.clone()).0, 400);
    server.post_ok(
        "/api/tester/input",
        json!({"id": id, "input": "interactive\n"}),
    );
    let result = server.wait_for_status(json!({"id": id}), |status| status["done"] == true);
    assert_eq!(result["status"], "Completed", "{result}");
    let output = result["terminal"].as_str().unwrap();
    assert!(output.contains("received: interactive"), "{output:?}");

    let second = server.post_ok("/api/tester/start", start);
    let id = second["id"].as_u64().unwrap();
    let state = server.wait_for_status(json!({"id": id}), terminal_started);
    assert_eq!(state["terminal_ready"], true, "{state}");
    server.post_ok("/api/tester/stop", json!({"id": id}));
    let stopped = server.wait_for_status(json!({"id": id}), |status| status["done"] == true);
    assert_eq!(stopped["status"], "Interrupted", "{stopped}");
    let repository = Repository::open(&fixture.0).unwrap();
    let events = repository.load_history_events(SOLUTION).unwrap();
    assert_eq!(events.len(), 2);
    assert!(events.iter().all(|event| event.kind() == "free_execution"));
    assert_eq!(events[0].payload["interrupted"], false);
    assert_eq!(events[1].payload["interrupted"], true);
}
