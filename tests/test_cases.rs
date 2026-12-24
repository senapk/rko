use std::{fs, io, path::Path, process::Command, time::Duration};

use tko::{
    application::test_cases::{self, ConvertOptions},
    config::LanguagesSettings,
    executor::{CommandRunner, Execution},
    loader,
};

struct EchoRunner {
    fail_on: Option<String>,
}

impl CommandRunner for EchoRunner {
    fn run(
        &self,
        _command: &[String],
        input: &str,
        _folder: Option<&Path>,
        _timeout: Option<Duration>,
    ) -> io::Result<Execution> {
        if self.fail_on.as_deref() == Some(input.trim()) {
            return Ok(Execution {
                return_code: 7,
                stdout: String::new(),
                stderr: "deliberate failure".into(),
                timed_out: false,
            });
        }
        Ok(Execution {
            return_code: 0,
            stdout: input.to_ascii_uppercase(),
            stderr: String::new(),
            timed_out: false,
        })
    }
}

#[test]
fn list_discovers_supported_files_and_directory_pairs_without_duplicate_inputs() {
    let root = tempfile::tempdir().unwrap();
    fs::write(
        root.path().join("cases.tio"),
        concat!(
            ">>>>>>>> INSERT first\na\n======== EXPECT\nA\n<<<<<<<< FINISH\n",
            ">>>>>>>> INSERT second\nb\n======== EXPECT\nB\n<<<<<<<< FINISH\n",
        ),
    )
    .unwrap();
    fs::write(root.path().join("00.in"), "a\n").unwrap();
    fs::write(root.path().join("00.sol"), "again\n").unwrap();
    fs::create_dir_all(root.path().join(".cache")).unwrap();
    fs::write(root.path().join(".cache/ignored.tio"), "bad").unwrap();

    let cases = test_cases::list(root.path()).unwrap();
    assert_eq!(cases.len(), 2);
    assert_eq!(cases[0].index, 0);
    assert_eq!(cases[0].case.name, "first");
    assert_eq!(cases[1].case.name, "second");
}

#[test]
fn convert_deduplicates_sorts_numbers_and_writes_supported_formats() {
    let root = tempfile::tempdir().unwrap();
    let input = root.path().join("in.tio");
    fs::write(
        &input,
        concat!(
            ">>>>>>>> INSERT 08 longer\nlong\n======== EXPECT\nLONG\n<<<<<<<< FINISH\n",
            ">>>>>>>> INSERT 02 short\nx\n======== EXPECT\nX\n<<<<<<<< FINISH\n",
        ),
    )
    .unwrap();
    let output = root.path().join("out.toml");
    let options = ConvertOptions {
        sort_by_input_length: true,
        number: true,
        ..ConvertOptions::default()
    };
    assert!(
        test_cases::convert(&[input.clone(), input.clone()], Some(&output), &options)
            .unwrap()
            .is_none()
    );
    let converted = loader::parse_source(&output, "@.in @.sol").unwrap();
    assert_eq!(converted.len(), 2);
    assert_eq!(converted[0].name, "00 short");
    assert_eq!(converted[0].input, "x\n");
    assert_eq!(converted[1].name, "01 longer");

    let directory = root.path().join("pairs");
    fs::create_dir(&directory).unwrap();
    test_cases::convert(&[input], Some(&directory), &ConvertOptions::default()).unwrap();
    assert_eq!(
        fs::read_to_string(directory.join("00.in")).unwrap(),
        "long\n"
    );
    assert_eq!(fs::read_to_string(directory.join("01.in")).unwrap(), "x\n");
}

#[test]
fn update_outputs_previews_then_writes_only_after_all_cases_succeed() {
    let root = tempfile::tempdir().unwrap();
    let test_file = root.path().join("tests.toml");
    let solver = root.path().join("solver.py");
    let original = concat!(
        "# keep this comment\n",
        "[[tests]]\nlabel = \"first\"\ninput = \"hello\"\noutput = \"old\"\n\n",
        "[[tests]]\nlabel = \"second\"\ninput = \"world\"\noutput = \"stale\"\n",
    );
    fs::write(&test_file, original).unwrap();
    fs::write(&solver, "# placeholder").unwrap();
    let report = test_cases::update_outputs_with_runner(
        &test_file,
        &solver,
        "py",
        1,
        false,
        LanguagesSettings::defaults(),
        EchoRunner { fail_on: None },
    )
    .unwrap();
    assert_eq!(report.changes.len(), 2);
    assert!(!report.written);
    assert_eq!(fs::read_to_string(&test_file).unwrap(), original);

    let report = test_cases::update_outputs_with_runner(
        &test_file,
        &solver,
        "py",
        1,
        true,
        LanguagesSettings::defaults(),
        EchoRunner { fail_on: None },
    )
    .unwrap();
    assert!(report.written);
    let updated = fs::read_to_string(&test_file).unwrap();
    assert!(updated.contains("# keep this comment"));
    let cases = loader::parse_source(&test_file, "@.in @.sol").unwrap();
    assert_eq!(cases[0].expected, "HELLO\n");
    assert_eq!(cases[1].expected, "WORLD\n");

    fs::write(&test_file, original).unwrap();
    let error = test_cases::update_outputs_with_runner(
        &test_file,
        &solver,
        "py",
        1,
        true,
        LanguagesSettings::defaults(),
        EchoRunner {
            fail_on: Some("world".into()),
        },
    )
    .unwrap_err();
    assert!(error.to_string().contains("case 2 execution failed"));
    assert_eq!(fs::read_to_string(&test_file).unwrap(), original);
}

#[test]
fn update_outputs_rejects_load_and_language_mismatch() {
    let root = tempfile::tempdir().unwrap();
    let test_file = root.path().join("tests.toml");
    let solver = root.path().join("solver.py");
    fs::write(&solver, "# placeholder").unwrap();
    fs::write(&test_file, "load = \"other.toml\"\n").unwrap();
    let error = test_cases::update_outputs_with_runner(
        &test_file,
        &solver,
        "py",
        1,
        true,
        LanguagesSettings::defaults(),
        EchoRunner { fail_on: None },
    )
    .unwrap_err();
    assert!(error.to_string().contains("using `load`"));

    let error = test_cases::update_outputs_with_runner(
        &test_file,
        &solver,
        "js",
        1,
        false,
        LanguagesSettings::defaults(),
        EchoRunner { fail_on: None },
    )
    .unwrap_err();
    assert!(error.to_string().contains("must match"));
}

#[test]
fn cli_exposes_list_and_convert_subcommands() {
    let root = tempfile::tempdir().unwrap();
    let input = root.path().join("cases.tio");
    fs::write(
        &input,
        ">>>>>>>> INSERT sample\nhi\n======== EXPECT\nhello\n<<<<<<<< FINISH\n",
    )
    .unwrap();
    let listed = Command::new(env!("CARGO_BIN_EXE_rko"))
        .args(["--json", "tests", "list"])
        .arg(&input)
        .output()
        .unwrap();
    assert!(listed.status.success());
    let list: serde_json::Value = serde_json::from_slice(&listed.stdout).unwrap();
    assert_eq!(list[0]["cases"][0]["name"], "sample");

    let output = root.path().join("converted.toml");
    let converted = Command::new(env!("CARGO_BIN_EXE_rko"))
        .args(["tests", "convert"])
        .arg(&input)
        .arg("--output")
        .arg(&output)
        .output()
        .unwrap();
    assert!(
        converted.status.success(),
        "{}",
        String::from_utf8_lossy(&converted.stderr)
    );
    assert_eq!(
        loader::parse_source(&output, "@.in @.sol").unwrap().len(),
        1
    );
}
