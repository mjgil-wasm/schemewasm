use schemewasm_analyze::{AnalyzedExpr, Analyzer, ExprInfo};
use schemewasm_core::{Core, Sexp, Spanned, Symbol};

fn spanned(core: Core) -> Spanned<Core> {
    Spanned::new(core, 0, 1)
}

#[test]
fn test_lcov_analyzer_globals_define_set_and_lookup() {
    let mut analyzer = Analyzer::new();
    let plus = Symbol::new("+");
    analyzer.add_global(plus.clone(), Some(2));
    assert!(analyzer.is_global_defined(&plus));
    assert_eq!(analyzer.get_global(&plus).unwrap().arity, Some(2));
    assert_eq!(analyzer.get_global(&plus).unwrap().name.as_str(), "+");

    let define = spanned(Core::Define(
        Symbol::new("x"),
        Box::new(spanned(Core::Number(10.0))),
    ));
    let analyzed = analyzer.analyze(&define).unwrap();
    assert!(matches!(analyzed.form, Core::Define(_, _)));
    assert!(analyzer.is_defined(&Symbol::new("x")));

    let set = spanned(Core::Set(
        Symbol::new("x"),
        Box::new(spanned(Core::Number(11.0))),
    ));
    assert!(matches!(
        analyzer.analyze(&set).unwrap().form,
        Core::Set(_, _)
    ));

    let missing_set = spanned(Core::Set(
        Symbol::new("missing"),
        Box::new(spanned(Core::Number(1.0))),
    ));
    assert!(analyzer
        .analyze(&missing_set)
        .unwrap_err()
        .to_string()
        .contains("undefined variable"));
}

#[test]
fn test_lcov_analyzer_literals_quote_vector_begin_and_if() {
    let mut analyzer = Analyzer::new();
    analyzer.add_global(Symbol::new("p"), None);

    for core in [
        Core::Nil,
        Core::Boolean(true),
        Core::Number(1.0),
        Core::Character('c'),
        Core::String("s".into()),
        Core::Quote(Box::new(Sexp::Symbol(Symbol::new("q")))),
        Core::Vector(vec![Spanned::new(Sexp::Number(1.0), 0, 1)]),
    ] {
        assert!(analyzer.analyze(&spanned(core)).is_ok());
    }

    let begin = spanned(Core::Begin(vec![
        spanned(Core::Number(1.0)),
        spanned(Core::Boolean(false)),
    ]));
    let analyzed = analyzer.analyze(&begin).unwrap();
    assert!(matches!(analyzed.form, Core::Begin(_)));
    assert!(analyzed.info.is_tail);

    let single_begin = spanned(Core::Begin(vec![spanned(Core::Number(99.0))]));
    assert!(matches!(
        analyzer.analyze(&single_begin).unwrap().form,
        Core::Number(99.0)
    ));

    let if_expr = spanned(Core::If(
        Box::new(spanned(Core::Boolean(true))),
        Box::new(spanned(Core::Number(1.0))),
        Some(Box::new(spanned(Core::Number(2.0)))),
    ));
    assert!(matches!(
        analyzer.analyze(&if_expr).unwrap().form,
        Core::If(_, _, _)
    ));
}

#[test]
fn test_lcov_analyzer_lambda_app_syntax_and_undefined_var() {
    let mut analyzer = Analyzer::new();
    analyzer.add_global(Symbol::new("f"), Some(1));
    analyzer.add_global(Symbol::new("x"), None);

    let lambda = spanned(Core::Lambda {
        params: vec![Symbol::new("p")],
        body: vec![spanned(Core::Number(1.0)), spanned(Core::Number(2.0))],
    });
    assert!(matches!(
        analyzer.analyze(&lambda).unwrap().form,
        Core::Lambda { .. }
    ));

    let app = spanned(Core::App(
        Box::new(spanned(Core::Var(Symbol::new("f")))),
        vec![spanned(Core::Var(Symbol::new("x")))],
    ));
    assert!(matches!(
        analyzer.analyze(&app).unwrap().form,
        Core::App(_, _)
    ));

    let syntax = spanned(Core::SyntaxDef(Symbol::new("m"), Box::new(Sexp::Nil)));
    assert!(matches!(
        analyzer.analyze(&syntax).unwrap().form,
        Core::SyntaxDef(_, _)
    ));

    let missing = spanned(Core::Var(Symbol::new("not-defined")));
    let err = analyzer.analyze(&missing).unwrap_err();
    assert!(err.to_string().contains("undefined variable"));
}

#[test]
fn test_lcov_analyzed_expr_constructors_and_default() {
    let simple = AnalyzedExpr::simple(Core::Number(1.0));
    assert!(!simple.info.is_tail);

    let info = ExprInfo {
        is_tail: true,
        free_vars: vec![Symbol::new("free")],
        bound_vars: vec![Symbol::new("bound")],
    };
    let expr = AnalyzedExpr::new(Core::Boolean(true), info.clone());
    assert!(expr.info.is_tail);
    assert_eq!(expr.info.free_vars[0].as_str(), "free");
    assert_eq!(expr.info.bound_vars[0].as_str(), "bound");

    let _default = Analyzer::default();
}
