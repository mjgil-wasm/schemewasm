mod test_allocator;

use schemewasm::reader::{parse, Token, Tokenizer};
/// Tests for Tasks 34-38: Dotted pairs and quote shorthand parsing
use schemewasm::value::Symbol;

#[test]
fn test_parse_dotted_pair_syntax() {
    // Tokenize a dotted pair
    let mut t = Tokenizer::new("(a . b)");
    let tokens = t.tokenize();
    // Should be: LParen, Symbol(a), Dot, Symbol(b), RParen
    assert_eq!(tokens.len(), 5);
    assert_eq!(tokens[0].token, Token::LParen);
    assert_eq!(tokens[1].token, Token::Symbol(Symbol::new("a")));
    assert_eq!(tokens[2].token, Token::Dot);
    assert_eq!(tokens[3].token, Token::Symbol(Symbol::new("b")));
    assert_eq!(tokens[4].token, Token::RParen);
}

#[test]
fn test_parse_dotted_pair_result() {
    let result = parse("(a . b)");
    assert!(result.is_ok());
    // Result is a Pair placeholder - actual dotted structure needs heap
}

#[test]
fn test_parse_quote_shorthand() {
    // 'x should produce (quote x)
    let mut t = Tokenizer::new("'x");
    let tokens = t.tokenize();
    // Should be: Quote, Symbol(x)
    assert_eq!(tokens.len(), 2);
    assert_eq!(tokens[0].token, Token::Quote);
    assert_eq!(tokens[1].token, Token::Symbol(Symbol::new("x")));
}

#[test]
fn test_parse_quasiquote() {
    // `x should produce (quasiquote x)
    let mut t = Tokenizer::new("`x");
    let tokens = t.tokenize();
    assert_eq!(tokens.len(), 2);
    assert_eq!(tokens[0].token, Token::Quasiquote);
    assert_eq!(tokens[1].token, Token::Symbol(Symbol::new("x")));
}

#[test]
fn test_parse_unquote() {
    // ,x should produce (unquote x)
    let mut t = Tokenizer::new(",x");
    let tokens = t.tokenize();
    assert_eq!(tokens.len(), 2);
    assert_eq!(tokens[0].token, Token::Unquote);
    assert_eq!(tokens[1].token, Token::Symbol(Symbol::new("x")));
}

#[test]
fn test_parse_unquote_splicing() {
    // ,@x should produce (unquote-splicing x)
    let mut t = Tokenizer::new(",@x");
    let tokens = t.tokenize();
    assert_eq!(tokens.len(), 2);
    assert_eq!(tokens[0].token, Token::UnquoteSplicing);
    assert_eq!(tokens[1].token, Token::Symbol(Symbol::new("x")));
}

#[test]
fn test_parse_quoted_list() {
    // '(a b c) should produce (quote (a b c))
    let mut t = Tokenizer::new("'(a b c)");
    let tokens = t.tokenize();
    // Should be: Quote, LParen, Symbol(a), Symbol(b), Symbol(c), RParen
    assert_eq!(tokens.len(), 6);
    assert_eq!(tokens[0].token, Token::Quote);
    assert_eq!(tokens[1].token, Token::LParen);
}

#[test]
fn test_parse_nested_quasiquote() {
    // ``(a ,b) should tokenize correctly
    let mut t = Tokenizer::new("``(a ,b)");
    let tokens = t.tokenize();
    assert!(!tokens.is_empty());
    // Check that we have Quasiquote tokens
    assert!(tokens.iter().any(|t| matches!(t.token, Token::Quasiquote)));
}

#[test]
fn test_parse_quote_standalone() {
    // ' alone followed by something
    let result = parse("'foo");
    assert!(result.is_ok());
}

#[test]
fn test_parse_quasiquote_standalone() {
    let result = parse("`bar");
    assert!(result.is_ok());
}

#[test]
fn test_token_source_representation() {
    // Test Token::to_source for all quote-related tokens
    assert_eq!(Token::Quote.to_source(), "'");
    assert_eq!(Token::Quasiquote.to_source(), "`");
    assert_eq!(Token::Unquote.to_source(), ",");
    assert_eq!(Token::UnquoteSplicing.to_source(), ",@");
}

#[test]
fn test_complex_quoted_expression() {
    // Test a complex nested expression
    let result = parse("'(a . b)");
    assert!(result.is_ok());

    let result2 = parse("`(x ,y ,@z)");
    assert!(result2.is_ok());
}

// ============================================================================
// Task 45: AST-to-runtime data conversion boundary tests
// ============================================================================

use schemewasm::analyze::{AnalyzedKind, Analyzer};
use schemewasm::expand::Expander;
use schemewasm::value::Value;

#[test]
fn test_quote_literal_becomes_literal() {
    // '(quote 42) expands to Quote(Pair(Symbol("quote"), Pair(Number(42), Nil)))
    // which is a list structure requiring pair allocation, so it stays as Quote
    // not Literal. To test literal conversion, we use the direct quote shorthand.
    let parsed = parse("'42").unwrap();
    let mut expander = Expander::new();
    let expanded = expander.expand(&parsed).unwrap();
    let mut analyzer = Analyzer::new();
    let analyzed = analyzer.analyze(&expanded).unwrap();

    // '42 should convert to Literal(Number(42)) since 42 is a simple literal
    match analyzed.kind {
        AnalyzedKind::Literal(value) => {
            assert_eq!(value, Value::Number(42.0));
        }
        other => panic!("expected Literal for quoted number, got {:?}", other),
    }
}

#[test]
fn test_quote_symbol_becomes_literal() {
    // 'foo should convert to Literal(Symbol("foo")) at analysis phase
    let parsed = parse("'foo").unwrap();
    let mut expander = Expander::new();
    let expanded = expander.expand(&parsed).unwrap();
    let mut analyzer = Analyzer::new();
    let analyzed = analyzer.analyze(&expanded).unwrap();

    match analyzed.kind {
        AnalyzedKind::Literal(value) => {
            assert!(matches!(value, Value::Symbol(_)));
        }
        other => panic!("expected Literal for quoted symbol, got {:?}", other),
    }
}

#[test]
fn test_quote_list_becomes_quote_for_pair_allocation() {
    // '(1 2 3) should become Quote(Sexp) at analysis phase
    // since lists need runtime pair allocation, not simple Value conversion
    let parsed = parse("'(1 2 3)").unwrap();
    let mut expander = Expander::new();
    let expanded = expander.expand(&parsed).unwrap();
    let mut analyzer = Analyzer::new();
    let analyzed = analyzer.analyze(&expanded).unwrap();

    match analyzed.kind {
        AnalyzedKind::Quote(_) => {
            // Correctly kept as Quote for runtime pair allocation
        }
        other => panic!(
            "expected Quote for quoted list (needs pair allocation), got {:?}",
            other
        ),
    }
}

#[test]
fn test_quote_string_becomes_literal() {
    // '"hello" should convert to Literal(String) at analysis phase
    let parsed = parse("'\"hello\"").unwrap();
    let mut expander = Expander::new();
    let expanded = expander.expand(&parsed).unwrap();
    let mut analyzer = Analyzer::new();
    let analyzed = analyzer.analyze(&expanded).unwrap();

    match analyzed.kind {
        AnalyzedKind::Literal(value) => {
            assert!(matches!(value, Value::String(_)));
        }
        other => panic!("expected Literal for quoted string, got {:?}", other),
    }
}

#[test]
fn test_quote_nil_becomes_literal() {
    // '() should convert to Literal(Nil) at analysis phase
    let parsed = parse("'()").unwrap();
    let mut expander = Expander::new();
    let expanded = expander.expand(&parsed).unwrap();
    let mut analyzer = Analyzer::new();
    let analyzed = analyzer.analyze(&expanded).unwrap();

    match analyzed.kind {
        AnalyzedKind::Literal(value) => {
            assert_eq!(value, Value::Nil);
        }
        other => panic!("expected Literal for quoted nil, got {:?}", other),
    }
}
