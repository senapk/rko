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
}

type Command = (&'static str, Option<&'static str>, Action);

const ACTIONS: [Command; 5] = [
    ("Abrir Preview", Some("p"), Action::Open(Tab::Preview)),
    ("Abrir Graph", Some("g"), Action::Open(Tab::Graph)),
    ("Abrir Log", Some("l"), Action::Open(Tab::Log)),
    ("Expandir todas as quests", Some("]"), Action::Expand(true)),
    ("Recolher todas as quests", Some("["), Action::Expand(false)),
];

#[derive(Default)]
pub(super) struct Palette {
    query: String,
    selected: usize,
    hits: Vec<(Rect, Action)>,
    task_action: Option<&'static str>,
}

pub(super) enum Outcome {
    Continue,
    Cancel,
    Run(Action),
}

pub(super) fn shortcut(event: &Event) -> bool {
    matches!(event, Event::Key(key) if key.kind == KeyEventKind::Press
        && (key.code == KeyCode::Char('P') && !key.modifiers.contains(KeyModifiers::CONTROL)
            || matches!(key.code, KeyCode::Char('p' | 'P'))
                && key.modifiers.contains(KeyModifiers::CONTROL)))
}

impl Palette {
    pub fn for_task(task: Option<&tko::catalog::CatalogTask>) -> Self {
        let task_action = task.map(|task| {
            if task.external && !task.downloaded {
                "Baixar ou abrir tarefa selecionada"
            } else if task.evaluation == tko::catalog::EvalMode::None {
                "Abrir leitura da tarefa"
            } else {
                "Criar rascunho ou executar testes da tarefa"
            }
        });
        Self {
            task_action,
            ..Self::default()
        }
    }

    fn matches(&self) -> Vec<Command> {
        let query = super::highlight::normalized(&self.query);
        self.task_action
            .into_iter()
            .map(|label| (label, Some("Enter"), Action::ActivateTask))
            .chain(ACTIONS)
            .filter(|(label, _, _)| {
                let label = super::highlight::normalized(label);
                query.split_whitespace().all(|word| label.contains(word))
            })
            .collect()
    }

    pub fn render(&mut self, frame: &mut Frame<'_>) {
        self.hits.clear();
        let screen = frame.area();
        let width = screen.width.min(58);
        let height = screen.height.min(11);
        let area = Rect::new(
            screen.x + (screen.width - width) / 2,
            screen.y + (screen.height - height) / 2,
            width,
            height,
        );
        let block = Block::default()
            .borders(Borders::ALL)
            .title(" Paleta de comandos ");
        let inner = block.inner(area);
        frame.render_widget(Clear, area);
        frame.render_widget(block, area);
        if inner.is_empty() {
            return;
        }
        frame.render_widget(
            Line::raw(format!("Buscar: {}▏", self.query)),
            Rect { height: 1, ..inner },
        );
        let visible = usize::from(inner.height.saturating_sub(2));
        let actions = self.matches();
        let offset = (self.selected + 1).saturating_sub(visible);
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
            let row = format!(" {:<5}  {label}", shortcut.unwrap_or(""));
            frame.render_widget(Paragraph::new(row).style(style), area);
            self.hits.push((area, action));
        }
        if inner.height > 1 {
            let hint = if visible > 0 && self.hits.is_empty() {
                "Nenhuma ação encontrada"
            } else {
                "Enter executa • Esc fecha"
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
