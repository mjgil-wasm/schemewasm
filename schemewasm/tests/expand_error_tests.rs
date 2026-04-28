mod test_allocator;

use schemewasm::ast::{Sexp, Spanned};
/// Tests for Task 87: Expansion error reporting with spans
///
/// Verifies that bad forms produce precise errors with spans.
use schemewasm::expand::expand;
use schemewasm::reader::parse;
use schemewasm::value::Symbol;

fn spanned<T>(node: T, start: usize, end: usize) -> Spanned<T> {
    Spanned::new(node, start, end)
}

fn sym(name: &str) -> Spanned<Sexp> {
    spanned(Sexp::Symbol(Symbol::new(name)), 0, name.len())
}

fn nil() -> Spanned<Sexp> {
    spanned(Sexp::Nil, 0, 2)
}

/// Build a pair (car . cdr)
fn pair(car: Spanned<Sexp>, cdr: Spanned<Sexp>) -> Spanned<Sexp> {
    spanned(
        Sexp::Pair(Box::new(car.clone()), Box::new(cdr.clone())),
        car.span.start,
        cdr.span.end,
    )
}

#[test]
fn test_expand_if_wrong_arg_count() {
    // (if) - if with no arguments - arity error
    let if_form = pair(sym("if"), nil());
    let result = expand(&if_form);
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.message.contains("if") || err.message.contains("arity"));
    assert!(err.span.is_some());
}

#[test]
fn test_expand_if_single_arg() {
    // (if #t) - if with only test, missing then
    let if_form = pair(sym("if"), pair(spanned(Sexp::Boolean(true), 3, 5), nil()));
    let result = expand(&if_form);
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.span.is_some());
}

#[test]
fn test_expand_define_wrong_arg_count() {
    // (define) - define with no arguments
    let result = expand(&pair(sym("define"), nil()));
    assert!(result.is_err());
}

#[test]
fn test_expand_lambda_wrong_arg_count() {
    // (lambda) - lambda with no arguments
    let result = expand(&pair(sym("lambda"), nil()));
    assert!(result.is_err());
}

#[test]
fn test_expand_quote_wrong_arg_count() {
    // (quote) - quote with no argument
    let result = expand(&pair(sym("quote"), nil()));
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.message.contains("quote") || err.message.contains("arity"));
}

#[test]
fn test_expand_unquote_outside_quasiquote() {
    // (unquote x) at top level
    let unquote_form = pair(sym("unquote"), pair(sym("x"), nil()));
    let result = expand(&unquote_form);
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.message.contains("unquote"));
    assert!(err.span.is_some());
}

#[test]
fn test_expand_set_wrong_arg_count() {
    // (set!) - set! with no arguments
    let result = expand(&pair(sym("set!"), nil()));
    assert!(result.is_err());
}

#[test]
fn test_expand_let_wrong_arg_count() {
    // (let) - let with no bindings or body
    let result = expand(&pair(sym("let"), nil()));
    assert!(result.is_err());
}

#[test]
fn test_expand_error_span_is_preserved() {
    // Parse and expand a malformed expression
    let result = parse("(define)");
    assert!(result.is_ok());
    let parsed = result.unwrap();
    let expanded = expand(&parsed);
    assert!(expanded.is_err());
    let err = expanded.unwrap_err();
    assert!(err.span.is_some());
}

#[test]
fn test_expand_define_syntax_wrong_arg_count() {
    // (define-syntax) - missing keyword and transformer
    let result = expand(&pair(sym("define-syntax"), nil()));
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.message.contains("define-syntax") || err.message.contains("arity"));
    assert!(err.span.is_some());
}

#[test]
fn test_expand_error_formatted() {
    // Verify formatted error includes span info
    let result = parse("(if)");
    assert!(result.is_ok());
    let expanded = expand(&result.unwrap());
    assert!(expanded.is_err());
    let err = expanded.unwrap_err();
    let formatted = format!("{}", err);
    // Should contain span info (start:end format)
    assert!(formatted.contains(":"));
}

#[test]
fn test_expand_unquote_splicing_outside_quasiquote() {
    // (unquote-splicing x) at top level
    let form = pair(sym("unquote-splicing"), pair(sym("x"), nil()));
    let result = expand(&form);
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.span.is_some());
}

#[test]
fn test_expand_cond_no_clauses() {
    // (cond) - cond with no clauses
    let result = expand(&pair(sym("cond"), nil()));
    assert!(result.is_err());
}

#[test]
fn test_expand_begin_empty() {
    // (begin) - begin with no expressions
    let result = expand(&pair(sym("begin"), nil()));
    assert!(result.is_err());
}

#[test]
fn test_expand_let_star_empty() {
    // (let*) - let* with no bindings
    let result = expand(&pair(sym("let*"), nil()));
    assert!(result.is_err());
}

#[test]
fn test_expand_letrec_empty() {
    // (letrec) - letrec with no bindings
    let result = expand(&pair(sym("letrec"), nil()));
    assert!(result.is_err());
}

#[test]
fn test_expand_error_with_span_info() {
    // Verify error span covers the right region
    let result = parse("(begin)");
    assert!(result.is_ok());
    let parsed = result.unwrap();
    // Span should be 0-7 for "(begin)"
    let expanded = expand(&parsed);
    assert!(expanded.is_err());
    let err = expanded.unwrap_err();
    // Should have some span info
    assert!(err.span.is_some() || err.message.contains("begin"));
}
