#![cfg(windows)]

use std::{
    io::{self, Write},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[test]
fn timeout_closes_pipes_held_by_a_descendant() {
    let executable = std::env::current_exe().unwrap();
    let started = Instant::now();
    let execution = tko::executor::run(
        [
            executable.to_str().unwrap(),
            "--ignored",
            "--exact",
            "parent_fixture",
            "--nocapture",
        ],
        "",
        None,
        Some(Duration::from_secs(3)),
    )
    .unwrap();

    assert!(execution.timed_out);
    assert!(
        execution.stdout.contains("descendant spawned"),
        "the parent never started its subprocess: {:?}",
        execution.stdout
    );
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "the descendant kept the output pipes open after the timeout"
    );
}

#[test]
#[ignore = "launched as a subprocess by the timeout test"]
fn parent_fixture() {
    let mut descendant = Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "descendant_fixture", "--nocapture"])
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
    println!("descendant spawned");
    io::stdout().flush().unwrap();
    descendant.wait().unwrap();
}

#[test]
#[ignore = "launched by the parent fixture"]
fn descendant_fixture() {
    thread::sleep(Duration::from_secs(15));
}
