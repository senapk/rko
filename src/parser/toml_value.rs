use super::{python_repr::python_repr, toml_numbers::Numbers};
use num_bigint::BigInt;
use serde_json::{Number, Value as Json};
use std::str::FromStr;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    String(String),
    Integer(BigInt),
    Float(f64),
    Boolean(bool),
    Datetime(toml::value::Datetime),
    Array(Vec<Value>),
    Table(Vec<(String, Value)>),
}

pub(super) fn convert(value: &toml::Value, numbers: &Numbers) -> Value {
    match value {
        toml::Value::String(value) => numbers.get(value).map_or_else(
            || Value::String(value.clone()),
            |(number, _)| Value::Integer(number.clone()),
        ),
        toml::Value::Integer(value) => Value::Integer((*value).into()),
        toml::Value::Float(value) => Value::Float(*value),
        toml::Value::Boolean(value) => Value::Boolean(*value),
        toml::Value::Datetime(value) => Value::Datetime(*value),
        toml::Value::Array(values) => {
            Value::Array(values.iter().map(|value| convert(value, numbers)).collect())
        }
        toml::Value::Table(table) => Value::Table(
            table
                .iter()
                .map(|(key, value)| {
                    (
                        numbers
                            .get(key)
                            .map_or_else(|| key.clone(), |(_, raw)| raw.clone()),
                        convert(value, numbers),
                    )
                })
                .collect(),
        ),
    }
}

fn datetime(value: &toml::value::Datetime, nested: bool) -> String {
    let date = value
        .date
        .map(|date| format!("{}, {}, {}", date.year, date.month, date.day));
    let time = value.time.map(|time| {
        let mut fields = vec![time.hour.to_string(), time.minute.to_string()];
        if time.second != 0 || time.nanosecond / 1000 != 0 {
            fields.push(time.second.to_string());
        }
        if time.nanosecond / 1000 != 0 {
            fields.push((time.nanosecond / 1000).to_string());
        }
        fields.join(", ")
    });
    if nested {
        let mut fields = [date.clone(), time]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(", ");
        if let Some(offset) = value.offset {
            let raw = offset.to_string();
            let minutes = if raw == "Z" {
                0
            } else {
                let hour: i32 = raw[1..3].parse().unwrap();
                let minute: i32 = raw[4..6].parse().unwrap();
                (hour * 60 + minute) * if raw.starts_with('-') { -1 } else { 1 }
            };
            let zone = if minutes == 0 {
                "datetime.timezone.utc".into()
            } else {
                let seconds = minutes * 60;
                let delta = if seconds < 0 {
                    format!("days=-1, seconds={}", 86400 + seconds)
                } else {
                    format!("seconds={seconds}")
                };
                format!("datetime.timezone(datetime.timedelta({delta}))")
            };
            fields.push_str(&format!(", tzinfo={zone}"));
        }
        let kind = if value.date.is_some() && value.time.is_some() {
            "datetime"
        } else if value.date.is_some() {
            "date"
        } else {
            "time"
        };
        format!("datetime.{kind}({fields})")
    } else {
        let mut text = String::new();
        if let Some(date) = value.date {
            text.push_str(&format!(
                "{:04}-{:02}-{:02}",
                date.year, date.month, date.day
            ));
        }
        if let Some(time) = value.time {
            if value.date.is_some() {
                text.push(' ');
            }
            text.push_str(&format!(
                "{:02}:{:02}:{:02}",
                time.hour, time.minute, time.second
            ));
            if time.nanosecond / 1000 != 0 {
                text.push_str(&format!(".{:06}", time.nanosecond / 1000));
            }
        }
        if let Some(offset) = value.offset {
            let raw = offset.to_string();
            text.push_str(if raw == "Z" { "+00:00" } else { &raw });
        }
        text
    }
}

pub fn python_value(value: &Value, nested: bool) -> String {
    match value {
        Value::String(value) => {
            if nested {
                python_repr(value)
            } else {
                value.clone()
            }
        }
        Value::Integer(value) => value.to_string(),
        Value::Boolean(value) => if *value { "True" } else { "False" }.into(),
        Value::Float(value) => {
            if value.is_nan() {
                return "nan".into();
            }
            if value.is_infinite() {
                return if value.is_sign_negative() {
                    "-inf"
                } else {
                    "inf"
                }
                .into();
            }
            let text = format!("{value:?}");
            if let Some((mantissa, exponent)) = text.split_once('e') {
                let exponent: i32 = exponent.parse().unwrap();
                format!("{mantissa}e{exponent:+03}")
            } else {
                text
            }
        }
        Value::Array(values) => format!(
            "[{}]",
            values
                .iter()
                .map(|value| python_value(value, true))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Value::Table(table) => format!(
            "{{{}}}",
            table
                .iter()
                .map(|(key, value)| format!("{}: {}", python_repr(key), python_value(value, true)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Value::Datetime(value) => datetime(value, nested),
    }
}

pub fn to_json(value: &Value) -> Json {
    match value {
        Value::String(value) => Json::String(value.clone()),
        Value::Integer(value) => Json::Number(Number::from_str(&value.to_string()).unwrap()),
        Value::Float(value) => {
            if value.is_finite() {
                Json::from(*value)
            } else {
                serde_json::json!({"$python_float":python_value(&Value::Float(*value),false)})
            }
        }
        Value::Boolean(value) => Json::Bool(*value),
        Value::Array(value) => Json::Array(value.iter().map(to_json).collect()),
        Value::Table(value) => Json::Object(
            value
                .iter()
                .map(|(key, value)| (key.clone(), to_json(value)))
                .collect(),
        ),
        Value::Datetime(value) => {
            let kind = if value.date.is_some() && value.time.is_some() {
                "datetime"
            } else if value.date.is_some() {
                "date"
            } else {
                "time"
            };
            let mut iso = datetime(value, false);
            if kind == "datetime" {
                iso = iso.replacen(' ', "T", 1);
            }
            serde_json::json!({"$python_type":kind,"iso":iso})
        }
    }
}
