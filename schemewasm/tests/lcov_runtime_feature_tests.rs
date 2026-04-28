mod test_allocator;

// LCOV-oriented runtime coverage for implemented library features.
//
// These tests intentionally cover direct calls, first-class calls, unhappy
// paths, and output-producing higher-order paths so coverage includes the
// heap-aware VM dispatch added for the previously unimplemented features.

use schemewasm::analyze::Analyzer;
use schemewasm::compiler::Compiler;
use schemewasm::expand::Expander;
use schemewasm::heap::Heap;
use schemewasm::reader::parse;
use schemewasm::value::Value;
use schemewasm::vm::Vm;
use std::cell::RefCell;
use std::rc::Rc;

#[allow(clippy::type_complexity)]
fn run_expr(source: &str) -> Result<(Value, Option<Rc<RefCell<Heap>>>, String), String> {
    let heap = Rc::new(RefCell::new(Heap::new()));
    let mut vm = Vm::new();
    vm.set_heap(Rc::clone(&heap));
    vm.install_primitives();

    let parsed = parse(source).map_err(|e| format!("parse error: {e}"))?;
    let mut expander = Expander::new();
    let expanded = expander
        .expand(&parsed)
        .map_err(|e| format!("expand error: {e}"))?;

    let mut analyzer = Analyzer::new();
    let analyzed = analyzer
        .analyze(&expanded)
        .map_err(|e| format!("analyze error: {e}"))?;

    let mut compiler = Compiler::new();
    let bytecode = compiler
        .compile_expr(&analyzed)
        .map_err(|e| format!("compile error: {e}"))?;

    vm.set_functions(compiler.nested_funcs().to_vec());
    for constant in compiler.constants() {
        vm.add_constant(constant.clone());
    }

    let value = vm.run(bytecode).map_err(|e| format!("vm error: {e}"))?;
    let output = vm.take_output();
    Ok((value, Some(heap), output))
}

fn eval_to_string(source: &str) -> Result<String, String> {
    run_expr(source).map(|(value, heap, _)| value.to_display_with_heap_refcell(heap.as_ref()))
}

fn eval_with_output(source: &str) -> Result<(String, String), String> {
    run_expr(source)
        .map(|(value, heap, output)| (value.to_display_with_heap_refcell(heap.as_ref()), output))
}

fn assert_eval_err_contains(source: &str, needle: &str) {
    let err = eval_to_string(source).expect_err("expression should fail");
    assert!(
        err.contains(needle),
        "expected error containing `{needle}`, got `{err}`"
    );
}

#[test]
fn test_lcov_append_direct_and_first_class_variants() {
    assert_eq!(eval_to_string("(append)").unwrap(), "()");
    assert_eq!(eval_to_string("(append '(1 2))").unwrap(), "(1 2)");
    assert_eq!(eval_to_string("(append '() '(1 2))").unwrap(), "(1 2)");
    assert_eq!(
        eval_to_string("(append '(1) '(2 3) '())").unwrap(),
        "(1 2 3)"
    );
    assert_eq!(
        eval_to_string("(let ((join append)) (join '(a) '(b c)))").unwrap(),
        "(a b c)"
    );
    assert_eq!(
        eval_to_string("((lambda (join xs ys) (join xs ys)) append '(x) '(y z))").unwrap(),
        "(x y z)"
    );
}

#[test]
fn test_lcov_append_rejects_improper_intermediate_list() {
    assert_eval_err_contains("(append '(1 . 2) '(3))", "proper list");
}

#[test]
fn test_lcov_length_and_reverse_first_class_and_error_paths() {
    assert_eq!(
        eval_to_string("((lambda (len xs) (len xs)) length '(1 2 3 4))").unwrap(),
        "4"
    );
    assert_eq!(
        eval_to_string("((lambda (rev xs) (rev xs)) reverse '(1 2 3))").unwrap(),
        "(3 2 1)"
    );
    assert_eval_err_contains("(length '(1 . 2))", "proper list");
    assert_eval_err_contains("(reverse 42)", "proper list");
}

#[test]
fn test_lcov_apply_fixed_args_closure_list_and_tail_position() {
    assert_eq!(eval_to_string("(apply + 1 '(2 3 4))").unwrap(), "10");
    assert_eq!(eval_to_string("(apply + 1 2 '(3 4))").unwrap(), "10");
    assert_eq!(eval_to_string("(apply list 1 '(2 3))").unwrap(), "(1 2 3)");
    assert_eq!(
        eval_to_string("(apply (lambda (a b c) (+ a (* b c))) '(2 3 4))").unwrap(),
        "14"
    );
    assert_eq!(
        eval_to_string("((lambda (f xs) (apply f xs)) + '(5 6 7))").unwrap(),
        "18"
    );
}

#[test]
fn test_lcov_apply_rejects_missing_or_improper_final_list() {
    assert_eval_err_contains("(apply +)", "apply expects");
    assert_eval_err_contains("(apply + '(1 . 2))", "proper list");
}

#[test]
fn test_lcov_map_direct_first_class_multi_list_and_shortest_list() {
    assert_eq!(
        eval_to_string("(map (lambda (x) (* x x)) '(1 2 3))").unwrap(),
        "(1 4 9)"
    );
    assert_eq!(
        eval_to_string("(let ((m map)) (m + '(1 2 3) '(10 20 30)))").unwrap(),
        "(11 22 33)"
    );
    assert_eq!(eval_to_string("(map + '(1 2 3) '(10))").unwrap(), "(11)");
    assert_eq!(
        eval_to_string(
            "((lambda (m) (m (lambda (a b c) (+ a b c)) '(1 2) '(10 20) '(100 200))) map)"
        )
        .unwrap(),
        "(111 222)"
    );
}

#[test]
fn test_lcov_map_rejects_bad_arity_and_bad_list() {
    assert_eval_err_contains("(map)", "map expects");
    assert_eval_err_contains("(map + '(1 . 2))", "proper list");
}

#[test]
fn test_lcov_for_each_runs_effects_and_returns_nil() {
    let (value, output) = eval_with_output("(for-each (lambda (x) (display x)) '(1 2 3))").unwrap();
    assert_eq!(value, "()");
    assert_eq!(output, "123");

    let (value, output) = eval_with_output("(for-each display '(a b c))").unwrap();
    assert_eq!(value, "()");
    assert_eq!(output, "abc");
}

#[test]
fn test_lcov_assoc_memq_member_success_and_failure_paths() {
    assert_eq!(
        eval_to_string("(assoc 'b '((a 1) (b 2) (c 3)))").unwrap(),
        "(b 2)"
    );
    assert_eq!(
        eval_to_string("(assoc '(x) '(((a) 1) ((x) 2)))").unwrap(),
        "((x) 2)"
    );
    assert_eq!(eval_to_string("(assoc 'z '((a 1) (b 2)))").unwrap(), "#f");
    assert_eq!(eval_to_string("(memq 'b '(a b c))").unwrap(), "(b c)");
    assert_eq!(eval_to_string("(memq 'z '(a b c))").unwrap(), "#f");
    assert_eq!(
        eval_to_string("(member '(2) '((1) (2) (3)))").unwrap(),
        "((2) (3))"
    );
    assert_eq!(eval_to_string("(member 9 '(1 2 3))").unwrap(), "#f");
}

#[test]
fn test_lcov_assoc_and_member_reject_malformed_lists() {
    assert_eval_err_contains("(assoc 'a '(a b c))", "association list");
    assert_eval_err_contains("(member 'z '(a . b))", "proper list");
}

#[test]
fn test_lcov_string_operations_and_boundaries() {
    assert_eq!(eval_to_string("(string-append)").unwrap(), "\"\"");
    assert_eq!(
        eval_to_string("(string-append \"ab\" \"cd\" \"ef\")").unwrap(),
        "\"abcdef\""
    );
    assert_eq!(
        eval_to_string("(substring \"abcdef\" 0 0)").unwrap(),
        "\"\""
    );
    assert_eq!(
        eval_to_string("(substring \"abcdef\" 2 6)").unwrap(),
        "\"cdef\""
    );
    assert_eq!(
        eval_to_string("(substring \"λambda\" 0 1)").unwrap(),
        "\"λ\""
    );
    assert_eq!(
        eval_to_string("((lambda (copy) (copy \"hi\")) string-copy)").unwrap(),
        "\"hi\""
    );
}

#[test]
fn test_lcov_string_operation_error_paths() {
    assert_eval_err_contains("(string-append \"ok\" 1)", "string-append expects strings");
    assert_eval_err_contains("(substring 42 0 1)", "substring expects a string");
    assert_eval_err_contains("(substring \"abc\" 2 1)", "substring indices out of bounds");
    assert_eval_err_contains("(string-copy 42)", "string-copy expects a string");
}

#[test]
fn test_lcov_values_zero_one_and_multiple_results() {
    assert_eq!(eval_to_string("(values)").unwrap(), "()");
    assert_eq!(eval_to_string("(values 42)").unwrap(), "42");
    assert_eq!(eval_to_string("(values 1 2 3)").unwrap(), "(1 2 3)");
    assert_eq!(eval_to_string("((lambda (v) (v 7)) values)").unwrap(), "7");
}

#[test]
fn test_lcov_named_let_and_quasiquote_combined_paths() {
    assert_eq!(
        eval_to_string("(let loop ((n 4) (acc '())) (if (= n 0) acc (loop (- n 1) (cons n acc))))")
            .unwrap(),
        "(1 2 3 4)"
    );
    assert_eq!(
        eval_to_string("(let ((x 2) (y '(3 4))) `(1 ,x ,y))").unwrap(),
        "(1 2 (3 4))"
    );
    assert_eq!(eval_to_string("`(a . b)").unwrap(), "(a . b)");
}
