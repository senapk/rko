use super::decimal_digits::decimal_digit;
use num_bigint::BigInt;

fn integer_whitespace(value: char) -> bool {
    matches!(value, '\t'..='\r' | ' ' | '\u{85}' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}')
}

#[derive(Debug)]
pub(super) enum IntegerError {
    Invalid,
    TooManyDigits(usize),
}

pub(super) fn python_integer(value: &str) -> Option<BigInt> {
    parse_python_integer(value).ok()
}

/// Sintaxe decimal de int() do Python, incluindo Nd e underscores entre dígitos.
pub(super) fn parse_python_integer(value: &str) -> Result<BigInt, IntegerError> {
    let value = value.trim_matches(integer_whitespace);
    let (negative, digits) = if let Some(value) = value.strip_prefix('-') {
        (true, value)
    } else {
        (false, value.strip_prefix('+').unwrap_or(value))
    };
    let mut ascii = Vec::new();
    let mut previous_digit = false;
    for character in digits.chars() {
        if character == '_' && previous_digit {
            previous_digit = false;
        } else {
            let digit = decimal_digit(character).ok_or(IntegerError::Invalid)?;
            ascii.push(b'0' + digit);
            previous_digit = true;
        }
    }
    // Limite decimal padrão do Python 3.12 da referência, excluindo sinal/underscores.
    if !previous_digit {
        return Err(IntegerError::Invalid);
    }
    if ascii.len() > 4300 {
        return Err(IntegerError::TooManyDigits(ascii.len()));
    }
    let integer = BigInt::parse_bytes(&ascii, 10).ok_or(IntegerError::Invalid)?;
    Ok(if negative { -integer } else { integer })
}

#[cfg(test)]
mod tests {
    use super::python_integer;

    #[test]
    fn integer_grammar_and_reference_limit() {
        for (text, expected) in [("\t+٢_٥\u{a0}", "25"), ("-000", "0"), ("９９", "99")] {
            assert_eq!(python_integer(text).unwrap().to_string(), expected);
        }
        for invalid in ["", "_1", "1_", "1__0", "+", "²", "1\t2", "\u{1c}1"] {
            assert!(python_integer(invalid).is_none(), "{invalid:?}");
        }
        assert!(python_integer(&"0".repeat(4300)).is_some());
        assert!(python_integer(&"0".repeat(4301)).is_none());
    }
}
