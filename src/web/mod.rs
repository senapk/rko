//! Standalone browser view of a repository workspace.
use std::{
    fmt::Write as _,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write as _},
    path::Path,
};

mod runner;
mod server;
pub use server::serve;

use tko::{
    application::{language, workspace::Workspace},
    catalog::{EvalMode, xp_text},
};

const PAGE: &str = include_str!("catalog.html");
const MARKER: &str = "<!-- Gerado pelo RKO -->";
const LEGACY_PAGE_PREFIX: &str = concat!(
    "<!doctype html>\n<html lang=\"pt-BR\">\n",
    "<meta charset=\"utf-8\">\n",
    "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n",
    "<title>RKO · Tasks</title>\n",
);

pub fn export(workspace: &Workspace, repository: &str, output: &Path) -> io::Result<()> {
    write_page(
        output,
        render(workspace, repository, None, false).as_bytes(),
    )
}

fn render(
    workspace: &Workspace,
    repository: &str,
    language_menu: Option<(&str, &[String])>,
    audit_enabled: bool,
) -> String {
    let interactive = language_menu.is_some();
    let mut rows = String::new();
    for quest in workspace
        .catalogs
        .iter()
        .flat_map(|catalog| &catalog.quests)
    {
        let _ = write!(
            rows,
            "<details open class=\"quest\" data-reference=\"{}@{}\"><summary><span>{}</span><small>{} tasks</small></summary><ul>",
            escape_attribute(&quest.source),
            escape_attribute(&quest.key),
            escape(&quest.title),
            quest.tasks.len()
        );
        for task in &quest.tasks {
            let mode = match task.evaluation {
                EvalMode::None => "Read",
                EvalMode::SelfAssessment => "Self",
                EvalMode::Diff => "Leet",
            };
            let progress = if task.evaluation == EvalMode::None {
                "—".to_owned()
            } else {
                format!("{:.0}%", task.percent)
            };
            let mut run_action = String::new();
            let mut download_actions = String::new();
            let mut feedback_actions = String::new();
            let mut view_action = String::new();
            let mut delete_action = String::new();
            let mut timeline_action = String::new();
            if interactive {
                let run_eligible = task.evaluation != EvalMode::None;
                let run_disabled = if run_eligible && task.available_locally {
                    ""
                } else {
                    " disabled"
                };
                let _ = write!(
                    run_action,
                    r#"<button type="button" class="run-task" data-action="run" data-runnable="{run_eligible}"{run_disabled}>Run</button>"#
                );
                let timeline_disabled = if task.execution_versions == 0 && task.audit_versions == 0
                {
                    " disabled"
                } else {
                    ""
                };
                let _ = write!(
                    timeline_action,
                    r#"<button type="button" data-action="timeline"{timeline_disabled}>Timeline</button>"#
                );

                let download_enabled = task.external;
                let download_action = if task.available_locally {
                    "update"
                } else {
                    "download"
                };
                let download_label = if task.available_locally {
                    "Download ↻"
                } else {
                    "Download"
                };
                let download_disabled = if download_enabled { "" } else { " disabled" };
                let download_title = if task.available_locally {
                    " title=\"Download updated description and tests while keeping student code\""
                } else {
                    ""
                };
                let _ = write!(
                    download_actions,
                    r#"<button type="button" data-action="{download_action}"{download_title}{download_disabled}>{download_label}</button>"#
                );
                let delete_disabled = if task.external && task.available_locally {
                    ""
                } else {
                    " disabled"
                };
                let _ = write!(
                    view_action,
                    r#"<button type="button" data-action="view" title="Open rendered activity"{}>View</button>"#,
                    if task.available_locally {
                        ""
                    } else {
                        " disabled"
                    }
                );
                let _ = write!(
                    delete_action,
                    r#"<button type="button" data-action="delete" class="delete-task"{delete_disabled}>Delete</button>"#
                );

                let assessable = task.evaluation != EvalMode::None;
                let feedback_disabled = if assessable && task.available_locally {
                    ""
                } else {
                    " disabled"
                };
                let (state, label, title) = if task.feedback && task.assessment_solo {
                    ("solo", "Solo", "Solo feedback complete. Click to review.")
                } else if task.feedback {
                    ("study", "Farm", "Farm feedback complete. Click to review.")
                } else if task.minutes <= 10 {
                    ("pending-short", "Feedback", "Feedback is pending.")
                } else if task.percent >= 100.0 {
                    (
                        "pending-complete",
                        "Feedback",
                        "Feedback is pending after more than 10 minutes at 100%.",
                    )
                } else {
                    (
                        "pending-progress",
                        "Feedback",
                        "Feedback is pending after more than 10 minutes.",
                    )
                };
                let _ = write!(
                    feedback_actions,
                    r#"<button type="button" class="feedback-button" data-action="assessment" data-assessable="{assessable}" data-state="{state}" title="{title}"{feedback_disabled}>{label}</button>"#
                );
            }
            let actions = if interactive {
                format!(
                    "{}{}",
                    action_row("primary", &format!("{feedback_actions}{view_action}")),
                    action_row("download", &format!("{download_actions}{delete_action}")),
                )
            } else {
                String::new()
            };
            let _ = write!(
                rows,
                concat!(
                    "<li><div class=\"task-heading\"><strong>{}</strong><small class=\"reference\">{}@{}</small><div class=\"task-meta\"><small>XP</small><span>{}</span><small>Mode</small><span class=\"mode\">{}</span><small>Time</small><span>{:02}h{:02}</span></div></div>",
                    "<div class=\"progress-cell\">{}<span><small>Progress</small><b data-progress>{}</b></span></div>",
                    "<div class=\"task-actions\">{}</div>",
                    "<div class=\"statistics-cell\">{}<span class=\"statistics\"><small>Statistics</small>E {} · A {}</span></div>",
                    "</li>"
                ),
                escape(&task.title),
                escape(&task.source),
                escape(&task.key),
                xp_text(task.xp),
                mode,
                task.minutes / 60,
                task.minutes % 60,
                run_action,
                progress,
                actions,
                timeline_action,
                version_count(task.execution_versions),
                version_count(task.audit_versions),
            );
        }
        rows.push_str("</ul></details>");
    }
    let (head, rest) = PAGE
        .split_once("<!-- REPOSITORY -->")
        .expect("repository marker");
    let (middle, tail) = rest.split_once("<!-- QUESTS -->").expect("quests marker");
    let control = language_menu.map_or_else(String::new, |(current, choices)| {
        let has_current = choices.iter().any(|choice| choice == current);
        let mut control = format!(
            r#"<div class="language-field"><label for="language">Language</label><select id="language"><option value="" disabled{}>Select</option>"#,
            if has_current { "" } else { " selected" },
        );
        for choice in choices {
            // Only alphanumeric extensions are accepted in language options.
            let _ = write!(control, r#"<option value="{choice}"{}>{}</option>"#,
                if choice == current { " selected" } else { "" }, escape(&language::label(choice)));
        }
        control.push_str(r#"</select><small id="language-error" role="alert"></small></div>"#);
        control
    });
    let audit_status = if interactive && audit_enabled {
        r#"<span class="audit-status" role="status" title="Continuous file audit is enabled">Audit: On</span>"#
    } else {
        ""
    };
    let middle = middle
        .replace("<!-- LANGUAGE -->", &control)
        .replace("<!-- AUDIT STATUS -->", audit_status);
    format!("{MARKER}\n{head}{}{middle}{rows}{tail}", escape(repository))
}

fn action_row(name: &str, content: &str) -> String {
    format!(r#"<div class="task-action-row {name}">{content}</div>"#)
}

fn version_count(count: u64) -> String {
    if count == 0 {
        "---".to_owned()
    } else {
        count.to_string()
    }
}

fn write_page(output: &Path, html: &[u8]) -> io::Result<()> {
    match OpenOptions::new().write(true).create_new(true).open(output) {
        Ok(mut file) => return file.write_all(html),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }

    if fs::symlink_metadata(output)?.is_file() {
        let mut prefix = Vec::new();
        File::open(output)?
            .take(LEGACY_PAGE_PREFIX.len() as u64)
            .read_to_end(&mut prefix)?;
        if prefix.starts_with(MARKER.as_bytes())
            || prefix.starts_with(LEGACY_PAGE_PREFIX.as_bytes())
        {
            let mut name = output
                .file_name()
                .expect("regular file has a name")
                .to_os_string();
            name.push(format!(".rko-{}.tmp", std::process::id()));
            let temporary = output.with_file_name(name);
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)?;
            let result = file.write_all(html);
            drop(file);
            let result = result.and_then(|()| fs::rename(&temporary, output));
            if result.is_err() {
                let _ = fs::remove_file(&temporary);
            }
            return result;
        }
    }

    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        format!(
            "{} already exists and is not an RKO page. Choose another file with --output.",
            output.display()
        ),
    ))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn escape_attribute(text: &str) -> String {
    escape(text).replace('"', "&quot;").replace('\'', "&#39;")
}
