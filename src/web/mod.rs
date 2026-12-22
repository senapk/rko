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
    "<title>RKO · Atividades</title>\n",
);

pub fn export(workspace: &Workspace, repository: &str, output: &Path) -> io::Result<()> {
    write_page(output, render(workspace, repository, None).as_bytes())
}

fn render(
    workspace: &Workspace,
    repository: &str,
    language_menu: Option<(&str, &[String])>,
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
            "<details open class=\"quest\"><summary><span>{}</span><small>{} atividades</small></summary><ul>",
            escape(&quest.title),
            quest.tasks.len()
        );
        for task in &quest.tasks {
            let mode = match task.evaluation {
                EvalMode::None => "Read",
                EvalMode::SelfAssessment => "Self",
                EvalMode::Diff => "Leet",
            };
            let assessment = match (task.evaluation, task.feedback, task.assessment_solo) {
                (EvalMode::None, _, _) => "—",
                (_, false, _) => "Pend",
                (_, true, false) => "Farm",
                (_, true, true) => "Solo",
            };
            let download = match (task.external, task.available_locally) {
                (true, true) => "Baixada",
                (true, false) => "Não baixada",
                (false, true) => "Local",
                (false, false) => "Ausente",
            };
            let progress = if task.evaluation == EvalMode::None {
                "—".to_owned()
            } else {
                format!("{:.0}%", task.percent)
            };
            let mut actions = String::new();
            if interactive {
                if task.evaluation != EvalMode::None && task.available_locally {
                    actions.push_str(r#"<a class="run-task" href="/tester">Executar</a>"#);
                }
                if task.external && !task.available_locally {
                    actions.push_str(
                        r#"<button type="button" data-action="download">Baixar</button>"#,
                    );
                }
                if task.evaluation != EvalMode::None {
                    let disabled = if task.available_locally {
                        ""
                    } else {
                        " disabled"
                    };
                    let (status, label) = if task.feedback {
                        (
                            r#" data-completed title="Autoavaliação feita. Clique para revisar.""#,
                            "✓ Autoavaliar",
                        )
                    } else {
                        ("", "Autoavaliar")
                    };
                    let _ = write!(
                        actions,
                        r#"<button type="button" data-action="assessment"{disabled}{status}>{label}</button>"#
                    );
                }
            }
            let _ = write!(
                rows,
                concat!(
                    "<li><div><strong>{}</strong><small class=\"reference\">{}@{}</small></div>",
                    "<span><small>XP</small>{}</span><span class=\"mode\"><small>Modo</small>{}</span>",
                    "<span><small>Progresso</small><b data-progress>{}</b></span>",
                    "<span><small>Avaliação</small><b data-assessment>{}</b></span>",
                    "<span><small>Tempo</small>{} min</span><span><small>Download</small><b data-download>{}</b></span>",
                    "<div class=\"task-actions\">{}</div></li>"
                ),
                escape(&task.title),
                escape(&task.source),
                escape(&task.key),
                xp_text(task.xp),
                mode,
                progress,
                assessment,
                task.minutes,
                download,
                actions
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
            r#"<div class="language-field"><label for="language">Linguagem</label><select id="language"><option value="" disabled{}>Selecionar</option>"#,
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
    let middle = middle.replace("<!-- LANGUAGE -->", &control);
    format!("{MARKER}\n{head}{}{middle}{rows}{tail}", escape(repository))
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
            "{} já existe e não é uma página do RKO. Escolha outro arquivo com --output.",
            output.display()
        ),
    ))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
