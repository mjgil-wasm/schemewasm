//! Error types for the Scheme implementation

use std::fmt;

#[derive(Debug, Clone)]
pub enum SchemeError {
    Reader(String),
    Expand(String),
    Analyze(String),
    Compile(String),
    Runtime(String),
    Wasm(String),
}

impl fmt::Display for SchemeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SchemeError::Reader(s) => write!(f, "reader error: {}", s),
            SchemeError::Expand(s) => write!(f, "expander error: {}", s),
            SchemeError::Analyze(s) => write!(f, "analyzer error: {}", s),
            SchemeError::Compile(s) => write!(f, "compiler error: {}", s),
            SchemeError::Runtime(s) => write!(f, "runtime error: {}", s),
            SchemeError::Wasm(s) => write!(f, "wasm error: {}", s),
        }
    }
}

impl std::error::Error for SchemeError {}
