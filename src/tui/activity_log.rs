//! Readable inspection of the records available for a selected task.
use std::{collections::HashSet, fmt::Write};

use serde_json::Value;
use tko::{history::HistoryEvent, repository::Repository};

pub(super) fn inspect(repository: &Repository, reference: &str) -> String {
    let mut output = format!("Histórico de {reference}\nMais recentes primeiro\n");
    let mut events = Vec::new();
    match repository.load_history_events(reference) {
        Ok(records) => events.extend(records),
        Err(error) => {
            let _ = writeln!(output, "Erro no histórico da tarefa: {error}");
        }
    }
    match repository.load_legacy_log_events() {
        Ok(records) => events.extend(
            records
                .into_iter()
                .filter(|event| event.reference == reference),
        ),
        Err(error) => {
            let _ = writeln!(output, "Erro nos logs diários: {error}");
        }
    }
    events.sort_by_cached_key(|event| {
        std::cmp::Reverse(chrono::DateTime::parse_from_rfc3339(&event.timestamp).ok())
    });

    let mut seen_daily = HashSet::new();
    let mut count = 0;
    for event in &events {
        if event.kind() == "legacy_log"
            && let Some(raw) = event.payload.get("raw").and_then(Value::as_str)
            && !seen_daily.insert(raw)
        {
            continue;
        }
        count += 1;
        render_event(&mut output, event);
    }
    if count == 0 {
        output.push_str("\nNenhum evento disponível.");
    }
    output
}

fn render_event(output: &mut String, event: &HistoryEvent) {
    let kind = event
        .payload
        .get("log_type")
        .and_then(Value::as_str)
        .filter(|_| event.kind() == "legacy_log")
        .unwrap_or_else(|| event.kind());
    let origin = if event.kind() == "legacy_log" {
        "log diário TKO"
    } else {
        "histórico da tarefa"
    };
    let _ = writeln!(output, "\n{}  {}  [{}]", event.timestamp, kind, origin);
    if event.kind() == "legacy_log"
        && let Some(fields) = event.payload.get("fields").and_then(Value::as_object)
    {
        for (key, value) in fields {
            if !matches!(key.as_str(), "k" | "v") {
                let _ = writeln!(
                    output,
                    "  {key}: {}",
                    value
                        .as_str()
                        .map_or_else(|| value.to_string(), str::to_owned)
                );
            }
        }
    } else {
        let _ = writeln!(output, "  schema_version: {}", event.schema_version);
        for (key, value) in &event.payload {
            if let Ok(rendered) = serde_json::to_string_pretty(value) {
                let _ = writeln!(output, "  {key}: {}", rendered.replace('\n', "\n  "));
            }
        }
    }
}
