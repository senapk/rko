//! Presentation state for the side panel.
use ratatui::{
    Frame,
    layout::{Alignment, Position, Rect},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Wrap},
};
use std::io;
use tko::{
    application::{task::TaskService, workspace::WorkspaceService},
    history::HistorySource,
    repository::Repository,
};

#[derive(Clone, Copy, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Tab {
    #[default]
    Preview,
    Graph,
    Log,
}

const TABS: [(&str, Tab); 3] = [
    ("Preview", Tab::Preview),
    ("Graph", Tab::Graph),
    ("Log", Tab::Log),
];

pub(super) struct Panel {
    pub tab: Tab,
    pub scroll: u16,
    reference: Option<String>,
    content: String,
    task_graph_by_time: bool,
    quest_graph_matrix: bool,
    quest: bool,
    references: Vec<String>,
    pub mouse_position: Option<Position>,
}

impl Default for Panel {
    fn default() -> Self {
        Self {
            tab: Tab::Preview,
            scroll: 0,
            reference: None,
            task_graph_by_time: false,
            quest_graph_matrix: false,
            quest: false,
            references: Vec::new(),
            mouse_position: None,
            content: "Select a task to view its details.".into(),
        }
    }
}

impl Panel {
    pub fn set_references(&mut self, references: Vec<String>) {
        self.references = references;
    }

    pub fn select(&mut self, reference: Option<&str>, quest: bool, repository: &Repository) {
        if self.reference.as_deref() == reference && self.quest == quest {
            return;
        }
        self.reference = reference.map(str::to_owned);
        self.quest = quest;
        self.reload(repository);
    }

    pub fn switch(&mut self, repository: &Repository) {
        self.tab = match self.tab {
            Tab::Preview => Tab::Graph,
            Tab::Graph => Tab::Log,
            Tab::Log => Tab::Preview,
        };
        self.reload(repository);
    }

    pub fn click_tab(&mut self, area: Rect, column: u16, row: u16, repository: &Repository) {
        if row != area.y || column <= area.x || column >= area.right().saturating_sub(1) {
            return;
        }
        let width: u16 = TABS.iter().map(|(label, _)| tab_width(label)).sum();
        let mut start = area.x + 1 + area.width.saturating_sub(2).saturating_sub(width) / 2;
        if column < start {
            return;
        }
        for (label, tab) in TABS {
            let end = start.saturating_add(tab_width(label));
            if column < end.saturating_sub(1) {
                if self.tab != tab {
                    self.tab = tab;
                    self.reload(repository);
                }
                return;
            }
            if column < end {
                return;
            }
            start = end;
        }
    }

    pub fn restore_view(&mut self, state: &toml::Value) {
        self.tab = state
            .get("panel_tab")
            .cloned()
            .and_then(|tab| tab.try_into().ok())
            .unwrap_or_default();
        self.task_graph_by_time = state
            .get("task_graph_by_time")
            .and_then(toml::Value::as_bool)
            .unwrap_or_default();
        self.quest_graph_matrix = state
            .get("quest_graph_matrix")
            .and_then(toml::Value::as_bool)
            .unwrap_or_default();
    }

    pub fn save_view(&self, state: &mut toml::Table) -> io::Result<()> {
        state.insert(
            "panel_tab".into(),
            toml::Value::try_from(self.tab).map_err(io::Error::other)?,
        );
        state.insert("task_graph_by_time".into(), self.task_graph_by_time.into());
        state.insert("quest_graph_matrix".into(), self.quest_graph_matrix.into());
        Ok(())
    }

    fn graph_mode(&self) -> bool {
        if self.quest {
            self.quest_graph_matrix
        } else {
            self.task_graph_by_time
        }
    }

    fn set_graph_mode(&mut self, alternate: bool) {
        if self.quest {
            self.quest_graph_matrix = alternate;
        } else {
            self.task_graph_by_time = alternate;
        }
    }

    fn graph_modes(&self) -> [&'static str; 2] {
        if self.quest {
            ["Diário", "Matriz"]
        } else {
            ["Execuções", "Tempo"]
        }
    }

    pub fn click_graph_mode(&mut self, area: Rect, column: u16, row: u16) -> bool {
        if self.tab != Tab::Graph || !area.contains((column, row).into()) || row != area.y {
            return false;
        }
        let modes = self.graph_modes();
        let width: u16 = modes.iter().map(|label| tab_width(label)).sum();
        let mut start = area.x + area.width.saturating_sub(width) / 2;
        if column < start {
            return false;
        }
        for (index, label) in modes.into_iter().enumerate() {
            let end = start.saturating_add(tab_width(label));
            if column < end.saturating_sub(1) {
                self.set_graph_mode(index == 1);
                self.scroll = 0;
                return true;
            }
            if column < end {
                return false;
            }
            start = end;
        }
        false
    }

    pub fn toggle_graph(&mut self) {
        if self.tab == Tab::Graph {
            self.set_graph_mode(!self.graph_mode());
            self.scroll = 0;
        }
    }

    fn reload(&mut self, repository: &Repository) {
        self.scroll = 0;
        if self.tab == Tab::Graph {
            self.content.clear();
            return;
        }
        let Some(reference) = self.reference.as_deref() else {
            self.content = "Select a task to view its details.".into();
            return;
        };
        self.content = match self.tab {
            Tab::Preview => {
                let tasks = TaskService::new(WorkspaceService::new(repository.clone()));
                match tasks.folder(reference) {
                    Ok(folder) => match std::fs::read_to_string(folder.join("README.md")) {
                        Ok(text) if text.trim().is_empty() => "The source README is empty.".into(),
                        Ok(text) => text,
                        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                            "README unavailable in the local source.".into()
                        }
                        Err(_) => "Unable to read the source README.".into(),
                    },
                    Err(_) => "README unavailable in the local source.".into(),
                }
            }
            Tab::Graph => unreachable!(),
            Tab::Log => match repository.read_events(reference) {
                Ok(events) if events.is_empty() => "No history found.".into(),
                Ok(mut events) => {
                    events.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
                    events
                        .iter()
                        .map(|event| format!("{}  {}", event.timestamp, event.kind()))
                        .collect::<Vec<_>>()
                        .join("\n")
                }
                Err(error) => format!("Unable to read history: {error}"),
            },
        };
    }

    fn graph_content(
        &self,
        repository: &Repository,
        width: usize,
        height: usize,
    ) -> ratatui::text::Text<'static> {
        use ratatui::text::Text;
        use tko::{activity_graph, chart};
        if self.quest {
            let logs = match repository.load_legacy_log_events() {
                Ok(logs) => logs,
                Err(error) => return Text::from(format!("Unable to read daily history: {error}")),
            };
            let mut days = activity_graph::daily_log_days(&logs);
            if days.is_empty() {
                let events: Vec<_> = self
                    .references
                    .iter()
                    .filter_map(|reference| repository.read_events(reference).ok())
                    .flatten()
                    .collect();
                days = activity_graph::study_days(&events);
            }
            if days.is_empty() {
                return Text::from("No study time recorded.");
            }
            if self.graph_mode() {
                use chrono::{Datelike, Duration};
                let last = *days.keys().next_back().unwrap();
                let first_week =
                    last - Duration::days(last.weekday().num_days_from_sunday() as i64);
                let border =
                    |left, joint, right| format!("{left}{}{right}", ["─────"; 8].join(joint));
                let separator = border('├', "┼", '┤');
                let mut lines = vec![
                    border('┌', "┬", '┐'),
                    "│Week │ Sun │ Mon │ Tue │ Wed │ Thu │ Fri │ Sat │".to_owned(),
                ];
                for (index, row) in activity_graph::weekly_matrix(&days).into_iter().enumerate() {
                    let week = first_week - Duration::days(index as i64 * 7);
                    lines.push(separator.clone());
                    lines.push(format!(
                        "│{}│{}│",
                        week.format("%d/%m"),
                        row.iter()
                            .map(|cell| match cell {
                                Some(seconds) if *seconds > 0 => {
                                    format!("{:02}h{:02}", seconds / 3600, seconds % 3600 / 60)
                                }
                                _ => "     ".into(),
                            })
                            .collect::<Vec<_>>()
                            .join("│")
                    ));
                }
                lines.push(border('└', "┴", '┘'));
                return Text::from(lines.join("\n"));
            }
            let first = *days.first_key_value().unwrap().0;
            let last = *days.last_key_value().unwrap().0;
            let maximum = days.values().copied().max().unwrap_or(0);
            let total: i64 = days.values().sum();
            let mut sum = 0;
            let mut bars = vec![(1.0 / 7.0, 0.0)];
            let mut accumulated = vec![(0.0, 0.0)];
            for (i, day) in first.iter_days().take_while(|day| *day <= last).enumerate() {
                let seconds = days.get(&day).copied().unwrap_or(0);
                sum += seconds;
                let x = (i + 2) as f64 / 7.0;
                bars.extend([
                    (x, 0.0),
                    (x, seconds as f64 / maximum.max(1) as f64 * 100.0),
                    (x, 0.0),
                ]);
                accumulated.push((
                    (i + 1) as f64 / 7.0,
                    sum as f64 / total.max(1) as f64 * 100.0,
                ));
            }
            let format_time =
                |seconds: i64| format!("{:02}h{:02}", seconds / 3600, seconds / 60 % 60);
            let mut header = tko::styled_text::StyledText::default();
            header.push(
                tko::styled_text::TextStyle::parse("c"),
                format!("Máximo diário: {}  ", format_time(maximum)),
            );
            header.push(
                tko::styled_text::TextStyle::parse("m"),
                format!("Acumulado: {}", format_time(total)),
            );
            let mut lines = vec![header];
            lines.extend(
                chart::TerminalChart::new(
                    width,
                    height.saturating_sub(1),
                    vec![
                        chart::Series::new(bars, "c"),
                        chart::Series::new(accumulated, "m"),
                    ],
                    0.0,
                    Some(100.0),
                )
                .render(),
            );
            return centered_graph_labels(lines, 1);
        }
        let Some(reference) = &self.reference else {
            return Text::from("Select a quest or task.");
        };
        let events = match repository.load_history_events(reference) {
            Ok(events) => events,
            Err(error) => return Text::from(format!("Unable to read history: {error}")),
        };
        let legacy_events = match repository.load_legacy_log_events() {
            Ok(events) => events,
            Err(error) => return Text::from(format!("Unable to read history: {error}")),
        };
        let graph = chart::task_history_graph(reference, &legacy_events, &events);
        if graph.progress.len() <= 1 {
            return Text::from("No execution history found.");
        }
        use tko::{
            presentation,
            styled_text::{StyledText, TextStyle},
        };
        let mut legend = StyledText::default();
        legend.push(TextStyle::parse("m"), "Linhas  ");
        legend.push(TextStyle::parse("g"), "Progresso  ");
        if !self.graph_mode() {
            legend.push(TextStyle::parse("b"), "Tempo ativo  ");
        }
        legend.push(TextStyle::parse("r"), "█ Execução");
        legend.push(
            TextStyle::default(),
            if self.graph_mode() {
                "  X: minutos ativos"
            } else {
                "  X: execuções"
            },
        );
        let mut lines = vec![
            presentation::task_history_graph_summary(
                graph.actual_rate,
                graph.total_elapsed_minutes,
                graph.max_lines,
                graph.versions,
            ),
            legend,
        ];
        lines.extend(
            chart::TerminalChart::new(
                width,
                height.saturating_sub(2),
                graph.series(self.graph_mode()),
                0.0,
                Some(100.0),
            )
            .render(),
        );
        centered_graph_labels(lines, 2)
    }

    fn buttons<const N: usize>(
        &self,
        area: Rect,
        buttons: [(&str, bool); N],
    ) -> Vec<Span<'static>> {
        let width = buttons.iter().map(|(label, _)| tab_width(label)).sum();
        let mut x = area.x + area.width.saturating_sub(width) / 2;
        let mut spans = Vec::new();
        for (label, selected) in buttons {
            let width = tab_width(label);
            let hit = Rect::new(x, area.y, width - 1, 1).intersection(area);
            let hover = self
                .mouse_position
                .is_some_and(|position| hit.contains(position));
            let background = if selected {
                Color::Blue
            } else if hover {
                Color::Gray
            } else {
                Color::DarkGray
            };
            let foreground = if hover && !selected {
                Color::Black
            } else {
                Color::White
            };
            spans.push(Span::styled(
                format!(" {label}  "),
                Style::default().fg(foreground).bg(background),
            ));
            spans.push(Span::raw(" "));
            x = x.saturating_add(width);
        }
        spans
    }

    pub fn render(&self, frame: &mut Frame<'_>, area: Rect, repository: &Repository, active: bool) {
        let title_area = Rect::new(
            area.x.saturating_add(1),
            area.y,
            area.width.saturating_sub(2),
            1,
        );
        let spans = self.buttons(
            title_area,
            TABS.map(|(label, tab)| (label, self.tab == tab)),
        );
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(super::pane_border_style(active))
            .title(Line::from(spans).centered());
        if self.tab == Tab::Graph {
            let mut inner = block.inner(area);
            frame.render_widget(block, area);
            if inner.is_empty() {
                return;
            }
            let mode_area = Rect { height: 1, ..inner };
            let [first, second] = self.graph_modes();
            let modes = self.buttons(
                mode_area,
                [(first, !self.graph_mode()), (second, self.graph_mode())],
            );
            frame.render_widget(Line::from(modes).centered(), mode_area);
            inner.y += 1;
            inner.height -= 1;
            let content =
                self.graph_content(repository, inner.width as usize, inner.height as usize);
            frame.render_widget(
                Paragraph::new(content)
                    .wrap(Wrap { trim: false })
                    .scroll((self.scroll, 0)),
                inner,
            );
            return;
        }
        let content = if self.tab == Tab::Preview {
            super::markdown::render(&self.content)
        } else {
            ratatui::text::Text::from(self.content.clone())
        };
        frame.render_widget(
            Paragraph::new(content)
                .block(block)
                .wrap(Wrap { trim: false })
                .scroll((self.scroll, 0)),
            area,
        );
    }
}

fn tab_width(label: &str) -> u16 {
    Span::raw(label).width() as u16 + 4
}

fn centered_graph_labels(
    lines: Vec<tko::styled_text::StyledText>,
    label_count: usize,
) -> ratatui::text::Text<'static> {
    let mut text = chart_text(lines);
    for line in text.lines.iter_mut().take(label_count) {
        line.alignment = Some(Alignment::Center);
    }
    text
}

fn chart_text(lines: Vec<tko::styled_text::StyledText>) -> ratatui::text::Text<'static> {
    use ratatui::text::Text;
    Text::from(
        lines
            .into_iter()
            .map(|line| {
                Line::from(
                    line.runs
                        .into_iter()
                        .map(|run| {
                            let color = match run.style.foreground {
                                Some('g') => Color::Green,
                                Some('b') => Color::Blue,
                                Some('c') => Color::Cyan,
                                Some('m') => Color::Magenta,
                                Some('y') => Color::Yellow,
                                Some('r') => Color::Red,
                                Some('s') => Color::DarkGray,
                                _ => Color::Reset,
                            };
                            Span::styled(run.text, Style::default().fg(color))
                        })
                        .collect::<Vec<_>>(),
                )
            })
            .collect::<Vec<_>>(),
    )
}
