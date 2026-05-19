//! Backend module - Compiler backend abstraction
//!
//! Provides an abstraction layer for compiling analyzed AST to different
//! target backends (bytecode VM, direct Wasm, etc.).

#[allow(clippy::module_inception)]
mod backend;
#[cfg(feature = "direct-wasm")]
mod wasm_backend;
mod wasm_value;

pub use backend::*;
#[cfg(feature = "direct-wasm")]
pub use wasm_backend::*;
pub use wasm_value::*;

#[cfg(feature = "direct-wasm")]
pub use schemewasm_direct_wasm::{
    decode_heap_ref, decode_heapref, decode_immediate, encode_value, is_heap_ref, is_snapshot_ref,
    DirectWasmBackend, DirectWasmMode, DirectWasmOptions, DirectWasmOutput, RuntimeImport,
    ENTRY_EXPORT, MEMORY_EXPORT, RUNTIME_EVAL_SOURCE_IMPORT, RUNTIME_IMPORT_MODULE,
};

/// Stub WasmBackend when direct-wasm feature is not enabled
/// Tests that need WasmBackend should require the direct-wasm feature.
#[cfg(not(feature = "direct-wasm"))]
#[derive(Debug, Default)]
pub struct WasmBackend;

#[cfg(not(feature = "direct-wasm"))]
impl WasmBackend {
    pub fn new() -> Self {
        WasmBackend
    }
}
