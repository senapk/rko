use num_bigint::BigInt;
use std::path::PathBuf;

/// Dados de um caso; não contém resultados de execução ou estado de interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case {
    pub name: String,
    pub input: String,
    pub expected: String,
    pub grade: Option<BigInt>,
    pub source: PathBuf,
}
