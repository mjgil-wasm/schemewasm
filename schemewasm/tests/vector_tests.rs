mod test_allocator;

use schemewasm::reader::{parse, Token, Tokenizer};
/// Tests for Task 39: Vector literal parsing
use schemewasm::value::Symbol;

#[test]
fn test_tokenize_vector_literal() {
    // Tokenize a vector
    let mut t = Tokenizer::new("#(a b c)");
    let tokens = t.tokenize();
    // Should be: VectorStart, Symbol(a), Symbol(b), Symbol(c), RParen
    // Note: VectorStart marker distinguishes from regular list
    assert!(tokens.len() >= 5);
    assert_eq!(tokens[0].token, Token::VectorStart);
    assert_eq!(tokens[1].token, Token::Symbol(Symbol::new("a")));
    assert_eq!(tokens[2].token, Token::Symbol(Symbol::new("b")));
    assert_eq!(tokens[3].token, Token::Symbol(Symbol::new("c")));
}

#[test]
fn test_tokenize_empty_vector() {
    let mut t = Tokenizer::new("#()");
    let tokens = t.tokenize();
    // VectorStart, RParen
    assert_eq!(tokens.len(), 2);
    assert_eq!(tokens[0].token, Token::VectorStart);
    assert_eq!(tokens[1].token, Token::RParen);
}

#[test]
fn test_tokenize_vector_with_numbers() {
    let mut t = Tokenizer::new("#(1 2 3)");
    let tokens = t.tokenize();
    assert_eq!(tokens.len(), 5);
    assert_eq!(tokens[0].token, Token::VectorStart);
    assert_eq!(tokens[1].token, Token::Number(1.0));
    assert_eq!(tokens[2].token, Token::Number(2.0));
    assert_eq!(tokens[3].token, Token::Number(3.0));
}

#[test]
fn test_tokenize_nested_vector() {
    let mut t = Tokenizer::new("#(a #(1 2) b)");
    let tokens = t.tokenize();
    // VectorStart, Symbol(a), VectorStart, Number(1), Number(2), RParen, Symbol(b), RParen
    assert!(tokens.len() >= 7);
    assert_eq!(tokens[0].token, Token::VectorStart);
}

#[test]
fn test_parse_vector_placeholder() {
    // For now, vectors parse to a placeholder
    let result = parse("#(a b c)");
    assert!(result.is_ok());
}

#[test]
fn test_parse_empty_vector() {
    let result = parse("#()");
    assert!(result.is_ok());
}

#[test]
fn test_token_source_vector() {
    // Vector token should have a source representation
    let mut t = Tokenizer::new("#(a)");
    let tokens = t.tokenize();
    assert_eq!(tokens[0].token.to_source(), "#(");
}
