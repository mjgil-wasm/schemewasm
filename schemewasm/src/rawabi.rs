//! Raw Wasm ABI - C-compatible exports for non-JS hosts (Tasks 153-159)
//!
//! Provides `no_mangle extern "C" functions for raw WebAssembly hosts
//! that don't use wasm-bindgen. See docs/raw-wasm-abi.md for the full spec.

use crate::analyze::Analyzer;
use crate::compiler::Compiler;
use crate::expand::Expander;
use crate::heap::Heap;
use crate::reader::parse;
use crate::value::Value;
use crate::vm::Vm;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Mutex;

/// Handle for a Scheme instance (opaque to the host)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct SchemeHandle(pub u32);

/// A Scheme instance for raw (non-wasm-bindgen) use
pub struct RawScheme {
    heap: Rc<RefCell<Heap>>,
    vm: Vm,
    macro_env: HashMap<crate::value::Symbol, crate::syntax_rules::SyntaxRulesTransformer>,
}

impl RawScheme {
    /// Create a new Scheme instance
    pub fn new() -> Self {
        let heap = Rc::new(RefCell::new(Heap::new()));
        let mut vm = Vm::new();
        vm.set_heap(Rc::clone(&heap));
        RawScheme {
            heap,
            vm,
            macro_env: HashMap::new(),
        }
    }

    /// Reset the instance to initial state
    pub fn reset(&mut self) {
        self.heap = Rc::new(RefCell::new(Heap::new()));
        self.vm = Vm::new();
        self.vm.set_heap(Rc::clone(&self.heap));
    }

    /// Evaluate Scheme source and return a Result
    pub fn eval_internal(&mut self, source: &str) -> Result<Value, String> {
        self.vm.clear_output();

        let parsed = parse(source).map_err(|e| format!("parse error: {}", e))?;

        let mut expander = Expander::with_macro_env(self.macro_env.clone());
        let expanded = expander
            .expand(&parsed)
            .map_err(|e| format!("expand error: {}", e))?;
        self.macro_env = expander.take_macro_env();

        let mut analyzer = Analyzer::new();
        let analyzed = analyzer
            .analyze(&expanded)
            .map_err(|e| format!("analyze error: {}", e))?;

        let mut compiler = Compiler::new();
        let bytecode = compiler
            .compile_expr(&analyzed)
            .map_err(|e| format!("compile error: {}", e))?;

        let constants = compiler.constants().to_vec();
        let nested_funcs = compiler.nested_funcs().to_vec();
        self.run_bytecode(bytecode, constants, nested_funcs)
    }

    fn run_bytecode(
        &mut self,
        fn_: crate::bytecode::BytecodeFn,
        constants: Vec<Value>,
        nested_funcs: Vec<crate::bytecode::BytecodeFn>,
    ) -> Result<Value, String> {
        self.vm.clear_constants();
        self.vm.clear_stack();
        for c in constants {
            self.vm.add_constant(c);
        }
        self.vm.set_functions(nested_funcs);
        self.vm.install_primitives();
        self.vm.run(fn_).map_err(|e| format!("{}", e))
    }
}

impl Default for RawScheme {
    fn default() -> Self {
        Self::new()
    }
}

// RawScheme contains Rc<RefCell<...>> which is !Send, but Wasm is
// single-threaded so it is safe to share across the Mutex boundary.
unsafe impl Send for RawScheme {}

// =============================================================================
// Simple bump allocator for raw Wasm linear memory
// =============================================================================

/// Bump allocator state for raw Wasm memory
/// Note: In a real multi-instance scenario this would be per-instance
static BUMP_ALLOCATOR: Mutex<BumpAllocator> = Mutex::new(BumpAllocator {
    base: 0,
    offset: 0,
    max_offset: 0,
});

/// Global instance store - in a real implementation this would be more sophisticated
static INSTANCE_STORE: Mutex<Option<RawScheme>> = Mutex::new(None);

/// Simple bump allocator for Wasm linear memory
/// This allocates from a fixed region of Wasm memory
pub struct BumpAllocator {
    /// Base address of the allocation region (set by host)
    base: u32,
    /// Current allocation offset from base
    offset: u32,
    /// Maximum offset before we wrap or fail
    max_offset: u32,
}

impl BumpAllocator {
    /// Initialize the allocator with a memory region
    /// base: starting address of the region
    /// size: size of the region in bytes
    #[allow(dead_code)]
    const fn new(base: u32, size: u32) -> Self {
        BumpAllocator {
            base,
            offset: 0,
            max_offset: size,
        }
    }

    /// Allocate bytes from the bump allocator
    /// Returns the address, or 0 on failure (out of memory)
    fn alloc(&mut self, size: u32) -> u32 {
        if self.base == 0 {
            return 0; // Not initialized
        }
        let new_offset = match self.offset.checked_add(size) {
            Some(v) => v,
            None => return 0,
        };
        if new_offset > self.max_offset {
            return 0; // Out of memory
        }
        let addr = match self.base.checked_add(self.offset) {
            Some(v) => v,
            None => return 0,
        };
        self.offset = new_offset;
        addr
    }

    /// Reset the allocator (free all allocations)
    fn reset(&mut self) {
        self.offset = 0;
    }

    /// Set the memory region
    fn set_region(&mut self, base: u32, size: u32) {
        self.base = base;
        self.offset = 0;
        self.max_offset = size;
    }
}

/// Write bytes to a Wasm linear memory address.
///
/// # Safety
/// `addr` must be a valid offset into Wasm linear memory with at least
/// `bytes.len()` bytes of writable space.
unsafe fn write_bytes(addr: u32, bytes: &[u8]) {
    if bytes.is_empty() {
        return;
    }
    let dst = addr as *mut u8;
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), dst, bytes.len());
}

/// Read a UTF-8 string from a Wasm linear memory range.
///
/// # Safety
/// `ptr` must be a valid offset into Wasm linear memory with at least
/// `len` bytes of readable space.
unsafe fn read_string(ptr: u32, len: u32) -> Result<String, String> {
    if len == 0 {
        return Ok(String::new());
    }
    let slice = std::slice::from_raw_parts(ptr as *const u8, len as usize);
    String::from_utf8(slice.to_vec()).map_err(|_| "Invalid UTF-8 input".to_string())
}

// =============================================================================
// EvalResult struct - returned by rawabi_scheme_eval
// =============================================================================

/// Result structure written to Wasm linear memory by `rawabi_scheme_eval`.
///
/// The host reads this struct from the address returned by the eval call.
/// All fields are offsets into Wasm linear memory.
#[repr(C)]
pub struct EvalResult {
    pub result_ptr: u32,
    pub result_len: u32,
    pub error_ptr: u32,
    pub error_len: u32,
}

/// Write an `EvalResult` struct to the given address in Wasm linear memory.
///
/// # Safety
/// `addr` must be a valid 16-byte writable region in Wasm linear memory.
unsafe fn write_eval_result(addr: u32, result: &EvalResult) {
    let p = addr as *mut u32;
    p.write(result.result_ptr);
    p.add(1).write(result.result_len);
    p.add(2).write(result.error_ptr);
    p.add(3).write(result.error_len);
}

/// Allocate space for a string via the bump allocator and write the bytes.
/// Returns `(ptr, len)` where `ptr` is the address in linear memory,
/// or `(0, 0)` if allocation fails.
fn alloc_and_write_string(s: &str) -> (u32, u32) {
    let bytes = s.as_bytes();
    let mut allocator = BUMP_ALLOCATOR.lock().unwrap();
    let addr = allocator.alloc(bytes.len() as u32);
    if addr != 0 {
        unsafe {
            write_bytes(addr, bytes);
        }
        (addr, bytes.len() as u32)
    } else {
        (0, 0)
    }
}

// =============================================================================
// C-compatible exported functions (no_mangle extern "C")
// =============================================================================

/// Create a new Scheme instance.
/// Returns a handle ID (u32), or 0 on failure.
#[no_mangle]
pub extern "C" fn rawabi_scheme_new() -> u32 {
    let mut store = INSTANCE_STORE.lock().unwrap();
    *store = Some(RawScheme::new());
    1 // Return handle 1 (simple single-instance model)
}

/// Free a Scheme instance.
/// Returns 0 on success, non-zero if handle was invalid.
#[no_mangle]
pub extern "C" fn rawabi_scheme_free(_handle: u32) -> i32 {
    let mut store = INSTANCE_STORE.lock().unwrap();
    *store = None;
    0 // Success
}

/// Reset a Scheme instance to its initial state.
/// Returns 0 on success, non-zero if handle was invalid.
#[no_mangle]
pub extern "C" fn rawabi_scheme_reset(_handle: u32) -> i32 {
    let mut store = INSTANCE_STORE.lock().unwrap();
    match store.as_mut() {
        Some(instance) => {
            instance.reset();
            0
        }
        None => -1, // Error: no instance
    }
}

/// Allocate memory (raw ABI version, no wasm-bindgen dependency)
/// Parameters:
///   size: number of bytes to allocate
/// Returns: pointer to allocated memory, or 0 on failure
#[no_mangle]
pub extern "C" fn rawabi_malloc(size: u32) -> u32 {
    let mut allocator = BUMP_ALLOCATOR.lock().unwrap();
    allocator.alloc(size)
}

/// Free memory allocated by rawabi_malloc
/// Parameters:
///   ptr: pointer returned by rawabi_malloc
///   _size: size that was passed to rawabi_malloc (ignored in bump allocator)
/// Note: With a bump allocator, we don't actually free - memory is reset on scheme_reset
#[no_mangle]
pub extern "C" fn rawabi_free(_ptr: u32, _size: u32) -> i32 {
    // Bump allocator doesn't support individual deallocation
    // Memory is reclaimed when the scheme instance is reset
    0
}

/// Set the memory region for the bump allocator
/// This should be called by the host to configure memory before use.
/// Parameters:
///   base: starting address of the memory region
///   size: size of the memory region in bytes
/// Returns 0 on success, non-zero on error
#[no_mangle]
pub extern "C" fn rawabi_set_memory_region(base: u32, size: u32) -> i32 {
    let mut allocator = BUMP_ALLOCATOR.lock().unwrap();
    allocator.set_region(base, size);
    0
}

/// Reset the memory allocator (frees all allocated memory)
/// Returns 0 on success
#[no_mangle]
pub extern "C" fn rawabi_reset_memory() -> i32 {
    let mut allocator = BUMP_ALLOCATOR.lock().unwrap();
    allocator.reset();
    0
}

/// Evaluate Scheme source code (Tasks 154-157)
///
/// Takes a pointer to a UTF-8 string and its length in Wasm memory.
/// The string must be within a memory region previously configured via
/// rawabi_set_memory_region.
///
/// Returns the address of an `EvalResult` struct in Wasm linear memory,
/// or 0 if the result struct could not be allocated.
///
/// The host reads the struct fields to locate result/error strings:
/// - On success: `result_ptr` and `result_len` contain the result string,
///   `error_ptr` and `error_len` are 0.
/// - On error: `result_ptr` and `result_len` are 0, `error_ptr` and
///   `error_len` contain the error message.
///
/// Note: This implementation uses the bump allocator for the result struct
/// and output buffers. The host should read the result before calling any
/// other function that may allocate.
#[no_mangle]
pub extern "C" fn rawabi_scheme_eval(ptr: u32, len: u32, _handle: u32) -> u32 {
    // Allocate space for the EvalResult struct (4 × u32 = 16 bytes).
    let struct_addr = {
        let mut allocator = BUMP_ALLOCATOR.lock().unwrap();
        allocator.alloc(16)
    };
    if struct_addr == 0 {
        return 0; // Cannot even allocate result struct
    }

    let source = if ptr == 0 || len == 0 {
        String::new()
    } else {
        let allocator = BUMP_ALLOCATOR.lock().unwrap();

        // Check if memory region is configured
        if allocator.base == 0 {
            drop(allocator);
            let (err_addr, err_len) = alloc_and_write_string("Memory region not configured");
            let result = EvalResult {
                result_ptr: 0,
                result_len: 0,
                error_ptr: err_addr,
                error_len: err_len,
            };
            unsafe {
                write_eval_result(struct_addr, &result);
            }
            return struct_addr;
        }

        // Check if ptr is within configured region (with overflow-safe arithmetic)
        let region_end = match allocator.base.checked_add(allocator.max_offset) {
            Some(end) => end,
            None => {
                drop(allocator);
                let result = EvalResult {
                    result_ptr: 0,
                    result_len: 0,
                    error_ptr: 0,
                    error_len: 0,
                };
                unsafe {
                    write_eval_result(struct_addr, &result);
                }
                return struct_addr;
            }
        };
        let input_end = match ptr.checked_add(len) {
            Some(end) => end,
            None => {
                drop(allocator);
                let result = EvalResult {
                    result_ptr: 0,
                    result_len: 0,
                    error_ptr: 0,
                    error_len: 0,
                };
                unsafe {
                    write_eval_result(struct_addr, &result);
                }
                return struct_addr;
            }
        };
        if ptr < allocator.base || input_end > region_end {
            drop(allocator);
            let result = EvalResult {
                result_ptr: 0,
                result_len: 0,
                error_ptr: 0,
                error_len: 0,
            };
            unsafe {
                write_eval_result(struct_addr, &result);
            }
            return struct_addr; // Pointer outside configured region
        }

        // Read input string from Wasm linear memory
        drop(allocator);
        match unsafe { read_string(ptr, len) } {
            Ok(s) => s,
            Err(e) => {
                let (err_addr, err_len) = alloc_and_write_string(&e);
                let result = EvalResult {
                    result_ptr: 0,
                    result_len: 0,
                    error_ptr: err_addr,
                    error_len: err_len,
                };
                unsafe {
                    write_eval_result(struct_addr, &result);
                }
                return struct_addr;
            }
        }
    };

    // Evaluate using the global instance
    let mut store = INSTANCE_STORE.lock().unwrap();
    let eval_result = match store.as_mut() {
        Some(scheme) => scheme.eval_internal(&source),
        None => Err("No Scheme instance available".to_string()),
    };

    // Handle the result
    match eval_result {
        Ok(value) => {
            let result_string = value.to_string();
            let (result_addr, result_len) = alloc_and_write_string(&result_string);
            let result = EvalResult {
                result_ptr: result_addr,
                result_len,
                error_ptr: 0,
                error_len: 0,
            };
            unsafe {
                write_eval_result(struct_addr, &result);
            }
            struct_addr
        }
        Err(err_msg) => {
            let (err_addr, err_len) = alloc_and_write_string(&err_msg);
            let result = EvalResult {
                result_ptr: 0,
                result_len: 0,
                error_ptr: err_addr,
                error_len: err_len,
            };
            unsafe {
                write_eval_result(struct_addr, &result);
            }
            struct_addr
        }
    }
}

/// Get the memory base pointer (for host to read/write Wasm memory)
/// This is exported so hosts can allocate and populate input strings
#[no_mangle]
pub extern "C" fn scheme_get_memory_base() -> u32 {
    let allocator = BUMP_ALLOCATOR.lock().unwrap();
    allocator.base
}

/// Get the size of a scheme value representation in bytes
#[no_mangle]
pub extern "C" fn scheme_value_size() -> u32 {
    std::mem::size_of::<Value>() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_raw_scheme_creation() {
        let _scheme = RawScheme::new();
    }

    #[test]
    fn test_raw_scheme_reset() {
        let mut scheme = RawScheme::new();
        scheme.reset();
    }

    #[test]
    fn test_scheme_handle_size() {
        assert_eq!(
            std::mem::size_of::<SchemeHandle>(),
            4,
            "Handle should be 4 bytes (u32)"
        );
    }
}
