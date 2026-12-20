//! Task activation and the interactive test results view.
use ratatui::{
    Frame,
    layout::{Constraint, Layout},
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap},
};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use tko::{
    application::{
        run::{RunObserver, RunReport},
        task::TaskService,
        workspace::WorkspaceService,
    },
    catalog::{CatalogTask, EvalMode},
    config::LanguagesSettings,
    executor::{CaseStatus, SystemRunner},
    repository::Repository,
};

pub(super) enum Activation {
    Created(PathBuf),
    Preview,
    Tester(Tester),
}

struct Observer;
impl RunObserver for Observer {}

pub(super) struct Tester {
    reference: String,
    solution: PathBuf,
    report: RunReport,
    selected: usize,
    cases: Vec<tko::case::Case>,
    settings: LanguagesSettings,
    timeout: u64,
}

fn language(repository: &Repository) -> io::Result<String> {
    let text = fs::read_to_string(repository.paths.config_file())?;
    let config: toml::Value = toml::from_str(&text).map_err(io::Error::other)?;
    Ok(config
        .get("profile")
        .and_then(|v| v.get("language"))
        .and_then(toml::Value::as_str)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            config
                .get("preferences")
                .and_then(|v| v.get("lang"))
                .and_then(toml::Value::as_str)
        })
        .unwrap_or("")
        .to_owned())
}

fn solution(folder: &Path, lang: &str) -> Option<PathBuf> {
    if lang.is_empty() || !lang.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    for dir in [
        folder.to_owned(),
        folder.join(lang),
        folder.join("src").join(lang),
    ] {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        let mut files: Vec<_> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.is_file() && p.extension().and_then(|s| s.to_str()) == Some(lang))
            .collect();
        files.sort_by_key(|file| {
            (
                file.file_stem().is_none_or(|stem| stem != "draft"),
                file.clone(),
            )
        });
        if let Some(file) = files.into_iter().next() {
            return Some(file);
        }
    }
    None
}

fn create_draft(folder: &Path, lang: &str, settings: &LanguagesSettings) -> io::Result<PathBuf> {
    let setup = settings
        .get(lang)
        .ok_or_else(|| io::Error::other("Select a supported language first."))?;
    if !lang.chars().all(|c| c.is_ascii_alphanumeric()) || lang.is_empty() {
        return Err(io::Error::other("Invalid language extension."));
    }
    let directory = folder.join("src").join(lang);
    fs::create_dir_all(&directory)?;
    let path = directory.join(format!("draft.{lang}"));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    file.write_all(setup.draft.as_bytes())?;
    Ok(path)
}

pub(super) fn activate(
    repository: &Repository,
    task: &CatalogTask,
    global_languages: &Path,
    timeout: u64,
) -> Result<Activation, Box<dyn std::error::Error>> {
    let reference = format!("{}@{}", task.source, task.key);
    let service = TaskService::new(WorkspaceService::new(repository.clone()));
    let folder = service.resolve_folder(task)?;
    let folder = if task.external && !folder.join("README.md").is_file() {
        service.download(&reference, false)?
    } else {
        folder
    };
    if task.evaluation == EvalMode::None {
        return Ok(Activation::Preview);
    }
    let lang = language(repository)?;
    let settings = LanguagesSettings::load_with_fallback(
        global_languages,
        &folder.join("programming-languages.toml"),
    );
    let Some(solution) = solution(&folder, &lang) else {
        return Ok(Activation::Created(create_draft(
            &folder, &lang, &settings,
        )?));
    };
    let cases = tko::loader::discover(&folder, tko::loader::DEFAULT_DIRECTORY_PATTERN)
        .map_err(|error| io::Error::other(error.to_string()))?
        .into_iter()
        .map(|item| item.case)
        .collect();
    let mut tester = Tester {
        reference,
        solution,
        cases,
        settings: settings.clone(),
        timeout,
        report: RunReport {
            total: 0,
            passed: 0,
            percent: 0,
            untested: 0,
            compile_error: None,
            cases: Vec::new(),
        },
        selected: 0,
    };
    tester.run(repository, &settings, timeout)?;
    Ok(Activation::Tester(tester))
}

impl Tester {
    pub fn run(
        &mut self,
        repository: &Repository,
        settings: &LanguagesSettings,
        timeout: u64,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let service = TaskService::new(WorkspaceService::new(repository.clone()));
        self.report = service.run(
            &self.reference,
            &self.solution,
            timeout,
            SystemRunner,
            settings.clone(),
            &mut Observer,
        )?;
        self.selected = self.selected.min(self.report.cases.len().saturating_sub(1));
        Ok(())
    }

    pub fn rerun(&mut self, repository: &Repository) -> Result<(), Box<dyn std::error::Error>> {
        self.run(repository, &self.settings.clone(), self.timeout)
    }

    pub fn move_by(&mut self, delta: isize) {
        self.selected = self
            .selected
            .saturating_add_signed(delta)
            .min(self.report.cases.len().saturating_sub(1));
    }

    pub fn render(&self, frame: &mut Frame<'_>) {
        let areas = Layout::vertical([
            Constraint::Length(2),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(frame.area());
        frame.render_widget(
            Paragraph::new(format!(
                "{}  |  {}/{} passed ({}%)\n{}",
                self.reference,
                self.report.passed,
                self.report.total,
                self.report.percent,
                self.solution.display()
            )),
            areas[0],
        );
        let columns = Layout::horizontal([Constraint::Percentage(32), Constraint::Percentage(68)])
            .split(areas[1]);
        let items = self
            .report
            .cases
            .iter()
            .map(|case| {
                let (mark, color) = match case.execution.status {
                    CaseStatus::Success => ("✓", Color::Green),
                    CaseStatus::WrongOutput => ("✗", Color::Red),
                    CaseStatus::ExecutionError => ("!", Color::Yellow),
                };
                ListItem::new(format!("{mark} {}", case.name)).style(Style::default().fg(color))
            })
            .collect::<Vec<_>>();
        let mut state = ListState::default()
            .with_selected((!self.report.cases.is_empty()).then_some(self.selected));
        frame.render_stateful_widget(
            List::new(items)
                .block(Block::default().borders(Borders::ALL).title("Cases"))
                .highlight_symbol("› "),
            columns[0],
            &mut state,
        );
        let detail = if let Some(error) = &self.report.compile_error {
            format!("Compilation failed\n{error}")
        } else if let Some(case) = self.report.cases.get(self.selected) {
            format!(
                "Input\n{}\n\nExpected\n{}\n\nReceived\n{}\n\nStderr\n{}",
                self.cases
                    .get(self.selected)
                    .map_or("", |c| c.input.as_str()),
                self.cases
                    .get(self.selected)
                    .map_or("", |c| c.expected.as_str()),
                case.execution.received,
                case.execution.execution.stderr
            )
        } else {
            "No test cases found.".into()
        };
        frame.render_widget(
            Paragraph::new(detail)
                .wrap(Wrap { trim: false })
                .block(Block::default().borders(Borders::ALL).title("Result")),
            columns[1],
        );
        frame.render_widget(
            Paragraph::new(Line::from("↑/↓ select  r rerun  Esc back")),
            areas[2],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draft_is_never_overwritten_and_solution_is_detected() {
        let folder = std::env::temp_dir().join(format!("rko-tester-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let settings = LanguagesSettings::defaults();
        let draft = create_draft(&folder, "py", &settings).unwrap();
        fs::write(&draft, "student work").unwrap();
        assert!(create_draft(&folder, "py", &settings).is_err());
        assert_eq!(fs::read_to_string(&draft).unwrap(), "student work");
        assert_eq!(solution(&folder, "py"), Some(draft));
        assert!(create_draft(&folder, "../py", &settings).is_err());
        fs::remove_dir_all(folder).unwrap();
    }
}
