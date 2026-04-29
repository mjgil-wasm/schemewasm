//! Compiler Benchmark (Task 245)
//!
//! Measures bytecode compilation performance for various Scheme constructs.

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use schemewasm::analyze::Analyzer;
use schemewasm::compiler::Compiler;
use schemewasm::expand::Expander;
use schemewasm::reader::parse;

fn compile_expr(source: &str) {
    let parsed = parse(source).unwrap();
    let mut expander = Expander::new();
    let expanded = expander.expand(&parsed).unwrap();
    let mut analyzer = Analyzer::new();
    let analyzed = analyzer.analyze(&expanded).unwrap();
    let mut compiler = Compiler::new();
    compiler.compile_expr(&analyzed).unwrap();
}

fn bench_compile_number(c: &mut Criterion) {
    c.bench_function("compile_number", |b| {
        b.iter(|| compile_expr(black_box("42")))
    });
}

fn bench_compile_arithmetic(c: &mut Criterion) {
    c.bench_function("compile_add_simple", |b| {
        b.iter(|| compile_expr(black_box("(+ 2 3)")))
    });
    c.bench_function("compile_add_variadic", |b| {
        b.iter(|| compile_expr(black_box("(+ 1 2 3 4 5)")))
    });
    c.bench_function("compile_mixed_arithmetic", |b| {
        b.iter(|| compile_expr(black_box("(+ (* 2 3) (- 10 5))")))
    });
}

fn bench_compile_if(c: &mut Criterion) {
    c.bench_function("compile_if_simple", |b| {
        b.iter(|| compile_expr(black_box("(if #t 1 2)")))
    });
    c.bench_function("compile_if_nested", |b| {
        b.iter(|| compile_expr(black_box("(if (if #t #t #f) 1 2)")))
    });
}

fn bench_compile_define(c: &mut Criterion) {
    c.bench_function("compile_define_variable", |b| {
        b.iter(|| compile_expr(black_box("(begin (define x 42) x)")))
    });
    c.bench_function("compile_define_function", |b| {
        b.iter(|| compile_expr(black_box("(begin (define (square x) (* x x)) (square 5))")))
    });
}

fn bench_compile_lambda(c: &mut Criterion) {
    c.bench_function("compile_lambda_identity", |b| {
        b.iter(|| compile_expr(black_box("(lambda (x) x)")))
    });
    c.bench_function("compile_lambda_closure", |b| {
        b.iter(|| compile_expr(black_box("(lambda (x) (lambda (y) (+ x y)))")))
    });
}

fn bench_compile_let(c: &mut Criterion) {
    c.bench_function("compile_let_single", |b| {
        b.iter(|| compile_expr(black_box("(let ((x 1)) x)")))
    });
    c.bench_function("compile_let_multi", |b| {
        b.iter(|| compile_expr(black_box("(let ((x 1) (y 2) (z 3)) (+ x y z))")))
    });
}

fn bench_compile_cond(c: &mut Criterion) {
    c.bench_function("compile_cond_simple", |b| {
        b.iter(|| compile_expr(black_box("(cond (#t 1) (else 2))")))
    });
}

fn bench_compile_recursive(c: &mut Criterion) {
    c.bench_function("compile_recursive_factorial", |b| {
        b.iter(|| {
            compile_expr(black_box(
                "(define (fact n) (if (= n 0) 1 (* n (fact (- n 1))))) (fact 10)",
            ))
        })
    });
}

criterion_group!(
    compilerbenches,
    bench_compile_number,
    bench_compile_arithmetic,
    bench_compile_if,
    bench_compile_define,
    bench_compile_lambda,
    bench_compile_let,
    bench_compile_cond,
    bench_compile_recursive,
);
criterion_main!(compilerbenches);
