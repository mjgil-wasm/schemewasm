//! VM Benchmark (Task 246)
//!
//! Measures VM execution performance for various Scheme programs.

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use schemewasm::analyze::Analyzer;
use schemewasm::compiler::Compiler;
use schemewasm::expand::Expander;
use schemewasm::heap::Heap;
use schemewasm::reader::parse;
use schemewasm::vm::Vm;
use std::cell::RefCell;
use std::rc::Rc;

fn run_program(source: &str) {
    let heap = Rc::new(RefCell::new(Heap::new()));
    let mut vm = Vm::new();
    vm.set_heap(Rc::clone(&heap));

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

    vm.run(bytecode).unwrap();
}

fn bench_vm_arithmetic(c: &mut Criterion) {
    c.bench_function("vm_add_simple", |b| {
        b.iter(|| run_program(black_box("(+ 2 3)")))
    });
    c.bench_function("vm_add_variadic", |b| {
        b.iter(|| run_program(black_box("(+ 1 2 3 4 5 6 7 8 9 10)")))
    });
}

fn bench_vm_function_call(c: &mut Criterion) {
    c.bench_function("vm_function_call_simple", |b| {
        b.iter(|| run_program(black_box("((lambda (x) (* x x)) 5)")))
    });
    c.bench_function("vm_function_call_closure", |b| {
        b.iter(|| run_program(black_box("((lambda (x) (lambda (y) (+ x y))) 10) 5)")))
    });
}

fn bench_vm_recursive(c: &mut Criterion) {
    c.bench_function("vm_tail_recursive_sum_1000", |b| {
        b.iter(|| {
            run_program(black_box(
                "(define (sum n acc) (if (= n 0) acc (sum (- n 1) (+ n acc)))) (sum 1000 0)",
            ))
        })
    });
    c.bench_function("vm_factorial_tail_10", |b| {
        b.iter(|| {
            run_program(black_box(
                "(define (fact n acc) (if (= n 0) acc (fact (- n 1) (* n acc)))) (fact 10 1)",
            ))
        })
    });
}

fn bench_vm_fibonacci(c: &mut Criterion) {
    c.bench_function("vm_fib_iterative_15", |b| {
        b.iter(|| {
            run_program(black_box(
                "(define (fib n) (if (<= n 1) n (+ (fib (- n 1)) (fib (- n 2))))) (fib 15)",
            ))
        })
    });
}

fn bench_vm_list_operations(c: &mut Criterion) {
    c.bench_function("vm_cons_car_cdr", |b| {
        b.iter(|| run_program(black_box("(car (cdr (cons 1 (cons 2 (cons 3 '())))))")))
    });
}

fn bench_vm_let(c: &mut Criterion) {
    c.bench_function("vm_let_binding", |b| {
        b.iter(|| run_program(black_box("(let ((x 10) (y 20) (z 30)) (+ x y z))")))
    });
}

criterion_group!(
    vmbenches,
    bench_vm_arithmetic,
    bench_vm_function_call,
    bench_vm_recursive,
    bench_vm_fibonacci,
    bench_vm_list_operations,
    bench_vm_let,
);
criterion_main!(vmbenches);
