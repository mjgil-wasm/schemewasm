mod test_allocator;

/// Tests for Task 43: AST definitions
use schemewasm::ast::{Core, Sexp, Span, Spanned};
use schemewasm::value::Symbol;

#[test]
fn test_span_creation() {
    let span = Span::new(0, 10);
    assert_eq!(span.start, 0);
    assert_eq!(span.end, 10);
}

#[test]
fn test_span_merge() {
    let span1 = Span::new(0, 5);
    let span2 = Span::new(3, 10);
    let merged = span1.merge(&span2);
    assert_eq!(merged.start, 0);
    assert_eq!(merged.end, 10);
}

#[test]
fn test_span_merge_disjoint() {
    let span1 = Span::new(10, 20);
    let span2 = Span::new(0, 5);
    let merged = span1.merge(&span2);
    assert_eq!(merged.start, 0);
    assert_eq!(merged.end, 20);
}

#[test]
fn test_spanned_creation() {
    let spanned = Spanned::new(Sexp::Nil, 0, 2);
    assert!(matches!(spanned.node, Sexp::Nil));
    assert_eq!(spanned.span.start, 0);
    assert_eq!(spanned.span.end, 2);
}

#[test]
fn test_spanned_map() {
    let spanned = Spanned::new(Sexp::Number(42.0), 0, 3);
    let mapped = spanned.map(|_n| Sexp::Boolean(true));
    assert!(matches!(mapped.node, Sexp::Boolean(true)));
    assert_eq!(mapped.span.start, 0);
    assert_eq!(mapped.span.end, 3);
}

#[test]
fn test_sexp_nil() {
    let sexp = Sexp::Nil;
    assert!(matches!(sexp, Sexp::Nil));
}

#[test]
fn test_sexp_boolean() {
    let t = Sexp::Boolean(true);
    let f = Sexp::Boolean(false);
    assert!(matches!(t, Sexp::Boolean(true)));
    assert!(matches!(f, Sexp::Boolean(false)));
}

#[test]
#[allow(clippy::approx_constant)]
fn test_sexp_number() {
    let sexp = Sexp::Number(3.14);
    assert!(matches!(sexp, Sexp::Number(n) if n == 3.14));
}

#[test]
fn test_sexp_character() {
    let sexp = Sexp::Character('a');
    assert!(matches!(sexp, Sexp::Character('a')));
}

#[test]
fn test_sexp_string() {
    let sexp = Sexp::String("hello".to_string());
    assert!(matches!(sexp, Sexp::String(s) if s == "hello"));
}

#[test]
fn test_sexp_symbol() {
    let sexp = Sexp::Symbol(Symbol::new("foo"));
    assert!(matches!(sexp, Sexp::Symbol(s) if s.as_str() == "foo"));
}

#[test]
fn test_sexp_vector() {
    let sexp = Sexp::Vector(vec![]);
    assert!(matches!(sexp, Sexp::Vector(_)));
}

#[test]
fn test_sexp_quote() {
    let inner = Spanned::new(Sexp::Symbol(Symbol::new("x")), 1, 2);
    let sexp = Sexp::Quote(Box::new(inner));
    assert!(matches!(sexp, Sexp::Quote(_)));
}

#[test]
fn test_sexp_quasiquote() {
    let inner = Spanned::new(Sexp::Symbol(Symbol::new("x")), 1, 2);
    let sexp = Sexp::Quasiquote(Box::new(inner));
    assert!(matches!(sexp, Sexp::Quasiquote(_)));
}

#[test]
fn test_sexp_unquote() {
    let inner = Spanned::new(Sexp::Symbol(Symbol::new("x")), 1, 2);
    let sexp = Sexp::Unquote(Box::new(inner));
    assert!(matches!(sexp, Sexp::Unquote(_)));
}

#[test]
fn test_sexp_unquote_splicing() {
    let inner = Spanned::new(Sexp::Symbol(Symbol::new("x")), 2, 3);
    let sexp = Sexp::UnquoteSplicing(Box::new(inner));
    assert!(matches!(sexp, Sexp::UnquoteSplicing(_)));
}

#[test]
fn test_core_nil() {
    let core = Core::Nil;
    assert!(matches!(core, Core::Nil));
}

#[test]
fn test_core_boolean() {
    assert!(matches!(Core::Boolean(true), Core::Boolean(true)));
    assert!(matches!(Core::Boolean(false), Core::Boolean(false)));
}

#[test]
fn test_core_number() {
    let core = Core::Number(42.0);
    assert!(matches!(core, Core::Number(n) if n == 42.0));
}

#[test]
fn test_core_var() {
    let core = Core::Var(Symbol::new("x"));
    assert!(matches!(core, Core::Var(s) if s.as_str() == "x"));
}

#[test]
fn test_core_begin() {
    let core = Core::Begin(vec![]);
    assert!(matches!(core, Core::Begin(_)));
}

#[test]
fn test_core_if() {
    let cond = Spanned::new(Core::Nil, 0, 0);
    let then = Spanned::new(Core::Nil, 0, 0);
    let core = Core::If(Box::new(cond), Box::new(then), None);
    assert!(matches!(core, Core::If(_, _, None)));
}

#[test]
fn test_core_define() {
    let core = Core::Define(Symbol::new("x"), Box::new(Spanned::new(Core::Nil, 0, 0)));
    assert!(matches!(core, Core::Define(s, _) if s.as_str() == "x"));
}

#[test]
fn test_core_lambda() {
    let core = Core::Lambda {
        params: vec![],
        body: vec![],
    };
    assert!(matches!(core, Core::Lambda { params: _, body: _ }));
}

#[test]
fn test_core_app() {
    let func = Spanned::new(Core::Var(Symbol::new("f")), 0, 1);
    let core = Core::App(Box::new(func), vec![]);
    assert!(matches!(core, Core::App(_, _)));
}

#[test]
fn test_core_set() {
    let core = Core::Set(Symbol::new("x"), Box::new(Spanned::new(Core::Nil, 0, 0)));
    assert!(matches!(core, Core::Set(s, _) if s.as_str() == "x"));
}
