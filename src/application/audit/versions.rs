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
    pub label: Option<String>,
}

/// Extract one JSONL history into a new directory, or into a retained temporary directory.
pub fn unpack(source: &Path, output: Option<&Path>) -> io::Result<(PathBuf, Vec<PathBuf>)> {
    if source.extension().is_none_or(|extension| {
        extension != "jsonl" && (extension != "json" || !is_legacy_patch_history(source))
    }) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Provide a .jsonl version history or a legacy patch .json file.",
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
            let label = version
                .label
                .as_deref()
                .map(sanitize_filename)
                .unwrap_or_else(|| {
                    version
                        .timestamp
                        .with_timezone(&Local)
                        .format("%Y-%m-%d_%H-%M-%S")
                        .to_string()
                });
            let path = folder.join(format!("{:04}_{label}_{name}", index + 1));
            let mut file = File::create_new(&path)?;
            io::Write::write_all(&mut file, version.content.as_bytes())?;
            Ok(path)
        })
        .collect()
}

pub(super) fn read_versions(path: &Path) -> io::Result<Vec<Version>> {
    if path
        .extension()
        .is_some_and(|extension| extension == "json")
    {
        return read_legacy_patch_history(path);
    }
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
        versions.push(Version {
            timestamp,
            content,
            label: None,
        });
    }
    Ok(versions)
}

#[derive(Deserialize)]
struct LegacyPatchHistory {
    patches: Vec<LegacyPatch>,
}

#[derive(Deserialize)]
struct LegacyPatch {
    label: String,
    content: String,
}

/// True only for the Python `{"patches": [...]}` archive, not RKO checkpoint JSON.
pub(super) fn is_legacy_patch_history(path: &Path) -> bool {
    fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|value| {
            value
                .get("patches")
                .and_then(serde_json::Value::as_array)
                .cloned()
        })
        .is_some()
}

fn read_legacy_patch_history(path: &Path) -> io::Result<Vec<Version>> {
    let history: LegacyPatchHistory = serde_json::from_slice(&fs::read(path)?)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let Some(last) = history.patches.last() else {
        return Ok(Vec::new());
    };
    let mut content = last.content.clone();
    let mut versions = vec![Version {
        timestamp: DateTime::from_timestamp(0, 0).expect("Unix epoch is valid"),
        content: content.clone(),
        label: Some(last.label.clone()),
    }];
    for patch in history.patches[..history.patches.len() - 1].iter().rev() {
        content = apply_legacy_patch(&content, &patch.content).map_err(|message| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "{}: invalid legacy patch '{}': {message}",
                    path.display(),
                    patch.label
                ),
            )
        })?;
        versions.push(Version {
            timestamp: DateTime::from_timestamp(0, 0).expect("Unix epoch is valid"),
            content: content.clone(),
            label: Some(patch.label.clone()),
        });
    }
    versions.reverse();
    Ok(versions)
}

fn apply_legacy_patch(input: &str, patch: &str) -> Result<String, String> {
    let mut hunks = Vec::<(usize, String, String)>::new();
    let mut old_start = 0usize;
    let mut old_text = String::new();
    let mut new_text = String::new();
    let mut in_hunk = false;
    let flush = |hunks: &mut Vec<(usize, String, String)>,
                 in_hunk: bool,
                 old_start: usize,
                 old_text: &mut String,
                 new_text: &mut String| {
        if in_hunk {
            hunks.push((
                old_start,
                std::mem::take(old_text),
                std::mem::take(new_text),
            ));
        }
    };
    for raw_line in patch.split_inclusive('\n') {
        let line = raw_line.trim_end_matches(['\r', '\n']);
        if line.starts_with("@@ ") {
            flush(&mut hunks, in_hunk, old_start, &mut old_text, &mut new_text);
            old_start = parse_patch_start(line).ok_or("invalid patch range")?;
            in_hunk = true;
            continue;
        }
        if !in_hunk || line.is_empty() {
            continue;
        }
        let (marker, encoded) = line.split_at(1);
        let decoded = percent_decode(encoded)?;
        match marker {
            " " => {
                old_text.push_str(&decoded);
                new_text.push_str(&decoded);
            }
            "-" => old_text.push_str(&decoded),
            "+" => new_text.push_str(&decoded),
            _ => return Err("invalid patch operation".to_owned()),
        }
    }
    flush(&mut hunks, in_hunk, old_start, &mut old_text, &mut new_text);
    if hunks.is_empty() {
        return Err("patch contains no hunks".to_owned());
    }

    let mut result = String::new();
    let mut cursor = 0usize;
    for (approximate, old, new) in hunks {
        let position = if old.is_empty() {
            char_offset(input, approximate).ok_or("patch range is outside the base text")?
        } else {
            let lower_bound = cursor.min(input.len());
            input[lower_bound..]
                .find(&old)
                .map(|offset| lower_bound + offset)
                .or_else(|| {
                    let approximate = char_offset(input, approximate)?;
                    input[approximate..]
                        .find(&old)
                        .map(|offset| approximate + offset)
                })
                .ok_or("patch context does not match the base text")?
        };
        if position < cursor {
            return Err("patch hunks overlap".to_owned());
        }
        result.push_str(&input[cursor..position]);
        result.push_str(&new);
        cursor = position + old.len();
    }
    result.push_str(&input[cursor..]);
    Ok(result)
}

fn parse_patch_start(header: &str) -> Option<usize> {
    let range = header.strip_prefix("@@ -")?.split_once(" +")?.0;
    let (start, length) = range.split_once(',').unwrap_or((range, "1"));
    let start = start.parse::<usize>().ok()?;
    let length = length.parse::<usize>().ok()?;
    Some(if length == 0 {
        start
    } else {
        start.saturating_sub(1)
    })
}

fn char_offset(text: &str, offset: usize) -> Option<usize> {
    if offset == 0 {
        return Some(0);
    }
    text.char_indices()
        .nth(offset)
        .map(|(index, _)| index)
        .or_else(|| (offset == text.chars().count()).then_some(text.len()))
}

fn percent_decode(text: &str) -> Result<String, String> {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            if index + 2 >= bytes.len() {
                return Err("truncated percent escape".to_owned());
            }
            let high = hex(bytes[index + 1]).ok_or("invalid percent escape")?;
            let low = hex(bytes[index + 2]).ok_or("invalid percent escape")?;
            decoded.push((high << 4) | low);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(decoded).map_err(|_| "patch text is not UTF-8".to_owned())
}

fn hex(value: u8) -> Option<u8> {
    match value {
        b'0'..=b'9' => Some(value - b'0'),
        b'a'..=b'f' => Some(value - b'a' + 10),
        b'A'..=b'F' => Some(value - b'A' + 10),
        _ => None,
    }
}

fn sanitize_filename(text: &str) -> String {
    text.chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | '-') {
                ch
            } else {
                '_'
            }
        })
        .collect()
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
