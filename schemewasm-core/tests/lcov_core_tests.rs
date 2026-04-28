use schemewasm_core::{
    Closure, Core, Handle, NativeProc, SchemeError, Sexp, Span, Spanned, Symbol, Value,
};

fn sexp_symbol(name: &str) -> Spanned<Sexp> {
    Spanned::new(Sexp::Symbol(Symbol::new(name)), 0, name.len())
}

#[test]
fn test_lcov_scheme_error_span_symbol_handle_and_spanned_helpers() {
    for error in [
        SchemeError::Reader("reader".into()),
        SchemeError::Expand("expand".into()),
        SchemeError::Analyze("analyze".into()),
        SchemeError::Compile("compile".into()),
        SchemeError::Runtime("runtime".into()),
        SchemeError::Wasm("wasm".into()),
    ] {
        assert!(error.to_string().contains("error"));
    }

    let span = Span::new(10, 20).merge(&Span::error(12, 8));
    assert_eq!(span, Span::new(10, 20));

    let mapped = Spanned::new(Sexp::Number(9.0), 3, 4).map(|_| Sexp::Boolean(false));
    assert_eq!(mapped.span, Span::new(3, 4));
    assert!(matches!(mapped.node, Sexp::Boolean(false)));

    let symbol = Symbol::new("alpha");
    assert_eq!(symbol.to_string(), "alpha");

    let handle = Handle::new(17);
    assert_eq!(handle.index(), 17);
}

#[test]
fn test_lcov_sexp_to_source_all_compound_forms() {
    let proper = Sexp::Pair(
        Box::new(sexp_symbol("a")),
        Box::new(Spanned::new(
            Sexp::Pair(
                Box::new(sexp_symbol("b")),
                Box::new(Spanned::new(Sexp::Nil, 3, 4)),
            ),
            2,
            4,
        )),
    );
    let dotted = Sexp::Pair(Box::new(sexp_symbol("a")), Box::new(sexp_symbol("tail")));
    let vector = Sexp::Vector(vec![
        Spanned::new(Sexp::Number(1.0), 0, 1),
        sexp_symbol("x"),
    ]);

    assert_eq!(proper.to_source(), "(a b)");
    assert_eq!(dotted.to_source(), "(a . tail)");
    assert_eq!(vector.to_source(), "#(1 x)");
    assert_eq!(Sexp::Character(' ').to_source(), "#\\space");
    assert_eq!(Sexp::Character('\n').to_source(), "#\\newline");
    assert_eq!(Sexp::Quote(Box::new(sexp_symbol("q"))).to_source(), "'q");
    assert_eq!(
        Sexp::Quasiquote(Box::new(sexp_symbol("q"))).to_source(),
        "`q"
    );
    assert_eq!(Sexp::Unquote(Box::new(sexp_symbol("q"))).to_source(), ",q");
    assert_eq!(
        Sexp::UnquoteSplicing(Box::new(sexp_symbol("q"))).to_source(),
        ",@q"
    );
}

#[test]
fn test_lcov_core_display_variants() {
    let expr = Spanned::new(Core::Number(1.0), 0, 1);
    let displays = vec![
        Core::Nil.to_string(),
        Core::Boolean(true).to_string(),
        Core::Boolean(false).to_string(),
        Core::Character(' ').to_string(),
        Core::Character('\n').to_string(),
        Core::Character('x').to_string(),
        Core::String("hello".into()).to_string(),
        Core::Symbol(Symbol::new("s")).to_string(),
        Core::Var(Symbol::new("v")).to_string(),
        Core::Quote(Box::new(Sexp::Symbol(Symbol::new("q")))).to_string(),
        Core::Begin(vec![expr.clone()]).to_string(),
        Core::If(
            Box::new(expr.clone()),
            Box::new(expr.clone()),
            Some(Box::new(expr.clone())),
        )
        .to_string(),
        Core::Define(Symbol::new("x"), Box::new(expr.clone())).to_string(),
        Core::Set(Symbol::new("x"), Box::new(expr.clone())).to_string(),
        Core::Lambda {
            params: vec![Symbol::new("x")],
            body: vec![expr.clone()],
        }
        .to_string(),
        Core::App(
            Box::new(Spanned::new(Core::Var(Symbol::new("f")), 0, 1)),
            vec![expr.clone()],
        )
        .to_string(),
        Core::SyntaxDef(Symbol::new("m"), Box::new(Sexp::Nil)).to_string(),
        Core::Vector(vec![Spanned::new(Sexp::Number(2.0), 0, 1)]).to_string(),
    ];

    assert!(displays.iter().any(|s| s == "nil"));
    assert!(displays.iter().any(|s| s.contains("lambda")));
    assert!(displays.iter().any(|s| s.contains("syntax-def")));
    assert!(displays.iter().any(|s| s.contains("#(")));
}

#[test]
fn test_lcov_value_display_and_type_helpers() {
    let native = NativeProc::new("native", None, |_| Ok(Value::Nil));
    let closure = Closure::new(2, 7, vec![1, 2, 3]);
    assert_eq!(closure.arity, 2);
    assert_eq!(closure.fn_, 7);
    assert_eq!(native.name, "native");

    let values = vec![
        Value::Nil,
        Value::Bool(true),
        Value::Bool(false),
        Value::Number(3.5),
        Value::Char(' '),
        Value::Char('\n'),
        Value::Char('z'),
        Value::Symbol(Symbol::new("sym")),
        Value::String("a\n\t\r\\\"".into()),
        Value::Pair(1, 2),
        Value::Vector(vec![1, 2]),
        Value::Closure(closure),
        Value::Native(native),
        Value::Uninitialized,
        Value::Error("boom".into()),
    ];

    let displays: Vec<String> = values.iter().map(Value::to_display).collect();
    assert!(displays.iter().any(|s| s == "#\\space"));
    assert!(displays.iter().any(|s| s == "#\\newline"));
    assert!(displays.iter().any(|s| s.contains("<closure arity=2>")));
    assert!(displays.iter().any(|s| s.contains("#<error boom>")));

    assert!(Value::Nil.is_nil());
    assert!(Value::Pair(0, 1).is_pair());
    assert!(Value::Symbol(Symbol::new("x")).is_symbol());
    assert!(Value::String("x".into()).is_string());
    assert!(Value::Number(1.0).is_number());
    assert!(Value::Bool(true).is_bool());
    assert!(Value::Char('x').is_char());
    assert!(Value::Vector(vec![]).is_vector());
    assert!(Value::Closure(Closure::new(0, 0, vec![])).is_closure());
    assert!(Value::Native(NativeProc::new("n", None, |_| Ok(Value::Nil))).is_native());
    assert!(!Value::Bool(false).is_truthy());
    assert_eq!(Value::Number(1.25).as_number(), Some(1.25));
    assert_eq!(
        Value::Symbol(Symbol::new("s"))
            .as_symbol()
            .unwrap()
            .as_str(),
        "s"
    );
    assert_eq!(Value::String("s".into()).as_string().unwrap(), "s");
    assert_eq!(Value::Bool(false).as_bool(), Some(false));
}
