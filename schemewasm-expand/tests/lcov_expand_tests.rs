use schemewasm_core::{Core, Sexp, Spanned, Symbol};
use schemewasm_expand::{Expander, MacroEnv, SyntaxRulesTransformer};
use schemewasm_reader::parse;

fn expand_source(source: &str) -> Result<Core, String> {
    let parsed = parse(source).map_err(|e| e.to_string())?;
    let mut expander = Expander::new();
    expander
        .expand(&parsed)
        .map(|e| e.node)
        .map_err(|e| e.to_string())
}

#[test]
fn test_lcov_expand_special_forms_and_nested_conditionals() {
    assert!(matches!(expand_source("(begin)").unwrap(), Core::Nil));
    assert!(matches!(
        expand_source("(and)").unwrap(),
        Core::Boolean(true)
    ));
    assert!(matches!(
        expand_source("(or)").unwrap(),
        Core::Boolean(false)
    ));
    assert!(matches!(
        expand_source("(and #t #f 1)").unwrap(),
        Core::If(_, _, _)
    ));
    assert!(matches!(
        expand_source("(or #f 1 2)").unwrap(),
        Core::If(_, _, _)
    ));
    assert!(matches!(
        expand_source("(cond ((> 2 1) 10) (else 20))").unwrap(),
        Core::If(_, _, _)
    ));
    assert!(matches!(
        expand_source("(let* ((x 1)) x)").unwrap(),
        Core::App(_, _)
    ));
}

#[test]
fn test_lcov_expand_define_set_lambda_and_vector() {
    match expand_source("(define x 5)").unwrap() {
        Core::Define(name, body) => {
            assert_eq!(name.as_str(), "x");
            assert!(matches!(body.node, Core::Number(5.0)));
        }
        other => panic!("expected define, got {other:?}"),
    }
    assert!(matches!(
        expand_source("(set! x 3)").unwrap(),
        Core::Set(_, _)
    ));
    assert!(matches!(
        expand_source("(lambda (x y) x)").unwrap(),
        Core::Lambda { .. }
    ));
    assert!(matches!(expand_source("#(1 2)").unwrap(), Core::Vector(_)));
}

#[test]
fn test_lcov_expand_quasiquote_unquote_and_errors() {
    assert!(matches!(expand_source("`x").unwrap(), Core::Quote(_)));
    assert!(expand_source(",x").unwrap_err().contains("unquote outside"));
    assert!(expand_source(",@x")
        .unwrap_err()
        .contains("unquote-splicing outside"));
    assert!(expand_source("(if)").unwrap_err().contains("if requires"));
    assert!(expand_source("(if #t 1 2 3)")
        .unwrap_err()
        .contains("too many"));
    let bad_quote = Spanned::new(
        Sexp::Pair(
            Box::new(Spanned::new(Sexp::Symbol(Symbol::new("quote")), 0, 5)),
            Box::new(Spanned::new(Sexp::Nil, 5, 6)),
        ),
        0,
        6,
    );
    let mut expander = Expander::new();
    assert!(expander
        .expand(&bad_quote)
        .unwrap_err()
        .to_string()
        .contains("quote expects"));
    assert!(expand_source("(lambda () 1)")
        .unwrap_err()
        .contains("parameters cannot be empty"));
    assert!(expand_source("(lambda (1) 1)")
        .unwrap_err()
        .contains("parameter must be a symbol"));
    assert!(expand_source("(let () 1)")
        .unwrap_err()
        .contains("let requires"));
    assert!(expand_source("(let ((1 2)) 1)")
        .unwrap_err()
        .contains("let binding name"));
    assert!(expand_source("(cond)")
        .unwrap_err()
        .contains("cond requires"));
}

#[test]
fn test_lcov_macro_env_registration_and_define_syntax() {
    let mut env = MacroEnv::new();
    let transformer = SyntaxRulesTransformer {
        literals: vec![Symbol::new("else")],
        rules: vec![(Sexp::Nil, Sexp::Nil)],
    };
    env.insert(Symbol::new("when"), transformer.clone());
    assert_eq!(
        env.get(&Symbol::new("when")).unwrap().literals[0].as_str(),
        "else"
    );

    let mut expander = Expander::with_macro_env(env);
    expander.register_macro(Symbol::new("unless"), transformer);
    assert!(expander.macro_env().get(&Symbol::new("unless")).is_some());
    let taken = expander.take_macro_env();
    assert!(taken.get(&Symbol::new("when")).is_some());

    let parsed = parse("(define-syntax my-rule (syntax-rules () ((_ x) x)))").unwrap();
    let mut expander = Expander::new();
    assert!(matches!(
        expander.expand(&parsed).unwrap().node,
        Core::SyntaxDef(_, _)
    ));

    let bad_name = Spanned::new(
        Sexp::Pair(
            Box::new(Spanned::new(
                Sexp::Symbol(Symbol::new("define-syntax")),
                0,
                13,
            )),
            Box::new(Spanned::new(
                Sexp::Pair(
                    Box::new(Spanned::new(Sexp::Number(1.0), 15, 16)),
                    Box::new(Spanned::new(Sexp::Nil, 17, 18)),
                ),
                15,
                18,
            )),
        ),
        0,
        18,
    );
    let mut expander = Expander::new();
    assert!(expander
        .expand(&bad_name)
        .unwrap_err()
        .to_string()
        .contains("define-syntax name"));
}
