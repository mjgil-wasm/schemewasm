mod test_allocator;

/// Documentation Example Verification Tests (Task 20)
///
/// These tests verify that examples in documentation actually work
/// and produce the expected output.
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

/// Helper to evaluate and convert result to string
fn eval_to_string(source: &str) -> String {
    run_expr(source)
        .map(|(v, heap_opt)| v.to_display_with_heap_refcell(heap_opt.as_ref()))
        .unwrap_or_else(|e| format!("error: {}", e))
}

/// Arithmetic Examples from docs
#[test]
fn test_doc_example_arithmetic() {
    assert_eq!(eval_to_string("(+ 1 2)"), "3");
    assert_eq!(eval_to_string("(- 5 3)"), "2");
    assert_eq!(eval_to_string("(* 4 5)"), "20");
    assert_eq!(eval_to_string("(/ 10 2)"), "5");
    assert_eq!(eval_to_string("(< 1 2)"), "#t");
    assert_eq!(eval_to_string("(= 3 3)"), "#t");
}

/// Quote Examples from docs
#[test]
fn test_doc_example_quote() {
    assert_eq!(eval_to_string("'x"), "x");
    assert_eq!(eval_to_string("(quote x)"), "x");
    assert_eq!(eval_to_string("'(a b c)"), "(a b c)");
}

/// Lambda Examples from docs
#[test]
fn test_doc_example_lambda() {
    assert_eq!(eval_to_string("((lambda (x) (* x x)) 5)"), "25");
}

/// Let Examples from docs
#[test]
fn test_doc_example_let() {
    assert_eq!(eval_to_string("(let ((x 1) (y 2)) (+ x y))"), "3");
}

/// List Examples from docs
#[test]
fn test_doc_example_lists() {
    assert_eq!(eval_to_string("(cons 1 2)"), "(1 . 2)");
    assert_eq!(eval_to_string("(car '(a b c))"), "a");
    assert_eq!(eval_to_string("(cdr '(a b c))"), "(b c)");
    assert_eq!(eval_to_string("(list 1 2 3)"), "(1 2 3)");
    assert_eq!(eval_to_string("(null? '())"), "#t");
    assert_eq!(eval_to_string("(null? '(a))"), "#f");
}

/// Boolean Examples from docs
#[test]
fn test_doc_example_booleans() {
    assert_eq!(eval_to_string("#t"), "#t");
    assert_eq!(eval_to_string("#f"), "#f");
    assert_eq!(eval_to_string("(not #t)"), "#f");
    assert_eq!(eval_to_string("(not #f)"), "#t");
    assert_eq!(eval_to_string("(boolean? #t)"), "#t");
    assert_eq!(eval_to_string("(boolean? 42)"), "#f");
}

/// Number Examples from docs
#[test]
fn test_doc_example_numbers() {
    assert_eq!(eval_to_string("42"), "42");
    assert_eq!(eval_to_string("3.14"), "3.14");
    assert_eq!(eval_to_string("-7"), "-7");
    assert_eq!(eval_to_string("(number? 42)"), "#t");
    assert_eq!(eval_to_string("(number? #t)"), "#f");
}

/// Control Flow Examples from docs
#[test]
fn test_doc_example_if() {
    assert_eq!(eval_to_string("(if #t 'yes 'no)"), "yes");
    assert_eq!(eval_to_string("(if #f 'yes 'no)"), "no");
}

#[test]
fn test_doc_example_begin() {
    assert_eq!(eval_to_string("(begin 1 2 3)"), "3");
}

#[test]
fn test_doc_example_and() {
    assert_eq!(eval_to_string("(and #t #t)"), "#t");
    assert_eq!(eval_to_string("(and #t #f)"), "#f");
    assert_eq!(eval_to_string("(and 1 2 3)"), "3");
}

#[test]
fn test_doc_example_or() {
    assert_eq!(eval_to_string("(or #f #t)"), "#t");
    assert_eq!(eval_to_string("(or #f #f)"), "#f");
    assert_eq!(eval_to_string("(or 1 2)"), "1");
}

#[test]
fn test_doc_example_cond() {
    assert_eq!(eval_to_string("(cond (#t 1) (else 2))"), "1");
    assert_eq!(eval_to_string("(cond (#f 1) (else 2))"), "2");
}

/// Procedure Examples from docs
#[test]
fn test_doc_example_procedure() {
    assert_eq!(eval_to_string("(procedure? (lambda (x) x))"), "#t");
    assert_eq!(eval_to_string("(procedure? 42)"), "#f");
}
