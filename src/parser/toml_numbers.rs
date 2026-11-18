//! Preserva inteiros aceitos pelo tomllib que excedem o i64 da biblioteca TOML.
use num_bigint::BigInt;
use regex::Regex;
use std::{collections::HashMap, sync::LazyLock};

pub(super) type Numbers = HashMap<String, (BigInt, String)>;
static INTEGER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\A(?:[+-]?(?:0|[1-9](?:_?[0-9])*)|0x[0-9a-fA-F](?:_?[0-9a-fA-F])*|0o[0-7](?:_?[0-7])*|0b[01](?:_?[01])*)\z").unwrap()
});

pub(super) fn protect(text: &str) -> (String, Numbers) {
    let mut prefix = String::from("__tko_bigint_");
    while text.contains(&prefix) {
        prefix.push('_');
    }
    let bytes = text.as_bytes();
    let mut position = 0;
    let mut output = String::new();
    let mut numbers = Numbers::new();
    while position < bytes.len() {
        let start = position;
        if bytes[position] == b'\'' || bytes[position] == b'"' {
            let quote = bytes[position];
            let triple = bytes
                .get(position..position + 3)
                .is_some_and(|value| value == [quote, quote, quote]);
            position += if triple { 3 } else { 1 };
            while position < bytes.len() {
                if quote == b'"' && bytes[position] == b'\\' {
                    position = (position + 2).min(bytes.len());
                    continue;
                }
                if bytes[position] == quote {
                    if !triple {
                        position += 1;
                        break;
                    }
                    if bytes
                        .get(position..position + 3)
                        .is_some_and(|value| value == [quote, quote, quote])
                    {
                        position += 3;
                        break;
                    }
                }
                position += 1;
            }
            output.push_str(&text[start..position]);
        } else if bytes[position] == b'#' {
            while position < bytes.len() && bytes[position] != b'\n' {
                position += 1;
            }
            output.push_str(&text[start..position]);
        } else if bytes[position].is_ascii_whitespace() || b",[]{}=".contains(&bytes[position]) {
            output.push(char::from(bytes[position]));
            position += 1;
        } else {
            while position < bytes.len()
                && !bytes[position].is_ascii_whitespace()
                && !b",[]{}=#\"'".contains(&bytes[position])
            {
                position += 1;
            }
            let token = &text[start..position];
            let normalized = token.replace('_', "");
            let parsed = if INTEGER.is_match(token) {
                if let Some(hex) = normalized.strip_prefix("0x") {
                    BigInt::parse_bytes(hex.as_bytes(), 16)
                } else if let Some(octal) = normalized.strip_prefix("0o") {
                    BigInt::parse_bytes(octal.as_bytes(), 8)
                } else if let Some(binary) = normalized.strip_prefix("0b") {
                    BigInt::parse_bytes(binary.as_bytes(), 2)
                } else {
                    BigInt::parse_bytes(normalized.trim_start_matches('+').as_bytes(), 10)
                }
            } else {
                None
            };
            if let Some(integer) = parsed.filter(|value| value.to_string().parse::<i64>().is_err())
            {
                let key = format!("{prefix}{}", numbers.len());
                output.push_str(&format!("\"{key}\""));
                numbers.insert(key, (integer, token.to_owned()));
            } else {
                output.push_str(token);
            }
        }
    }
    (output, numbers)
}
