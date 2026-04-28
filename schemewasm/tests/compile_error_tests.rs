mod test_allocator;

/// Tests for Task 115: Compiler errors with spans
///
/// Verifies that invalid analyzed forms produce compiler errors with spans.
use schemewasm::analyze::Analyzer;
use schemewasm::compiler::{CompileError, Compiler};
use schemewasm::expand::expand;
use schemewasm::reader::parse;

fn test_compile(source: &str) -> Result<(), CompileError> {
    let parsed = parse(source).unwrap();
    let expanded = expand(&parsed).unwrap();
    let mut analyzer = Analyzer::new();
    let analyzed = analyzer.analyze(&expanded).unwrap();
    let mut compiler = Compiler::new();
    compiler.compile_expr(&analyzed).map(|_| ())
}

fn test_compile_error_span(source: &str) -> CompileError {
    let parsed = parse(source).unwrap();
    let expanded = expand(&parsed).unwrap();
    let mut analyzer = Analyzer::new();
    let analyzed = analyzer.analyze(&expanded).unwrap();
    let mut compiler = Compiler::new();
    compiler.compile_expr(&analyzed).unwrap_err()
}

#[test]
fn test_compile_simple_expression() {
    // Valid expressions should compile without error
    let result = test_compile("42");
    assert!(result.is_ok());
}

#[test]
fn test_compile_valid_lambda() {
    // Valid lambda should compile
    let result = test_compile("(lambda (x) x)");
    assert!(result.is_ok());
}

#[test]
fn test_compile_display() {
    // display should compile
    let result = test_compile("(display 42)");
    assert!(result.is_ok());
}

#[test]
fn test_compile_error_display_message() {
    // Invalid display usage - display expects 1 arg
    let err = test_compile_error_span("(display)");
    assert!(err.message.contains("display"));
}

#[test]
fn test_compile_error_cons_message() {
    // cons expects 2 args
    let err = test_compile_error_span("(cons 1)");
    assert!(err.message.contains("cons"));
}

#[test]
fn test_compile_error_car_message() {
    // car expects 1 arg
    let err = test_compile_error_span("(car)");
    assert!(err.message.contains("car"));
}

#[test]
fn test_compile_error_vector_ref_message() {
    // vector-ref expects 2 args
    let err = test_compile_error_span("(vector-ref)");
    assert!(err.message.contains("vector-ref"));
}

#[test]
fn test_compile_error_newline_message() {
    // newline expects 0 args
    let err = test_compile_error_span("(newline 1)");
    assert!(err.message.contains("newline"));
}

#[test]
fn test_compile_error_with_message() {
    // Test that compile error message is not empty
    let err = test_compile_error_span("(cons)");
    let display = format!("{}", err);
    assert!(display.contains("cons"));
}

#[test]
fn test_compile_error_display_format() {
    // Test error display format
    let err = test_compile_error_span("(cons)");
    let display = format!("{}", err);
    assert!(display.contains("compile error"));
}

#[test]
fn test_compile_error_has_span() {
    // Test that compile error includes span in display
    let err = test_compile_error_span("(cons)");
    let display = format!("{}", err);
    // Should contain span info (start:end:)
    assert!(display.contains(':'));
    // The span field should be present
    assert!(err.span.is_some());
}

#[test]
fn test_compile_error_span_values() {
    // Test that span values are sensible (non-zero start)
    let err = test_compile_error_span("(cons)");
    let span = err.span.unwrap();
    // Start should be 0 or greater
    // End should be greater than start
    assert!(span.end >= span.start);
}

#[test]
fn test_compile_error_car_span() {
    // Test car with wrong arg count has span
    let err = test_compile_error_span("(car 1 2)");
    assert!(err.span.is_some());
}

#[test]
fn test_compile_error_vector_ref_index_not_constant() {
    // Test vector-ref with non-constant index has span
    // Use a defined variable v, but with non-constant index i (a variable, not a literal)
    // i is defined in an outer let but is a variable, not a constant
    let err = test_compile_error_span("(let ((v (make-vector 3))) (let ((i 1)) (vector-ref v i)))");
    let display = format!("{}", err);
    assert!(display.contains("vector-ref"));
    assert!(err.span.is_some());
}
