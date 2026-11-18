//! Contrato comum para eventos persistidos no histórico.
use chrono::DateTime;
use serde::{Deserialize, Serialize};
use std::io;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HistoryEvent {
    pub schema_version: u32,
    pub timestamp: String,
    #[serde(rename = "type", default = "default_event_type")]
    pub event_type: String,
    pub reference: String,
    #[serde(flatten)]
    pub payload: serde_json::Map<String, serde_json::Value>,
}

fn default_event_type() -> String {
    "execution".to_owned()
}

impl HistoryEvent {
    pub fn kind(&self) -> &str {
        &self.event_type
    }

    pub fn validate(&self, expected_reference: &str) -> Result<(), String> {
        if self.schema_version != 1 {
            return Err(format!(
                "unsupported history schema version: {}",
                self.schema_version
            ));
        }
        if DateTime::parse_from_rfc3339(&self.timestamp).is_err() {
            return Err(format!("invalid RFC 3339 timestamp: {}", self.timestamp));
        }
        if self.event_type.trim().is_empty() {
            return Err("history event type cannot be empty".to_owned());
        }
        if self.reference != expected_reference {
            return Err(format!(
                "history reference mismatch: expected {expected_reference}, got {}",
                self.reference
            ));
        }
        Ok(())
    }
}

pub trait HistorySource {
    fn read_events(&self, reference: &str) -> io::Result<Vec<HistoryEvent>>;
}

pub struct HistoryQuery<S> {
    source: S,
}

impl<S: HistorySource> HistoryQuery<S> {
    pub fn new(source: S) -> Self {
        Self { source }
    }

    pub fn events(&self, reference: &str) -> io::Result<Vec<HistoryEvent>> {
        let mut events = self.source.read_events(reference)?;
        events.sort_by(|left, right| left.timestamp.cmp(&right.timestamp));
        Ok(events)
    }

    pub fn by_kind(&self, reference: &str, kind: &str) -> io::Result<Vec<HistoryEvent>> {
        Ok(self
            .events(reference)?
            .into_iter()
            .filter(|event| event.kind() == kind)
            .collect())
    }

    pub fn latest(&self, reference: &str) -> io::Result<Option<HistoryEvent>> {
        Ok(self.events(reference)?.pop())
    }
}
