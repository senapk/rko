//! Semântica TOML de conteúdo, sem acesso ao disco ou console.
pub use super::toml_value::{Value, python_value, to_json};
use super::{toml_numbers, toml_value::convert};

pub struct Document {
    pub table: toml::Table,
    numbers: toml_numbers::Numbers,
}

impl Document {
    pub fn load(&self) -> Option<&str> {
        match self.table.get("load") {
            Some(toml::Value::String(value)) if !self.numbers.contains_key(value) => Some(value),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Unit {
    // O Python não força label para string. Preservar seu tipo nesta fronteira.
    pub label: Value,
    pub input: String,
    pub expected: String,
}

#[derive(Debug, Clone)]
pub struct Warning {
    pub index: usize,
    pub case: Value,
}

/// TOML inválido é ignorado silenciosamente, como na referência.
pub fn document(content: &str) -> Option<Document> {
    let (content, numbers) = toml_numbers::protect(content);
    Some(Document {
        table: content.parse().ok()?,
        numbers,
    })
}

pub fn units(document: &Document, warnings: &mut Vec<Warning>) -> Result<Vec<Unit>, usize> {
    let Some(toml::Value::Array(cases)) = document.table.get("tests") else {
        return Ok(Vec::new());
    };
    let mut units = Vec::new();
    for (index, case) in cases.iter().enumerate() {
        let toml::Value::Table(table) = case else {
            return Err(index + 1);
        };
        let (Some(input), Some(expected)) = (table.get("input"), table.get("output")) else {
            warnings.push(Warning {
                index: index + 1,
                case: convert(case, &document.numbers),
            });
            continue;
        };
        let finish = |value: &toml::Value| {
            let mut text = python_value(&convert(value, &document.numbers), false);
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text
        };
        units.push(Unit {
            label: table
                .get("label")
                .map(|value| convert(value, &document.numbers))
                .unwrap_or(Value::String(String::new())),
            input: finish(input),
            expected: finish(expected),
        });
    }
    Ok(units)
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::String(value) => !value.is_empty(),
        Value::Boolean(value) => *value,
        Value::Integer(value) => *value != 0.into(),
        Value::Float(value) => *value != 0.0,
        Value::Array(value) => !value.is_empty(),
        Value::Table(value) => !value.is_empty(),
        Value::Datetime(_) => true,
    }
}

pub fn export(unit: &Unit) -> String {
    let multiline = |text: &str| {
        format!(
            "'''\n{text}{}'''",
            if text.ends_with('\n') { "" } else { "\n" }
        )
    };
    let label = if truthy(&unit.label) {
        format!("label = {}\n", python_value(&unit.label, true))
    } else {
        String::new()
    };
    format!(
        "[[tests]]\n{label}input = {}\noutput = {}\n",
        multiline(&unit.input),
        multiline(&unit.expected)
    )
}

pub fn empty_template() -> &'static str {
    "[[tests]]\nlabel = ''\ninput = '''\n'''\noutput = '''\n'''\n"
}
