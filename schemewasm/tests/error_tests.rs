mod test_allocator;

/// Tests for Error Handling (Tasks 229-234)
///
/// Verifies that errors are properly generated, propagated, and formatted
/// across all stages of the Scheme implementation.
use schemewasm::bytecode::BytecodeFn;
use schemewasm::error::SchemeError;
use schemewasm::reader::parse;
use schemewasm::vm::{Vm, VmError};

#[test]
fn test_scheme_error_display() {
    let err = SchemeError::Reader("test error".to_string());
    let display = format!("{}", err);
    assert!(display.contains("reader error"));
    assert!(display.contains("test error"));
}

#[test]
fn test_scheme_error_all_variants() {
    let variants = [
        SchemeError::Reader("reader error".to_string()),
        SchemeError::Expand("expand error".to_string()),
        SchemeError::Analyze("analyze error".to_string()),
        SchemeError::Compile("compile error".to_string()),
        SchemeError::Runtime("runtime error".to_string()),
        SchemeError::Wasm("wasm error".to_string()),
    ];

    for err in variants {
        let display = format!("{}", err);
        assert!(!display.is_empty(), "Error should have non-empty display");
    }
}

#[test]
fn test_vm_error_display() {
    let err = VmError::new("test error");
    let display = format!("{}", err);
    assert!(display.contains("VmError"));
    assert!(display.contains("test error"));
}

#[test]
fn test_vm_error_new() {
    let err = VmError::new("division by zero");
    assert!(err.message.contains("division by zero"));
}

#[test]
fn test_vm_error_clone() {
    let err = VmError::new("test");
    let cloned = err.clone();
    assert_eq!(err.message, cloned.message);
}

#[test]
fn test_reader_parse_error_unterminated_string() {
    let result = parse("\"hello");
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.contains("unterminated") || err.contains("error"));
}

#[test]
fn test_reader_parse_error_empty() {
    let result = parse("");
    assert!(result.is_err());
}

#[test]
fn test_reader_parse_error_invalid_syntax() {
    let result = parse("#x");
    assert!(result.is_err());
}

#[test]
fn test_reader_error_message_not_empty() {
    let result = parse("\"test\\n");
    if result.is_err() {
        let err = result.unwrap_err();
        assert!(!err.is_empty(), "Error message should not be empty");
    }
}

#[test]
fn test_vm_stack_underflow() {
    let mut vm = Vm::new();
    let result = vm.run(BytecodeFn::new(0));
    // Running empty bytecode should fail with "fell off end"
    assert!(result.is_err());
}

#[test]
fn test_vm_error_debug() {
    let err = VmError::new("test error");
    let debug = format!("{:?}", err);
    assert!(debug.contains("VmError"));
    assert!(debug.contains("test error"));
}

#[test]
fn test_vm_error_message_content() {
    let err1 = VmError::new("same error");
    let err2 = VmError::new("same error");
    let err3 = VmError::new("different error");
    assert_eq!(err1.message, err2.message);
    assert_ne!(err1.message, err3.message);
}

#[test]
fn test_scheme_error_debug() {
    let err = SchemeError::Runtime("test".to_string());
    let debug = format!("{:?}", err);
    assert!(debug.contains("Runtime"));
}

#[test]
fn test_scheme_error_clone() {
    let err = SchemeError::Compile("test".to_string());
    let cloned = err.clone();
    assert!(match (&err, &cloned) {
        (SchemeError::Compile(a), SchemeError::Compile(b)) => a == b,
        _ => false,
    });
}

#[test]
fn test_error_propagation_through_display() {
    // Verify error messages are user-friendly
    let errors = vec![
        (SchemeError::Reader("unexpected end".to_string()), "reader"),
        (SchemeError::Expand("macro error".to_string()), "expander"),
        (
            SchemeError::Analyze("analysis error".to_string()),
            "analyzer",
        ),
        (SchemeError::Compile("syntax error".to_string()), "compiler"),
        (SchemeError::Runtime("bound error".to_string()), "runtime"),
        (SchemeError::Wasm("memory error".to_string()), "wasm"),
    ];

    for (err, expected_tag) in errors {
        let display = format!("{}", err);
        assert!(
            display.to_lowercase().contains(expected_tag),
            "Error '{}' should contain '{}'",
            display,
            expected_tag
        );
    }
}
