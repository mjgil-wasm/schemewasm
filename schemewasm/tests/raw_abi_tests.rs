#![cfg(feature = "raw-abi")]

mod test_allocator;

use schemewasm::rawabi::{RawScheme, SchemeHandle};
use schemewasm::value::Value;

/// Test RawScheme creation
#[test]
fn test_raw_scheme_new() {
    let _scheme = RawScheme::new();
}

/// Test RawScheme reset
#[test]
fn test_raw_scheme_reset() {
    let mut scheme = RawScheme::new();
    scheme.reset();
}

/// Test RawScheme eval with simple expression
#[test]
fn test_raw_scheme_eval_simple() {
    let mut scheme = RawScheme::new();
    let result = scheme.eval_internal("(+ 2 3)");
    assert!(result.is_ok(), "Should evaluate successfully: {:?}", result);
    if let Ok(val) = result {
        assert_eq!(val, Value::Number(5.0));
    }
}

/// Test RawScheme eval with list
#[test]
fn test_raw_scheme_eval_list() {
    let mut scheme = RawScheme::new();
    let result = scheme.eval_internal("(quote (a b c))");
    assert!(result.is_ok(), "Should evaluate quote successfully");
}

/// Test RawScheme eval error handling
#[test]
fn test_raw_scheme_eval_error() {
    let mut scheme = RawScheme::new();
    let result = scheme.eval_internal("(+ 2 \"not a number\")");
    assert!(result.is_err(), "Should produce error for type mismatch");
}

/// Test RawScheme eval with lambda
#[test]
fn test_raw_scheme_eval_lambda() {
    let mut scheme = RawScheme::new();
    let result = scheme.eval_internal("((lambda (x) x) 42)");
    assert!(result.is_ok(), "Should evaluate lambda application");
    if let Ok(val) = result {
        assert_eq!(val, Value::Number(42.0));
    }
}

/// Test scheme_value_size
#[test]
fn test_scheme_value_size() {
    let size = schemewasm::rawabi::scheme_value_size();
    assert!(size > 0, "Value size should be > 0");
    assert_eq!(
        size as usize,
        std::mem::size_of::<Value>(),
        "Value size should match mem::size_of"
    );
}

/// Test SchemeHandle is transparent wrapper
#[test]
fn test_scheme_handle_is_transparent() {
    let handle = SchemeHandle(42);
    let ptr = &handle as *const SchemeHandle as *const u32;
    assert_eq!(unsafe { *ptr }, 42, "SchemeHandle should wrap u32");
}

/// Test memory base returns 0 when not initialized
#[test]
fn test_memory_base_uninitialized() {
    let base = schemewasm::rawabi::scheme_get_memory_base();
    assert_eq!(base, 0, "Memory base should be 0 when not initialized");
}

/// Test rawabi_set_memory_region function
#[test]
fn test_rawabi_set_memory_region() {
    let result = schemewasm::rawabi::rawabi_set_memory_region(1000, 4096);
    assert_eq!(result, 0, "Should return 0 on success");
    let base = schemewasm::rawabi::scheme_get_memory_base();
    assert_eq!(base, 1000, "Memory base should be set to configured value");
}

/// Test rawabi_reset_memory function
#[test]
fn test_rawabi_reset_memory() {
    // First set a region
    schemewasm::rawabi::rawabi_set_memory_region(2000, 8192);
    // Then reset it
    let result = schemewasm::rawabi::rawabi_reset_memory();
    assert_eq!(result, 0, "Should return 0 on success");
}

// Note: The no_mangle extern "C" functions (scheme_new, scheme_free,
// scheme_reset, scheme_eval) use global mutable state (INSTANCE_STORE)
// and require integration tests from outside the wasm module. They are
// not safe to test directly in parallel unit test contexts.
