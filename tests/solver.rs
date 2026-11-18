use std::{fs, io, path::PathBuf};
use tko::{
    application::run,
    config::LanguagesSettings,
    executor::{CommandRunner, Execution},
    solver::SolverBuilder,
};

fn temp_dir() -> PathBuf {
    let suffix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("tko-solver-{suffix}"));
    fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn integrated_run_report_executes_cases_and_can_abort_on_runtime_error() {
    let dir = temp_dir();
    let source = dir.join("main.sh");
    fs::write(
        &source,
        "read value\nif [ \"$value\" = bad ]; then exit 2; else printf '%s\\n' \"$value\"; fi\n",
    )
    .unwrap();
    let config = dir.join("programming-languages.toml");
    fs::write(
        &config,
        "[sh]\nbuild_cmd = []\nrun_cmd = ['/bin/sh', '{files}']\n",
    )
    .unwrap();
    let mut builder = SolverBuilder::new(vec![source], LanguagesSettings::load(&config)).unwrap();
    builder.prepare().unwrap();
    let cases = vec![
        tko::case::Case {
            name: "ok".into(),
            input: "good\n".into(),
            expected: "good\n".into(),
            grade: None,
            source: dir.clone(),
        },
        tko::case::Case {
            name: "bad".into(),
            input: "bad\n".into(),
            expected: "bad\n".into(),
            grade: None,
            source: dir.clone(),
        },
        tko::case::Case {
            name: "untested".into(),
            input: "later\n".into(),
            expected: "later\n".into(),
            grade: None,
            source: dir.clone(),
        },
    ];
    let report = run::execute(&builder, &cases, None, true).unwrap();
    assert_eq!(
        (report.total, report.passed, report.untested, report.percent),
        (3, 1, 1, 33)
    );
    assert_eq!(report.cases.len(), 2);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn expands_custom_build_and_run_commands() {
    let dir = temp_dir();
    let source = dir.join("main.ts");
    fs::write(&source, "console.log('ok')\n").unwrap();
    let config = dir.join("programming-languages.toml");
    fs::write(
        &config,
        "[ts]\nbuild_cmd = []\nrun_cmd = ['custom-run', '{entry}']\n",
    )
    .unwrap();
    let mut builder = SolverBuilder::new(vec![source], LanguagesSettings::load(&config)).unwrap();
    builder.prepare().unwrap();
    let executable = builder.executable().unwrap();
    assert_eq!(executable.command[0], "custom-run");
    assert!(executable.command[1].ends_with("/.build/main.js"));
    assert_eq!(executable.folder, dir);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn compiles_and_prepares_rust_solution() {
    let dir = temp_dir();
    let source = dir.join("main.rs");
    fs::write(&source, "fn main() { println!(\"ok\"); }\n").unwrap();
    let mut builder = SolverBuilder::new(vec![source], LanguagesSettings::defaults()).unwrap();
    builder.prepare().unwrap();
    assert!(
        builder.compile_error().is_none(),
        "{:?}",
        builder.compile_error()
    );
    assert!(builder.executable().is_some());
    fs::remove_dir_all(dir).unwrap();
}

#[derive(Clone)]
struct FakeRunner {
    result: Execution,
}

impl CommandRunner for FakeRunner {
    fn run(
        &self,
        _command: &[String],
        _input: &str,
        _folder: Option<&std::path::Path>,
        _timeout: Option<std::time::Duration>,
    ) -> io::Result<Execution> {
        Ok(self.result.clone())
    }
}

#[test]
fn solver_builder_can_test_compilation_without_system_tools() {
    let dir = temp_dir();
    let source = dir.join("main.cpp");
    fs::write(&source, "not compiled here").unwrap();
    let fake = FakeRunner {
        result: Execution {
            return_code: 0,
            stdout: String::new(),
            stderr: String::new(),
            timed_out: false,
        },
    };
    let mut builder =
        SolverBuilder::with_runner(vec![source], LanguagesSettings::defaults(), fake).unwrap();
    builder.prepare().unwrap();
    assert!(builder.compile_error().is_none());
    assert!(builder.executable().unwrap().command[0].ends_with("/.build/a.out"));
    fs::remove_dir_all(dir).unwrap();
}
