mod test_allocator;

// LCOV-oriented structural tests for parser, AST/value formatting, and bytecode.

use schemewasm::ast::{Core, Sexp, Span, Spanned};
use schemewasm::bytecode::{disassemble, verify, BytecodeFn, Instr, VerifyError};
use schemewasm::reader::{parse, parse_program, Token, Tokenizer};
use schemewasm::value::{Closure, NativeProc, Symbol, Value};

fn sym(name: &str) -> Spanned<Sexp> {
    Spanned::new(Sexp::Symbol(Symbol::new(name)), 0, name.len())
}

#[test]
fn test_lcov_token_sources_and_tokenizer_edges() {
    let tokens = [
        Token::LParen,
        Token::RParen,
        Token::Dot,
        Token::Quote,
        Token::Quasiquote,
        Token::Unquote,
        Token::UnquoteSplicing,
        Token::VectorStart,
        Token::Nil,
        Token::Boolean(true),
        Token::Boolean(false),
        Token::Number(12.5),
        Token::Character('x'),
        Token::String("hi".to_string()),
        Token::Symbol(Symbol::new("alpha")),
    ];
    let rendered: Vec<String> = tokens.iter().map(Token::to_source).collect();
    assert_eq!(rendered[0], "(");
    assert_eq!(rendered[6], ",@");
    assert_eq!(rendered[10], "#f");
    assert_eq!(rendered[14], "alpha");

    let mut tokenizer = Tokenizer::new(" ; skip me\n#\\tab #\\return ,@x");
    assert_eq!(
        tokenizer.next_token().unwrap().unwrap(),
        Token::Character('\t')
    );
    assert_eq!(
        tokenizer.next_token().unwrap().unwrap(),
        Token::Character('\r')
    );
    assert_eq!(
        tokenizer.next_token().unwrap().unwrap(),
        Token::UnquoteSplicing
    );
    assert_eq!(
        tokenizer.next_token().unwrap().unwrap(),
        Token::Symbol(Symbol::new("x"))
    );
    assert!(tokenizer.next_token().is_none());
}

#[test]
fn test_lcov_parse_program_vectors_dotted_pairs_and_errors() {
    let program = parse_program("(define x 1) #(1 2) `(,x ,@xs)").unwrap();
    assert_eq!(program.forms.len(), 3);
    assert!(matches!(program.forms[1].node, Sexp::Vector(_)));

    assert!(matches!(parse("(a . b)").unwrap().node, Sexp::Pair(_, _)));
    assert!(parse("#(1 . 2)").unwrap_err().contains("dot"));
    assert!(parse("(a . b c)").unwrap_err().contains("dotted pair"));
    assert!(parse(".").unwrap_err().contains("unexpected"));
    assert!(parse("#").unwrap_err().contains("incomplete # syntax"));
}

#[test]
fn test_lcov_sexp_to_source_and_spanned_map_paths() {
    let dotted = Sexp::Pair(Box::new(sym("a")), Box::new(sym("b")));
    let vector = Sexp::Vector(vec![Spanned::new(Sexp::Number(1.0), 0, 1), sym("x")]);
    let quoted = Sexp::Quote(Box::new(sym("q")));
    let quasiquoted = Sexp::Quasiquote(Box::new(Spanned::new(vector.clone(), 0, 5)));
    let unquoted = Sexp::Unquote(Box::new(sym("u")));
    let splicing = Sexp::UnquoteSplicing(Box::new(sym("rest")));

    assert_eq!(dotted.to_source(), "(a . b)");
    assert_eq!(vector.to_source(), "#(1 x)");
    assert_eq!(quoted.to_source(), "'q");
    assert_eq!(quasiquoted.to_source(), "`#(1 x)");
    assert_eq!(unquoted.to_source(), ",u");
    assert_eq!(splicing.to_source(), ",@rest");

    let mapped = Spanned::new(Sexp::Number(1.0), 10, 11).map(|_| Core::Boolean(true));
    assert_eq!(mapped.span, Span::new(10, 11));
    assert!(matches!(mapped.node, Core::Boolean(true)));
}

#[test]
fn test_lcov_core_display_all_structural_variants() {
    let body = Spanned::new(Core::Number(1.0), 0, 1);
    let variants = vec![
        Core::Nil,
        Core::Boolean(true),
        Core::Boolean(false),
        Core::Number(42.0),
        Core::Character(' '),
        Core::Character('\n'),
        Core::Character('z'),
        Core::String("s".to_string()),
        Core::Symbol(Symbol::new("lit")),
        Core::Var(Symbol::new("v")),
        Core::Quote(Box::new(Sexp::Symbol(Symbol::new("q")))),
        Core::Begin(vec![body.clone()]),
        Core::If(
            Box::new(body.clone()),
            Box::new(body.clone()),
            Some(Box::new(body.clone())),
        ),
        Core::Define(Symbol::new("x"), Box::new(body.clone())),
        Core::Set(Symbol::new("x"), Box::new(body.clone())),
        Core::Lambda {
            params: vec![Symbol::new("x"), Symbol::new("y")],
            body: vec![body.clone()],
        },
        Core::App(
            Box::new(Spanned::new(Core::Var(Symbol::new("f")), 0, 1)),
            vec![body.clone()],
        ),
        Core::SyntaxDef(Symbol::new("m"), Box::new(Sexp::Nil)),
        Core::Vector(vec![Spanned::new(Sexp::Number(1.0), 0, 1)]),
    ];

    let rendered = variants
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(" | ");
    assert!(rendered.contains("nil"));
    assert!(rendered.contains("#\\space"));
    assert!(rendered.contains("#\\newline"));
    assert!(rendered.contains("lambda"));
    assert!(rendered.contains("syntax-def"));
}

#[test]
fn test_lcov_value_display_type_helpers_and_error_variants() {
    let native = NativeProc::new("id", Some(1), |args| Ok(args[0].clone()));
    let closure = Closure::new(2, BytecodeFn::new(2), vec![Value::Number(1.0)]);
    let values = vec![
        Value::Nil,
        Value::Bool(true),
        Value::Bool(false),
        Value::Number(0.0),
        Value::Char(' '),
        Value::Char('\n'),
        Value::String("a\n\t\r\\\"".to_string()),
        Value::Symbol(Symbol::new("sym")),
        Value::Pair(0, 1),
        Value::Vector(vec![0, 1]),
        Value::Closure(closure),
        Value::Native(native),
        Value::Uninitialized,
        Value::Error("boom".to_string()),
    ];

    let displays: Vec<String> = values.iter().map(Value::to_display).collect();
    assert!(displays.iter().any(|s| s.contains("\\n")));
    assert!(displays.iter().any(|s| s == "#<pair>"));
    assert!(displays.iter().any(|s| s.contains("error: boom")));

    assert!(Value::Vector(vec![]).is_vector());
    assert!(Value::Closure(Closure::new(0, BytecodeFn::new(0), vec![])).is_closure());
    assert!(Value::Native(NativeProc::new("n", None, |_| Ok(Value::Nil))).is_native());
    assert!(!Value::Bool(false).is_truthy());
    assert_eq!(Value::Number(7.0).as_number(), Some(7.0));
    assert_eq!(Value::Bool(true).as_bool(), Some(true));
}

#[test]
fn test_lcov_bytecode_new_feature_stack_effects_and_display() {
    let cases = [
        (Instr::Length, 1, 1, "Length"),
        (Instr::Reverse, 1, 1, "Reverse"),
        (Instr::Append(3), 3, 1, "Append 3"),
        (Instr::Apply(4), 4, 1, "Apply 4"),
        (Instr::Map(2), 3, 1, "Map 2"),
        (Instr::OutputDisplay, 1, 1, "OutputDisplay"),
        (Instr::OutputWrite, 1, 1, "OutputWrite"),
    ];

    for (instr, slots, produced, display) in cases {
        assert_eq!(instr.stackSlots(), slots, "{instr:?} slots");
        assert_eq!(instr.stackProduced(), produced, "{instr:?} produced");
        assert_eq!(instr.to_string(), display);
    }
}

#[test]
fn test_lcov_bytecode_verify_and_disassemble_paths() {
    let mut valid = BytecodeFn::new(0);
    valid.setNumLocals(2);
    valid.addConst(0);
    valid.addInstr(Instr::Const(0));
    valid.addInstr(Instr::Length);
    valid.addInstr(Instr::Return);
    assert!(verify(&valid).is_ok());

    let listing = disassemble(&valid);
    assert!(listing.contains("arity=0"));
    assert!(listing.contains("Length"));

    let mut missing_return = BytecodeFn::new(0);
    missing_return.addInstr(Instr::Nil);
    assert!(matches!(
        verify(&missing_return),
        Err(VerifyError::MissingReturn { .. })
    ));

    let mut unreachable = BytecodeFn::new(0);
    unreachable.addInstr(Instr::Halt);
    unreachable.addInstr(Instr::Nil);
    assert!(matches!(
        verify(&unreachable),
        Err(VerifyError::UnreachableAfterHalt { at: 1 })
    ));

    let mut invalid_const = BytecodeFn::new(0);
    invalid_const.addInstr(Instr::Const(7));
    invalid_const.addInstr(Instr::Return);
    assert!(matches!(
        verify(&invalid_const),
        Err(VerifyError::InvalidConstantIndex {
            at: 0,
            index: 7,
            ..
        })
    ));

    for err in [
        VerifyError::StackOverflow {
            at: 1,
            needed: 0,
            had: 2048,
        },
        VerifyError::JumpNotAligned { at: 2, target: 3 },
        VerifyError::CallArityTooHigh {
            at: 4,
            arity: 255,
            max_locals: 8,
        },
    ] {
        assert!(!err.to_string().is_empty());
    }
}
