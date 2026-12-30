//! Repository collection reports used by the student and instructor workflows.
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

use chrono::DateTime;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::{
    application::{audit, workspace::Workspace},
    catalog::{CatalogTask, EvalMode},
    chart::{Series, TerminalChart},
    repository::{Repository, RepositoryPaths},
};

#[derive(Debug, Clone, Copy, Default)]
pub struct RepoOptions {
    pub resume: bool,
    pub history: bool,
    pub log: bool,
    pub game: bool,
    pub daily: bool,
    pub width: usize,
    pub height: usize,
}

const TASK_COLUMNS: &[&str] = &[
    "username",
    "remote",
    "key",
    "quest",
    "grader",
    "init",
    "duration",
    "events",
    "diffs",
    "audit_versions",
    "executions",
    "xp",
    "mode",
    "progress",
    "feedback",
    "assessment",
];

#[derive(Debug, Serialize)]
pub struct TaskExportReport {
    pub rows: usize,
    pub output: PathBuf,
    pub skipped: Vec<String>,
}

/// Collect each student's local repository and write one spreadsheet-ready TSV.
pub fn tasks(repositories: &[PathBuf], output: &Path) -> io::Result<TaskExportReport> {
    let mut roots = Vec::new();
    let mut skipped = Vec::new();
    for folder in repositories {
        if Repository::open(folder).is_some() {
            roots.push(folder.clone());
        } else {
            let found = RepositoryPaths::find_nested(folder)?;
            if found.is_empty() {
                skipped.push(format!(
                    "no TKO repository found under {}",
                    folder.display()
                ));
            }
            roots.extend(found);
        }
    }
    roots.sort();
    roots.dedup();
    let names = roots
        .iter()
        .filter_map(|root| {
            root.file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .collect::<Vec<_>>();
    let prefix = common_prefix(&names);
    let mut rows = Vec::<Vec<String>>::new();
    for root in roots {
        let repo_name = root
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let username = repo_name
            .strip_prefix(&prefix)
            .unwrap_or(&repo_name)
            .trim_matches(['/', '\\'])
            .to_owned();
        let Some(repository) = Repository::open(&root) else {
            skipped.push(format!("repository not found in {}", root.display()));
            continue;
        };
        let workspace =
            match crate::application::workspace::WorkspaceService::new(repository.clone())
                .load(false)
            {
                Ok(workspace) => workspace,
                Err(error) => {
                    skipped.push(format!("{}: {error}", root.display()));
                    continue;
                }
            };
        let report = match repo(
            &repository,
            &workspace,
            RepoOptions {
                resume: true,
                ..RepoOptions::default()
            },
        ) {
            Ok(report) => report,
            Err(error) => {
                skipped.push(format!("{}: {error}", root.display()));
                continue;
            }
        };
        let Some(entries) = report["resume"].as_object() else {
            continue;
        };
        for entry in entries.values() {
            rows.push(
                TASK_COLUMNS
                    .iter()
                    .map(|column| {
                        if *column == "username" {
                            username.clone()
                        } else {
                            entry.get(*column).map(value_text).unwrap_or_default()
                        }
                    })
                    .collect(),
            );
        }
    }
    if let Some(parent) = output
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)?;
    }
    let mut file = File::create(output)?;
    write_tsv_row(&mut file, TASK_COLUMNS.iter().copied())?;
    for row in &rows {
        write_tsv_row(&mut file, row.iter().map(String::as_str))?;
    }
    Ok(TaskExportReport {
        rows: rows.len(),
        output: output.to_owned(),
        skipped,
    })
}

fn value_text(value: &Value) -> String {
    value
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| value.to_string())
}

fn write_tsv_row<'a>(file: &mut File, fields: impl IntoIterator<Item = &'a str>) -> io::Result<()> {
    let mut first = true;
    for field in fields {
        if !first {
            file.write_all(b"\t")?;
        }
        first = false;
        if field.contains(['\t', '\n', '\r', '"']) {
            file.write_all(b"\"")?;
            file.write_all(field.replace('"', "\"\"").as_bytes())?;
            file.write_all(b"\"")?;
        } else {
            file.write_all(field.as_bytes())?;
        }
    }
    file.write_all(b"\n")
}

fn common_prefix(values: &[String]) -> String {
    let Some(first) = values.first() else {
        return String::new();
    };
    let mut prefix = String::new();
    for (index, character) in first.char_indices() {
        if values
            .iter()
            .all(|value| value.chars().nth(prefix.chars().count()) == Some(character))
        {
            prefix.push(character);
        } else {
            return first[..index].to_owned();
        }
    }
    prefix
}

#[cfg(test)]
mod tests {
    use super::write_tsv_row;
    use std::{fs, fs::File};

    #[test]
    fn tsv_export_quotes_tabs_quotes_and_newlines() {
        let fixture = tempfile::tempdir().unwrap();
        let path = fixture.path().join("row.tsv");
        let mut file = File::create(&path).unwrap();
        write_tsv_row(
            &mut file,
            ["plain", "two\tcolumns", "quote \"x\"", "line\nbreak"],
        )
        .unwrap();
        assert_eq!(
            fs::read_to_string(path).unwrap(),
            "plain\t\"two\tcolumns\"\t\"quote \"\"x\"\"\"\t\"line\nbreak\"\n"
        );
    }
}

/// Collect the requested task summaries from one local repository.
pub fn repo(
    repository: &Repository,
    workspace: &Workspace,
    options: RepoOptions,
) -> io::Result<Value> {
    let mut resume = BTreeMap::<String, Value>::new();
    let mut history = Vec::<Value>::new();
    let mut log = Vec::<String>::new();
    let mut all_events = Vec::new();

    for task in workspace
        .catalogs
        .iter()
        .flat_map(|catalog| &catalog.quests)
        .flat_map(|quest| &quest.tasks)
    {
        let reference = format!("{}@{}", task.source, task.key);
        let events = repository.load_history_events(&reference)?;
        all_events.extend(events.iter().cloned());
        if events.is_empty() {
            continue;
        }
        let summary = summarize_task(repository, task, &events)?;
        if options.resume {
            resume.insert(reference.clone(), summary.clone());
        }
        if options.history {
            history.push(summary);
        }
        if options.log {
            log.extend(events.iter().map(|event| {
                serde_json::to_string(event)
                    .unwrap_or_else(|_| format!("{} {}", event.timestamp, event.event_type))
            }));
        }
    }

    let mut result = Map::new();
    result.insert("resume".into(), json!(resume));
    result.insert("history".into(), json!(history));
    result.insert("log".into(), json!(log));
    result.insert(
        "graph".into(),
        json!(if options.daily {
            daily_graph(&all_events, options.width, options.height)
        } else {
            String::new()
        }),
    );
    result.insert(
        "quests".into(),
        if options.game {
            game_structure(workspace)
        } else {
            json!([])
        },
    );
    Ok(Value::Object(result))
}

/// Collect the XP target, available XP, and earned XP grouped by catalog skill.
pub fn skills(workspace: &Workspace) -> Value {
    #[derive(Default)]
    struct Totals {
        obtained: f64,
        target100: f64,
        available: f64,
    }

    let mut totals = BTreeMap::<String, Totals>::new();
    for quest in workspace
        .catalogs
        .iter()
        .flat_map(|catalog| &catalog.quests)
    {
        let Some(skill) = quest.skill.as_ref() else {
            continue;
        };
        let total = totals.entry(skill.clone()).or_default();
        total.target100 += quest.xp_goal;
        for task in &quest.tasks {
            total.available += task.xp;
            let earned = if task.percent < 0.1 {
                0.0
            } else {
                task.xp * task.percent / 100.0
            };
            total.obtained += earned;
        }
    }
    let skills = totals
        .into_iter()
        .map(|(skill, values)| {
            (
                skill,
                json!({
                    "obtained": values.obtained,
                    "target100": values.target100,
                    "available": values.available,
                }),
            )
        })
        .collect::<Map<String, Value>>();
    json!(skills)
}

fn daily_graph(events: &[crate::history::HistoryEvent], width: usize, height: usize) -> String {
    let mut ordered = events.to_vec();
    ordered.sort_by(|left, right| left.timestamp.cmp(&right.timestamp));
    let mut daily = BTreeMap::<String, f64>::new();
    let mut previous: Option<(&str, DateTime<chrono::FixedOffset>)> = None;
    for event in &ordered {
        let Ok(timestamp) = DateTime::parse_from_rfc3339(&event.timestamp) else {
            continue;
        };
        if let Some((reference, prior)) = previous {
            let seconds = (timestamp - prior).num_seconds();
            if reference == event.reference && (0..=30 * 60).contains(&seconds) {
                *daily
                    .entry(prior.format("%Y-%m-%d").to_string())
                    .or_default() += seconds as f64;
            }
        }
        previous = Some((&event.reference, timestamp));
    }
    if daily.is_empty() {
        return String::new();
    }
    let values = daily.values().copied().collect::<Vec<_>>();
    let max_daily = values.iter().copied().reduce(f64::max).unwrap_or(0.0);
    let mut accumulated = Vec::with_capacity(values.len() + 1);
    let mut total = 0.0;
    accumulated.push((0.0, 0.0));
    let mut daily_points = Vec::with_capacity(values.len() * 3 + 1);
    daily_points.extend([(0.0, 0.0), (1.0, 0.0)]);
    for (index, value) in values.iter().enumerate() {
        let x = index as f64 + 1.0;
        let percent = if max_daily > 0.0 {
            value / max_daily * 100.0
        } else {
            0.0
        };
        total += value;
        daily_points.extend([(x, 0.0), (x, percent), (x, 0.0)]);
        accumulated.push((x, total));
    }
    let max_total = total;
    let accumulated = accumulated
        .into_iter()
        .map(|(x, value)| {
            (
                x,
                if max_total > 0.0 {
                    value / max_total * 100.0
                } else {
                    0.0
                },
            )
        })
        .collect();
    let chart = TerminalChart::new(
        width,
        height,
        vec![
            Series::new(daily_points, "c"),
            Series::new(accumulated, "m"),
        ],
        0.0,
        Some(100.0),
    );
    let graph = chart
        .render()
        .iter()
        .map(|line| line.plain_text())
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "Max daily: {}  Accumulated: {}\n{graph}",
        format_hours_minutes(max_daily / 3600.0),
        format_hours_minutes(total / 3600.0),
    )
}

fn format_hours_minutes(hours: f64) -> String {
    let total_minutes = (hours.max(0.0) * 60.0) as u64;
    format!("{:02}h{:02}", total_minutes / 60, total_minutes % 60)
}

fn summarize_task(
    repository: &Repository,
    task: &CatalogTask,
    events: &[crate::history::HistoryEvent],
) -> io::Result<Value> {
    let reference = format!("{}@{}", task.source, task.key);
    let (execution_versions, audit_versions) =
        audit::file_version_counts(repository, &reference, events)?;
    let executions = events
        .iter()
        .filter(|event| event.kind() == "execution")
        .count();
    let timestamps = events
        .iter()
        .filter_map(|event| DateTime::parse_from_rfc3339(&event.timestamp).ok())
        .collect::<Vec<_>>();
    let first = timestamps.first().copied();
    let mut duration_seconds = 0i64;
    let mut sessions = usize::from(!timestamps.is_empty());
    for pair in timestamps.windows(2) {
        let elapsed = (pair[1] - pair[0]).num_seconds();
        if elapsed >= 30 * 60 {
            sessions += 1;
        } else if elapsed > 0 {
            duration_seconds += elapsed;
        }
    }
    let duration = duration_seconds as f64 / 60.0;
    let percent = events
        .iter()
        .rev()
        .filter(|event| event.kind() == "execution")
        .find_map(|event| event.payload.get("report")?.get("percent")?.as_f64())
        .unwrap_or(task.percent);
    let feedback_info = events.iter().rev().find_map(|event| {
        if event.kind() == "self" {
            event.payload.get("info")
        } else if event.kind() == "legacy_log"
            && event.payload.get("log_type").and_then(Value::as_str) == Some("SELF")
        {
            event.payload.get("fields")
        } else {
            None
        }
    });
    let feedback = feedback_info
        .and_then(|info| info.get("self"))
        .and_then(json_bool)
        .unwrap_or(task.feedback);
    let assessment_solo = feedback_info
        .and_then(|info| info.get("boss"))
        .and_then(json_bool)
        .unwrap_or(task.assessment_solo);
    let rate = feedback_info
        .and_then(|info| info.get("rate"))
        .and_then(json_i64)
        .unwrap_or(0);
    let study = feedback_info
        .and_then(|info| info.get("study"))
        .and_then(json_i64)
        .unwrap_or(0);
    let mode = match task.evaluation {
        EvalMode::None => "Read",
        EvalMode::SelfAssessment => "Self",
        EvalMode::Diff => "Leet",
    };
    Ok(json!({
        "remote": task.source,
        "key": task.key,
        "quest": task.quest,
        "grader": 0,
        "init": first.map(|value| value.to_rfc3339()).unwrap_or_default(),
        "duration": duration,
        "events": sessions,
        "diffs": execution_versions,
        "audit_versions": audit_versions,
        "executions": executions,
        "xp": task.xp,
        "mode": mode,
        "progress": percent,
        "feedback": feedback,
        "rate": rate,
        "study": study,
        "boss": assessment_solo,
        "assessment": if assessment_solo { "Solo" } else { "Farm" },
    }))
}

fn json_bool(value: &Value) -> Option<bool> {
    value.as_bool().or_else(|| {
        value
            .as_i64()
            .map(|number| number != 0)
            .or_else(|| value.as_str().map(|text| matches!(text, "1" | "true")))
    })
}

fn json_i64(value: &Value) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_str()?.parse::<i64>().ok())
}

fn game_structure(workspace: &Workspace) -> Value {
    let quests = workspace
        .catalogs
        .iter()
        .flat_map(|catalog| &catalog.quests)
        .map(|quest| {
            let tasks = quest
                .tasks
                .iter()
                .map(|task| {
                    json!({
                        "key": format!("{}@{}", task.source, task.key),
                        "value": task.xp,
                        "leet": task.evaluation == EvalMode::Diff,
                    })
                })
                .collect::<Vec<_>>();
            json!({ "key": format!("{}@{}", quest.source, quest.key), "tasks": tasks })
        })
        .collect::<Vec<_>>();
    json!(quests)
}
