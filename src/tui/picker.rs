//! Searchable lists and optional previews for CLI commands.
use std::io::{self, IsTerminal, stderr};

use crossterm::{
    cursor::Show,
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{
    Terminal,
    backend::CrosstermBackend,
    layout::{Constraint, Layout, Rect},
    style::{Color, Style},
    text::{Line, Span, Text},
    widgets::{Block, List, ListItem, ListState, Paragraph},
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum PreviewMode {
    #[default]
    Diff,
    Full,
}

type LoadPreview<'a> = dyn FnMut(usize, u16, PreviewMode) -> io::Result<Text<'static>> + 'a;

struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(stderr(), LeaveAlternateScreen, Show);
    }
}

pub(crate) fn pick(
    title: &str,
    labels: &[String],
    initial_query: &str,
    mut load_preview: Option<&mut LoadPreview<'_>>,
) -> io::Result<Option<usize>> {
    if labels.is_empty() {
        return Ok(None);
    }
    if !io::stdin().is_terminal() || !stderr().is_terminal() {
        return Err(io::Error::other(
            "Interactive selection requires a terminal.",
        ));
    }
    enable_raw_mode()?;
    let _guard = TerminalGuard;
    execute!(stderr(), EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stderr()))?;
    let has_preview = load_preview.is_some();
    let mut query = initial_query.to_owned();
    let mut matches = matching(labels, &query);
    let mut selection = ListState::default().with_selected(Some(0));
    let mut preview = Text::default();
    let mut preview_key = None;
    let mut scroll = 0usize;
    let mut preview_mode = PreviewMode::Diff;

    loop {
        let size = terminal.size()?;
        let areas = panes(Rect::new(0, 0, size.width, size.height), has_preview);
        let selected = selection
            .selected()
            .and_then(|row| matches.get(row))
            .copied();
        let preview_width = areas[2].width.saturating_sub(2);
        let page = usize::from(areas[2].height.saturating_sub(2)).max(1);
        let key = selected.map(|index| (index, preview_width, preview_mode));
        if key != preview_key {
            if let Some((index, width, mode)) = key
                && let Some(load) = load_preview.as_mut()
            {
                preview =
                    load(index, width, mode).unwrap_or_else(|error| Text::from(error.to_string()));
            } else {
                preview = Text::default();
            }
            if key.map(|(index, _, mode)| (index, mode))
                != preview_key.map(|(index, _, mode)| (index, mode))
            {
                scroll = 0;
            }
            preview_key = key;
        }
        scroll = scroll.min(preview.lines.len().saturating_sub(page));
        terminal.draw(|frame| {
            let [search, list, body, footer] = panes(frame.area(), has_preview);
            frame.render_widget(Paragraph::new(format!("Search: {query}")), search);
            let items = matches
                .iter()
                .map(|&index| ListItem::new(labels[index].as_str()));
            let list_widget = List::new(items)
                .block(Block::bordered().title(format!("{title} ({})", matches.len())))
                .highlight_style(Style::default().bg(Color::DarkGray).fg(Color::White));
            frame.render_stateful_widget(list_widget, list, &mut selection);
            if has_preview {
                let text = Text::from(
                    preview
                        .lines
                        .iter()
                        .skip(scroll)
                        .take(page)
                        .cloned()
                        .collect::<Vec<_>>(),
                );
                frame.render_widget(
                    Paragraph::new(text).block(Block::bordered().title(Line::from(vec![
                        Span::raw("Preview · "),
                        mode_span("Diff", PreviewMode::Diff, preview_mode),
                        Span::raw("  "),
                        mode_span("Full", PreviewMode::Full, preview_mode),
                    ]))),
                    body,
                );
            }
            let help = if has_preview {
                "←/→ Versions · ↑/↓ Scroll · PgUp/PgDn Page · 1 Diff · 2 Full · T Close · Esc Quit"
            } else {
                "↑/↓ Items · Enter Select · Esc Quit"
            };
            frame.render_widget(Paragraph::new(help), footer);
        })?;
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if !matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) {
            continue;
        }
        let current = selection.selected().unwrap_or_default();
        match key.code {
            KeyCode::Esc => return Ok(None),
            KeyCode::Char('T') if has_preview && key.modifiers.contains(KeyModifiers::SHIFT) => {
                return Ok(None);
            }
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => return Ok(None),
            KeyCode::Enter if !has_preview => return Ok(selected),
            KeyCode::Left => selection.select(Some(current.saturating_sub(1))),
            KeyCode::Right => selection.select(Some(
                current
                    .saturating_add(1)
                    .min(matches.len().saturating_sub(1)),
            )),
            KeyCode::Up if has_preview => scroll = scroll.saturating_sub(1),
            KeyCode::Down if has_preview => scroll = scroll.saturating_add(1),
            KeyCode::Up => selection.select(Some(current.saturating_sub(1))),
            KeyCode::Down => selection.select(Some(
                current
                    .saturating_add(1)
                    .min(matches.len().saturating_sub(1)),
            )),
            KeyCode::PageUp if has_preview => scroll = scroll.saturating_sub(page),
            KeyCode::PageDown if has_preview => scroll = scroll.saturating_add(page),
            KeyCode::PageUp => selection.select(Some(current.saturating_sub(10))),
            KeyCode::PageDown => selection.select(Some(
                current
                    .saturating_add(10)
                    .min(matches.len().saturating_sub(1)),
            )),
            KeyCode::Char('1') if has_preview => preview_mode = PreviewMode::Diff,
            KeyCode::Char('2') if has_preview => preview_mode = PreviewMode::Full,
            KeyCode::Backspace => {
                query.pop();
                matches = matching(labels, &query);
                selection = ListState::default().with_selected(Some(0));
            }
            KeyCode::Char(ch)
                if !key
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                query.push(ch);
                matches = matching(labels, &query);
                selection = ListState::default().with_selected(Some(0));
            }
            _ => {}
        }
    }
}

fn mode_span(label: &str, mode: PreviewMode, selected: PreviewMode) -> Span<'static> {
    let style = if mode == selected {
        Style::default().fg(Color::Black).bg(Color::Cyan)
    } else {
        Style::default().fg(Color::Gray)
    };
    Span::styled(format!(" {label} "), style)
}

fn matching(labels: &[String], query: &str) -> Vec<usize> {
    let query = query.to_lowercase();
    labels
        .iter()
        .enumerate()
        .filter_map(|(index, label)| {
            let label = label.to_lowercase();
            query
                .split_whitespace()
                .all(|word| label.contains(word))
                .then_some(index)
        })
        .collect()
}

fn panes(area: Rect, preview: bool) -> [Rect; 4] {
    let [search, content, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(area);
    if preview {
        let [list, body] =
            Layout::vertical([Constraint::Percentage(30), Constraint::Percentage(70)])
                .areas(content);
        [search, list, body, footer]
    } else {
        [search, content, Rect::default(), footer]
    }
}
