use regex::Regex;
use std::sync::LazyLock;

static NON_PRINTABLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\p{C}\p{Z}]").unwrap());

pub(super) fn python_repr(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut output = String::from(quote);
    for value in text.chars() {
        match value {
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            value if value == quote => {
                output.push('\\');
                output.push(value);
            }
            value if value != ' ' && NON_PRINTABLE.is_match(&value.to_string()) => {
                let code = u32::from(value);
                output.push_str(&if code <= 255 {
                    format!("\\x{code:02x}")
                } else if code <= 65535 {
                    format!("\\u{code:04x}")
                } else {
                    format!("\\U{code:08x}")
                });
            }
            value => output.push(value),
        }
    }
    output.push(quote);
    output
}
