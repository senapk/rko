//! Adaptador interativo de terminal. Removível sem alterar os serviços.
use ansi_to_tui::IntoText;
mod activity_log;
mod assessment;
mod highlight;
mod markdown;
mod palette;
mod panel;
pub(crate) mod picker;
pub(crate) mod tester;
mod tree;

use crossterm::{
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers,
        MouseButton, MouseEventKind,
    },
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{
    Terminal,
    backend::CrosstermBackend,
    layout::{Constraint, Layout, Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{
        Block, Borders, List, ListItem, ListState, Paragraph, Scrollbar, ScrollbarOrientation,
        ScrollbarState,
    },
};
use std::io::{self, Write, stdout};
use tko::{application::workspace::Workspace, repository::Repository, styled_text::TextStyle};
use tree::Tree;

const DEFAULT_PANEL_PERCENT: u16 = 42;
const MIN_PANEL_PERCENT: u16 = 25;
const MAX_PANEL_PERCENT: u16 = 75;

fn panel_percent_at(area: Rect, x: u16) -> u16 {
    if area.width == 0 {
        return DEFAULT_PANEL_PERCENT;
    }
    let relative_x = x.saturating_sub(area.x).min(area.width);
    ((u32::from(relative_x) * 100 / u32::from(area.width)) as u16)
        .clamp(MIN_PANEL_PERCENT, MAX_PANEL_PERCENT)
}

fn pane_layout(area: Rect, left_percent: u16, side_open: bool) -> [Rect; 2] {
    if !side_open {
        return [area, Rect::default()];
    }
    let split = Layout::horizontal([
        Constraint::Percentage(left_percent),
        Constraint::Percentage(100 - left_percent),
    ])
    .split(area);
    [split[0], split[1]]
}

fn render_scrollbar(frame: &mut ratatui::Frame<'_>, area: Rect, total: usize, offset: usize) {
    let viewport = usize::from(area.height);
    if viewport == 0 || area.width == 0 || total <= viewport {
        return;
    }
    let mut state = ScrollbarState::new(total - viewport + 1)
        .viewport_content_length(viewport)
        .position(offset);
    let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
        .begin_symbol(None)
        .end_symbol(None)
        .track_symbol(Some("│"))
        .thumb_symbol("█")
        .track_style(Style::default().fg(Color::DarkGray))
        .thumb_style(Style::default().fg(Color::Gray));
    frame.render_stateful_widget(scrollbar, area, &mut state);
}

fn pane_border_style(active: bool) -> Style {
    Style::default().fg(if active {
        Color::LightBlue
    } else {
        Color::DarkGray
    })
}

fn terminal_style(text_style: TextStyle) -> Style {
    let mut style = Style::default();
    if let Some(color) = text_style.foreground {
        style = style.fg(match color {
            'k' => Color::Black,
            'r' => Color::Red,
            'g' => Color::Green,
            'y' => Color::Yellow,
            'b' => Color::Blue,
            'm' => Color::Magenta,
            'c' => Color::Cyan,
            's' => Color::DarkGray,
            'w' => Color::White,
            _ => Color::Reset,
        });
    }
    if text_style.bold {
        style = style.add_modifier(Modifier::BOLD);
    }
    if text_style.italic {
        style = style.add_modifier(Modifier::ITALIC);
    }
    if text_style.underline {
        style = style.add_modifier(Modifier::UNDERLINED);
    }
    if text_style.reverse {
        style = style.add_modifier(Modifier::REVERSED);
    }
    if text_style.strike {
        style = style.add_modifier(Modifier::CROSSED_OUT);
    }
    style
}

struct TextSelection {
    pane: usize,
    anchor: Position,
    end: Position,
    dragging: bool,
}

impl TextSelection {
    fn paint(&self, frame: &mut ratatui::Frame<'_>, area: Rect) -> String {
        if area.is_empty() || self.anchor == self.end {
            return String::new();
        }
        let clamp = |p: Position| {
            (
                p.y.clamp(area.y, area.bottom() - 1),
                p.x.clamp(area.x, area.right() - 1),
            )
        };
        let a = clamp(self.anchor);
        let b = clamp(self.end);
        let (start, end) = (a.min(b), a.max(b));
        let mut lines = Vec::new();
        for y in start.0..=end.0 {
            let first = if y == start.0 { start.1 } else { area.x };
            let last = if y == end.0 { end.1 } else { area.right() - 1 };
            let mut line = String::new();
            let mut x = area.x;
            while x <= last {
                let cell = &mut frame.buffer_mut()[(x, y)];
                let width = Span::raw(cell.symbol()).width().max(1) as u16;
                if x.saturating_add(width) > first {
                    line.push_str(cell.symbol());
                    cell.modifier.toggle(Modifier::REVERSED);
                }
                x = x.saturating_add(width);
            }
            lines.push(line.trim_end().to_owned());
        }
        lines.join("\n")
    }
}

fn copy_selection(text: &str) -> io::Result<()> {
    // OSC 52 transports clipboard text as Base64.
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = stdout().lock();
    output.write_all(b"\x1b]52;c;")?;
    for chunk in text.as_bytes().chunks(3) {
        let a = chunk[0];
        let b = chunk.get(1).copied().unwrap_or(0);
        let c = chunk.get(2).copied().unwrap_or(0);
        output.write_all(&[
            ALPHABET[(a >> 2) as usize],
            ALPHABET[((a & 3) << 4 | b >> 4) as usize],
            if chunk.len() > 1 {
                ALPHABET[((b & 15) << 2 | c >> 6) as usize]
            } else {
                b'='
            },
            if chunk.len() > 2 {
                ALPHABET[(c & 63) as usize]
            } else {
                b'='
            },
        ])?;
    }
    output.write_all(b"\x07")?;
    output.flush()
}

struct TerminalGuard;
impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(stdout(), DisableMouseCapture, LeaveAlternateScreen);
    }
}

fn with_normal_terminal(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    action: impl FnOnce() -> io::Result<()>,
) -> io::Result<io::Result<()>> {
    terminal.show_cursor()?;
    execute!(stdout(), DisableMouseCapture, LeaveAlternateScreen)?;
    disable_raw_mode()?;
    let result = action();
    enable_raw_mode()?;
    execute!(stdout(), EnterAlternateScreen, EnableMouseCapture)?;
    terminal.clear()?;
    Ok(result)
}

fn open_timeline(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    repository: &Repository,
    reference: Option<&str>,
) -> io::Result<()> {
    let reference = reference.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "Select a task to view its versions.",
        )
    })?;
    let folder = repository
        .paths
        .task_history_folder("history", reference)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Invalid task."))?
        .join("files");
    if !folder.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "The selected task has no recorded versions yet.",
        ));
    }
    with_normal_terminal(terminal, || {
        let timeline = tko::application::audit::timeline(&[folder])?;
        picker::pick(
            "Versions",
            &timeline.labels(),
            "",
            Some(&mut |index, width, mode| {
                let mode = match mode {
                    picker::PreviewMode::Diff => tko::application::audit::PreviewMode::Diff,
                    picker::PreviewMode::Full => tko::application::audit::PreviewMode::Full,
                };
                let text = timeline.preview(index, width, mode)?;
                text.into_text().map_err(io::Error::other)
            }),
        )?;
        Ok(())
    })?
}

fn read_repository_document(path: &std::path::Path) -> io::Result<toml::Table> {
    toml::from_str(&std::fs::read_to_string(path)?).map_err(io::Error::other)
}

fn save_open_state(
    path: &std::path::Path,
    state: tree::TreeState,
    left_panel_percent: u16,
    panel: &panel::Panel,
) -> io::Result<()> {
    let mut document = read_repository_document(path)?;
    let stored = document
        .entry("state".to_owned())
        .or_insert_with(|| toml::Value::Table(toml::Table::new()))
        .as_table_mut()
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "repository state must be a table",
            )
        })?;
    let fields = toml::Table::try_from(state).map_err(io::Error::other)?;
    stored.remove("show_history_counts");
    stored.extend(fields);
    stored.insert(
        "left_panel_percent".to_owned(),
        i64::from(left_panel_percent).into(),
    );
    panel.save_view(stored)?;
    let text = toml::to_string(&document).map_err(io::Error::other)?;
    let temporary = path.with_extension("state.tmp");
    std::fs::write(&temporary, text)?;
    std::fs::rename(temporary, path)
}

pub fn play(
    workspace: &Workspace,
    repository: Repository,
    preferences: tko::preferences::PreferencesStore,
) -> io::Result<()> {
    if !std::io::IsTerminal::is_terminal(&stdout()) {
        return Err(io::Error::other("play requires an interactive terminal"));
    }
    enable_raw_mode()?;
    let _guard = TerminalGuard;
    execute!(stdout(), EnterAlternateScreen, EnableMouseCapture)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout()))?;
    let mut workspace = workspace.clone();
    let mut tree = Tree::new(&workspace);
    let mut form: Option<assessment::Form> = None;
    let mut tester: Option<tester::Tester> = None;
    let mut settings = preferences.load().unwrap_or_default();
    let mut diff_mode = match settings.diff_mode {
        tko::preferences::GlobalDiffMode::Down => tko::presentation::DiffMode::Down,
        tko::preferences::GlobalDiffMode::Side => tko::presentation::DiffMode::Side,
    };
    let mut notice = String::new();
    let mut commands: Option<palette::Palette> = None;
    let mut pending_delete: Option<String> = None;
    let config_path = repository.paths.config_file();
    let mut current_language = tko::application::language::current(&repository)?;
    let mut document = read_repository_document(&config_path)?;
    let mut left_panel_percent = DEFAULT_PANEL_PERCENT;
    let mut panel = panel::Panel::default();
    if let Some(mut state) = document.remove("state") {
        if let Some(stored) = state.as_table_mut()
            && stored.contains_key("show_statistics")
        {
            stored.remove("show_history_counts");
        }
        panel.restore_view(&state);
        if let Some(percent) = state
            .get("left_panel_percent")
            .and_then(toml::Value::as_integer)
        {
            left_panel_percent =
                percent.clamp(i64::from(MIN_PANEL_PERCENT), i64::from(MAX_PANEL_PERCENT)) as u16;
        }
        tree.restore(state.try_into().map_err(io::Error::other)?);
    }
    let mut list_state = ListState::default();
    let mut query_cursor = 0usize;
    let mut resizing_panels = false;
    let mut selection: Option<TextSelection> = None;
    let mut selected_text = String::new();

    loop {
        let rows = tree.rows();
        list_state.select(tree.selected_index());
        let reference = tree
            .selected_index()
            .and_then(|i| rows.get(i))
            .and_then(|row| row.reference.as_deref());
        let quest = tree
            .selected_index()
            .and_then(|i| rows.get(i))
            .is_some_and(|row| row.quest);
        panel.set_references(
            tree.selected_index()
                .and_then(|i| rows.get(i))
                .map(|row| row.task_references.clone())
                .unwrap_or_default(),
        );
        panel.select(reference, quest, &repository);
        let mut content_area = Rect::default();
        let mut panel_area = Rect::default();
        let mut selectable = [Rect::default(); 2];
        let can_assess = reference
            .and_then(|key| workspace.task(key).ok())
            .is_some_and(|task| task.evaluation != tko::catalog::EvalMode::None);
        let mut assessment_button = Rect::default();
        let mut divider_x = 0;
        terminal.draw(|frame| {
            if let Some(tester) = tester.as_mut() {
                tester.poll();
                tester.render(frame);
                return;
            }
            let areas =
                Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).split(frame.area());
            content_area = areas[0];
            let columns = pane_layout(content_area, left_panel_percent, panel.is_open());
            divider_x = columns[0].right();
            panel_area = columns[1];
            let border = Block::default().borders(Borders::ALL);
            selectable = [border.inner(columns[0]), border.inner(columns[1])];
            let items = rows
                .iter()
                .map(|row| {
                    let marker = if row.quest {
                        if row.expanded { "▾" } else { "▸" }
                    } else {
                        "·"
                    };
                    let prefix = format!("{}{} ", if row.quest { "" } else { "  " }, marker);
                    let mut spans = vec![Span::raw(prefix)];
                    for run in &row.display.runs {
                        for (text, matched) in
                            highlight::parts(&run.text, tree.search_text().unwrap_or_default())
                        {
                            spans.push(if matched {
                                Span::styled(
                                    text,
                                    Style::default()
                                        .fg(Color::Black)
                                        .bg(Color::Yellow)
                                        .add_modifier(Modifier::BOLD),
                                )
                            } else {
                                Span::styled(text, terminal_style(run.style))
                            });
                        }
                    }
                    ListItem::new(Line::from(spans))
                })
                .collect::<Vec<_>>();
            let list = List::new(items)
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .border_style(pane_border_style(!panel.details_active()))
                        .title(" RKO Play "),
                )
                .highlight_symbol("› ")
                .highlight_style(Style::default().add_modifier(Modifier::BOLD));
            frame.render_stateful_widget(list, columns[0], &mut list_state);
            if !selectable[0].is_empty() {
                render_scrollbar(
                    frame,
                    Rect {
                        width: columns[0].width,
                        x: columns[0].x,
                        ..selectable[0]
                    },
                    rows.len(),
                    list_state.offset(),
                );
            }
            if panel.is_open() {
                panel.render(frame, columns[1], &repository, panel.details_active());
            }
            selected_text = selection.as_ref().map_or_else(String::new, |selection| {
                selection.paint(frame, selectable[selection.pane])
            });
            let mut footer = areas[1];
            if can_assess && footer.width >= 20 {
                assessment_button = Rect::new(footer.right() - 16, footer.y, 16, 1);
                footer.width -= assessment_button.width;
            }
            frame.render_widget(
                Paragraph::new(match tree.search_text() {
                    _ if !selected_text.is_empty() => "Ctrl+C copy selection  Esc clear".to_owned(),
                    Some(query) => format!("/ {}  ↑/↓ move  Enter finish  Esc cancel", query),
                    None if !notice.is_empty() => notice.clone(),
                    None => format!(
                        "Ctrl+P Palette  / Search  Tab Focus  S Stats  D Debug  P Preview  G Graph  T Timeline  L Language ({})",
                        if current_language.is_empty() {
                            "not set"
                        } else {
                            &current_language
                        }
                    ),
                }),
                footer,
            );
            if !assessment_button.is_empty() {
                frame.render_widget(
                    Line::styled(
                        " Feedback [F]",
                        Style::default().fg(Color::White).bg(Color::DarkGray),
                    ),
                    assessment_button,
                );
            }
            if let Some(form) = form.as_mut() {
                form.render(frame);
            }
            if let Some(commands) = commands.as_mut() {
                commands.render(frame);
            }
        })?;
        if tester.as_ref().is_some_and(tester::Tester::is_running)
            && !event::poll(std::time::Duration::from_millis(50))?
        {
            continue;
        }
        let input = event::read()?;
        if let Some(active) = tester.as_mut() {
            match &input {
                Event::Key(key)
                    if matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) =>
                {
                    match key.code {
                        KeyCode::Esc | KeyCode::Char('q') if !active.is_running() => tester = None,
                        KeyCode::Left => active.move_by(-1),
                        KeyCode::Right => active.move_by(1),
                        KeyCode::Up | KeyCode::Char('k') => active.scroll_by(-1),
                        KeyCode::Down | KeyCode::Char('j') => active.scroll_by(1),
                        KeyCode::PageUp => active.scroll_by(-8),
                        KeyCode::PageDown => active.scroll_by(8),
                        KeyCode::Char('f') if key.kind == KeyEventKind::Press => {
                            active.toggle_lock()
                        }
                        KeyCode::Char('l')
                            if key.kind == KeyEventKind::Press && !active.is_running() =>
                        {
                            settings.timeout = active.cycle_timeout();
                            if let Err(error) = preferences.save(&settings) {
                                active.show_error(error);
                            }
                        }
                        KeyCode::Char('v')
                            if key.kind == KeyEventKind::Press && !active.is_running() =>
                        {
                            let result = with_normal_terminal(&mut terminal, || {
                                active.open_files(&settings.editor)
                            })?;
                            if let Err(error) = result {
                                active.show_error(error);
                            }
                        }
                        KeyCode::Char('d') if key.kind == KeyEventKind::Press => {
                            diff_mode = active.toggle_diff();
                            settings.diff_mode = match diff_mode {
                                tko::presentation::DiffMode::Down => {
                                    tko::preferences::GlobalDiffMode::Down
                                }
                                tko::presentation::DiffMode::Side => {
                                    tko::preferences::GlobalDiffMode::Side
                                }
                            };
                            if let Err(error) = preferences.save(&settings) {
                                active.show_error(error);
                            }
                        }
                        KeyCode::Enter | KeyCode::Char('r' | 't' | 'e') | KeyCode::Backspace
                            if key.kind == KeyEventKind::Press
                                && !active.is_running()
                                && (!active.has_cases()
                                    || matches!(
                                        key.code,
                                        KeyCode::Char('e') | KeyCode::Backspace
                                    )) =>
                        {
                            let result = with_normal_terminal(&mut terminal, || {
                                active.run_free(&repository)
                            })?;
                            if let Err(error) = result {
                                active.show_error(error);
                            }
                        }
                        KeyCode::Enter | KeyCode::Char('r' | 't')
                            if key.kind == KeyEventKind::Press =>
                        {
                            if let Err(error) = active.start(&repository) {
                                active.show_error(error);
                            }
                        }
                        _ => {}
                    }
                }
                Event::Mouse(mouse) => match mouse.kind {
                    MouseEventKind::ScrollUp => active.scroll_by(-3),
                    MouseEventKind::ScrollDown => active.scroll_by(3),
                    _ => {}
                },
                _ => {}
            }
            continue;
        }
        if let Some(dialog) = form.as_mut() {
            match dialog.handle(&input, &repository) {
                assessment::Outcome::Editing => {}
                assessment::Outcome::Cancel => form = None,
                assessment::Outcome::Saved => {
                    for task in workspace
                        .catalogs
                        .iter_mut()
                        .flat_map(|catalog| &mut catalog.quests)
                        .flat_map(|quest| &mut quest.tasks)
                    {
                        if format!("{}@{}", task.source, task.key) == dialog.draft.reference {
                            task.feedback = true;
                            task.assessment_solo = dialog.draft.boss;
                            if dialog.draft.editable_rate {
                                task.percent = f64::from(dialog.draft.rate);
                            }
                        }
                    }
                    let state = tree.saved_state();
                    tree = Tree::new(&workspace);
                    tree.restore(state);
                    panel.reload(&repository);
                    notice = "Feedback saved.".into();
                    form = None;
                }
            }
            continue;
        }
        let mut activate_from_palette = false;
        if let Some(active) = commands.as_mut() {
            match active.handle(&input) {
                palette::Outcome::Continue => {}
                palette::Outcome::Cancel => {
                    commands = None;
                    pending_delete = None;
                }
                palette::Outcome::Run(action) => match action {
                    palette::Action::Open(tab) => panel.open(tab, &repository),
                    palette::Action::ActivateTask => activate_from_palette = true,
                    palette::Action::LanguageMenu => {
                        commands = Some(palette::Palette::for_languages(
                            tko::application::language::options(&preferences.languages_path()),
                            &current_language,
                        ));
                    }
                    palette::Action::Timeline => {
                        commands = None;
                        if let Err(error) = open_timeline(&mut terminal, &repository, reference) {
                            notice = error.to_string();
                        }
                    }
                    palette::Action::ToggleStatistics => {
                        let visible = tree.toggle_statistics();
                        notice = if visible {
                            "Statistics shown.".into()
                        } else {
                            "Statistics hidden.".into()
                        };
                    }
                    palette::Action::UpdateTask => {
                        commands = None;
                        if let Some(reference) = reference {
                            let service = tko::application::task::TaskService::new(
                                tko::application::workspace::WorkspaceService::new(
                                    repository.clone(),
                                ),
                            );
                            match service.update_download(reference) {
                                Ok(_) => {
                                    let state = tree.saved_state();
                                    match tko::application::workspace::WorkspaceService::new(
                                        repository.clone(),
                                    )
                                    .load(false)
                                    {
                                        Ok(updated) => {
                                            workspace = updated;
                                            tree = Tree::new(&workspace);
                                            tree.restore(state);
                                            panel.reload(&repository);
                                            notice =
                                                "Task materials updated. Student code was kept."
                                                    .into();
                                        }
                                        Err(error) => notice = error.to_string(),
                                    }
                                }
                                Err(error) => notice = error.to_string(),
                            }
                        }
                    }
                    palette::Action::DeleteTask => {
                        if let Some(reference) = reference {
                            pending_delete = Some(reference.to_owned());
                            let (title, task_key) = workspace
                                .task(reference)
                                .map(|task| (task.title.clone(), task.key.clone()))
                                .unwrap_or_else(|_| (reference.to_owned(), reference.to_owned()));
                            commands =
                                Some(palette::Palette::for_delete_confirmation(&title, &task_key));
                        } else {
                            commands = None;
                        }
                    }
                    palette::Action::ConfirmDelete => {
                        commands = None;
                        if let Some(reference) = pending_delete.take() {
                            let service = tko::application::task::TaskService::new(
                                tko::application::workspace::WorkspaceService::new(
                                    repository.clone(),
                                ),
                            );
                            match service.delete_download(&reference) {
                                Ok(_) => {
                                    let state = tree.saved_state();
                                    match tko::application::workspace::WorkspaceService::new(
                                        repository.clone(),
                                    )
                                    .load(false)
                                    {
                                        Ok(updated) => {
                                            workspace = updated;
                                            tree = Tree::new(&workspace);
                                            tree.restore(state);
                                            panel.reload(&repository);
                                            notice = "Task folder deleted. Audit history was kept."
                                                .into();
                                        }
                                        Err(error) => notice = error.to_string(),
                                    }
                                }
                                Err(error) => notice = error.to_string(),
                            }
                        }
                    }
                    palette::Action::CancelDelete => {
                        pending_delete = None;
                        commands = None;
                    }
                    palette::Action::SetLanguage(index) => {
                        if let Some(language) = active.language(index).map(str::to_owned) {
                            match tko::application::language::select(
                                &repository,
                                &preferences.languages_path(),
                                &language,
                            ) {
                                Ok(updated) => {
                                    let state = tree.saved_state();
                                    workspace = updated;
                                    tree = Tree::new(&workspace);
                                    tree.restore(state);
                                    current_language = language;
                                    panel.reload(&repository);
                                    notice = format!(
                                        "Language: {}",
                                        tko::application::language::label(&current_language)
                                    );
                                }
                                Err(error) => notice = error.to_string(),
                            }
                            commands = None;
                        }
                    }
                    palette::Action::Expand(expanded) => {
                        tree.set_all_expanded(expanded);
                        panel.focus_tree();
                    }
                },
            }
            if !activate_from_palette {
                continue;
            }
        }
        if tree.search_text().is_none()
            && matches!(&input, Event::Key(key) if key.kind == KeyEventKind::Press
            && key.code == KeyCode::Char('L')
            && key.modifiers.contains(KeyModifiers::SHIFT)
            && !key.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT))
        {
            selection = None;
            commands = Some(palette::Palette::for_languages(
                tko::application::language::options(&preferences.languages_path()),
                &current_language,
            ));
            continue;
        }
        if palette::shortcut(&input) && tree.search_text().is_none() {
            selection = None;
            commands = Some(palette::Palette::for_task(
                reference.and_then(|key| workspace.task(key).ok()),
            ));
            continue;
        }
        notice.clear();
        let open_assessment = match &input {
            Event::Key(key) => {
                key.code == KeyCode::Char('F')
                    && key.kind == KeyEventKind::Press
                    && key.modifiers.contains(KeyModifiers::SHIFT)
                    && !key
                        .modifiers
                        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
                    && tree.search_text().is_none()
            }
            Event::Mouse(mouse) => {
                mouse.kind == MouseEventKind::Down(MouseButton::Left)
                    && assessment_button.contains(Position::new(mouse.column, mouse.row))
            }
            _ => false,
        };
        if !activate_from_palette && open_assessment && can_assess {
            let key = reference.expect("assessment requires selected task");
            let task = workspace
                .task(key)
                .expect("assessment requires catalog entry");
            match tko::application::assessment::Assessment::load(&repository, key, task) {
                Ok(draft) => {
                    form = Some(assessment::Form::new(draft));
                    selection = None;
                    // Scrolling the side view keeps keyboard focus unchanged.
                }
                Err(error) => notice = error.to_string(),
            }
            continue;
        }
        if !quest
            && (activate_from_palette
                || (!panel.details_active()
                    && tree.search_text().is_none()
                    && matches!(&input, Event::Key(key) if key.kind == KeyEventKind::Press && key.code == KeyCode::Enter)))
        {
            if let Some(task) = reference.and_then(|key| workspace.task(key).ok()) {
                let activation = tester::activate(
                    &repository,
                    task,
                    &preferences.languages_path(),
                    settings.timeout,
                    diff_mode,
                );
                let refresh = (task.external && !task.downloaded)
                    || matches!(&activation, Ok(tester::Activation::Created(_)));
                match activation {
                    Ok(tester::Activation::Created(path)) => {
                        notice = format!(
                            "Draft created at {}. Press Enter to open the Tester.",
                            path.display()
                        );
                    }
                    Ok(tester::Activation::Preview) => panel.open(panel::Tab::Preview, &repository),
                    Ok(tester::Activation::Tester(view)) => tester = Some(view),
                    Err(error) => notice = error.to_string(),
                }
                if refresh {
                    let service =
                        tko::application::workspace::WorkspaceService::new(repository.clone());
                    match service.load(false) {
                        Ok(updated) => {
                            let state = tree.saved_state();
                            workspace = updated;
                            tree = Tree::new(&workspace);
                            tree.restore(state);
                            panel.reload(&repository);
                        }
                        Err(error) => {
                            notice = format!("{notice} Failed to update the tree: {error}")
                        }
                    }
                }
            }
            continue;
        }
        match &input {
            Event::Mouse(mouse) => {
                panel.mouse_position = Some(Position::new(mouse.column, mouse.row))
            }
            Event::FocusLost | Event::Resize(..) => panel.mouse_position = None,
            _ => {}
        }
        match input {
            Event::Mouse(mouse) => match mouse.kind {
                MouseEventKind::Down(MouseButton::Left) => {
                    let left_edge = divider_x.saturating_sub(1);
                    resizing_panels = mouse.column >= left_edge
                        && mouse.column <= divider_x
                        && mouse.row >= content_area.y
                        && mouse.row < content_area.bottom();
                    if !resizing_panels {
                        let position = Position::new(mouse.column, mouse.row);
                        if content_area.contains(position) && !panel_area.contains(position) {
                            panel.focus_tree();
                        }
                        panel.click_tab(panel_area, mouse.column, mouse.row, &repository);
                    }
                    if panel.click_graph_mode(selectable[1], mouse.column, mouse.row) {
                        selection = None;
                        continue;
                    }
                    let position = Position::new(mouse.column, mouse.row);
                    selection = selectable
                        .iter()
                        .position(|area| area.contains(position))
                        .filter(|_| !resizing_panels)
                        .map(|pane| TextSelection {
                            pane,
                            anchor: position,
                            end: position,
                            dragging: true,
                        });
                }
                MouseEventKind::Drag(MouseButton::Left) | MouseEventKind::Moved
                    if resizing_panels =>
                {
                    left_panel_percent = panel_percent_at(content_area, mouse.column);
                }
                MouseEventKind::ScrollUp
                    if mouse.column >= panel_area.x
                        && mouse.column < panel_area.right()
                        && mouse.row >= panel_area.y
                        && mouse.row < panel_area.bottom() =>
                {
                    selection = None;
                    // Scrolling the side view keeps keyboard focus unchanged.
                    panel.scroll_by(-3);
                }
                MouseEventKind::ScrollDown
                    if mouse.column >= panel_area.x
                        && mouse.column < panel_area.right()
                        && mouse.row >= panel_area.y
                        && mouse.row < panel_area.bottom() =>
                {
                    selection = None;
                    // Scrolling the side view keeps keyboard focus unchanged.
                    panel.scroll_by(3);
                }
                MouseEventKind::Drag(MouseButton::Left) | MouseEventKind::Up(MouseButton::Left) => {
                    resizing_panels = false;
                    if let Some(selection) =
                        selection.as_mut().filter(|selection| selection.dragging)
                    {
                        selection.end = Position::new(mouse.column, mouse.row);
                        selection.dragging = matches!(mouse.kind, MouseEventKind::Drag(_));
                    }
                }
                _ => {}
            },
            Event::Key(key) if key.kind == KeyEventKind::Press => {
                if !selected_text.is_empty()
                    && matches!(key.code, KeyCode::Char('c' | 'C'))
                    && key.modifiers.contains(KeyModifiers::CONTROL)
                {
                    copy_selection(&selected_text)?;
                    continue;
                }
                if selection.take().is_some() && key.code == KeyCode::Esc {
                    continue;
                }
                if let Some(query) = tree.search_text() {
                    let mut chars: Vec<char> = query.chars().collect();
                    match key.code {
                        KeyCode::Esc => tree.cancel_search(),
                        KeyCode::Enter => tree.finish_search(),
                        KeyCode::Up => tree.move_by(-1),
                        KeyCode::Down => tree.move_by(1),
                        KeyCode::Left => query_cursor = query_cursor.saturating_sub(1),
                        KeyCode::Right => query_cursor = (query_cursor + 1).min(chars.len()),
                        KeyCode::Home => query_cursor = 0,
                        KeyCode::End => query_cursor = chars.len(),
                        KeyCode::Backspace if query_cursor > 0 => {
                            query_cursor -= 1;
                            chars.remove(query_cursor);
                            tree.update_search(chars.into_iter().collect());
                        }
                        KeyCode::Delete if query_cursor < chars.len() => {
                            chars.remove(query_cursor);
                            tree.update_search(chars.into_iter().collect());
                        }
                        KeyCode::Char(c) if !c.is_control() => {
                            chars.insert(query_cursor, c);
                            query_cursor += 1;
                            tree.update_search(chars.into_iter().collect());
                        }
                        _ => {}
                    }
                    continue;
                }
                match key.code {
                    KeyCode::Tab | KeyCode::BackTab => {
                        let reverse = key.code == KeyCode::BackTab
                            || key.modifiers.contains(KeyModifiers::SHIFT);
                        panel.cycle(reverse, &repository);
                        continue;
                    }
                    KeyCode::Char('x') if key.modifiers.is_empty() => {
                        panel.close(&repository);
                        continue;
                    }
                    KeyCode::Char('S')
                        if key.modifiers.contains(KeyModifiers::SHIFT)
                            && !key
                                .modifiers
                                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                    {
                        let visible = tree.toggle_statistics();
                        notice = if visible {
                            "Statistics shown.".into()
                        } else {
                            "Statistics hidden.".into()
                        };
                        continue;
                    }
                    KeyCode::Char('D')
                        if key.modifiers.contains(KeyModifiers::SHIFT)
                            && !key
                                .modifiers
                                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                    {
                        panel.open(panel::Tab::Log, &repository);
                        continue;
                    }
                    KeyCode::Char('P')
                        if key.modifiers.contains(KeyModifiers::SHIFT)
                            && !key
                                .modifiers
                                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                    {
                        panel.open(panel::Tab::Preview, &repository);
                        continue;
                    }
                    KeyCode::Char('G')
                        if key.modifiers.contains(KeyModifiers::SHIFT)
                            && !key
                                .modifiers
                                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                    {
                        panel.open(panel::Tab::Graph, &repository);
                        continue;
                    }
                    KeyCode::Char('T')
                        if key.modifiers.contains(KeyModifiers::SHIFT)
                            && !key
                                .modifiers
                                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                    {
                        if let Err(error) = open_timeline(&mut terminal, &repository, reference) {
                            notice = error.to_string();
                        }
                        continue;
                    }
                    _ => {}
                }
                if panel.details_active() {
                    match key.code {
                        KeyCode::Up | KeyCode::Char('k') => {
                            panel.scroll_by(-1);
                            continue;
                        }
                        KeyCode::Down | KeyCode::Char('j') => {
                            panel.scroll_by(1);
                            continue;
                        }
                        KeyCode::Left | KeyCode::Right | KeyCode::Enter => continue,
                        _ => {}
                    }
                }
                match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => break,

                    KeyCode::PageUp => panel.scroll_by(-5),
                    KeyCode::PageDown => panel.scroll_by(5),
                    KeyCode::Char('/') => {
                        query_cursor = 0;
                        tree.start_search();
                    }
                    KeyCode::Up | KeyCode::Char('k') => tree.move_by(-1),
                    KeyCode::Down | KeyCode::Char('j') => tree.move_by(1),
                    KeyCode::Char('[' | ']') => {
                        tree.set_all_expanded(key.code == KeyCode::Char(']'));
                        panel.focus_tree();
                    }
                    KeyCode::Left => tree.move_left(),
                    KeyCode::Right => tree.move_right(),
                    KeyCode::Enter | KeyCode::Char(' ') => tree.toggle(),
                    KeyCode::Home => tree.home(),
                    KeyCode::End => tree.end(),
                    _ => {}
                }
            }
            Event::Resize(..) => selection = None,
            _ => {}
        }
    }
    terminal.show_cursor()?;
    save_open_state(&config_path, tree.saved_state(), left_panel_percent, &panel)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closed_panel_restores_full_tree_width() {
        let area = Rect::new(3, 2, 100, 20);
        let [tree, side] = pane_layout(area, 42, false);
        assert_eq!(tree, area);
        assert!(side.is_empty());
        let [tree, side] = pane_layout(area, 42, true);
        assert_eq!(tree.width + side.width, area.width);
        assert!(!side.is_empty());
    }

    #[test]
    fn divider_drag_keeps_both_panels_visible_and_respects_area_origin() {
        let area = Rect::new(10, 2, 100, 30);
        assert_eq!(panel_percent_at(area, 10), MIN_PANEL_PERCENT);
        assert_eq!(panel_percent_at(area, 52), 42);
        assert_eq!(panel_percent_at(area, 100), MAX_PANEL_PERCENT);
        assert_eq!(panel_percent_at(Rect::new(0, 0, 0, 10), 0), 42);
    }
}
