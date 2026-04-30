//! schemewasm-rawabi - Raw Wasm C-style ABI for Scheme WASM
//!
//! This crate provides raw Wasm function exports for use without
//! JavaScript or wasm-bindgen.

use serde::{Deserialize, Serialize};

/// Evaluation result written to Wasm linear memory
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvalResult {
    /// Pointer to result string in memory (0 if error)
    pub res_ptr: u32,
    /// Length of result string
    pub res_len: u32,
    /// Pointer to error string in memory (0 if no error)
    pub err_ptr: u32,
    /// Length of error string
    pub err_len: u32,
}

impl Default for EvalResult {
    fn default() -> Self {
        EvalResult {
            res_ptr: 0,
            res_len: 0,
            err_ptr: 0,
            err_len: 0,
        }
    }
}

/// Raw Scheme instance for direct Wasm usage
#[derive(Debug)]
pub struct RawScheme {
    // TODO: Add actual engine/heap state
}

impl RawScheme {
    /// Create a new raw scheme instance
    pub fn new() -> Self {
        RawScheme {}
    }

    /// Evaluate a string internally
    pub fn eval_internal(&mut self, _source: &str) -> Result<String, String> {
        // TODO: Implement actual evaluation
        Err("rawabi not yet implemented".to_string())
    }

    /// Reset the instance to initial state
    pub fn reset(&mut self) {
        // TODO: Implement reset
    }
}

impl Default for RawScheme {
    fn default() -> Self {
        Self::new()
    }
}
