mod test_allocator;

/// Unimplemented Scheme Feature Tests (Tracking Document)
///
/// These tests document features that are NOT YET implemented but SHOULD BE.
/// They verify expected behavior via MIT Scheme reference.
///
/// Once a feature is implemented, move its tests to conformance_tests.rs.
use schemewasm::analyze::Analyzer;
use schemewasm::compiler::Compiler;
use schemewasm::expand::Expander;
use schemewasm::heap::Heap;
use schemewasm::reader::parse;
use schemewasm::value::Value;
use schemewasm::vm::Vm;
use std::cell::RefCell;
use std::rc::Rc;

/// Helper to compile and run a single expression through full pipeline
#[allow(clippy::type_complexity)]
fn run_expr(source: &str) -> Result<(Value, Option<Rc<RefCell<Heap>>>), String> {
    let heap = Rc::new(RefCell::new(Heap::new()));
    let mut vm = Vm::new();
    vm.set_heap(Rc::clone(&heap));
    vm.install_primitives();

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
        .map(|v| (v, Some(heap)))
        .map_err(|e| format!("vm error: {}", e))
}

fn eval_to_string(source: &str) -> Result<String, String> {
    run_expr(source).map(|(v, heap_opt)| v.to_display_with_heap_refcell(heap_opt.as_ref()))
}

// ============================================================================
// Quasiquote / Unquote - PENDING IMPLEMENTATION
// ============================================================================

/// Quasiquote expansion and evaluation is not fully implemented.
/// While parsing works, runtime unquote evaluation requires
/// additional expander support.

#[test]
fn test_quasiquote_simple_mit() {
    // `x should be equivalent to 'x
    // MIT Scheme: `x => x
    let result = eval_to_string("`x");
    assert!(result.is_ok(), "quasiquote not implemented: {:?}", result);
    assert_eq!(result.unwrap(), "x");
}

#[test]
fn test_quasiquote_list_mit() {
    // `(1 2 3) should be equivalent to '(1 2 3)
    // MIT Scheme: `(1 2 3) => (1 2 3)
    let result = eval_to_string("`(1 2 3)");
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "(1 2 3)");
}

#[test]
fn test_unquote_simple_mit() {
    // ,x should evaluate x and inline the result
    // MIT Scheme: (let ((x 42)) `,x) => 42
    let result = eval_to_string("(let ((x 42)) `,x)");
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "42");
}

#[test]
fn test_unquote_in_list_mit() {
    // (let ((x 3)) `(1 ,x 5)) should produce (1 3 5)
    // MIT Scheme: (let ((x 3)) `(1 ,x 5)) => (1 3 5)
    let result = eval_to_string("(let ((x 3)) `(1 ,x 5))");
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "(1 3 5)");
}

// ============================================================================
// List Utilities - PENDING IMPLEMENTATION
// ============================================================================

/// These list utilities are standard R5RS/R7RS but not yet registered
/// as primitives in schemewasm.

#[test]
fn test_append_two_mit() {
    // MIT Scheme: (append '(1 2) '(3 4)) => (1 2 3 4)
    let result = eval_to_string("(append '(1 2) '(3 4))");
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "(1 2 3 4)");
}

#[test]
fn test_append_three_mit() {
    // MIT Scheme: (append '(1) '(2) '(3)) => (1 2 3)
    let result = eval_to_string("(append '(1) '(2) '(3))");
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "(1 2 3)");
}

#[test]
fn test_append_empty_mit() {
    // MIT Scheme: (append) => ()
    let result = eval_to_string("(append)");
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "()");
}

#[test]
fn test_reverse_mit() {
    // MIT Scheme: (reverse '(1 2 3 4)) => (4 3 2 1)
    let result = eval_to_string("(reverse '(1 2 3 4))");
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "(4 3 2 1)");
}

#[test]
fn test_length_mit() {
    // MIT Scheme: (length '(1 2 3)) => 3
    let result = eval_to_string("(length '(1 2 3))");
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "3");
}

#[test]
fn test_length_empty_mit() {
    // MIT Scheme: (length '()) => 0
    let result = eval_to_string("(length '())");
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "0");
}

#[test]
fn test_assoc_mit() {
    // MIT Scheme: (assoc 'b '((a 1) (b 2) (c 3))) => (b 2)
    let result = eval_to_string("(assoc 'b '((a 1) (b 2) (c 3)))");
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "(b 2)");
}

#[test]
fn test_assoc_not_found_mit() {
    // MIT Scheme: (assoc 'z '((a 1) (b 2))) => #f
    let result = eval_to_string("(assoc 'z '((a 1) (b 2)))");
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "#f");
}

#[test]
fn test_memq_mit() {
    // MIT Scheme: (memq 'b '(a b c d)) => (b c d)
    let result = eval_to_string("(memq 'b '(a b c d))");
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "(b c d)");
}

#[test]
fn test_memq_not_found_mit() {
    // MIT Scheme: (memq 'z '(a b c)) => #f
    let result = eval_to_string("(memq 'z '(a b c))");
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "#f");
}

#[test]
fn test_member_mit() {
    // MIT Scheme: (member 2 '(1 2 3)) => (2 3)
    let result = eval_to_string("(member 2 '(1 2 3))");
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "(2 3)");
}

// ============================================================================
// Named Let - PENDING IMPLEMENTATION
// ============================================================================

/// Named let expansion may not be correctly handling the loop binding.
/// The pattern (let name ((var init) ...) body...) creates a procedure
/// named `name` with parameters `(var ...)` and body `(let name ... body...)`.

#[test]
fn test_named_let_simple_mit() {
    // MIT Scheme: (let loop ((i 0)) (if (= i 5) i (loop (+ i 1)))) => 5
    let result = eval_to_string("(let loop ((i 0)) (if (= i 5) i (loop (+ i 1))))");
    assert!(result.is_ok(), "named let failed: {:?}", result);
    assert_eq!(result.unwrap(), "5");
}

#[test]
fn test_named_let_factorial_mit() {
    // MIT Scheme: (let fact ((n 5) (acc 1)) (if (= n 0) acc (fact (- n 1) (* n acc)))) => 120
    let result =
        eval_to_string("(let fact ((n 5) (acc 1)) (if (= n 0) acc (fact (- n 1) (* n acc))))");
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "120");
}

#[test]
fn test_named_let_loop_mit() {
    // MIT Scheme: (let loop ((n 3) (result '())) (if (= n 0) result (loop (- n 1) (cons n result)))) => (1 2 3)
    let result = eval_to_string(
        "(let loop ((n 3) (result '())) (if (= n 0) result (loop (- n 1) (cons n result))))",
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "(1 2 3)");
}

// ============================================================================
// Higher-order functions - PENDING IMPLEMENTATION
// ============================================================================

/// apply, map, for-each require proper list handling and closure invocation.

#[test]
fn test_apply_plus_mit() {
    // MIT Scheme: (apply + '(1 2 3 4)) => 10
    let result = eval_to_string("(apply + '(1 2 3 4))");
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "10");
}

#[test]
fn test_apply_list_mit() {
    // MIT Scheme: (apply list '(1 2 3)) => (1 2 3)
    let result = eval_to_string("(apply list '(1 2 3))");
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "(1 2 3)");
}

#[test]
fn test_map_mit() {
    // MIT Scheme: (map (lambda (x) (+ x 1)) '(1 2 3)) => (2 3 4)
    let result = eval_to_string("(map (lambda (x) (+ x 1)) '(1 2 3))");
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "(2 3 4)");
}

#[test]
fn test_map_two_lists_mit() {
    // MIT Scheme: (map + '(1 2 3) '(10 20 30)) => (11 22 33)
    let result = eval_to_string("(map + '(1 2 3) '(10 20 30))");
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "(11 22 33)");
}

#[test]
fn test_for_each_mit() {
    // MIT Scheme: (for-each (lambda (x) x) '(1 2 3)) => unspecified (typically returns #t or void)
    let result = eval_to_string("(for-each (lambda (x) x) '(1 2 3))");
    assert!(result.is_ok());
}

// ============================================================================
// String Operations - PENDING IMPLEMENTATION
// ============================================================================

/// string-append, substring, string-copy are standard but not yet implemented.

#[test]
fn test_string_append_mit() {
    // MIT Scheme: (string-append "hello" " " "world") => "hello world"
    let result = eval_to_string("(string-append \"hello\" \" \" \"world\")");
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "\"hello world\"");
}

#[test]
fn test_substring_mit() {
    // MIT Scheme: (substring "hello world" 0 5) => "hello"
    let result = eval_to_string("(substring \"hello world\" 0 5)");
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "\"hello\"");
}

#[test]
fn test_substring_middle_mit() {
    // MIT Scheme: (substring "hello world" 6 11) => "world"
    let result = eval_to_string("(substring \"hello world\" 6 11)");
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "\"world\"");
}

#[test]
fn test_string_copy_mit() {
    // MIT Scheme: (string-copy "hello") => "hello"
    let result = eval_to_string("(string-copy \"hello\")");
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "\"hello\"");
}

// ============================================================================
// Multiple Values - PENDING IMPLEMENTATION
// ============================================================================

/// values and receive require the full continuation system.

#[test]
fn test_values_single_mit() {
    // MIT Scheme: (values 42) => 42 (single value)
    let result = eval_to_string("(values 42)");
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "42");
}

// ============================================================================
// Implementation Priority
// ============================================================================
//
// HIGH PRIORITY:
// - append, reverse, length (basic list operations)
// - apply (needed for rest argument calling convention)
// - map (core higher-order function)
//
// MEDIUM PRIORITY:
// - named let (iteration pattern)
// - string-append, substring, string-copy (string ops)
// - assoc, memq, member (association lists)
//
// LOW PRIORITY:
// - quasiquote/unquote (advanced macro)
// - for-each (similar to map)
// - values/receive (continuations)
//
// See docs/coverage-report.md for full feature matrix.
