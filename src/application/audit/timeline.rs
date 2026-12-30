//! Reconstruct snapshots for the timeline and render diffs between versions.
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

use chrono::Local;

use super::versions::{is_legacy_patch_history, read_versions};

struct Entry {
    current: PathBuf,
    previous: Option<PathBuf>,
    label: String,
}

pub struct Timeline {
    _scratch: tempfile::TempDir,
    entries: Vec<Entry>,
}

impl Timeline {
    pub fn labels(&self) -> Vec<String> {
        self.entries
            .iter()
            .map(|entry| entry.label.clone())
            .collect()
    }

    pub fn preview(&self, index: usize, width: u16, mode: PreviewMode) -> io::Result<Vec<u8>> {
        let entry = self
            .entries
            .get(index)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Invalid version."))?;
        render_preview(entry, width, mode)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PreviewMode {
    Diff,
    Full,
}

pub fn timeline(targets: &[PathBuf]) -> io::Result<Timeline> {
    let mut histories = Vec::new();
    for path in targets {
        collect(path, &mut histories)?;
    }
    histories.sort();
    histories.dedup();

    let scratch = tempfile::Builder::new().prefix("rko-timeline-").tempdir()?;
    let mut entries = Vec::new();
    for history in histories {
        let mut filename = std::ffi::OsString::from("version-");
        filename.push(history.file_stem().expect("history file stem"));
        let mut previous = None;
        for (version_index, version) in read_versions(&history)?.into_iter().enumerate() {
            let directory = scratch.path().join((entries.len() + 1).to_string());
            fs::create_dir(&directory)?;
            let current = directory.join(&filename);
            fs::write(&current, version.content)?;
            let version_label = version.label.unwrap_or_else(|| {
                version
                    .timestamp
                    .with_timezone(&Local)
                    .format("%Y-%m-%d %H:%M:%S")
                    .to_string()
            });
            let label = format!(
                "{} · version {} · {} · {}",
                history
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .replace(['\t', '\r', '\n'], " "),
                version_index + 1,
                version_label,
                history
                    .parent()
                    .unwrap_or_else(|| Path::new("."))
                    .to_string_lossy()
                    .replace(['\t', '\r', '\n'], " "),
            );
            entries.push(Entry {
                previous: previous.replace(current.clone()),
                current,
                label,
            });
        }
    }
    if entries.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "No file versions found.",
        ));
    }
    Ok(Timeline {
        _scratch: scratch,
        entries,
    })
}

fn collect(path: &Path, histories: &mut Vec<PathBuf>) -> io::Result<()> {
    if path.is_dir() {
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_symlink() || (kind.is_dir() && entry.file_name() == "events") {
                continue;
            }
            collect(&entry.path(), histories)?;
        }
    } else if path
        .extension()
        .is_some_and(|extension| extension == "jsonl")
        && path
            .file_name()
            .is_some_and(|name| name != "events.jsonl" && name != "track.jsonl")
    {
        histories.push(path.canonicalize()?);
    } else if path
        .extension()
        .is_some_and(|extension| extension == "json")
        && is_legacy_patch_history(path)
    {
        histories.push(path.canonicalize()?);
    }
    Ok(())
}

fn render_preview(entry: &Entry, width: u16, mode: PreviewMode) -> io::Result<Vec<u8>> {
    let Some(previous) = &entry.previous else {
        let content = fs::read_to_string(&entry.current)?;
        let side_width = usize::from(width.saturating_sub(3) / 2).max(1);
        let mut rendered = format!(
            "{:^width$} │ {:^width$}\n",
            "PREVIOUS VERSION",
            "NEW VERSION",
            width = side_width
        );
        for (index, line) in content.lines().enumerate() {
            push_side_by_side(
                &mut rendered,
                None,
                Some((index + 1, line)),
                side_width,
                RowKind::Context,
            );
        }
        return Ok(rendered.into_bytes());
    };
    let context = match mode {
        PreviewMode::Diff => "10",
        PreviewMode::Full => "999999",
    };
    let mut command = Command::new("git");
    command.args([
        "diff",
        "--no-index",
        "--no-ext-diff",
        "--no-textconv",
        "--no-color",
        &format!("--unified={context}"),
    ]);
    if mode == PreviewMode::Full {
        command.arg("--inter-hunk-context=999999");
    }
    let output = command
        .arg("--")
        .arg(previous)
        .arg(&entry.current)
        .output()?;
    if !matches!(output.status.code(), Some(0 | 1)) {
        return Err(io::Error::other(
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        ));
    }
    Ok(render_side_by_side(&output.stdout, width).into_bytes())
}

fn render_side_by_side(diff: &[u8], width: u16) -> String {
    let diff = String::from_utf8_lossy(diff);
    let side_width = usize::from(width.saturating_sub(3) / 2).max(1);
    let mut rendered = String::new();
    let mut old_number = 0usize;
    let mut new_number = 0usize;
    let mut removed = Vec::new();
    let mut added = Vec::new();
    let mut in_hunk = false;

    let flush_changes = |rendered: &mut String,
                         removed: &mut Vec<(usize, String)>,
                         added: &mut Vec<(usize, String)>| {
        for index in 0..removed.len().max(added.len()) {
            let left = removed
                .get(index)
                .map(|(number, line)| (*number, line.as_str()));
            let right = added
                .get(index)
                .map(|(number, line)| (*number, line.as_str()));
            let kind = match (left, right) {
                (Some(_), Some(_)) => RowKind::Changed,
                (Some(_), None) => RowKind::Removed,
                (None, Some(_)) => RowKind::Added,
                (None, None) => RowKind::Context,
            };
            push_side_by_side(rendered, left, right, side_width, kind);
        }
        removed.clear();
        added.clear();
    };

    rendered.push_str(&format!(
        "{:^width$} │ {:^width$}\n",
        "PREVIOUS VERSION",
        "NEW VERSION",
        width = side_width
    ));

    for line in diff.lines() {
        if let Some(header) = line.strip_prefix("@@ ") {
            flush_changes(&mut rendered, &mut removed, &mut added);
            let (old, new) = header.split_once(" @@").map_or(("", ""), |(ranges, _)| {
                let mut ranges = ranges.split_whitespace();
                (ranges.next().unwrap_or(""), ranges.next().unwrap_or(""))
            });
            old_number = range_start(old, '-');
            new_number = range_start(new, '+');
            in_hunk = true;
            continue;
        }
        if !in_hunk || line.starts_with("\\ No newline") {
            continue;
        }
        match line.as_bytes().first().copied() {
            Some(b' ') => {
                flush_changes(&mut rendered, &mut removed, &mut added);
                let text = &line[1..];
                push_side_by_side(
                    &mut rendered,
                    Some((old_number, text)),
                    Some((new_number, text)),
                    side_width,
                    RowKind::Context,
                );
                old_number += 1;
                new_number += 1;
            }
            Some(b'-') => {
                removed.push((old_number, line[1..].to_owned()));
                old_number += 1;
            }
            Some(b'+') => {
                added.push((new_number, line[1..].to_owned()));
                new_number += 1;
            }
            _ => {}
        }
    }
    flush_changes(&mut rendered, &mut removed, &mut added);
    rendered
}

fn range_start(range: &str, marker: char) -> usize {
    range
        .strip_prefix(marker)
        .and_then(|range| range.split(',').next())
        .and_then(|number| number.parse().ok())
        .unwrap_or(1)
}

fn push_side_by_side(
    output: &mut String,
    left: Option<(usize, &str)>,
    right: Option<(usize, &str)>,
    width: usize,
    kind: RowKind,
) {
    let side = |entry: Option<(usize, &str)>, color: Option<u8>| {
        let text = entry.map_or_else(String::new, |(number, text)| format!("{number:>4} {text}"));
        let mut text = text.chars().take(width).collect::<String>();
        let padding = width.saturating_sub(text.chars().count());
        text.extend(std::iter::repeat_n(' ', padding));
        match color {
            Some(color) if !text.trim().is_empty() => {
                format!("\x1b[{color}m{text}\x1b[0m")
            }
            _ => text,
        }
    };
    let (left_color, right_color) = match kind {
        RowKind::Changed => (Some(31), Some(32)),
        RowKind::Removed => (Some(31), None),
        RowKind::Added => (None, Some(32)),
        RowKind::Context => (None, None),
    };
    output.push_str(&format!(
        "{} │ {}\n",
        side(left, left_color),
        side(right, right_color),
    ));
}

#[derive(Clone, Copy)]
enum RowKind {
    Context,
    Removed,
    Added,
    Changed,
}
