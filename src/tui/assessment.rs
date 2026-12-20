use crossterm::event::{Event, KeyCode, KeyEventKind, MouseButton, MouseEventKind};
use ratatui::{
    Frame,
    layout::{Position, Rect},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Padding, Paragraph},
};
use tko::{application::assessment::Assessment, repository::Repository};

const STUDY_LEVELS: [u32; 20] = [
    5, 10, 20, 30, 45, 60, 80, 100, 120, 150, 180, 210, 240, 270, 300, 360, 420, 480, 540, 600,
];

const LABELS: [&str; 7] = [
    "Percentual concluído",
    "Tempo de estudo e código",
    "Modo de avaliação",
    "O que fez ou falta fazer?",
    "Como e com quem fez?",
    "Ferramentas usadas, incluindo IA",
    "O que aprendeu ou precisa estudar?",
];

fn study_index(minutes: u32) -> usize {
    STUDY_LEVELS
        .iter()
        .enumerate()
        .min_by_key(|(_, level)| level.abs_diff(minutes))
        .map_or(0, |(index, _)| index)
}

pub struct Form {
    pub draft: Assessment,
    focus: usize,
    error: String,
    fields: Rect,
    offset: usize,
    controls: Rect,
    actions: Rect,
}

pub enum Outcome {
    Editing,
    Cancel,
    Saved,
}

impl Form {
    pub fn new(mut draft: Assessment) -> Self {
        draft.study = STUDY_LEVELS[study_index(draft.study)];
        Self {
            focus: usize::from(!draft.editable_rate),
            draft,
            error: String::new(),
            fields: Rect::default(),
            offset: 0,
            controls: Rect::default(),
            actions: Rect::default(),
        }
    }

    fn enabled(&self, field: usize) -> bool {
        match field {
            0 => self.draft.editable_rate,
            3..=6 => self.draft.enabled(field - 3),
            _ => true,
        }
    }

    fn ready(&self) -> bool {
        self.draft
            .answers
            .iter()
            .enumerate()
            .all(|(index, answer)| !self.draft.enabled(index) || !answer.trim().is_empty())
    }

    fn control_style(&self, field: usize) -> Style {
        if !self.enabled(field) || (field == 7 && !self.ready()) {
            Style::default().fg(Color::DarkGray)
        } else if self.focus == field {
            Style::default().fg(Color::White).bg(Color::Blue)
        } else {
            Style::default().fg(Color::White).bg(Color::DarkGray)
        }
    }

    pub fn render(&mut self, frame: &mut Frame<'_>) {
        let screen = frame.area();
        let width = screen.width.min(100);
        let height = screen.height.min(23);
        let area = Rect::new(
            screen.x + (screen.width - width) / 2,
            screen.y + (screen.height - height) / 2,
            width,
            height,
        );
        let block = Block::default()
            .title(" Autoavaliação ")
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(Color::LightBlue))
            .padding(Padding::horizontal(2));
        let inner = block.inner(area);
        frame.render_widget(Clear, area);
        frame.render_widget(block, area);
        self.fields = Rect::default();
        self.controls = Rect::default();
        self.actions = Rect::default();
        if inner.is_empty() {
            return;
        }

        let footer_height = inner.height.min(5);
        let top = u16::from(inner.height > 8);
        let row_height = if inner.height >= 20 { 2 } else { 1 };
        let visible =
            usize::from((inner.height.saturating_sub(footer_height + top) / row_height).min(7));
        self.offset = (self.focus.min(6) + 1).saturating_sub(visible);
        let y = inner.y + top;
        let label_width = (inner.width / 2).min(37);
        self.fields = Rect::new(inner.x, y, inner.width, visible as u16 * row_height);
        self.controls = Rect::new(
            inner.x + label_width,
            y,
            inner.width - label_width,
            row_height,
        );
        for (row, field) in (self.offset..7).take(visible).enumerate() {
            let y = y + row as u16 * row_height;
            let label_style = if !self.enabled(field) {
                Style::default().fg(Color::DarkGray)
            } else if field >= 3 && self.draft.answers[field - 3].trim().is_empty() {
                Style::default().fg(Color::Yellow)
            } else {
                Style::default()
            };
            frame.render_widget(
                Line::styled(LABELS[field], label_style),
                Rect::new(inner.x, y, label_width.saturating_sub(1), 1),
            );
            let area = Rect::new(self.controls.x, y, self.controls.width, 1);
            let style = self.control_style(field);
            let line = match field {
                0 | 1 => {
                    let (fraction, value) = if field == 0 {
                        (
                            f64::from(self.draft.rate) / 100.0,
                            format!("{}%", self.draft.rate),
                        )
                    } else {
                        let minutes = self.draft.study;
                        (
                            (study_index(minutes) + 1) as f64 / STUDY_LEVELS.len() as f64,
                            format!("{}h{:02}", minutes / 60, minutes % 60),
                        )
                    };
                    let bar = usize::from(area.width.saturating_sub(8));
                    let filled = (bar as f64 * fraction).round() as usize;
                    Line::from(vec![
                        Span::styled("█".repeat(filled) + &"░".repeat(bar - filled), style),
                        Span::styled(format!("  {value:>6}"), style),
                    ])
                }
                2 => Line::from(vec![
                    Span::styled(
                        if self.draft.boss {
                            " ○ Estudo "
                        } else {
                            " ● Estudo "
                        },
                        style,
                    ),
                    Span::styled(
                        if self.draft.boss {
                            " ● Avaliação "
                        } else {
                            " ○ Avaliação "
                        },
                        style,
                    ),
                ]),
                _ => {
                    let answer = self.draft.answers[field - 3].replace(['\r', '\n'], " ");
                    let value = if !self.enabled(field) {
                        "—".to_owned()
                    } else if self.focus == field {
                        let mut tail = answer.as_str();
                        while Span::raw(tail).width() > usize::from(area.width.saturating_sub(2)) {
                            tail = &tail[tail.chars().next().unwrap().len_utf8()..];
                        }
                        format!(" {tail}▏")
                    } else {
                        format!(" {answer}")
                    };
                    frame.render_widget(Block::default().style(style), area);
                    Line::styled(value, style)
                }
            };
            frame.render_widget(line, area);
        }

        let footer_y = inner.bottom() - footer_height;
        let declaration = if self.draft.boss {
            "Avaliação: sem pesquisa, ajuda externa ou IA."
        } else {
            "Estudo: pesquisa, ajuda externa e IA são permitidas."
        };
        let actions = Line::from(vec![
            Span::styled(" Salvar ", self.control_style(7)),
            Span::raw("  "),
            Span::styled(" Cancelar ", self.control_style(8)),
        ])
        .right_aligned();
        frame.render_widget(
            Paragraph::new(vec![
                Line::styled(declaration, Style::default().fg(Color::Yellow)),
                Line::raw("Tab campo  ←/→ ajustar  Esc cancelar"),
                Line::styled(self.error.as_str(), Style::default().fg(Color::LightRed)),
                actions,
            ]),
            Rect::new(inner.x, footer_y, inner.width, footer_height),
        );
        if footer_height >= 4 && inner.width >= 20 {
            self.actions = Rect::new(inner.right() - 20, footer_y + 3, 20, 1);
        }
    }

    pub fn handle(&mut self, event: &Event, repository: &Repository) -> Outcome {
        let code = match event {
            Event::Key(key) if matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) => {
                key.code
            }
            Event::Mouse(mouse) if mouse.kind == MouseEventKind::Down(MouseButton::Left) => {
                let position = Position::new(mouse.column, mouse.row);
                if self.actions.contains(position) {
                    match mouse.column - self.actions.x {
                        0..=7 => self.focus = 7,
                        10..=19 => self.focus = 8,
                        _ => return Outcome::Editing,
                    }
                    KeyCode::Enter
                } else if self.fields.contains(position) {
                    let row_height = self.controls.height.max(1);
                    let field = self.offset + usize::from((mouse.row - self.fields.y) / row_height);
                    if !self.enabled(field) {
                        return Outcome::Editing;
                    }
                    self.focus = field;
                    if mouse.column >= self.controls.x {
                        let x = mouse.column - self.controls.x;
                        let width = self.controls.width.saturating_sub(8);
                        if field < 2 && x < width {
                            let fraction = f64::from(x) / f64::from(width.saturating_sub(1).max(1));
                            if field == 0 {
                                self.draft.rate = (fraction * 100.0).round() as u8;
                            } else {
                                self.draft.study = STUDY_LEVELS
                                    [(fraction * (STUDY_LEVELS.len() - 1) as f64).round() as usize];
                            }
                        } else if field == 2 {
                            self.draft.boss = x >= 10;
                        }
                    }
                    return Outcome::Editing;
                } else {
                    return Outcome::Editing;
                }
            }
            _ => return Outcome::Editing,
        };
        match code {
            KeyCode::Esc => return Outcome::Cancel,
            KeyCode::Enter if self.focus == 8 => return Outcome::Cancel,
            KeyCode::Enter if self.focus == 7 => match self.draft.save(repository) {
                Ok(()) => return Outcome::Saved,
                Err(error) => self.error = error.to_string(),
            },
            KeyCode::Tab | KeyCode::BackTab | KeyCode::Up | KeyCode::Down | KeyCode::Enter => {
                let step = if matches!(code, KeyCode::BackTab | KeyCode::Up) {
                    8
                } else {
                    1
                };
                loop {
                    self.focus = (self.focus + step) % 9;
                    if self.enabled(self.focus) {
                        break;
                    }
                }
            }
            KeyCode::Home | KeyCode::End if self.focus < 2 => {
                let maximum = code == KeyCode::End;
                if self.focus == 0 {
                    self.draft.rate = if maximum { 100 } else { 0 };
                } else {
                    self.draft.study =
                        STUDY_LEVELS[if maximum { STUDY_LEVELS.len() - 1 } else { 0 }];
                }
            }
            KeyCode::Left | KeyCode::Right => {
                let increment = code == KeyCode::Right;
                match self.focus {
                    0 => {
                        self.draft.rate = if increment {
                            self.draft.rate.saturating_add(5).min(100)
                        } else {
                            self.draft.rate.saturating_sub(5)
                        }
                    }
                    1 => {
                        let index = study_index(self.draft.study);
                        let next = if increment {
                            (index + 1).min(STUDY_LEVELS.len() - 1)
                        } else {
                            index.saturating_sub(1)
                        };
                        self.draft.study = STUDY_LEVELS[next];
                    }
                    2 => self.draft.boss = !self.draft.boss,
                    _ => {}
                }
            }
            KeyCode::Char(c) if (3..=6).contains(&self.focus) && !c.is_control() => {
                self.draft.answers[self.focus - 3].push(c)
            }
            KeyCode::Backspace if (3..=6).contains(&self.focus) => {
                self.draft.answers[self.focus - 3].pop();
            }
            _ => {}
        }
        Outcome::Editing
    }
}
