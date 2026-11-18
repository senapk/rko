//! Texto formatado independente do terminal ou da interface de apresentação.
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextStyle {
    pub foreground: Option<char>,
    pub background: Option<char>,
    pub bold: bool,
    pub underline: bool,
    pub italic: bool,
    pub reverse: bool,
    pub strike: bool,
}

impl TextStyle {
    pub fn parse(value: &str) -> Self {
        let mut style = Self::default();
        for character in value.chars() {
            match character {
                'd' => style.foreground = None,
                'D' => style.background = None,
                'k' | 'r' | 'g' | 'y' | 'b' | 'm' | 'c' | 's' | 'w' => {
                    style.foreground = Some(character)
                }
                'K' | 'R' | 'G' | 'Y' | 'B' | 'M' | 'C' | 'W' | 'Q' => {
                    style.background = Some(character)
                }
                '*' => style.bold = true,
                '_' => style.underline = true,
                '/' => style.italic = true,
                'X' => style.reverse = true,
                '!' => style.strike = true,
                _ => {}
            }
        }
        style
    }

    pub fn overlay(self, other: Self) -> Self {
        Self {
            foreground: other.foreground.or(self.foreground),
            background: other.background.or(self.background),
            bold: self.bold || other.bold,
            underline: self.underline || other.underline,
            italic: self.italic || other.italic,
            reverse: self.reverse || other.reverse,
            strike: self.strike || other.strike,
        }
    }

    pub fn is_plain(self) -> bool {
        self == Self::default()
    }

    pub fn tag(self) -> String {
        let mut value = String::new();
        if let Some(foreground) = self.foreground {
            value.push(foreground);
        }
        if let Some(background) = self.background {
            value.push(background);
        }
        if self.bold {
            value.push('*');
        }
        if self.underline {
            value.push('_');
        }
        if self.italic {
            value.push('/');
        }
        if self.reverse {
            value.push('X');
        }
        if self.strike {
            value.push('!');
        }
        value
    }

    pub fn ansi(self) -> String {
        let mut codes = Vec::new();
        if let Some(foreground) = self.foreground {
            codes.push(match foreground {
                'k' => "30",
                'r' => "31",
                'g' => "32",
                'y' => "33",
                'b' => "34",
                'm' => "35",
                'c' => "36",
                's' => "90",
                'w' => "37",
                _ => "",
            });
        }
        if let Some(background) = self.background {
            codes.push(match background {
                'K' => "40",
                'R' => "41",
                'G' => "42",
                'Y' => "43",
                'B' => "44",
                'M' => "45",
                'C' => "46",
                'W' => "47",
                'Q' => "100",
                _ => "",
            });
        }
        if self.bold {
            codes.push("1");
        }
        if self.underline {
            codes.push("4");
        }
        if self.italic {
            codes.push("3");
        }
        if self.reverse {
            codes.push("7");
        }
        if self.strike {
            codes.push("9");
        }
        codes.retain(|code| !code.is_empty());
        if codes.is_empty() {
            String::new()
        } else {
            format!("\x1b[{}m", codes.join(";"))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StyledRun {
    pub style: TextStyle,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StyledText {
    pub runs: Vec<StyledRun>,
}

impl StyledText {
    pub fn new(text: impl Into<String>, style: TextStyle) -> Self {
        let mut value = Self::default();
        value.push(style, text.into());
        value
    }

    pub fn plain(text: impl Into<String>) -> Self {
        Self::new(text, TextStyle::default())
    }

    pub fn parse(template: &str) -> Result<Self, String> {
        let mut output = Self::default();
        let mut stack = vec![TextStyle::default()];
        let mut buffer = String::new();
        let mut chars = template.char_indices().peekable();
        while let Some((index, character)) = chars.next() {
            if character == '[' && chars.peek().is_some_and(|(_, next)| *next == '[') {
                chars.next();
                buffer.push('[');
                continue;
            }
            if character == ']' && chars.peek().is_some_and(|(_, next)| *next == ']') {
                chars.next();
                buffer.push(']');
                continue;
            }
            if character != '[' {
                buffer.push(character);
                continue;
            }
            let Some((close_offset, _)) = chars.find(|(_, value)| *value == ']') else {
                return Err(format!("missing closing ] at pos {index}"));
            };
            output.push(stack.last().copied().unwrap_or_default(), &buffer);
            buffer.clear();
            let token_start = index + 1;
            let token = &template[token_start..close_offset];
            if token.is_empty() {
                if stack.len() > 1 {
                    stack.pop();
                }
            } else if let Some(style) = token.strip_prefix('.') {
                stack.push(TextStyle::parse(style));
            } else {
                let current = stack.last().copied().unwrap_or_default();
                stack.push(current.overlay(TextStyle::parse(token)));
            }
        }
        output.push(stack.last().copied().unwrap_or_default(), &buffer);
        Ok(output)
    }

    pub fn push(&mut self, style: TextStyle, text: impl AsRef<str>) {
        let text = text.as_ref();
        if text.is_empty() {
            return;
        }
        if let Some(last) = self.runs.last_mut()
            && last.style == style
        {
            last.text.push_str(text);
            return;
        }
        self.runs.push(StyledRun {
            style,
            text: text.to_owned(),
        });
    }

    pub fn concat(mut self, other: &Self) -> Self {
        for run in &other.runs {
            self.push(run.style, &run.text);
        }
        self
    }

    pub fn plain_text(&self) -> String {
        self.runs.iter().map(|run| run.text.as_str()).collect()
    }

    pub fn ansi(&self) -> String {
        let mut output = String::new();
        for run in &self.runs {
            if !run.style.is_plain() {
                output.push_str(&run.style.ansi());
                output.push_str(&run.text);
                output.push_str("\x1b[0m");
            } else {
                output.push_str(&run.text);
            }
        }
        output
    }

    pub fn flat(&self) -> String {
        self.runs
            .iter()
            .map(|run| {
                if run.style.is_plain() {
                    run.text.clone()
                } else {
                    format!("[{}]{}[]", run.style.tag(), run.text)
                }
            })
            .collect()
    }
}

impl fmt::Display for StyledText {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.plain_text())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderMode {
    Color,
    Plain,
    Flat,
}

pub struct Renderer {
    pub mode: RenderMode,
}

impl Renderer {
    pub fn render(&self, value: &StyledText) -> String {
        match self.mode {
            RenderMode::Color => value.ansi(),
            RenderMode::Plain => value.plain_text(),
            RenderMode::Flat => value.flat(),
        }
    }
}
