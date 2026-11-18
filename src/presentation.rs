//! Conversão de resultados do domínio em texto estruturado para interfaces.
//!
//! Este módulo não escreve no terminal nem produz ANSI. Ele apenas transforma
//! resultados semânticos em `StyledText`; cada adaptador escolhe como renderizar.

use crate::{
    application::run::{ReportedCase, RunReport},
    executor::CaseStatus,
    styled_text::{RenderMode, Renderer, StyledText, TextStyle},
};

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
    let renderer = Renderer { mode };
    run_report(report)
        .iter()
        .map(|line| renderer.render(line))
        .collect()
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
