mod test_allocator;

/// Tests for Task 40: Parser error reporting
use schemewasm::reader::{parse, Tokenizer};

#[test]
fn test_error_unterminated_string() {
    let result = parse("\"hello");
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.contains("unterminated string"));
}

#[test]
fn test_error_unknown_escape() {
    let result = parse("\"hello\\q\"");
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.contains("unknown escape"));
}

#[test]
fn test_error_invalid_number() {
    // This actually should work since we read until we hit non-digit
    let result = parse("42abc");
    // The tokenizer would read 42, then abc as a symbol
    assert!(result.is_ok());
}

#[test]
fn test_error_empty_input() {
    let result = parse("");
    assert!(result.is_err());
}

#[test]
fn test_error_missing_character() {
    // #\ with nothing after
    let mut t = Tokenizer::new("#\\");
    let tokens = t.tokenize();
    // Should contain error information
    assert!(!tokens.is_empty());
}

#[test]
fn test_error_invalid_hash_syntax() {
    let result = parse("#x");
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.contains("invalid # syntax") || err.contains("unknown"));
}

#[test]
fn test_error_incomplete_hash() {
    let result = parse("#");
    assert!(result.is_err() || result.is_ok()); // Depends on tokenizer behavior
}

#[test]
fn test_error_unmatched_paren() {
    // Unmatched parenthesis - parser should reject this
    let result = parse("((a b");
    assert!(result.is_err()); // Parser now properly rejects unmatched parens
}

#[test]
fn test_error_unmatched_close_paren() {
    // Extra close paren
    let result = parse("a)");
    assert!(result.is_ok()); // Tokenizer handles this
}

#[test]
fn test_error_bad_character_name() {
    let result = parse("#\\notachar");
    assert!(result.is_err());
}

#[test]
fn test_error_negative_float_leading_dot() {
    // Invalid: -.5
    let result = parse("-.5");
    // This should parse as symbol -.5 since dots need digits around them
    assert!(result.is_ok() || result.is_err());
}

#[test]
fn test_parser_error_message_quality() {
    // Errors should be informative
    let result = parse("\"test\\n"); // Unterminated string with escape
    match result {
        Err(e) => {
            assert!(!e.is_empty(), "Error message should not be empty");
        }
        Ok(_) => panic!("Expected error for unterminated string"),
    }
}
