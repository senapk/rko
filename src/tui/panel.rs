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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Tab {
    #[default]
    Preview,
    Graph,
    Log,
}

fn tab_index(tab: Tab) -> usize {
    match tab {
        Tab::Preview => 0,
        Tab::Graph => 1,
        Tab::Log => 2,
    }
}

fn tab_label(tab: Tab) -> &'static str {
    match tab {
        Tab::Preview => "Preview",
        Tab::Graph => "Graph",
        Tab::Log => "Debug",
    }
}

/// Focus and visibility are independent so the tree can retain a side view.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Views {
    open: Vec<Tab>,
    visible: Option<Tab>,
    focus: Option<Tab>,
}

impl Default for Views {
    fn default() -> Self {
        Self {
            open: vec![Tab::Preview],
            visible: Some(Tab::Preview),
            focus: None,
        }
    }
}

impl Views {
    fn open(&mut self, tab: Tab) {
        if !self.open.contains(&tab) {
            self.open.push(tab);
        }
        self.visible = Some(tab);
        self.focus = Some(tab);
    }

    fn cycle(&mut self, reverse: bool) {
        if self.open.is_empty() {
            return;
        }
        let next = match self.focus {
            None if reverse => self.open.last().copied(),
            None => self.open.first().copied(),
            Some(tab) => {
                let index = self.open.iter().position(|t| *t == tab).unwrap_or(0);
                if reverse {
                    index.checked_sub(1).map(|i| self.open[i])
                } else {
                    self.open.get(index + 1).copied()
                }
            }
        };
        self.focus = next;
        if let Some(tab) = next {
            self.visible = Some(tab);
        }
    }

    fn close(&mut self) {
        let Some(tab) = self.visible else {
            return;
        };
        self.close_tab(tab);
    }

    fn close_tab(&mut self, tab: Tab) {
        let Some(index) = self.open.iter().position(|t| *t == tab) else {
            return;
        };
        self.open.remove(index);
        let next = self.open.get(index).or_else(|| self.open.last()).copied();
        if self.visible == Some(tab) {
            self.visible = next;
        }
        if self.focus == Some(tab) {
            self.focus = next;
        }
    }

    fn focus_tree(&mut self) {
        self.focus = None;
    }

    fn hide(&mut self) {
        self.visible = None;
        self.focus = None;
    }
}

pub(super) struct Panel {
    views: Views,
    scroll: u16,
    tab_scroll: [u16; 3],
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
            views: Views::default(),
            scroll: 0,
            tab_scroll: [0; 3],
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
    pub fn scroll_by(&mut self, lines: i16) {
        if self.tab() != Tab::Graph {
            self.scroll = self.scroll.saturating_add_signed(lines);
        }
    }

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

    pub fn tab(&self) -> Tab {
        self.views.visible.unwrap_or_default()
    }
    pub fn is_open(&self) -> bool {
        self.views.visible.is_some()
    }
    pub fn details_active(&self) -> bool {
        self.views.focus.is_some()
    }
    pub fn focus_tree(&mut self) {
        self.views.focus_tree();
    }
    pub fn cycle(&mut self, reverse: bool, repository: &Repository) {
        let previous = self.views.visible;
        self.views.cycle(reverse);
        if previous != self.views.visible {
            self.change_view(previous, repository);
        }
    }
    pub fn open(&mut self, tab: Tab, repository: &Repository) {
        let previous = self.views.visible;
        if previous == Some(tab) {
            self.views.hide();
        } else {
            self.views.open(tab);
        }
        if previous != self.views.visible {
            self.change_view(previous, repository);
        }
    }
    pub fn close(&mut self, repository: &Repository) {
        let previous = self.views.visible;
        self.views.close();
        self.change_view(previous, repository);
    }

    fn change_view(&mut self, previous: Option<Tab>, repository: &Repository) {
        if let Some(tab) = previous {
            self.tab_scroll[tab_index(tab)] = self.scroll;
        }
        self.reload(repository);
        if let Some(tab) = self.views.visible {
            self.scroll = self.tab_scroll[tab_index(tab)];
        }
    }

    pub fn click_tab(&mut self, area: Rect, column: u16, row: u16, repository: &Repository) {
        if row != area.y || column <= area.x || column >= area.right().saturating_sub(1) {
            return;
        }
        let tabs: Vec<_> = self
            .views
            .open
            .iter()
            .map(|tab| (closable_label(*tab), *tab))
            .collect();
        let width: u16 = tabs.iter().map(|(label, _)| tab_width(label)).sum();
        let title_area = tab_button_area(area);
        let mut start = title_area.x + title_area.width.saturating_sub(width) / 2;
        for (label, tab) in tabs {
            let end = start.saturating_add(tab_width(&label));
            if column >= start && column < end.saturating_sub(1) {
                if column >= end.saturating_sub(4) {
                    if self.views.visible == Some(tab) {
                        self.close(repository);
                    } else {
                        self.views.close_tab(tab);
                    }
                } else {
                    self.open(tab, repository);
                }
                return;
            }
            start = end;
        }
    }

    pub fn restore_view(&mut self, state: &toml::Value) {
        let visible: Option<Tab> = state
            .get("panel_tab")
            .cloned()
            .and_then(|v| v.try_into().ok());
        if let Some(open) = state
            .get("panel_tabs")
            .cloned()
            .and_then(|v| v.try_into::<Vec<Tab>>().ok())
        {
            self.views.open.clear();
            for tab in open {
                if !self.views.open.contains(&tab) {
                    self.views.open.push(tab);
                }
            }
            self.views.visible = visible
                .filter(|t| self.views.open.contains(t))
                .or_else(|| self.views.open.first().copied());
        } else if let Some(tab) = visible {
            self.views.open(tab);
        }
        self.views.focus_tree();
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
        if self.is_open() {
            state.insert(
                "panel_tab".into(),
                toml::Value::try_from(self.tab()).map_err(io::Error::other)?,
            );
        } else {
            state.remove("panel_tab");
        }
        state.insert(
            "panel_tabs".into(),
            toml::Value::try_from(self.views.open.clone()).map_err(io::Error::other)?,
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
            ["Daily", "Matrix"]
        } else {
            ["Runs", "Time"]
        }
    }

    pub fn click_graph_mode(&mut self, area: Rect, column: u16, row: u16) -> bool {
        if self.tab() != Tab::Graph || !area.contains((column, row).into()) || row != area.y {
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

    pub(super) fn reload(&mut self, repository: &Repository) {
        self.scroll = 0;
        if !self.is_open() {
            self.content.clear();
            return;
        }
        if self.tab() == Tab::Graph {
            self.content.clear();
            return;
        }
        let Some(reference) = self.reference.as_deref() else {
            self.content = "Select a task to view its details.".into();
            return;
        };
        self.content = match self.tab() {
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
            Tab::Log => super::activity_log::inspect(repository, reference),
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
                format!("Daily maximum: {}  ", format_time(maximum)),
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
        legend.push(TextStyle::parse("g"), "Progress  ");
        if !self.graph_mode() {
            legend.push(TextStyle::parse("b"), "Active time  ");
        }
        legend.push(TextStyle::parse("r"), "█ Run");
        legend.push(
            TextStyle::default(),
            if self.graph_mode() {
                "  X: active minutes"
            } else {
                "  X: runs"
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
        self.button_spans(area, &buttons)
    }

    fn button_spans(&self, area: Rect, buttons: &[(&str, bool)]) -> Vec<Span<'static>> {
        let width = buttons.iter().map(|(label, _)| tab_width(label)).sum();
        let mut x = area.x + area.width.saturating_sub(width) / 2;
        let mut spans = Vec::new();
        for &(label, selected) in buttons {
            let width = tab_width(label);
            let hit = Rect::new(x, area.y, width - 1, 1).intersection(area);
            let hover = self
                .mouse_position
                .is_some_and(|position| hit.contains(position));
            let background = if selected {
                Color::LightYellow
            } else if hover {
                Color::Gray
            } else {
                Color::DarkGray
            };
            let foreground = if selected || hover {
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

    pub fn render(
        &mut self,
        frame: &mut Frame<'_>,
        area: Rect,
        repository: &Repository,
        active: bool,
    ) {
        let tabs: Vec<_> = self
            .views
            .open
            .iter()
            .map(|tab| (closable_label(*tab), self.tab() == *tab))
            .collect();
        let labels: Vec<_> = tabs
            .iter()
            .map(|(label, selected)| (label.as_str(), *selected))
            .collect();
        let mut spans = vec![Span::raw(" ")];
        spans.extend(self.button_spans(tab_button_area(area), &labels));
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(super::pane_border_style(active))
            .title(Line::from(spans).centered());
        if self.tab() == Tab::Graph {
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
            frame.render_widget(Paragraph::new(content).wrap(Wrap { trim: false }), inner);
            return;
        }
        let content = if self.tab() == Tab::Preview {
            super::markdown::render(&self.content)
        } else {
            ratatui::text::Text::from(self.content.clone())
        };
        let inner = block.inner(area);
        let paragraph = Paragraph::new(content).wrap(Wrap { trim: false });
        let total = paragraph.line_count(inner.width);
        let max_scroll = total.saturating_sub(usize::from(inner.height));
        self.scroll = usize::from(self.scroll).min(max_scroll) as u16;
        frame.render_widget(paragraph.block(block).scroll((self.scroll, 0)), area);
        if !inner.is_empty() {
            super::render_scrollbar(
                frame,
                Rect {
                    x: area.x,
                    width: area.width,
                    ..inner
                },
                total,
                usize::from(self.scroll),
            );
        }
    }
}

fn tab_button_area(frame: Rect) -> Rect {
    // Reserve both border corners and the blank before the first tab.
    Rect::new(
        frame.x.saturating_add(2),
        frame.y,
        frame.width.saturating_sub(3),
        1,
    )
}

fn closable_label(tab: Tab) -> String {
    format!("{} ×", tab_label(tab))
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

#[cfg(test)]
mod view_tests {
    use super::*;

    fn all() -> Views {
        let mut views = Views::default();
        views.open.clear();
        views.visible = None;
        for tab in [Tab::Graph, Tab::Log, Tab::Preview] {
            views.open(tab);
        }
        views.focus_tree();
        views
    }

    #[test]
    fn opening_existing_tab_does_not_duplicate() {
        let mut views = all();
        views.open(Tab::Graph);
        assert_eq!(views.open.len(), 3);
        assert_eq!(views.visible, Some(Tab::Graph));
    }

    #[test]
    fn focus_cycles_both_directions() {
        let mut views = all();
        for expected in [Some(Tab::Graph), Some(Tab::Log), Some(Tab::Preview), None] {
            views.cycle(false);
            assert_eq!(views.focus, expected);
        }
        for expected in [Some(Tab::Preview), Some(Tab::Log), Some(Tab::Graph), None] {
            views.cycle(true);
            assert_eq!(views.focus, expected);
        }
    }

    #[test]
    fn returning_to_tree_keeps_visible_tab() {
        let mut views = all();
        views.open(Tab::Log);
        views.focus_tree();
        assert_eq!(views.visible, Some(Tab::Log));
        assert_eq!(views.focus, None);
    }

    #[test]
    fn closing_selects_neighbor_then_full_tree() {
        let mut views = all();
        views.open(Tab::Log);
        views.close();
        assert_eq!(views.visible, Some(Tab::Preview));
        views.close();
        assert_eq!(views.visible, Some(Tab::Graph));
        views.close();
        assert!(views.open.is_empty());
        assert_eq!(views.visible, None);
        assert_eq!(views.focus, None);
        views.cycle(false);
        assert_eq!(views.focus, None);
    }

    #[test]
    fn graph_modes_survive_view_changes() {
        let mut panel = Panel {
            quest: true,
            ..Panel::default()
        };
        panel.set_graph_mode(true);
        panel.quest = false;
        panel.set_graph_mode(true);
        panel.views.open(Tab::Graph);
        panel.views.open(Tab::Log);
        panel.views.open(Tab::Graph);
        assert!(panel.graph_mode());
        panel.quest = true;
        assert!(panel.graph_mode());
    }
}
