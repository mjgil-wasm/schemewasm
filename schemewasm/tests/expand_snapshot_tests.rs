mod test_allocator;

/// Tests for Task 68: Expansion snapshot tests
///
/// These tests verify that each surface form (Sexp) expands into the expected core form (Core).
/// Unlike unit tests that test individual behaviors, these snapshot tests verify the complete
/// expansion of a form and check the resulting structure.
use schemewasm::ast::{Core, Sexp, Spanned};
use schemewasm::expand::expand;
use schemewasm::value::Symbol;

/// Helper to create a spanned value
fn spanned<T>(node: T, start: usize, end: usize) -> Spanned<T> {
    Spanned::new(node, start, end)
}

/// Helper to create a symbol
fn sym(name: &str) -> Spanned<Sexp> {
    spanned(Sexp::Symbol(Symbol::new(name)), 0, name.len())
}

/// Helper to create a number
fn num(n: f64) -> Spanned<Sexp> {
    spanned(Sexp::Number(n), 0, 3)
}

/// Helper to create nil
fn nil() -> Spanned<Sexp> {
    spanned(Sexp::Nil, 0, 2)
}

// ============================================
// Snapshot tests for special forms
// ============================================

#[test]
fn test_snapshot_expand_quote() {
    // (quote x) -> (quote x)
    let inner = sym("x");
    let sexp = spanned(Sexp::Quote(Box::new(inner)), 0, 9);
    let result = expand(&sexp).unwrap();
    match result.node {
        Core::Quote(_) => {}
        other => panic!("expected Quote, got {:?}", other),
    }
}

#[test]
fn test_snapshot_expand_if() {
    // (if test then else) -> If
    let _test = num(1.0);
    let then = num(2.0);
    let else_ = num(3.0);
    let cond = spanned(
        Sexp::Pair(
            Box::new(then),
            Box::new(spanned(Sexp::Pair(Box::new(else_), Box::new(nil())), 4, 6)),
        ),
        2,
        6,
    );
    let sexp = spanned(
        Sexp::Pair(
            Box::new(spanned(Sexp::Symbol(Symbol::new("if")), 0, 2)),
            Box::new(cond),
        ),
        0,
        6,
    );
    let result = expand(&sexp).unwrap();
    match result.node {
        Core::If(_, _, _) => {}
        other => panic!("expected If, got {:?}", other),
    }
}

#[test]
fn test_snapshot_expand_begin() {
    // (begin a b c) -> Begin
    let a = sym("a");
    let b = sym("b");
    let c = sym("c");
    let rest = spanned(
        Sexp::Pair(
            Box::new(b),
            Box::new(spanned(Sexp::Pair(Box::new(c), Box::new(nil())), 4, 5)),
        ),
        3,
        5,
    );
    let cdr = spanned(Sexp::Pair(Box::new(a), Box::new(rest)), 2, 5);
    let sexp = spanned(
        Sexp::Pair(
            Box::new(spanned(Sexp::Symbol(Symbol::new("begin")), 0, 5)),
            Box::new(cdr),
        ),
        0,
        5,
    );
    let result = expand(&sexp).unwrap();
    match result.node {
        Core::Begin(exprs) => assert_eq!(exprs.len(), 3),
        other => panic!("expected Begin, got {:?}", other),
    }
}

#[test]
fn test_snapshot_expand_define_variable() {
    // (define x 42) -> Define
    let name = sym("x");
    let value = num(42.0);
    let cdr = spanned(Sexp::Pair(Box::new(value), Box::new(nil())), 3, 6);
    let sexp = spanned(
        Sexp::Pair(
            Box::new(spanned(Sexp::Symbol(Symbol::new("define")), 0, 7)),
            Box::new(spanned(Sexp::Pair(Box::new(name), Box::new(cdr)), 2, 6)),
        ),
        0,
        6,
    );
    let result = expand(&sexp).unwrap();
    match result.node {
        Core::Define(s, _) => assert_eq!(s.as_str(), "x"),
        other => panic!("expected Define, got {:?}", other),
    }
}

#[test]
fn test_snapshot_expand_define_function() {
    // (define (f x) x) -> Define with Lambda
    // Build: (define (f x) x)
    // cdr structure: ((f x) x)
    let f = spanned(Sexp::Symbol(Symbol::new("f")), 2, 3);
    let x = spanned(Sexp::Symbol(Symbol::new("x")), 5, 6);
    let param_list = spanned(Sexp::Pair(Box::new(x), Box::new(nil())), 4, 6);
    let name_and_params = spanned(Sexp::Pair(Box::new(f), Box::new(param_list)), 2, 6);
    let body = spanned(Sexp::Symbol(Symbol::new("x")), 8, 9);
    let rest = spanned(
        Sexp::Pair(
            Box::new(name_and_params),
            Box::new(spanned(Sexp::Pair(Box::new(body), Box::new(nil())), 8, 9)),
        ),
        2,
        9,
    );
    let sexp = spanned(
        Sexp::Pair(
            Box::new(spanned(Sexp::Symbol(Symbol::new("define")), 0, 7)),
            Box::new(rest),
        ),
        0,
        9,
    );
    let result = expand(&sexp).unwrap();
    // Should expand to Define with a Lambda body
    match result.node {
        Core::Define(_, body_expr) => {
            match &body_expr.node {
                Core::Lambda { .. } => {} // Lambda exists
                _ => panic!("expected Lambda in Define body"),
            }
        }
        other => panic!("expected Define, got {:?}", other),
    }
}

#[test]
fn test_snapshot_expand_lambda() {
    // (lambda (x) x) -> Lambda
    let x = sym("x");
    let param_list = spanned(Sexp::Pair(Box::new(x), Box::new(nil())), 3, 4);
    let body = sym("x");
    let cdr = spanned(
        Sexp::Pair(
            Box::new(param_list),
            Box::new(spanned(Sexp::Pair(Box::new(body), Box::new(nil())), 6, 7)),
        ),
        3,
        7,
    );
    let sexp = spanned(
        Sexp::Pair(
            Box::new(spanned(Sexp::Symbol(Symbol::new("lambda")), 0, 6)),
            Box::new(cdr),
        ),
        0,
        7,
    );
    let result = expand(&sexp).unwrap();
    match result.node {
        Core::Lambda { params, body: _ } => assert_eq!(params.len(), 1),
        other => panic!("expected Lambda, got {:?}", other),
    }
}

#[test]
fn test_snapshot_expand_set() {
    // (set! x 42) -> Set
    let name = sym("x");
    let value = num(42.0);
    let cdr = spanned(Sexp::Pair(Box::new(value), Box::new(nil())), 4, 6);
    let sexp = spanned(
        Sexp::Pair(
            Box::new(spanned(Sexp::Symbol(Symbol::new("set!")), 0, 4)),
            Box::new(spanned(Sexp::Pair(Box::new(name), Box::new(cdr)), 2, 6)),
        ),
        0,
        6,
    );
    let result = expand(&sexp).unwrap();
    match result.node {
        Core::Set(s, _) => assert_eq!(s.as_str(), "x"),
        other => panic!("expected Set, got {:?}", other),
    }
}

#[test]
fn test_snapshot_expand_let() {
    // (let ((x 1)) x) -> App(Lambda(...))
    let x = sym("x");
    let binding_val = num(1.0);
    let binding = spanned(
        Sexp::Pair(
            Box::new(x),
            Box::new(spanned(
                Sexp::Pair(Box::new(binding_val), Box::new(nil())),
                5,
                6,
            )),
        ),
        3,
        6,
    );
    let bindings = spanned(Sexp::Pair(Box::new(binding), Box::new(nil())), 2, 6);
    let body = sym("x");
    let cdr = spanned(
        Sexp::Pair(
            Box::new(bindings),
            Box::new(spanned(Sexp::Pair(Box::new(body), Box::new(nil())), 9, 10)),
        ),
        2,
        10,
    );
    let sexp = spanned(
        Sexp::Pair(
            Box::new(spanned(Sexp::Symbol(Symbol::new("let")), 0, 3)),
            Box::new(cdr),
        ),
        0,
        10,
    );
    let result = expand(&sexp).unwrap();
    match result.node {
        Core::App(_, _) => {} // let becomes lambda application
        other => panic!("expected App, got {:?}", other),
    }
}

#[test]
fn test_snapshot_expand_cond() {
    // (cond (test body)) -> If
    let test = sym("test");
    let body = sym("body");
    let clause = spanned(
        Sexp::Pair(
            Box::new(test),
            Box::new(spanned(Sexp::Pair(Box::new(body), Box::new(nil())), 6, 7)),
        ),
        3,
        7,
    );
    let clauses = spanned(Sexp::Pair(Box::new(clause), Box::new(nil())), 2, 7);
    let sexp = spanned(
        Sexp::Pair(
            Box::new(spanned(Sexp::Symbol(Symbol::new("cond")), 0, 4)),
            Box::new(clauses),
        ),
        0,
        7,
    );
    let result = expand(&sexp).unwrap();
    match result.node {
        Core::If(_, _, _) => {}
        other => panic!("expected If, got {:?}", other),
    }
}

#[test]
fn test_snapshot_expand_and() {
    // (and) -> Boolean(true)
    let sexp = spanned(
        Sexp::Pair(
            Box::new(spanned(Sexp::Symbol(Symbol::new("and")), 0, 3)),
            Box::new(nil()),
        ),
        0,
        3,
    );
    let result = expand(&sexp).unwrap();
    match result.node {
        Core::Boolean(true) => {}
        other => panic!("expected Boolean(true), got {:?}", other),
    }
}

#[test]
fn test_snapshot_expand_or() {
    // (or) -> Boolean(false)
    let sexp = spanned(
        Sexp::Pair(
            Box::new(spanned(Sexp::Symbol(Symbol::new("or")), 0, 2)),
            Box::new(nil()),
        ),
        0,
        2,
    );
    let result = expand(&sexp).unwrap();
    match result.node {
        Core::Boolean(false) => {}
        other => panic!("expected Boolean(false), got {:?}", other),
    }
}

#[test]
fn test_snapshot_expand_quasiquote() {
    // (quasiquote x) -> Quote
    let inner = sym("x");
    let sexp = spanned(Sexp::Quasiquote(Box::new(inner)), 0, 14);
    let result = expand(&sexp).unwrap();
    match result.node {
        Core::Quote(_) => {}
        other => panic!("expected Quote, got {:?}", other),
    }
}

#[test]
fn test_snapshot_expand_quasiquote_with_unquote() {
    // `(,x) -> unquote at depth 1 evaluates and returns the expression
    // Create Sexp for `,x
    let inner_sym = sym("x");
    let unquote = spanned(Sexp::Unquote(Box::new(inner_sym)), 1, 4);
    let sexp = spanned(Sexp::Quasiquote(Box::new(unquote)), 0, 5);
    let result = expand(&sexp).unwrap();
    // At depth 1, unquote should expand x directly (for runtime evaluation)
    match result.node {
        Core::Var(ref s) if s.as_str() == "x" => {} // unquote produces variable reference
        other => panic!("expected Var(x), got {:?}", other),
    }
}

#[test]
fn test_snapshot_expand_quasiquote_nested() {
    // ``x`` - nested quasiquote
    let inner = sym("x");
    let inner_qq = spanned(Sexp::Quasiquote(Box::new(inner)), 1, 4);
    let outer_qq = spanned(Sexp::Quasiquote(Box::new(inner_qq)), 0, 5);
    let result = expand(&outer_qq).unwrap();
    match result.node {
        Core::Quote(_) => {}
        other => panic!("expected Quote, got {:?}", other),
    }
}

#[test]
fn test_snapshot_expand_quasiquote_list() {
    // `(a b c) -> list structure (quoted proper list becomes list call)
    let a = sym("a");
    let b = sym("b");
    let c = sym("c");
    let cdr3 = spanned(Sexp::Pair(Box::new(c), Box::new(nil())), 4, 5);
    let cdr2 = spanned(Sexp::Pair(Box::new(b), Box::new(cdr3)), 2, 5);
    let cdr1 = spanned(Sexp::Pair(Box::new(a), Box::new(cdr2)), 0, 5);
    let sexp = spanned(Sexp::Quasiquote(Box::new(cdr1)), 0, 9);
    let result = expand(&sexp).unwrap();
    // Proper list in quasiquote now expands to list call with quoted elements
    match result.node {
        Core::App(ref func, _) if matches!(func.node, Core::Var(ref s) if s.as_str() == "list") => {
        }
        other => panic!("expected App(list, ...), got {:?}", other),
    }
}

#[test]
fn test_snapshot_expand_define_syntax() {
    // (define-syntax x transformer) -> Begin([]) since macro is stored in macro_env
    let name = sym("my-macro");
    let transformer = sym("transformer-spec");
    let cdr = spanned(
        Sexp::Pair(
            Box::new(name),
            Box::new(spanned(
                Sexp::Pair(Box::new(transformer), Box::new(nil())),
                12,
                20,
            )),
        ),
        11,
        20,
    );
    let sexp = spanned(
        Sexp::Pair(
            Box::new(spanned(Sexp::Symbol(Symbol::new("define-syntax")), 0, 14)),
            Box::new(cdr),
        ),
        0,
        20,
    );
    let result = expand(&sexp).unwrap();
    match result.node {
        Core::Begin(exprs) => assert!(
            exprs.is_empty(),
            "define-syntax stores macro in env and returns empty begin"
        ),
        other => panic!("expected Begin([]), got {:?}", other),
    }
}

#[test]
fn test_snapshot_expand_application() {
    // (f x y) -> App
    let x = sym("x");
    let y = sym("y");
    let cdr = spanned(
        Sexp::Pair(
            Box::new(x),
            Box::new(spanned(Sexp::Pair(Box::new(y), Box::new(nil())), 3, 4)),
        ),
        2,
        4,
    );
    let sexp = spanned(
        Sexp::Pair(
            Box::new(spanned(Sexp::Symbol(Symbol::new("f")), 0, 1)),
            Box::new(cdr),
        ),
        0,
        4,
    );
    let result = expand(&sexp).unwrap();
    match result.node {
        Core::App(_, args) => assert_eq!(args.len(), 2),
        other => panic!("expected App, got {:?}", other),
    }
}

// ============================================
// Snapshot tests for literals
// ============================================

#[test]
fn test_snapshot_expand_nil() {
    let sexp = nil();
    let result = expand(&sexp).unwrap();
    match result.node {
        Core::Nil => {}
        other => panic!("expected Nil, got {:?}", other),
    }
}

#[test]
fn test_snapshot_expand_boolean_true() {
    let sexp = spanned(Sexp::Boolean(true), 0, 2);
    let result = expand(&sexp).unwrap();
    match result.node {
        Core::Boolean(true) => {}
        other => panic!("expected Boolean(true), got {:?}", other),
    }
}

#[test]
fn test_snapshot_expand_boolean_false() {
    let sexp = spanned(Sexp::Boolean(false), 0, 2);
    let result = expand(&sexp).unwrap();
    match result.node {
        Core::Boolean(false) => {}
        other => panic!("expected Boolean(false), got {:?}", other),
    }
}

#[test]
fn test_snapshot_expand_number() {
    let sexp = num(42.0);
    let result = expand(&sexp).unwrap();
    match result.node {
        Core::Number(n) => assert_eq!(n, 42.0),
        other => panic!("expected Number, got {:?}", other),
    }
}

#[test]
fn test_snapshot_expand_string() {
    let sexp = spanned(Sexp::String("hello".to_string()), 0, 7);
    let result = expand(&sexp).unwrap();
    match result.node {
        Core::String(s) => assert_eq!(s, "hello"),
        other => panic!("expected String, got {:?}", other),
    }
}

#[test]
fn test_snapshot_expand_symbol() {
    let sexp = sym("x");
    let result = expand(&sexp).unwrap();
    match result.node {
        Core::Var(s) => assert_eq!(s.as_str(), "x"),
        other => panic!("expected Var, got {:?}", other),
    }
}

// ============================================
// Snapshot rendering tests (Task 44)
// ============================================

#[test]
fn test_core_display_number() {
    use schemewasm::ast::Core;
    let core = Core::Number(42.0);
    assert_eq!(format!("{}", core), "42");
}

#[test]
fn test_core_display_symbol() {
    use schemewasm::ast::Core;
    let core = Core::Symbol(schemewasm::value::Symbol::new("foo"));
    assert_eq!(format!("{}", core), "foo");
}

#[test]
fn test_core_display_boolean_true() {
    use schemewasm::ast::Core;
    let core = Core::Boolean(true);
    assert_eq!(format!("{}", core), "#t");
}

#[test]
fn test_core_display_boolean_false() {
    use schemewasm::ast::Core;
    let core = Core::Boolean(false);
    assert_eq!(format!("{}", core), "#f");
}

#[test]
fn test_core_display_nil() {
    use schemewasm::ast::Core;
    let core = Core::Nil;
    assert_eq!(format!("{}", core), "nil");
}

#[test]
fn test_core_display_string() {
    use schemewasm::ast::Core;
    let core = Core::String("hello".to_string());
    assert_eq!(format!("{}", core), "\"hello\"");
}

#[test]
fn test_core_display_quote() {
    use schemewasm::ast::{Core, Sexp, Spanned};
    // (quote x) should display as "(quote x)"
    let _inner = Spanned::new(Sexp::Symbol(schemewasm::value::Symbol::new("x")), 7, 8);
    let quote = Core::Quote(Box::new(Sexp::Symbol(schemewasm::value::Symbol::new("x"))));
    let display = format!("{}", quote);
    assert!(
        display.contains("quote"),
        "quote should display as '(quote ...)', got: {}",
        display
    );
}

#[test]
fn test_core_display_lambda() {
    use schemewasm::ast::Core;
    let params = vec![schemewasm::value::Symbol::new("x")];
    let body = vec![Spanned::new(
        Core::Var(schemewasm::value::Symbol::new("x")),
        10,
        11,
    )];
    let lambda = Core::Lambda { params, body };
    let display = format!("{}", lambda);
    assert!(
        display.contains("lambda"),
        "lambda should display with 'lambda' keyword"
    );
    assert!(display.contains("x"), "lambda should show params");
}

#[test]
fn test_core_display_app() {
    use schemewasm::ast::Core;
    let func = Spanned::new(Core::Var(schemewasm::value::Symbol::new("f")), 0, 1);
    let args = vec![
        Spanned::new(Core::Number(1.0), 2, 3),
        Spanned::new(Core::Number(2.0), 4, 5),
    ];
    let app = Core::App(Box::new(func), args);
    let display = format!("{}", app);
    assert!(display.contains("f"), "app should show function name");
    assert!(display.contains("1"), "app should show args");
}

#[test]
fn test_core_display_if() {
    use schemewasm::ast::Core;
    let test = Spanned::new(Core::Boolean(true), 3, 7);
    let then = Spanned::new(Core::Number(1.0), 8, 9);
    let else_ = Some(Box::new(Spanned::new(Core::Number(2.0), 10, 11)));
    let if_expr = Core::If(Box::new(test), Box::new(then), else_);
    let display = format!("{}", if_expr);
    assert!(
        display.contains("if"),
        "if should display with 'if' keyword"
    );
}

#[test]
fn test_core_display_define() {
    use schemewasm::ast::Core;
    let name = schemewasm::value::Symbol::new("x");
    let body = Spanned::new(Core::Number(42.0), 9, 11);
    let def = Core::Define(name, Box::new(body));
    let display = format!("{}", def);
    assert!(
        display.contains("define"),
        "define should display with 'define' keyword"
    );
    assert!(display.contains("x"), "define should show name");
}

#[test]
fn test_core_display_begin() {
    use schemewasm::ast::Core;
    let body = vec![
        Spanned::new(Core::Number(1.0), 6, 7),
        Spanned::new(Core::Number(2.0), 8, 9),
    ];
    let begin = Core::Begin(body);
    let display = format!("{}", begin);
    assert!(
        display.contains("begin"),
        "begin should display with 'begin' keyword"
    );
}

#[test]
fn test_sexp_to_source_roundtrip() {
    // Test that to_source produces valid parseable output
    use schemewasm::ast::{Sexp, Spanned};
    use schemewasm::reader::parse;

    let sexp = Spanned::new(Sexp::Number(42.0), 0, 2);
    let source = sexp.to_source();
    let reparsed = parse(&source);
    assert!(
        reparsed.is_ok(),
        "to_source should produce valid Scheme: '{}'",
        source
    );
}

#[test]
fn test_sexp_to_source_list() {
    use schemewasm::ast::{Sexp, Spanned};
    // (1 2 3) list
    let inner1 = Spanned::new(Sexp::Number(1.0), 1, 2);
    let inner2 = Spanned::new(Sexp::Number(2.0), 3, 4);
    let inner3 = Spanned::new(Sexp::Number(3.0), 5, 6);
    let nil_node = Spanned::new(Sexp::Nil, 7, 9);
    let nil_node2 = nil_node.clone();
    let cdr3 = Spanned::new(Sexp::Pair(Box::new(inner3), Box::new(nil_node)), 5, 9);
    let cdr2 = Spanned::new(Sexp::Pair(Box::new(inner2), Box::new(cdr3)), 3, 9);
    let cdr1 = Spanned::new(Sexp::Pair(Box::new(inner1), Box::new(cdr2)), 1, 9);
    let list_sexp = Spanned::new(Sexp::Pair(Box::new(cdr1), Box::new(nil_node2)), 0, 9);
    let source = list_sexp.to_source();
    assert!(
        source.contains("1") && source.contains("2") && source.contains("3"),
        "list to_source should contain elements: {}",
        source
    );
}
