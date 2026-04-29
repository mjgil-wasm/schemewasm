//! Parser Benchmark (Task 244)
//!
//! Measures parsing performance for various Scheme constructs.

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use schemewasm::reader::parse;

fn bench_parse_simple_number(c: &mut Criterion) {
    c.bench_function("parse_number_42", |b| b.iter(|| parse(black_box("42"))));
}

fn bench_parse_boolean(c: &mut Criterion) {
    c.bench_function("parse_boolean_true", |b| b.iter(|| parse(black_box("#t"))));
    c.bench_function("parse_boolean_false", |b| b.iter(|| parse(black_box("#f"))));
}

fn bench_parse_string(c: &mut Criterion) {
    c.bench_function("parse_string_simple", |b| {
        b.iter(|| parse(black_box("\"hello\"")))
    });
    c.bench_function("parse_string_with_escape", |b| {
        b.iter(|| parse(black_box("\"hello\\nworld\"")))
    });
}

fn bench_parse_symbol(c: &mut Criterion) {
    c.bench_function("parse_symbol_simple", |b| {
        b.iter(|| parse(black_box("foo")))
    });
    c.bench_function("parse_symbol_with_plus", |b| {
        b.iter(|| parse(black_box("+")))
    });
}

fn bench_parse_empty_list(c: &mut Criterion) {
    c.bench_function("parse_empty_list", |b| b.iter(|| parse(black_box("()"))));
}

fn bench_parse_small_list(c: &mut Criterion) {
    c.bench_function("parse_small_list_3", |b| {
        b.iter(|| parse(black_box("(1 2 3)")))
    });
    c.bench_function("parse_small_list_5", |b| {
        b.iter(|| parse(black_box("(1 2 3 4 5)")))
    });
}

fn bench_parse_nested_list(c: &mut Criterion) {
    c.bench_function("parse_nested_list_3deep", |b| {
        b.iter(|| parse(black_box("((1 2) (3 4))")))
    });
    c.bench_function("parse_nested_list_5deep", |b| {
        b.iter(|| parse(black_box("((((1 2) 3) 4) 5)")))
    });
}

fn bench_parse_quoted_list(c: &mut Criterion) {
    c.bench_function("parse_quoted_simple", |b| {
        b.iter(|| parse(black_box("'(1 2 3)")))
    });
    c.bench_function("parse_quasiquote", |b| {
        b.iter(|| parse(black_box("`(1 ,(+ 2 3) 4)")))
    });
}

fn bench_parse_lambda(c: &mut Criterion) {
    c.bench_function("parse_lambda_simple", |b| {
        b.iter(|| parse(black_box("(lambda (x) x)")))
    });
    c.bench_function("parse_lambda_multi_arg", |b| {
        b.iter(|| parse(black_box("(lambda (x y z) (+ x y z))")))
    });
}

fn bench_parse_let(c: &mut Criterion) {
    c.bench_function("parse_let_single_binding", |b| {
        b.iter(|| parse(black_box("(let ((x 1)) x)")))
    });
    c.bench_function("parse_let_multi_binding", |b| {
        b.iter(|| parse(black_box("(let ((x 1) (y 2) (z 3)) (+ x y z))")))
    });
}

fn bench_parse_define_function(c: &mut Criterion) {
    c.bench_function("parse_define_function_simple", |b| {
        b.iter(|| parse(black_box("(define (square x) (* x x))")))
    });
    c.bench_function("parse_define_function_complex", |b| {
        b.iter(|| {
            parse(black_box(
                "(define (fib n) (if (<= n 1) n (+ (fib (- n 1)) (fib (- n 2)))))",
            ))
        })
    });
}

criterion_group!(
    parserbenches,
    bench_parse_simple_number,
    bench_parse_boolean,
    bench_parse_string,
    bench_parse_symbol,
    bench_parse_empty_list,
    bench_parse_small_list,
    bench_parse_nested_list,
    bench_parse_quoted_list,
    bench_parse_lambda,
    bench_parse_let,
    bench_parse_define_function,
);
criterion_main!(parserbenches);
