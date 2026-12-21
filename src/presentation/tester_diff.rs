//! Diff presentation used by the interactive Tester, following the Python builders.
use super::{Case, CaseStatus, DiffMode, ReportedCase, StyledText, TextStyle};

fn styled(text: impl Into<String>, color: &str) -> StyledText {
    StyledText::new(text, TextStyle::parse(color))
}

fn clip(text: &StyledText, width: usize) -> StyledText {
    let mut output = StyledText::default();
    let mut remaining = width;
    for run in &text.runs {
        let part: String = run.text.chars().take(remaining).collect();
        remaining -= part.chars().count();
        output.push(run.style, part);
    }
    output
}

fn len(text: &StyledText) -> usize {
    text.runs.iter().map(|run| run.text.chars().count()).sum()
}

fn pad(text: StyledText, width: usize, fill: &str) -> StyledText {
    let count = width.saturating_sub(len(&text));
    text.concat(&StyledText::plain(fill.repeat(count)))
}

fn center(text: StyledText, width: usize, fill: &str) -> StyledText {
    let text = clip(&text, width);
    let left = width.saturating_sub(len(&text)) / 2;
    pad(
        StyledText::plain(fill.repeat(left)).concat(&text),
        width,
        fill,
    )
}

fn title(width: usize, label: &str, color: &str, left: &str, right: &str) -> StyledText {
    StyledText::plain(left)
        .concat(&center(styled(label, color), width.saturating_sub(2), "─"))
        .concat(&StyledText::plain(right))
}

fn framed(text: StyledText, width: usize, right: &str) -> StyledText {
    pad(
        clip(&text, width.saturating_sub(1)),
        width.saturating_sub(1),
        " ",
    )
    .concat(&StyledText::plain(right))
}

fn prefix(left: &str, right: &str) -> usize {
    left.chars()
        .zip(right.chars())
        .take_while(|(a, b)| a == b)
        .count()
}

fn difference<'a>(expected: &'a str, received: &'a str) -> Option<(usize, &'a str, &'a str)> {
    let mut expected = expected.split_inclusive('\n');
    let mut received = received.split_inclusive('\n');
    let mut row = 0;
    loop {
        let a = expected.next();
        let b = received.next();
        if a.is_none() && b.is_none() {
            return None;
        }
        if a != b {
            return Some((row, a.unwrap_or(""), b.unwrap_or("")));
        }
        row += 1;
    }
}

pub fn first_case_difference(case: &Case, result: &ReportedCase) -> Option<(usize, usize)> {
    if result.execution.status != CaseStatus::WrongOutput || case.expected.is_empty() {
        return None;
    }
    let received = result.execution.received.replace('\r', "");
    difference(&case.expected, &received).map(|(row, a, b)| (row + 1, prefix(a, b) + 1))
}

fn colorize(value: &str, matched: usize, color: &str) -> StyledText {
    styled(value.chars().take(matched).collect::<String>(), "g").concat(&styled(
        value.chars().skip(matched).collect::<String>(),
        color,
    ))
}

fn split_row(width: usize, mark: &str, left: &StyledText, right: &StyledText) -> StyledText {
    let half = width.saturating_sub(7) / 2;
    let gutter = StyledText::plain(format!("{mark} "));
    gutter
        .clone()
        .concat(&pad(clip(left, half), half, " "))
        .concat(&StyledText::plain(" "))
        .concat(&gutter)
        .concat(&pad(clip(right, half), half, " "))
        .concat(&StyledText::plain(if width.is_multiple_of(2) {
            "  │"
        } else {
            " │"
        }))
}

fn diagnostic(output: &mut Vec<StyledText>, width: usize, a: &str, b: &str) {
    let visible = |line: &str| line.replace(' ', "·").replace('\n', "↲");
    let (a, b) = (visible(a), visible(b));
    let column = prefix(&a, &b);
    let a = colorize(&a, column, "y");
    let b = colorize(&b, column, "r");
    let longest = len(&a).max(len(&b));
    let arrow = StyledText::plain(format!("{}↑", " ".repeat(column)));
    for (line, label, color) in [
        (a, " (esperado)", "y"),
        (b, " (recebido)", "r"),
        (arrow, " (primeiro)", "b"),
    ] {
        let content = StyledText::plain(" ").concat(&pad(line, longest, " "));
        let content = clip(&content, width.saturating_sub(13));
        let row = StyledText::plain("│")
            .concat(&content)
            .concat(&styled(label, color));
        output.push(framed(row, width, "│"));
    }
}

pub fn build_case_output(
    case: &Case,
    result: &ReportedCase,
    mode: DiffMode,
    width: usize,
) -> Vec<StyledText> {
    if width < 7 {
        return Vec::new();
    }
    let expected = &case.expected;
    let received = result.execution.received.replace('\r', "");
    let equal = expected == &received;
    let neutral_mark = result.execution.status == CaseStatus::ExecutionError;
    let side = mode == DiffMode::Side;
    let free_output = case.input.is_empty() && expected.is_empty();
    let input_color = if equal { "g" } else { "b" };
    let expected_color = if equal { "g" } else { "y" };
    let received_color = if equal || (!side && free_output) {
        "g"
    } else {
        "r"
    };
    let mut output = Vec::new();
    if side || !free_output {
        output.push(title(width, " INSERIDO ", input_color, "╭", "╮"));
        for line in case.input.lines() {
            let line = StyledText::plain(line);
            output.push(if side {
                split_row(width, "│", &line, &line)
            } else {
                framed(StyledText::plain("│ ").concat(&line), width, "│")
            });
        }
    }

    let left: Vec<_> = expected.lines().collect();
    let right: Vec<_> = received.lines().collect();
    let rows = (0..left.len().max(right.len())).map(|index| {
        let (a, b) = (left.get(index).copied(), right.get(index).copied());
        let shared = prefix(a.unwrap_or(""), b.unwrap_or(""));
        let mark = if (a != b || a.is_none()) && !neutral_mark && (side || !expected.is_empty()) {
            "├"
        } else {
            "│"
        };
        (
            mark,
            a.map(|value| colorize(value, shared, "y")),
            b.map(|value| colorize(value, shared, if expected.is_empty() { "" } else { "r" })),
        )
    });
    if side {
        let half = width.saturating_sub(3) / 2;
        let mut header = StyledText::plain("├")
            .concat(&center(styled(" ESPERADO ", expected_color), half, "─"))
            .concat(&StyledText::plain("┼"))
            .concat(&center(styled(" RECEBIDO ", received_color), half, "─"));
        header = pad(header, width - 1, "─");
        output.push(header.concat(&StyledText::plain("┤")));
        for (mark, a, b) in rows {
            output.push(split_row(
                width,
                mark,
                &a.unwrap_or_default(),
                &b.unwrap_or_default(),
            ));
        }
    } else {
        let (mut expected_rows, mut received_rows) = (Vec::new(), Vec::new());
        for (mark, a, b) in rows {
            let gutter = StyledText::plain(format!("{mark} "));
            expected_rows.push(gutter.clone().concat(&a.unwrap_or_default()));
            received_rows.push(gutter.concat(&b.unwrap_or_default()));
        }
        for rows in [&mut expected_rows, &mut received_rows] {
            while rows.len() > 1 && rows.last().is_some_and(|row| len(row) == 2) {
                rows.pop();
            }
        }
        if !expected.is_empty() {
            output.push(title(width, " ESPERADO ", expected_color, "├", "╯"));
            output.extend(expected_rows);
        }
        output.push(title(
            width,
            " RECEBIDO ",
            received_color,
            if free_output { "╭" } else { "├" },
            "─",
        ));
        output.extend(received_rows);
    }

    let show_diagnostic = !expected.is_empty() && !equal && (side || !neutral_mark);
    if show_diagnostic && let Some((_, a, b)) = difference(expected, &received) {
        output.push(title(
            width,
            " DESIGUAL ",
            "b",
            "├",
            if side { "┤" } else { "╮" },
        ));
        diagnostic(&mut output, width, a, b);
    }
    let bottom_label = if side && (equal || expected.is_empty()) {
        "┴"
    } else {
        ""
    };
    let bottom_right = if side || show_diagnostic {
        "╯"
    } else {
        "─"
    };
    output.push(title(width, bottom_label, "", "╰", bottom_right));
    output
}
