//! Fórmulas numéricas de XP declaradas no início do índice Markdown.
use std::collections::HashMap;

#[derive(Debug, Clone, Default)]
pub struct XpConfig {
    pub args: Vec<String>,
    pub expression: Option<String>,
}

impl XpConfig {
    /// Aceita args em lista inline ou em linhas com hífen e expr como string.
    pub fn parse(index: &str) -> Result<Self, String> {
        let mut lines = index.lines();
        if lines.next() != Some("---") {
            return Ok(Self::default());
        }
        let mut args = None;
        let mut expression = None;
        let mut block_args = false;
        let mut closed = false;
        for line in lines {
            let line = line.trim();
            if matches!(line, "---" | "...") {
                closed = true;
                break;
            }
            let pair = line
                .split_once(':')
                .map(|(key, value)| (key.trim_end(), value.trim()));
            if let Some(("args", value)) = pair {
                let value = value.trim();
                block_args = value.is_empty();
                args = Some(if block_args {
                    Vec::new()
                } else {
                    let list = value
                        .strip_prefix('[')
                        .and_then(|v| v.strip_suffix(']'))
                        .ok_or("args must be a list")?;
                    list.split(',')
                        .map(|v| unquote(v.trim()).to_owned())
                        .collect()
                });
            } else if let Some(("expr", value)) = pair {
                block_args = false;
                expression = Some(unquote(value.trim()).to_owned());
            } else if block_args && let Some(value) = line.strip_prefix("- ") {
                args.as_mut()
                    .expect("args initialized")
                    .push(unquote(value.trim()).to_owned());
            } else if matches!(pair, Some(("var" | "xp", _))) {
                return Err("legacy XP fields are unsupported; use args and expr".into());
            } else if !line.is_empty() && !line.starts_with('#') {
                block_args = false;
            }
        }
        if !closed {
            return Err("unclosed YAML front matter".into());
        }
        match (args, expression) {
            (None, None) => Ok(Self::default()),
            (Some(args), Some(expression)) => {
                let mut unique = std::collections::HashSet::new();
                if args.is_empty()
                    || args
                        .iter()
                        .any(|name| !identifier(name) || !unique.insert(name))
                {
                    return Err("args must contain unique identifiers".into());
                }
                // Parse once with dummy values to validate syntax and names.
                let values = args.iter().map(|name| (name.clone(), 1.0)).collect();
                let mut parser = Parser::new(&expression, &values);
                parser.parse(false)?;
                Ok(Self {
                    args,
                    expression: Some(expression),
                })
            }
            _ => Err("args and expr must be declared together".into()),
        }
    }

    pub fn calculate(&self, fields: &[&str]) -> Result<f64, String> {
        let Some(expression) = &self.expression else {
            return Ok(1.0);
        };
        let mut values = HashMap::new();
        for field in fields {
            let Some((name, value)) = field.split_once('=') else {
                continue;
            };
            if name == "eval" {
                continue;
            }
            if !self.args.iter().any(|arg| arg == name) {
                return Err(format!("undeclared XP variable: {name}"));
            }
            let value: f64 = value
                .parse()
                .map_err(|_| format!("invalid XP value: {name}"))?;
            if !value.is_finite() {
                return Err(format!("invalid XP value: {name}"));
            }
            values.insert(name.to_owned(), value);
        }
        if let Some(name) = self.args.iter().find(|name| !values.contains_key(*name)) {
            return Err(format!("missing XP variable: {name}"));
        }
        Parser::new(expression, &values).parse(true)
    }
}

fn unquote(value: &str) -> &str {
    if value.len() >= 2
        && ((value.starts_with('"') && value.ends_with('"'))
            || (value.starts_with('\'') && value.ends_with('\'')))
    {
        &value[1..value.len() - 1]
    } else {
        value
    }
}

fn identifier(value: &str) -> bool {
    let mut chars = value.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

struct Parser<'a> {
    input: &'a str,
    offset: usize,
    values: &'a HashMap<String, f64>,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str, values: &'a HashMap<String, f64>) -> Self {
        Self {
            input,
            offset: 0,
            values,
            depth: 0,
        }
    }
    fn rest(&mut self) -> &'a str {
        let remaining = &self.input[self.offset..];
        self.offset += remaining.len() - remaining.trim_start().len();
        &self.input[self.offset..]
    }
    fn eat(&mut self, token: &str) -> bool {
        if self.rest().starts_with(token) {
            self.offset += token.len();
            true
        } else {
            false
        }
    }
    fn parse(&mut self, evaluate: bool) -> Result<f64, String> {
        let value = self.sum(evaluate)?;
        if !self.rest().is_empty() {
            return Err("unexpected token in XP expression".into());
        }
        if evaluate && !value.is_finite() {
            return Err("non-finite XP expression".into());
        }
        Ok(value)
    }
    fn sum(&mut self, eval: bool) -> Result<f64, String> {
        let mut value = self.product(eval)?;
        loop {
            if self.eat("+") {
                value += self.product(eval)?;
            } else if self.eat("-") {
                value -= self.product(eval)?;
            } else {
                break;
            }
        }
        Ok(value)
    }
    fn product(&mut self, eval: bool) -> Result<f64, String> {
        let mut value = self.unary(eval)?;
        loop {
            if self.rest().starts_with("**") {
                break;
            }
            if self.eat("*") {
                value *= self.unary(eval)?;
            } else if self.eat("/") {
                let divisor = self.unary(eval)?;
                if eval && divisor == 0.0 {
                    return Err("division by zero in XP expression".into());
                }
                value /= divisor;
            } else {
                break;
            }
        }
        Ok(value)
    }
    fn unary(&mut self, eval: bool) -> Result<f64, String> {
        self.depth += 1;
        if self.depth > 128 {
            return Err("XP expression is too deeply nested".into());
        }
        let value = if self.eat("+") {
            self.unary(eval)?
        } else if self.eat("-") {
            -self.unary(eval)?
        } else {
            let base = self.atom(eval)?;
            if self.eat("**") {
                base.powf(self.unary(eval)?)
            } else {
                base
            }
        };
        self.depth -= 1;
        Ok(value)
    }
    fn atom(&mut self, eval: bool) -> Result<f64, String> {
        if self.eat("(") {
            let value = self.sum(eval)?;
            if !self.eat(")") {
                return Err("missing closing parenthesis in XP expression".into());
            }
            return Ok(value);
        }
        let rest = self.rest();
        if rest.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
            let len = rest
                .bytes()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == b'_')
                .count();
            let name = &rest[..len];
            self.offset += len;
            return self
                .values
                .get(name)
                .copied()
                .ok_or_else(|| format!("undeclared XP variable: {name}"));
        }
        let len = rest
            .bytes()
            .take_while(|c| c.is_ascii_digit() || *c == b'.' || *c == b'e' || *c == b'E')
            .count();
        // Exponent signs belong to the number only immediately after e/E.
        let mut len = len;
        if len > 0 && matches!(rest.as_bytes()[len - 1], b'e' | b'E') {
            let tail = &rest[len..];
            let sign = usize::from(tail.starts_with(['+', '-']));
            len += sign + tail[sign..].bytes().take_while(u8::is_ascii_digit).count();
        }
        let value = rest[..len]
            .parse::<f64>()
            .map_err(|_| "expected number or variable in XP expression")?;
        self.offset += len;
        Ok(value)
    }
}
