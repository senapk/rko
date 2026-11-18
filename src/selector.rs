//! Seleção opcional de elementos para a CLI terminal.
use std::{
    io,
    process::{Command, Stdio},
};

pub trait Selector {
    fn select(&self, candidates: &[String]) -> io::Result<Option<String>>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct FzfSelector;

impl Selector for FzfSelector {
    fn select(&self, candidates: &[String]) -> io::Result<Option<String>> {
        let mut child = Command::new("fzf")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()?;
        if let Some(stdin) = child.stdin.as_mut() {
            use std::io::Write;
            stdin.write_all(candidates.join("\n").as_bytes())?;
        }
        let output = child.wait_with_output()?;
        if !output.status.success() {
            return Ok(None);
        }
        let value = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        Ok((!value.is_empty()).then_some(value))
    }
}

pub fn filter(candidates: &[String], query: &str) -> Vec<String> {
    let query = query.to_lowercase();
    candidates
        .iter()
        .filter(|item| item.to_lowercase().contains(&query))
        .cloned()
        .collect()
}
