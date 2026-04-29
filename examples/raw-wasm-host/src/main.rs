//! Raw Wasm Host Example (Task 160)
//!
//! Demonstrates using schemewasm's raw Wasm ABI from a Rust host
//! without any JavaScript or wasm-bindgen JS glue.
//!
//! This example shows the API surface that the raw Wasm exports provide.
//!
//! # Building for Raw (no wasm-bindgen) Wasm Target
//!
//! ```ignore
//! # Build with no-modules target to get raw exports:
//! wasm-pack build schemewasm --target no-modules --release
//!
//! # Or build for wasm32-unknown-unknown with some adjustments
//! cargo build --target wasm32-unknown-unknown --release -p schemewasm
//! ```
//!
//! # Required Exports
//!
//! The Wasm module must export these functions (which rawabi.rs provides):
//!
//! - `scheme_new() -> u32` - Create Scheme instance, return handle
//! - `scheme_free(handle: u32) -> i32` - Free instance, return 0 on success
//! - `scheme_reset(handle: u32) -> i32` - Reset instance, return 0 on success
//! - `scheme_eval(ptr: u32, len: u32, handle: u32) -> u32`
//!   - Returns the address of an `EvalResult` struct in Wasm linear memory
//!   - Returns 0 if the result struct could not be allocated
//! - `rawabi_malloc(size: u32) -> u32` - Allocate memory, return pointer or 0
//! - `rawabi_free(ptr: u32, size: u32) -> i32` - Free memory
//! - `rawabi_set_memory_region(base: u32, size: u32) -> i32` - Configure memory region
//! - `rawabi_reset_memory() -> i32` - Reset memory allocator
//! - `scheme_get_memory_base() -> u32` - Get memory region base
//! - `scheme_value_size() -> u32` - Get Value struct size
//!
//! # Usage with a Wasm Runtime (wasmer/wasmtime)
//!
//! ```ignore
//! use wasmer::{Instance, Store, Module, imports};
//!
//! fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     // Load compiled Wasm
//!     let wasm_bytes = std::fs::read("schemewasm/pkg/schemewasm_bg.wasm")?;
//!     let store = Store::default();
//!     let module = Module::new(&store, &wasm_bytes)?;
//!
//!     // Create minimal import object (no imports needed for rawabi)
//!     let import_object = imports! {};
//!     let instance = Instance::new(&module, &import_object)?;
//!     let exports = instance.exports;
//!
//!     // Get memory export
//!     let memory = exports.get_memory("memory")?;
//!
//!     // Get function exports
//!     let scheme_new: NativeFunc<(), u32> = exports.get_native_function("scheme_new")?;
//!     let scheme_eval: NativeFunc<(u32, u32, u32), u32> =
//!         exports.get_native_function("scheme_eval")?;
//!     let rawabi_malloc: NativeFunc<u32, u32> = exports.get_native_function("rawabi_malloc")?;
//!     let rawabi_free: NativeFunc<(u32, u32)> = exports.get_native_function("rawabi_free")?;
//!
//!     // Configure memory region
//!     let set_region: NativeFunc<(u32, u32), u32> =
//!         exports.get_native_function("rawabi_set_memory_region")?;
//!     set_region.call(1024, 65536)?;  // 64KB at offset 1024
//!
//!     // Create Scheme instance
//!     let scheme = scheme_new.call()?;
//!
//!     // Write input to Wasm memory
//!     let input = "(+ 2 3)";
//!     let input_len = input.len() as u32;
//!     let input_ptr = rawabi_malloc.call(input_len)?;
//!
//!     // Copy input bytes to memory view
//!     let view = memory.view();
//!     view[input_ptr as usize..(input_ptr + input_len) as usize]
//!         .copy_from_slice(input.as_bytes());
//!
//!     // Evaluate - returns address of EvalResult struct
//!     let result_addr = scheme_eval.call(input_ptr, input_len, scheme)?;
//!     if result_addr == 0 {
//!         eprintln!("Failed to allocate result struct");
//!         return Ok(());
//!     }
//!
//!     // Read EvalResult struct (4 × u32 = 16 bytes)
//!     let res_ptr = u32::from_le_bytes([
//!         view[result_addr as usize],
//!         view[result_addr as usize + 1],
//!         view[result_addr as usize + 2],
//!         view[result_addr as usize + 3],
//!     ]);
//!     let res_len = u32::from_le_bytes([
//!         view[result_addr as usize + 4],
//!         view[result_addr as usize + 5],
//!         view[result_addr as usize + 6],
//!         view[result_addr as usize + 7],
//!     ]);
//!     let err_ptr = u32::from_le_bytes([
//!         view[result_addr as usize + 8],
//!         view[result_addr as usize + 9],
//!         view[result_addr as usize + 10],
//!         view[result_addr as usize + 11],
//!     ]);
//!     let err_len = u32::from_le_bytes([
//!         view[result_addr as usize + 12],
//!         view[result_addr as usize + 13],
//!         view[result_addr as usize + 14],
//!         view[result_addr as usize + 15],
//!     ]);
//!
//!     // Process result
//!     if err_ptr != 0 {
//!         let error = read_string_from_memory(&view, err_ptr, err_len);
//!         eprintln!("Error: {}", error);
//!     } else {
//!         let result = read_string_from_memory(&view, res_ptr, res_len);
//!         println!("Result: {}", result);
//!     }
//!
//!     // Cleanup
//!     rawabi_free.call(input_ptr, input_len)?;
//!
//!     Ok(())
//! }
//!
//! fn read_string_from_memory(view: &MemoryView, ptr: u32, len: u32) -> String {
//!     let bytes = view[ptr as usize..(ptr + len) as usize].iter()
//!         .map(|&b| b as char)
//!         .collect::<Vec<_>>();
//!     String::from_utf8_lossy(&bytes).to_string()
//! }
//! ```

// EvalResult is now exported from schemewasm_rawabi crate
pub use schemewasm_rawabi::EvalResult;

/// Host memory helper for writing/reading strings to Wasm memory
pub struct HostMemory {
    buffer: Vec<u8>,
}

impl HostMemory {
    pub fn new() -> Self {
        HostMemory {
            buffer: Vec::with_capacity(4096),
        }
    }

    /// Write a string to the buffer and return (ptr, len) for Wasm
    /// The returned pointer is actually an offset into our buffer
    /// In real Wasm integration, this would be actual Wasm memory
    pub fn write_string(&mut self, s: &str) -> (u32, u32) {
        let ptr = self.buffer.len() as u32;
        self.buffer.extend_from_slice(s.as_bytes());
        (ptr, s.len() as u32)
    }

    /// Read a string from the buffer at the given offset
    pub fn read_string(&self, ptr: u32, len: u32) -> Option<String> {
        let ptr = ptr as usize;
        let len = len as usize;
        if ptr >= self.buffer.len() || ptr + len > self.buffer.len() {
            return None;
        }
        Some(String::from_utf8_lossy(&self.buffer[ptr..ptr + len]).to_string())
    }

    pub fn as_ptr(&self) -> *const u8 {
        self.buffer.as_ptr()
    }

    pub fn len(&self) -> u32 {
        self.buffer.len() as u32
    }

    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }
}

impl Default for HostMemory {
    fn default() -> Self {
        Self::new()
    }
}

/// Demonstrates the rawabi module API usage
/// This is what the Wasm exports wrap internally
pub fn demonstrate_rawabi_api() {
    use schemewasm_rawabi::RawScheme;

    println!("Raw ABI API Demonstration");
    println!("=========================");
    println!();

    // Create a RawScheme instance (this is what scheme_new() wraps)
    let mut scheme = RawScheme::new();
    println!("Created RawScheme instance");

    // Evaluate a simple expression
    match scheme.eval_internal("(+ 2 3)") {
        Ok(result) => println!("eval_internal(\"(+ 2 3)\") = {}", result),
        Err(e) => println!("Error: {}", e),
    }

    // Evaluate a list
    match scheme.eval_internal("(quote (a b c))") {
        Ok(result) => println!("eval_internal(\"(quote (a b c))\") = {}", result),
        Err(e) => println!("Error: {}", e),
    }

    // Evaluate with lambda
    match scheme.eval_internal("((lambda (x) (* x 2)) 21)") {
        Ok(result) => println!("eval_internal(\"((lambda (x) (* x 2)) 21)\") = {}", result),
        Err(e) => println!("Error: {}", e),
    }

    // Reset the instance
    scheme.reset();
    println!("Reset RawScheme instance");

    // After reset, it should work again
    match scheme.eval_internal("(+ 1 1)") {
        Ok(result) => println!("After reset: eval_internal(\"(+ 1 1)\") = {}", result),
        Err(e) => println!("Error: {}", e),
    }

    println!();
    println!("Note: The no_mangle extern \"C\" functions (scheme_new, scheme_free,");
    println!("scheme_reset, scheme_eval) use static mutable state and are only");
    println!("safe to call from single-threaded Wasm hosts.");
}

fn main() {
    println!();
    demonstrate_rawabi_api();
    println!();
    println!("For full Wasm host integration, see comments in this file.");
    println!("Build with: wasm-pack build schemewasm --target no-modules --release");
}
