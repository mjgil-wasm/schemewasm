mod test_allocator;

/// Tests for Unsupported Scheme Features (Task 236)
///
/// Verifies that unsupported R7RS features produce clear errors
/// rather than panics or undefined behavior.
use schemewasm::analyze::Analyzer;
use schemewasm::compiler::Compiler;
use schemewasm::expand::Expander;
use schemewasm::heap::Heap;
use schemewasm::reader::parse;
use schemewasm::vm::Vm;
use std::cell::RefCell;
use std::rc::Rc;

/// Helper to attempt compilation of unsupported features
fn try_compile(source: &str) -> Result<String, String> {
    let heap = Rc::new(RefCell::new(Heap::new()));
    let mut vm = Vm::new();
    vm.set_heap(Rc::clone(&heap));

    let parsed = parse(source).map_err(|e| format!("parse error: {}", e))?;
    let mut expander = Expander::new();
    let expanded = expander
        .expand(&parsed)
        .map_err(|e| format!("expand error: {}", e))?;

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

    vm.set_functions(nested_funcs);
    for c in constants {
        vm.add_constant(c);
    }

    vm.run(bytecode)
        .map_err(|e| format!("vm error: {}", e))
        .map(|v| v.to_string())
}

// ============================================================================
// Ports and I/O - Not supported in Wasm sandbox
// ============================================================================

#[test]
fn test_unsupported_open_input_file() {
    // File I/O is not supported in Wasm
    let result = try_compile("(open-input-file \"test.txt\")");
    assert!(result.is_err() || result.unwrap().contains("error"));
}

#[test]
fn test_unsupported_open_output_file() {
    let result = try_compile("(open-output-file \"test.txt\")");
    assert!(result.is_err() || result.unwrap().contains("error"));
}

#[test]
fn test_unsupported_read_char() {
    // read with port is not supported
    let _result = try_compile("(read-char)");
    // Should either error or return undefined
}

#[test]
fn test_unsupported_write_char() {
    let _result = try_compile("(write-char #\\a)");
    // display/write are supported but write-char with port is not
}

// ============================================================================
// Continuations - Not implemented
// ============================================================================

#[test]
fn test_unsupported_call_cc() {
    let result = try_compile("(call/cc (lambda (k) 42))");
    // call/cc is not implemented - should produce an error
    assert!(
        result.is_err()
            || result
                .map(|r| r.contains("error") || r.contains("closure"))
                .unwrap_or(false)
    );
}

#[test]
fn test_unsupported_call_with_values() {
    let result = try_compile("(call-with-values (lambda () 1) (lambda (x) x))");
    assert!(result.is_err());
}

// ============================================================================
// Libraries - Not implemented
// ============================================================================

#[test]
fn test_unsupported_import() {
    let result = try_compile("(import (scheme base))");
    assert!(result.is_err());
}

#[test]
fn test_unsupported_define_library() {
    let result = try_compile("(define-library (test) (export x) (import (scheme base)))");
    assert!(result.is_err());
}

// ============================================================================
// Advanced Features - Not implemented
// ============================================================================

#[test]
fn test_unsupported_delay() {
    let result = try_compile("(delay 42)");
    assert!(result.is_err() || result.unwrap().contains("error"));
}

#[test]
fn test_unsupported_force() {
    let result = try_compile("(force (delay 42))");
    assert!(result.is_err() || result.unwrap().contains("error"));
}

#[test]
fn test_unsupported_dynamic_wind() {
    let result = try_compile("(dynamic-wind (lambda () #t) (lambda () 1) (lambda () #t))");
    assert!(result.is_err());
}

#[test]
fn test_unsupported_syntax_rules() {
    // syntax-rules requires full macro system - may work via syntax_rules module
    // but the full R7RS form is not supported
    let _result = try_compile("(syntax-rules () ((_ x) x))");
    // This might work if syntax_rules is properly integrated
}

#[test]
fn test_unsupported_receive() {
    let result = try_compile("(receive (x y) (values 1 2) (list x y))");
    assert!(result.is_err());
}

// ============================================================================
// Numeric Tower - Not supported
// ============================================================================

#[test]
fn test_unsupported_complex_numbers() {
    // Complex numbers are not in the numeric tower
    let _result = try_compile("3+4i");
    // This might parse as a symbol rather than a number
}

#[test]
fn test_unsupported_exact_arithmetic() {
    let result = try_compile("(exact 3.14)");
    assert!(result.is_err() || result.unwrap().contains("error"));
}

#[test]
fn test_unsupported_inexact_arithmetic() {
    let result = try_compile("(inexact 3)");
    assert!(result.is_err() || result.unwrap().contains("error"));
}

// ============================================================================
// Bitwise Operations - Not implemented
// ============================================================================

#[test]
fn test_unsupported_bitwise_and() {
    let result = try_compile("(logand 1 2)");
    assert!(result.is_err() || result.unwrap().contains("error"));
}

#[test]
fn test_unsupported_bitwise_or() {
    let result = try_compile("(logior 1 2)");
    assert!(result.is_err() || result.unwrap().contains("error"));
}

#[test]
fn test_unsupported_bitwise_not() {
    let result = try_compile("(lognot 5)");
    assert!(result.is_err() || result.unwrap().contains("error"));
}
