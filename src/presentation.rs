//! Conversão de resultados do domínio em texto estruturado para interfaces.
//!
//! Este módulo não escreve no terminal nem produz ANSI. Ele apenas transforma
//! resultados semânticos em `StyledText`; cada adaptador escolhe como renderizar.

use crate::{
    application::run::{ReportedCase, RunObserver, RunReport},
    case::Case,
    executor::CaseStatus,
    styled_text::{RenderMode, Renderer, StyledText, TextStyle},
};
use std::path::Path;

const OPENING: &str = "=> ";
const SUCCESS: &str = "✓";
const WRONG_OUTPUT: &str = "ω";
const COMPILATION_ERROR: &str = "c";
const EXECUTION_ERROR: &str = "ϵ";

/// Converte um relatório de execução em linhas estruturadas para apresentação.
///
/// O relatório continua sendo a fonte de verdade. As linhas são uma projeção
/// descartável e podem ser renderizadas como ANSI, texto puro ou JSON com runs.
pub fn run_report(report: &RunReport) -> Vec<StyledText> {
    if let Some(error) = &report.compile_error {
        return vec![styled_line(
            COMPILATION_ERROR,
            TextStyle::parse("r"),
            format!("compilation error: {error}"),
        )];
    }

    let mut progress = StyledText::plain(OPENING);
    for (index, case) in report.cases.iter().enumerate() {
        if index > 0 {
            progress.push(TextStyle::default(), " ");
        }
        progress.push(case_style(case), case_symbol(case));
    }

    let summary = StyledText::plain(format!(
        "{} / {} passed ({}%)",
        report.passed, report.total, report.percent
    ));
    vec![progress, summary]
}

/// Renderiza a apresentação sem acoplar a CLI aos detalhes dos runs.
pub fn render_run_report(report: &RunReport, mode: RenderMode) -> Vec<String> {
    render_lines(&run_report(report), mode)
}

/// Compact terminal summary with the source files and status sequence.
///
/// This is intentionally a presentation concern: the execution report keeps
/// only typed data, while the terminal adapter supplies the two path labels.
pub fn run_summary(solution: &Path, target: &Path, report: &RunReport) -> StyledText {
    let solution_name = solution
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_else(|| solution.to_str().unwrap_or("solution"));
    let target_name = target
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_else(|| target.to_str().unwrap_or("tests"));

    let mut line = StyledText::plain("=> Code:[");
    line.push(TextStyle::parse("c"), solution_name);
    line.push(TextStyle::default(), "] Tests:[");
    line.push(TextStyle::parse("c"), target_name);
    line.push(TextStyle::default(), format!("({:02})] [", report.total));
    for (index, case) in report.cases.iter().enumerate() {
        if index > 0 {
            line.push(TextStyle::default(), " ");
        }
        line.push(case_style(case), case_symbol(case));
    }
    line.push(TextStyle::default(), format!("] {}%", report.percent));
    line
}

/// Linha de fonte já reduzida ao conteúdo necessário para apresentação.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRow {
    pub label: String,
    pub context: String,
    pub uri: String,
    pub authoring: bool,
}

/// Apresenta a tabela de fontes no formato textual do projeto original.
pub fn source_list(config_path: &str, rows: &[SourceRow]) -> Vec<StyledText> {
    let mut lines = vec![StyledText::plain(
        "You can also configure sources manually by editing the file: ",
    )];
    let mut path = StyledText::default();
    path.push(TextStyle::parse("y"), config_path);
    let hint = lines.remove(0).concat(&path);
    lines.push(hint);

    if rows.is_empty() {
        lines.push(StyledText::plain("No sources configured"));
        return lines;
    }

    lines.push(StyledText::plain("Configured sources:"));
    lines.push(StyledText::plain("LABEL  CONTEXT  URI  AUTHORING"));
    for row in rows {
        let authoring = if row.authoring { "yes" } else { "no" };
        lines.push(StyledText::plain(format!(
            "{:<8} {:<8} {}  {}",
            row.label, row.context, row.uri, authoring
        )));
    }
    lines
}

pub fn source_added(label: &str) -> StyledText {
    status_message("source added", label, "g")
}

pub fn source_updated(label: &str) -> StyledText {
    status_message("source updated", label, "g")
}

pub fn source_removed(label: &str) -> StyledText {
    status_message("source removed", label, "g")
}

pub fn source_not_found(label: &str) -> StyledText {
    status_message("source not found", label, "r")
}

pub fn source_elements(elements: &[String]) -> Vec<StyledText> {
    elements
        .iter()
        .map(|element| {
            let mut line = StyledText::default();
            line.push(TextStyle::parse("c"), element);
            line
        })
        .collect()
}

pub fn source_selected(element: &str) -> StyledText {
    let mut line = StyledText::default();
    line.push(TextStyle::parse("y"), element);
    line
}

pub fn source_downloaded(path: &str) -> StyledText {
    let mut line = StyledText::default();
    line.push(TextStyle::parse("g"), path);
    line
}

pub fn path_result(path: &str) -> StyledText {
    let mut line = StyledText::default();
    line.push(TextStyle::parse("g"), path);
    line
}

pub fn repository_element(reference: &str) -> StyledText {
    let mut line = StyledText::default();
    line.push(TextStyle::parse("c"), reference);
    line
}

pub fn quest_entry(entry: &str) -> StyledText {
    let Some((key, title)) = entry.split_once('\t') else {
        return repository_element(entry);
    };
    let mut line = StyledText::default();
    line.push(TextStyle::parse("y"), key);
    line.push(TextStyle::default(), "\t");
    line.push(TextStyle::parse("c"), title);
    line
}

pub fn history_saved(path: &str) -> StyledText {
    let mut line = StyledText::plain("history: ");
    line.push(TextStyle::parse("g"), path);
    line
}

/// Presenter incremental alimentado por eventos de execução.
#[derive(Debug, Default)]
pub struct ProgressPresenter {
    lines: Vec<StyledText>,
}

impl ProgressPresenter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn lines(&self) -> &[StyledText] {
        &self.lines
    }

    pub fn take_lines(&mut self) -> Vec<StyledText> {
        std::mem::take(&mut self.lines)
    }
}

impl RunObserver for ProgressPresenter {
    fn compilation_failed(&mut self, message: &str) {
        self.lines.push(styled_line(
            COMPILATION_ERROR,
            TextStyle::parse("r"),
            format!("compilation error: {message}"),
        ));
    }

    fn case_finished(&mut self, case: &ReportedCase) {
        self.lines.push(case_progress(case));
    }

    fn case_finished_with_input(&mut self, input: &Case, case: &ReportedCase) {
        self.case_finished(case);
        self.lines.extend(output_diff(input, case));
    }
}

pub fn case_progress(case: &ReportedCase) -> StyledText {
    let mut line = StyledText::default();
    line.push(case_style(case), case_symbol(case));
    line
}

pub fn case_detail(index: usize, case: &ReportedCase) -> StyledText {
    let (symbol, label, style) = match case.execution.status {
        CaseStatus::Success => ('✓', "success", "g"),
        CaseStatus::WrongOutput => ('ω', "wrong_output", "r"),
        CaseStatus::ExecutionError => ('ϵ', "execution_error", "y"),
    };
    let mut line = StyledText::default();
    line.push(TextStyle::parse(style), symbol.to_string());
    line.push(TextStyle::default(), format!(" [{index:02}] {label} "));
    line.push(TextStyle::parse("c"), &case.source);
    if !case.name.is_empty() {
        line.push(TextStyle::default(), " (");
        line.push(TextStyle::parse("y"), &case.name);
        line.push(TextStyle::default(), ")");
    }
    line
}

pub fn run_heading(width: usize) -> StyledText {
    let width = width.max(24);
    let title = "Testing code against test cases";
    let available = width.saturating_sub(title.chars().count() + 2);
    let left = available / 2;
    let right = available - left;
    let mut line = StyledText::plain("═".repeat(left));
    line.push(TextStyle::parse("b"), format!(" {title} "));
    line.push(TextStyle::default(), "═".repeat(right));
    line
}

pub fn output_diff(case: &Case, result: &ReportedCase) -> Vec<StyledText> {
    output_diff_with_mode(case, result, DiffMode::Down)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffMode {
    Down,
    Side,
}

pub fn output_diff_with_mode(
    case: &Case,
    result: &ReportedCase,
    mode: DiffMode,
) -> Vec<StyledText> {
    output_diff_with_mode_width(case, result, mode, 80)
}

pub fn output_diff_with_mode_width(
    case: &Case,
    result: &ReportedCase,
    mode: DiffMode,
    width: usize,
) -> Vec<StyledText> {
    if result.execution.status != CaseStatus::WrongOutput {
        return Vec::new();
    }
    let width = width.max(24);
    let mismatches = differences(&case.expected, &result.execution.received);
    match mode {
        DiffMode::Down => {
            let content_width = width.saturating_sub(4);
            let mut lines = case_frame(width, result);
            if !case.input.is_empty() {
                lines.push(frame_header(width, '├', "input", '┤', "b"));
                lines.extend(diff_content_lines(&case.input, "b", &[], content_width));
            }
            if !case.expected.is_empty() {
                lines.push(frame_header(width, '├', "expected", '┤', "y"));
                lines.extend(diff_content_lines(
                    &case.expected,
                    "y",
                    &mismatches,
                    content_width,
                ));
            }
            lines.push(frame_header(width, '├', "received", '┤', "r"));
            lines.extend(diff_content_lines(
                &result.execution.received,
                "r",
                &mismatches,
                content_width,
            ));
            if let Some(index) = (!case.expected.is_empty())
                .then(|| mismatches.first())
                .flatten()
            {
                lines.push(frame_header(
                    width,
                    '├',
                    &format!("first difference: column {}", index + 1),
                    '┤',
                    "b",
                ));
                lines.extend(first_difference_details(
                    case,
                    &result.execution.received,
                    *index,
                    content_width,
                ));
            }
            lines.push(frame_border(width, '╰', '╯'));
            lines
        }
        DiffMode::Side => {
            let expected = case.expected.lines().collect::<Vec<_>>();
            let received = result.execution.received.lines().collect::<Vec<_>>();
            let count = expected.len().max(received.len());
            let half = width.saturating_sub(7) / 2;
            let mut lines = case_frame(width, result);
            if !case.input.is_empty() {
                lines.push(frame_header(width, '╭', "input | input", '╮', "b"));
                for input_line in case.input.lines() {
                    lines.push(side_content_row(
                        width,
                        input_line,
                        input_line,
                        "b",
                        "b",
                        &[],
                        half,
                    ));
                }
            }
            lines.push(frame_header(width, '├', "expected | received", '┤', "b"));
            for index in 0..count {
                let left = fit(expected.get(index).copied().unwrap_or(""), half);
                let right = fit(received.get(index).copied().unwrap_or(""), half);
                lines.push(side_content_row(
                    width,
                    &left,
                    &right,
                    "y",
                    "r",
                    &mismatches,
                    half,
                ));
            }
            if let Some(index) = (!case.expected.is_empty())
                .then(|| mismatches.first())
                .flatten()
            {
                lines.push(frame_header(
                    width,
                    '├',
                    &format!("first difference: column {}", index + 1),
                    '┤',
                    "b",
                ));
                lines.extend(first_difference_details(
                    case,
                    &result.execution.received,
                    *index,
                    half * 2,
                ));
            }
            lines.push(frame_border(width, '╰', '╯'));
            lines
        }
    }
}

fn diff_header(prefix: &str, label: &str, suffix: &str, style: &str) -> StyledText {
    let mut line = StyledText::plain(prefix);
    line.push(TextStyle::parse(style), label);
    line.push(TextStyle::default(), suffix);
    line
}

fn frame_header(width: usize, left: char, label: &str, right: char, style: &str) -> StyledText {
    let inner = width.saturating_sub(2);
    let label = fit(label, inner);
    let filler = inner.saturating_sub(label.chars().count());
    let left_fill = filler / 2;
    let right_fill = filler - left_fill;
    let mut line = StyledText::plain(left.to_string());
    line.push(TextStyle::default(), "─".repeat(left_fill));
    line.push(TextStyle::parse(style), label);
    line.push(TextStyle::default(), "─".repeat(right_fill));
    line.push(TextStyle::default(), right.to_string());
    line
}

fn frame_border(width: usize, left: char, right: char) -> StyledText {
    let mut line = StyledText::plain(left.to_string());
    line.push(TextStyle::default(), "─".repeat(width.saturating_sub(2)));
    line.push(TextStyle::default(), right.to_string());
    line
}

fn case_frame(width: usize, case: &ReportedCase) -> Vec<StyledText> {
    let (symbol, label, style) = match case.execution.status {
        CaseStatus::Success => ('✓', "success", "g"),
        CaseStatus::WrongOutput => ('ω', "wrong_output", "r"),
        CaseStatus::ExecutionError => ('ϵ', "execution_error", "y"),
    };
    let mut title = StyledText::default();
    title.push(TextStyle::parse(style), symbol.to_string());
    title.push(TextStyle::default(), format!(" {label} "));
    title.push(TextStyle::parse("c"), &case.source);
    if !case.name.is_empty() {
        title.push(TextStyle::default(), " (");
        title.push(TextStyle::parse("y"), &case.name);
        title.push(TextStyle::default(), ")");
    }
    let mut row = StyledText::plain("│ ");
    row = row.concat(&title);
    pad_styled(&mut row, width.saturating_sub(2));
    row.push(TextStyle::default(), " │");
    vec![frame_border(width, '╭', '╮'), row]
}

fn side_content_row(
    width: usize,
    left: &str,
    right: &str,
    left_style: &str,
    right_style: &str,
    differences: &[usize],
    half: usize,
) -> StyledText {
    let mut line = StyledText::plain("│ ");
    let mut left_content = diff_content_inner_offset(left, left_style, differences, 0);
    pad_styled(&mut left_content, half);
    line = line.concat(&left_content);
    line.push(TextStyle::default(), " | ");
    let mut right_content = diff_content_inner_offset(right, right_style, differences, 0);
    pad_styled(&mut right_content, half);
    line = line.concat(&right_content);
    if width.is_multiple_of(2) {
        line.push(TextStyle::default(), " ");
    }
    line.push(TextStyle::default(), " │");
    line
}

fn diff_content_lines(
    value: &str,
    style: &str,
    differences: &[usize],
    width: usize,
) -> Vec<StyledText> {
    let mut lines = Vec::new();
    let mut offset = 0;
    let source_lines = if value.is_empty() {
        vec![""]
    } else {
        value.lines().collect::<Vec<_>>()
    };
    for source_line in source_lines {
        let clipped = fit(source_line, width);
        let mut content = diff_content_inner_offset(&clipped, style, differences, offset);
        pad_styled(&mut content, width);
        let mut line = StyledText::plain("│ ");
        line = line.concat(&content);
        line.push(TextStyle::default(), " │");
        lines.push(line);
        offset += source_line.chars().count() + 1;
    }
    lines
}

fn diff_content_inner_offset(
    value: &str,
    style: &str,
    differences: &[usize],
    offset: usize,
) -> StyledText {
    let mut line = StyledText::default();
    for (index, character) in value.chars().enumerate() {
        let current_style = if differences.contains(&(offset + index)) {
            TextStyle::parse(&format!("{style}X"))
        } else {
            TextStyle::parse(style)
        };
        line.push(current_style, character.to_string());
    }
    line
}

fn pad_styled(value: &mut StyledText, width: usize) {
    let current = value.plain_text().chars().count();
    if current < width {
        value.push(TextStyle::default(), " ".repeat(width - current));
    }
}

fn first_difference_details(
    case: &Case,
    received: &str,
    index: usize,
    width: usize,
) -> Vec<StyledText> {
    let expected = case.expected.chars().collect::<Vec<_>>();
    let line_start = expected[..index.min(expected.len())]
        .iter()
        .rposition(|character| *character == '\n')
        .map_or(0, |position| position + 1);
    let line_number = expected[..index.min(expected.len())]
        .iter()
        .filter(|character| **character == '\n')
        .count()
        + 1;
    let expected_line = visible_line(&case.expected, line_number - 1);
    let received_line = visible_line(received, line_number - 1);
    let local_index = index.saturating_sub(line_start);
    let arrow = format!("{}↑", " ".repeat(local_index.min(width.saturating_sub(1))));
    vec![
        diff_header(
            "│ ",
            &format!("line {line_number}: {expected_line}"),
            " (expected)",
            "y",
        ),
        diff_header(
            "│ ",
            &format!("line {line_number}: {received_line}"),
            " (received)",
            "r",
        ),
        diff_header("│ ", &arrow, " (first)", "b"),
    ]
}

fn visible_line(value: &str, index: usize) -> String {
    let Some(line) = value.split_inclusive('\n').nth(index) else {
        return String::new();
    };
    let has_newline = line.ends_with('\n');
    let content = line.trim_end_matches('\n').replace(' ', "·");
    if has_newline {
        format!("{content}↲")
    } else {
        content
    }
}

fn differences(expected: &str, received: &str) -> Vec<usize> {
    let expected = expected.chars().collect::<Vec<_>>();
    let received = received.chars().collect::<Vec<_>>();
    (0..expected.len().max(received.len()))
        .filter(|index| expected.get(*index) != received.get(*index))
        .collect()
}

fn fit(value: &str, width: usize) -> String {
    value.chars().take(width).collect()
}

pub fn task_summary(
    path: &str,
    languages: &[String],
    cases: usize,
    files: &[String],
) -> Vec<StyledText> {
    let mut lines = vec![
        labeled_value("task", path),
        labeled_value("languages", &languages.join(", ")),
        labeled_value("cases", &cases.to_string()),
    ];
    lines.extend(files.iter().map(|file| labeled_value("file", file)));
    lines
}

pub fn task_check(path: &str, languages: usize, cases: usize) -> StyledText {
    let mut line = StyledText::plain(format!("{path}: "));
    line.push(TextStyle::parse("g"), "valid");
    line.push(
        TextStyle::default(),
        format!(" ({languages} languages, {cases} cases)"),
    );
    line
}

pub fn task_graph_header(path: &str) -> StyledText {
    let mut line = StyledText::plain("Task graph: ");
    line.push(TextStyle::parse("c"), path);
    line.push(TextStyle::default(), " (expected lines per case)");
    line
}

pub fn task_history_graph_header(reference: &str) -> StyledText {
    let mut line = StyledText::plain("Task history graph: ");
    line.push(TextStyle::parse("c"), reference);
    line.push(
        TextStyle::default(),
        " (progress, source lines and active time)",
    );
    line
}

pub fn task_history_graph_summary(
    total_percent: f64,
    elapsed_minutes: f64,
    max_lines: f64,
    versions: usize,
) -> StyledText {
    let hours = elapsed_minutes as u64 / 60;
    let minutes = elapsed_minutes as u64 % 60;
    let mut line = StyledText::default();
    line.push(
        TextStyle::parse("g"),
        format!(" Total {total_percent:.0}% "),
    );
    line.push(
        TextStyle::parse("b"),
        format!("Tempo {hours:02}h {minutes:02}min "),
    );
    line.push(TextStyle::parse("m"), format!("Linhas {max_lines:.0} "));
    line.push(TextStyle::parse("r"), format!("Versões {versions} "));
    line
}

pub fn task_history_graph_legend() -> StyledText {
    let mut line = StyledText::default();
    line.push(TextStyle::parse("m"), "■ Linhas");
    line.push(TextStyle::default(), "  ");
    line.push(TextStyle::parse("g"), "■ Progress");
    line.push(TextStyle::default(), "  ");
    line.push(TextStyle::parse("b"), "■ Active time");
    line.push(TextStyle::default(), "  ");
    line.push(TextStyle::parse("r"), "█ Progress points");
    line
}

pub fn task_history_graph_empty() -> StyledText {
    StyledText::plain("No execution history found")
}

pub fn history_migration(
    status: &str,
    reference: &str,
    legacy: &str,
    events: &str,
) -> Vec<StyledText> {
    vec![
        status_reference("history", status, reference),
        labeled_value("legacy", legacy),
        labeled_value("events", events),
    ]
}

pub fn legacy_history_migration(
    status: &str,
    history_csv: &str,
    log_folder: &str,
    migrated_events: usize,
) -> Vec<StyledText> {
    vec![
        status_reference("legacy history", status, ""),
        labeled_value("history.csv", history_csv),
        labeled_value("log folder", log_folder),
        labeled_value("migrated events", &migrated_events.to_string()),
    ]
}

fn labeled_value(label: &str, value: &str) -> StyledText {
    let mut line = StyledText::plain(format!("{label}: "));
    line.push(TextStyle::parse("c"), value);
    line
}

fn status_reference(prefix: &str, status: &str, reference: &str) -> StyledText {
    let mut line = StyledText::plain(format!("{prefix} {status}"));
    if !reference.is_empty() {
        line.push(TextStyle::default(), format!(": {reference}"));
    }
    line
}

fn status_message(prefix: &str, label: &str, style: &str) -> StyledText {
    let mut line = StyledText::plain(format!("{prefix}: "));
    line.push(TextStyle::parse(style), label);
    line
}

/// Renderiza linhas estruturadas sem acoplar os comandos ao formato final.
pub fn render_lines(lines: &[StyledText], mode: RenderMode) -> Vec<String> {
    let renderer = Renderer { mode };
    lines.iter().map(|line| renderer.render(line)).collect()
}

fn case_style(case: &ReportedCase) -> TextStyle {
    match case.execution.status {
        CaseStatus::Success => TextStyle::parse("g"),
        CaseStatus::WrongOutput => TextStyle::parse("r"),
        CaseStatus::ExecutionError => TextStyle::parse("y"),
    }
}

fn case_symbol(case: &ReportedCase) -> &'static str {
    match case.execution.status {
        CaseStatus::Success => SUCCESS,
        CaseStatus::WrongOutput => WRONG_OUTPUT,
        CaseStatus::ExecutionError => EXECUTION_ERROR,
    }
}

fn styled_line(symbol: &str, style: TextStyle, message: String) -> StyledText {
    let mut line = StyledText::plain(format!("{symbol} "));
    line.push(style, message);
    line
}

mod tester_diff;
pub use tester_diff::{build_case_output, first_case_difference};
