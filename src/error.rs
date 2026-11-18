//! Erros operacionais estáveis para CLI e futuros adaptadores.
use serde::Serialize;
use std::{fmt, io};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    InvalidInput,
    NotFound,
    Configuration,
    Compilation,
    Execution,
    Io,
}

#[derive(Debug)]
pub struct TkoError {
    pub kind: ErrorKind,
    pub message: String,
    pub source: Option<io::Error>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ErrorPayload {
    pub kind: &'static str,
    pub message: String,
    pub code: u8,
}

impl TkoError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            source: None,
        }
    }

    pub fn code(&self) -> u8 {
        match self.kind {
            ErrorKind::Compilation => 2,
            ErrorKind::Execution => 3,
            _ => 1,
        }
    }

    pub fn payload(&self) -> ErrorPayload {
        ErrorPayload {
            kind: match self.kind {
                ErrorKind::InvalidInput => "invalid_input",
                ErrorKind::NotFound => "not_found",
                ErrorKind::Configuration => "configuration",
                ErrorKind::Compilation => "compilation",
                ErrorKind::Execution => "execution",
                ErrorKind::Io => "io",
            },
            message: self.message.clone(),
            code: self.code(),
        }
    }
}

impl fmt::Display for TkoError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.message)
    }
}

impl std::error::Error for TkoError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.source
            .as_ref()
            .map(|error| error as &dyn std::error::Error)
    }
}

impl From<io::Error> for TkoError {
    fn from(error: io::Error) -> Self {
        let kind = match error.kind() {
            io::ErrorKind::NotFound => ErrorKind::NotFound,
            io::ErrorKind::InvalidInput | io::ErrorKind::InvalidData => ErrorKind::InvalidInput,
            _ => ErrorKind::Io,
        };
        Self {
            kind,
            message: error.to_string(),
            source: Some(error),
        }
    }
}
