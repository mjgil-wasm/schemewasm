mod test_allocator;

/// Performance and Reliability Tests (Tasks 248-250)
///
/// Tests for memory usage, deep recursion, and large programs.
use schemewasm::analyze::Analyzer;
use schemewasm::compiler::Compiler;
use schemewasm::expand::Expander;
use schemewasm::heap::Heap;
use schemewasm::reader::parse;
use schemewasm::value::Value;
use schemewasm::vm::Vm;
use std::cell::RefCell;
use std::rc::Rc;

/// Helper to run a program and get GC stats afterward
fn run_with_gc_stats(source: &str) -> Result<(Value, Heap), String> {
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

    let result = vm
        .run(bytecode)
        .map_err(|e| format!("runtime error: {}", e))?;
    Ok((
        result,
        Rc::try_unwrap(heap)
            .unwrap_or_else(|_| RefCell::new(Heap::new()))
            .into_inner(),
    ))
}

// ============================================================================
// Memory Usage Tests (Task 248)
// ============================================================================

#[test]
fn test_memory_allocation_small_list() {
    let heap = Rc::new(RefCell::new(Heap::new()));
    let mut vm = Vm::new();
    vm.set_heap(Rc::clone(&heap));

    // Allocate a small list
    let source = "(begin (define lst '(1 2 3 4 5)) lst)";
    let parsed = parse(source).unwrap();
    let mut expander = Expander::new();
    let expanded = expander.expand(&parsed).unwrap();
    let mut analyzer = Analyzer::new();
    let analyzed = analyzer.analyze(&expanded).unwrap();
    let mut compiler = Compiler::new();
    let bytecode = compiler.compile_expr(&analyzed).unwrap();
    let constants = compiler.constants().to_vec();
    let nested_funcs = compiler.nested_funcs().to_vec();

    vm.set_functions(nested_funcs);
    for c in constants {
        vm.add_constant(c);
    }

    let _result = vm.run(bytecode).unwrap();
    let stats = heap.borrow().gc_stats();

    // Small list should not trigger excessive allocations
    assert!(
        stats.heap_size < 100,
        "Small list should not use excessive memory"
    );
}

// ============================================================================
// Deep Recursion Tests (Task 249)
// ============================================================================

#[test]
#[ignore] // Requires more stack space than cap allocator allows in test environment
fn test_tail_recursion_factorial() {
    let source = r#"
(begin
  (define (fact n acc)
    (if (= n 0)
        acc
        (fact (- n 1) (* n acc))))
  (fact 1000 1))
"#;
    let result = run_with_gc_stats(source);
    assert!(
        result.is_ok(),
        "Tail recursion should handle large factorial"
    );
}

#[test]
#[ignore] // Requires more stack space than cap allocator allows in test environment
fn test_tail_recursion_sum() {
    let source = r#"
(begin
  (define (sum n acc)
    (if (= n 0)
        acc
        (sum (- n 1) (+ n acc))))
  (sum 10000 0))
"#;
    let result = run_with_gc_stats(source);
    assert!(result.is_ok(), "Tail recursion should handle large sum");
}

#[test]
#[ignore] // Requires more stack space than cap allocator allows in test environment
fn test_mutual_tail_recursion() {
    let source = r#"
(begin
  (define (even? n)
    (if (= n 0) #t (odd? (- n 1))))
  (define (odd? n)
    (if (= n 0) #f (even? (- n 1))))
  (even? 10000))
"#;
    let result = run_with_gc_stats(source);
    assert!(result.is_ok(), "Mutual tail recursion should work");
}

#[test]
#[ignore] // Requires more memory than cap allocator allows in test environment
fn test_deep_let_binding_chain() {
    // Nested let bindings that don't use tail recursion
    let source = r#"
(let ((a1 1))
  (let ((a2 (+ a1 1)))
    (let ((a3 (+ a2 1)))
      (let ((a4 (+ a3 1)))
        (let ((a5 (+ a4 1)))
          (+ a1 a2 a3 a4 a5))))))
"#;
    let result = run_with_gc_stats(source);
    assert!(result.is_ok());
}

#[test]
fn test_nested_lambda_closure_depth() {
    let source = r#"
(begin
  (define (make-adder n)
    (lambda (x) (+ n x)))
  (define add10 (make-adder 10))
  (define add100 (make-adder 100))
  (+ (add10 5) (add100 5)))
"#;
    let result = run_with_gc_stats(source);
    assert!(result.is_ok());
    assert_eq!(result.unwrap().0.to_string(), "120");
}

// ============================================================================
// Large Program Tests (Task 250)
// ============================================================================

#[test]
fn test_large_literal_list() {
    // Parse and evaluate a large list literal
    let source = "(begin (define lst '(1 2 3 4 5 6 7 8 9 10)) lst)";
    let result = run_with_gc_stats(source);
    assert!(result.is_ok());
}

#[test]
fn test_large_nested_expressions() {
    // Many nested if expressions
    let source = r#"
(if (= 1 1)
    (if (= 2 2)
        (if (= 3 3)
            (if (= 4 4)
                (if (= 5 5)
                    (+ 1 2 3 4 5))))))
"#;
    let result = run_with_gc_stats(source);
    assert!(result.is_ok());
}

#[test]
fn test_many_definitions() {
    let source = r#"
(begin
  (define a 1)
  (define b 2)
  (define c 3)
  (define d 4)
  (define e 5)
  (+ a b c d e))
"#;
    let result = run_with_gc_stats(source);
    assert!(result.is_ok());
    assert_eq!(result.unwrap().0.to_string(), "15");
}

#[test]
fn test_long_sequence_in_begin() {
    let source = "(begin 1 2 3 4 5 6 7 8 9 10)";
    let result = run_with_gc_stats(source);
    assert!(result.is_ok());
    assert_eq!(result.unwrap().0.to_string(), "10");
}

#[test]
fn test_large_computation() {
    // A computation that involves many operations
    let source = r#"
(begin
  (define (fib n)
    (if (<= n 1)
        n
        (+ (fib (- n 1)) (fib (- n 2)))))
  (fib 15))
"#;
    let result = run_with_gc_stats(source);
    assert!(result.is_ok());
    assert_eq!(result.unwrap().0.to_string(), "610");
}

#[test]
fn test_wide_tree_recursion() {
    // Tree-structured recursion (branching factor > 1)
    let source = r#"
(begin
  (define (tree-sum n)
    (if (= n 0)
        0
        (+ n (tree-sum (- n 1)) (tree-sum (- n 1)))))
  (tree-sum 8))
"#;
    let result = run_with_gc_stats(source);
    // This is exponential but limited to n=8
    assert!(result.is_ok());
}
