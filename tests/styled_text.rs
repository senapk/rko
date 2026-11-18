use tko::styled_text::{RenderMode, Renderer, StyledText, TextStyle};

#[test]
fn parses_plain_and_styled_runs() {
    let value = StyledText::parse("[r]error[] [g]ok[]").expect("valid markup");

    assert_eq!(value.plain_text(), "error ok");
    assert_eq!(value.runs.len(), 3);
    assert_eq!(value.runs[0].style.foreground, Some('r'));
    assert!(value.runs[1].style.is_plain());
    assert_eq!(value.runs[2].style.foreground, Some('g'));
}

#[test]
fn renders_the_three_compatibility_modes() {
    let value = StyledText::parse("[r]error[] [*g]ok[]").expect("valid markup");

    assert_eq!(
        Renderer {
            mode: RenderMode::Plain
        }
        .render(&value),
        "error ok"
    );
    assert_eq!(
        Renderer {
            mode: RenderMode::Flat
        }
        .render(&value),
        "[r]error[] [g*]ok[]"
    );

    let ansi = Renderer {
        mode: RenderMode::Color,
    }
    .render(&value);
    assert!(ansi.contains("\x1b[31merror\x1b[0m"));
    assert!(ansi.contains("\x1b[32;1mok\x1b[0m"));
}

#[test]
fn supports_overlay_reset_and_literal_brackets() {
    let value = StyledText::parse("[*r]bold [/_]italic[] [[x]]").expect("valid markup");

    assert_eq!(value.plain_text(), "bold italic [x]");
    assert_eq!(value.runs[0].style, TextStyle::parse("*r"));
    assert_eq!(value.runs[1].style, TextStyle::parse("*/_r"));
    assert_eq!(value.runs[2].style, TextStyle::parse("*r"));
}

#[test]
fn rejects_unclosed_markup() {
    let error = StyledText::parse("before [r").expect_err("markup must close");
    assert!(error.contains("missing closing ]"));
}
