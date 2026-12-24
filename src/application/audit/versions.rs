//! Reconstruct Python and Rust snapshots without modifying the source history.
use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, Read},
    path::{Path, PathBuf},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{DateTime, Local, Utc};
use flate2::read::MultiGzDecoder;
use serde::Deserialize;

#[derive(Deserialize)]
struct Record {
    ts: i64,
    #[serde(default)]
    mode: Mode,
    content: Option<String>,
    #[serde(default)]
    ops: Vec<Operation>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    #[default]
    Full,
    Diff,
}

#[derive(Deserialize)]
struct Operation {
    tag: OperationKind,
    a1: usize,
    a2: usize,
    #[serde(default)]
    text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum OperationKind {
    Replace,
    Insert,
    Delete,
}

pub(super) struct Version {
    pub timestamp: DateTime<Utc>,
    pub content: String,
}

/// Extract one JSONL history into a new directory, or into a retained temporary directory.
pub fn unpack(source: &Path, output: Option<&Path>) -> io::Result<(PathBuf, Vec<PathBuf>)> {
    if source
        .extension()
        .is_none_or(|extension| extension != "jsonl")
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Provide a .jsonl version history.",
        ));
    }
    let versions = read_versions(source)?;
    let name = source
        .file_stem()
        .expect("JSONL file stem")
        .to_string_lossy();
    let filename: String = name
        .chars()
        .map(|ch| match ch {
            ch if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | '-') => ch,
            _ => '_',
        })
        .collect();
    if let Some(output) = output {
        fs::create_dir(output)?;
        let files = write_versions(output, &filename, &versions)?;
        Ok((output.to_owned(), files))
    } else {
        let output = tempfile::Builder::new()
            .prefix("rko-audit-unpack-")
            .tempdir()?;
        let files = write_versions(output.path(), &filename, &versions)?;
        Ok((output.keep(), files))
    }
}

fn write_versions(folder: &Path, name: &str, versions: &[Version]) -> io::Result<Vec<PathBuf>> {
    versions
        .iter()
        .enumerate()
        .map(|(index, version)| {
            let time = version
                .timestamp
                .with_timezone(&Local)
                .format("%Y-%m-%d_%H-%M-%S");
            let path = folder.join(format!("{:04}_{time}_{name}", index + 1));
            let mut file = File::create_new(&path)?;
            io::Write::write_all(&mut file, version.content.as_bytes())?;
            Ok(path)
        })
        .collect()
}

pub(super) fn read_versions(path: &Path) -> io::Result<Vec<Version>> {
    let mut versions: Vec<Version> = Vec::new();
    for (index, line) in BufReader::new(File::open(path)?).lines().enumerate() {
        let invalid = |message: &dyn std::fmt::Display| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{}:{}: {message}", path.display(), index + 1),
            )
        };
        let line = line.map_err(|error| invalid(&error))?;
        if line.trim().is_empty() {
            continue;
        }
        let record: Record = serde_json::from_str(&line).map_err(|error| invalid(&error))?;
        let timestamp = DateTime::from_timestamp(record.ts, 0)
            .ok_or_else(|| invalid(&"version date is outside the supported range"))?;
        let content = match record.mode {
            Mode::Full => {
                let content = record
                    .content
                    .ok_or_else(|| invalid(&"full version has no content"))?;
                decode_full(content).map_err(|error| invalid(&error))?
            }
            Mode::Diff => {
                let previous = versions
                    .last()
                    .ok_or_else(|| invalid(&"delta has no base version"))?;
                apply_diff(&previous.content, record.ops).map_err(|error| invalid(&error))?
            }
        };
        versions.push(Version { timestamp, content });
    }
    Ok(versions)
}

fn decode_full(content: String) -> io::Result<String> {
    if let Ok(bytes) = STANDARD.decode(&content)
        && bytes.starts_with(&[0x1f, 0x8b])
    {
        let mut text = String::new();
        MultiGzDecoder::new(bytes.as_slice()).read_to_string(&mut text)?;
        return Ok(text);
    }
    Ok(content)
}

fn apply_diff(previous: &str, ops: Vec<Operation>) -> Result<String, &'static str> {
    let lines = lines_with_endings(previous);
    let mut result = String::new();
    let mut cursor = 0;
    for op in ops {
        if op.a1 < cursor || op.a1 > op.a2 || op.a2 > lines.len() {
            return Err("delta has an invalid line range");
        }
        for line in &lines[cursor..op.a1] {
            result.push_str(line);
        }
        match op.tag {
            OperationKind::Insert if op.a1 != op.a2 => {
                return Err("insertion has an invalid range");
            }
            OperationKind::Replace | OperationKind::Insert => result.push_str(&op.text),
            OperationKind::Delete => {}
        }
        cursor = op.a2;
    }
    for line in &lines[cursor..] {
        result.push_str(line);
    }
    Ok(result)
}

fn lines_with_endings(text: &str) -> Vec<&str> {
    // Match Python str.splitlines(keepends=True), including CRLF as one ending.
    let mut indices = text.char_indices().peekable();
    let mut lines = Vec::new();
    let mut start = 0;
    while let Some((index, ch)) = indices.next() {
        if matches!(
            ch,
            '\n' | '\r' | '\x0b' | '\x0c' | '\x1c'..='\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}'
        ) {
            let end = if ch == '\r' && indices.peek().is_some_and(|(_, next)| *next == '\n') {
                indices.next().expect("peeked LF").0 + 1
            } else {
                index + ch.len_utf8()
            };
            lines.push(&text[start..end]);
            start = end;
        }
    }
    if start < text.len() {
        lines.push(&text[start..]);
    }
    lines
}
