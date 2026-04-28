//! Scheme WASM - A Scheme implementation that compiles to WebAssembly
//!
//! This is the public facade crate that re-exports the stable Rust API
//! for use in both native Rust and wasm32 targets.

// Re-export core types
pub use schemewasm_core::{Core, Handle, Program, SchemeError, Sexp, Span, Spanned, Symbol, Value};

// Re-export reader
pub use schemewasm_reader::{parse, parse_program, ParseError, Token, Tokenizer};

// Re-export engine (when available)
#[cfg(feature = "engine")]
pub use schemewasm_engine::{Engine, EngineOptions, EvalResult};

// Re-export raw ABI types when available
#[cfg(feature = "raw-abi")]
pub use schemewasm_rawabi::{EvalResult as RawEvalResult, RawScheme};

// Re-export direct Wasm backend when available
#[cfg(feature = "direct-wasm")]
pub use schemewasm_direct_wasm::{
    decode_heap_ref, decode_heapref, decode_immediate, encode_value, is_heap_ref, is_snapshot_ref,
    DirectWasmBackend, DirectWasmMode, DirectWasmOptions, DirectWasmOutput, RuntimeImport,
};

// Re-export bytecode for tools
pub use schemewasm_core::bytecode::BytecodeFn;

// Re-export backend module (used by tests for direct-wasm feature)
pub mod backend;

// Re-export scheme types
pub use crate::scheme::{SchemeResult, SchemeResultDetails};

// Internal modules re-exported for existing tests
// Note: These modules contain the actual implementation.
// The workspace crates (schemewasm-analyze, etc.) are stubs.
pub mod analyze;
pub mod ast;
pub mod bytecode;
pub mod compiler;
pub mod error;
pub mod expand;
pub mod heap;
pub mod prim;
#[cfg(feature = "raw-abi")]
pub mod rawabi;
pub mod reader;
pub mod scheme;
pub mod syntax_rules;
pub mod value;
pub mod vm;

#[cfg(test)]
mod cap_tests {
    use cap::Cap;
    use std::alloc;

    const TEST_ALLOCATION_LIMIT_BYTES: usize = 100 * 1024 * 1024;

    #[global_allocator]
    static TEST_ALLOCATOR: Cap<alloc::System> =
        Cap::new(alloc::System, TEST_ALLOCATION_LIMIT_BYTES);

    #[test]
    fn small_allocations_fit_under_test_cap() {
        let bytes: Vec<u8> = std::iter::repeat(0_u8).take(16 * 1024).collect();
        assert_eq!(bytes.len(), 16 * 1024);
    }
}
