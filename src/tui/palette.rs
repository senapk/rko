use crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind};
use ratatui::{
    Frame,
    layout::{Position, Rect},
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Clear, Paragraph},
};

use super::panel::Tab;

#[derive(Clone, Copy)]
pub(super) enum Action {
    Open(Tab),
    ActivateTask,
    Expand(bool),
    LanguageMenu,
    SetLanguage(usize),
    Timeline,
    ToggleStatistics,
    UpdateTask,
    DeleteTask,
    ConfirmDelete,
    CancelDelete,
}

type Command = (&'static str, Option<&'static str>, Action);

const ACTIONS: [Command; 8] = [
    ("View: Graph Tab", Some("G"), Action::Open(Tab::Graph)),
    ("View: Preview Tab", Some("P"), Action::Open(Tab::Preview)),
    ("View: Debug Tab", Some("D"), Action::Open(Tab::Log)),
    ("View: Statistics", Some("S"), Action::ToggleStatistics),
    ("View: Timeline", Some("T"), Action::Timeline),
    ("Expand all quests", Some("]"), Action::Expand(true)),
    ("Collapse all quests", Some("["), Action::Expand(false)),
    (
        "Change programming language",
        Some("L"),
        Action::LanguageMenu,
    ),
];

#[derive(Default)]
pub(super) struct Palette {
    query: String,
    selected: usize,
    hits: Vec<(Rect, Action)>,
    task_action: Option<&'static str>,
    task_actions: Vec<(&'static str, Action)>,
    languages: Option<Vec<(String, String)>>,
    confirmation_title: Option<String>,
    confirmation_key: Option<String>,
}

pub(super) enum Outcome {
    Continue,
    Cancel,
    Run(Action),
}

pub(super) fn shortcut(event: &Event) -> bool {
    matches!(event, Event::Key(key) if key.kind == KeyEventKind::Press
        && matches!(key.code, KeyCode::Char('p' | 'P'))
        && key.modifiers.contains(KeyModifiers::CONTROL))
}

impl Palette {
    pub fn for_task(task: Option<&tko::catalog::CatalogTask>) -> Self {
        let task_action = task.map(|task| {
            if task.external && !task.available_locally {
                "Download or open selected task"
            } else if task.evaluation == tko::catalog::EvalMode::None {
                "Open task reading"
            } else {
                "Create draft or run task tests"
            }
        });
        let task_actions = task
            .filter(|task| task.external && task.available_locally)
            .map_or_else(Vec::new, |_| {
                vec![
                    (
                        "Download updated task materials (keep code)",
                        Action::UpdateTask,
                    ),
                    ("Delete downloaded task", Action::DeleteTask),
                ]
            });
        Self {
            task_action,
            task_actions,
            ..Self::default()
        }
    }

    pub fn for_delete_confirmation(task_title: &str, task_key: &str) -> Self {
        Self {
            confirmation_title: Some(format!("Delete {task_title}?")),
            confirmation_key: Some(task_key.to_owned()),
            ..Self::default()
        }
    }

    pub fn for_languages(options: Vec<String>, current: &str) -> Self {
        let selected = options
            .iter()
            .position(|language| language == current)
            .unwrap_or(0);
        let languages = options
            .into_iter()
            .map(|language| {
                let label = tko::application::language::label(&language);
                let label = if language == current {
                    format!("✓ {label}")
                } else {
                    label
                };
                (language, label)
            })
            .collect();
        Self {
            languages: Some(languages),
            selected,
            ..Self::default()
        }
    }

    pub fn language(&self, index: usize) -> Option<&str> {
        self.languages
            .as_ref()?
            .get(index)
            .map(|(language, _)| language.as_str())
    }

    fn matches(&self) -> Vec<(&str, Option<&'static str>, Action)> {
        let query = super::highlight::normalized(&self.query);
        let mut commands: Vec<_> = if let Some(languages) = &self.languages {
            languages
                .iter()
                .enumerate()
                .map(|(index, (_, label))| (label.as_str(), None, Action::SetLanguage(index)))
                .collect()
        } else if let Some(key) = &self.confirmation_key {
            let mut confirm = Vec::new();
            if self.query == *key {
                confirm.push((
                    "Confirm: delete task folder and keep audit history",
                    None,
                    Action::ConfirmDelete,
                ));
            }
            confirm.push(("Cancel", None, Action::CancelDelete));
            return confirm;
        } else {
            self.task_action
                .into_iter()
                .map(|label| (label, Some("Enter"), Action::ActivateTask))
                .chain(
                    self.task_actions
                        .iter()
                        .map(|(label, action)| (*label, None, *action)),
                )
                .chain(ACTIONS)
                .collect()
        };
        commands.retain(|(label, _, _)| {
            let label = super::highlight::normalized(label);
            query.split_whitespace().all(|word| label.contains(word))
        });
        commands
    }

    pub fn render(&mut self, frame: &mut Frame<'_>) {
        self.hits.clear();
        let screen = frame.area();
        let width = screen.width.min(58);
        let height = screen
            .height
            .min(if self.languages.is_some() { 15 } else { 11 });
        let area = Rect::new(
            screen.x + (screen.width - width) / 2,
            screen.y + (screen.height - height) / 2,
            width,
            height,
        );
        let block = Block::default().borders(Borders::ALL).title(
            self.confirmation_title.as_deref().map_or_else(
                || {
                    if self.languages.is_some() {
                        " Programming language "
                    } else {
                        " Command palette "
                    }
                },
                |title| title,
            ),
        );
        let inner = block.inner(area);
        frame.render_widget(Clear, area);
        frame.render_widget(block, area);
        if inner.is_empty() {
            return;
        }
        frame.render_widget(
            Line::raw(self.confirmation_key.as_ref().map_or_else(
                || format!("Search: {}▏", self.query),
                |key| format!("Type {key} to confirm: {}▏", self.query),
            )),
            Rect { height: 1, ..inner },
        );
        let visible = usize::from(inner.height.saturating_sub(2));
        let actions = self.matches();
        let offset = (self.selected + 1).saturating_sub(visible);
        let mut hits = Vec::new();
        for (row, (label, shortcut, action)) in
            actions.into_iter().skip(offset).take(visible).enumerate()
        {
            let area = Rect {
                y: inner.y + 1 + row as u16,
                height: 1,
                ..inner
            };
            let style = if offset + row == self.selected {
                Style::default().fg(Color::Black).bg(Color::LightYellow)
            } else {
                Style::default()
            };
            let row = format!(" {:<8}  {label}", shortcut.unwrap_or(""));
            frame.render_widget(Paragraph::new(row).style(style), area);
            hits.push((area, action));
        }
        self.hits = hits;
        if inner.height > 1 {
            let hint = if visible > 0 && self.hits.is_empty() {
                "No matching actions"
            } else {
                "Enter run • Esc close"
            };
            frame.render_widget(
                Line::raw(hint),
                Rect {
                    y: inner.bottom() - 1,
                    height: 1,
                    ..inner
                },
            );
        }
    }

    pub fn handle(&mut self, event: &Event) -> Outcome {
        match event {
            Event::Key(key) if matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) => {
                match key.code {
                    KeyCode::Esc => return Outcome::Cancel,
                    KeyCode::Enter => {
                        if let Some((_, _, action)) = self.matches().get(self.selected) {
                            return Outcome::Run(*action);
                        }
                    }
                    KeyCode::Up => self.selected = self.selected.saturating_sub(1),
                    KeyCode::Down => {
                        self.selected =
                            (self.selected + 1).min(self.matches().len().saturating_sub(1))
                    }
                    KeyCode::Backspace => {
                        self.query.pop();
                        self.selected = 0;
                    }
                    KeyCode::Char(c)
                        if !c.is_control()
                            && !key
                                .modifiers
                                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                    {
                        self.query.push(c);
                        self.selected = 0;
                    }
                    _ => {}
                }
            }
            Event::Mouse(mouse) if mouse.kind == MouseEventKind::Down(MouseButton::Left) => {
                let point = Position::new(mouse.column, mouse.row);
                if let Some((_, action)) = self.hits.iter().find(|(area, _)| area.contains(point)) {
                    return Outcome::Run(*action);
                }
            }
            _ => {}
        }
        Outcome::Continue
    }
}
