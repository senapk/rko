//! Leitura UTF-8 estrita, separada dos parsers de texto.
use std::{fs, io, path::Path};

/// Lê bytes UTF-8 sem fallback, normalização de Unicode ou alteração de newline.
pub fn read_utf8(path: &Path) -> io::Result<String> {
    String::from_utf8(fs::read(path)?)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}
