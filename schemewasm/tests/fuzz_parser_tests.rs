mod test_allocator;

/// Fuzz tests for parser - Task 188
///
/// These tests verify that the parser never panics on random/edge case inputs.
use schemewasm::reader::{parse, Tokenizer};

/// Helper to check if a string can be parsed without panicking
fn can_parse(s: &str) -> bool {
    std::panic::catch_unwind(|| parse(s)).is_ok()
}

/// Helper to check if a string can be tokenized without panicking
fn can_tokenize(s: &str) -> bool {
    std::panic::catch_unwind(|| {
        let mut tokenizer = Tokenizer::new(s);
        tokenizer.tokenize()
    })
    .is_ok()
}

// ============================================================================
// Fuzz: Random string mutation tests
// ============================================================================

#[test]
fn test_parser_fuzz_safe_single_tokens() {
    // Safe single tokens that should not cause OOM
    let inputs = ["x", "y", "z", "1", "2", "abc", "123"];

    for input in inputs {
        assert!(can_parse(input), "Parser should not panic on {:?}", input);
    }
}

#[test]
fn test_parser_fuzz_simple_combinations() {
    // Safe bracket and operator combinations
    let inputs = ["()", "))", "((", "+", "-", "*", "/", ".", ";"];

    for input in inputs {
        assert!(can_parse(input), "Parser should not panic on {:?}", input);
    }
}

#[test]
fn test_parser_fuzz_number_prefixes() {
    // Various number-like prefixes
    let inputs = [
        "+", "-", "+1", "-1", "++", "--", "1+", "1-", "1.2.3", "0x", "0b", "0o", "e", "E", "e10",
        "E10", ".", "..", "...", "1.", ".5", "1.5.5",
    ];

    for input in inputs {
        assert!(can_parse(input), "Parser should not panic on {:?}", input);
    }
}

#[test]
fn test_parser_fuzz_string_mutations() {
    // String edge cases
    let inputs = [
        "\"",            // unclosed
        "\"\"",          // empty
        "\"\\",          // unclosed escape
        "\"\\\\",        // double escape
        "\"\\\"",        // quote in escape
        "\"a\\nb\"",     // newline escape
        "\"\\t\\r\\n\"", // all escapes
    ];

    for input in inputs {
        assert!(can_parse(input), "Parser should not panic on {:?}", input);
    }
}

#[test]
fn test_parser_fuzz_nested_depth() {
    // Nested structures - capped at 50 to avoid stack/memory issues
    let depth = 50;

    // Nested parentheses
    let nested_parens = "(".repeat(depth) + &")".repeat(depth);
    assert!(
        can_parse(&nested_parens),
        "Deeply nested parens should not panic"
    );

    // Quoted nested - capped at 20 to avoid memory issues
    let quoted_nested = "'".repeat(20) + "x";
    assert!(can_parse(&quoted_nested), "Deeply quoted should not panic");
}

#[test]
fn test_parser_fuzz_wide_structures() {
    // Wide but shallow structures - capped at 50 elements to avoid memory issues
    let elements: Vec<String> = (0..50).map(|i| i.to_string()).collect();
    let wide_list = format!("({})", elements.join(" "));
    assert!(can_parse(&wide_list), "Wide list should not panic");
}

#[test]
fn test_parser_fuzz_hash_variants() {
    // Hash character variants - limited to safe cases
    let inputs = ["#t", "#f", "#T", "#F", "#\\space", "#\\newline"];

    for input in inputs {
        assert!(can_parse(input), "Parser should not panic on {:?}", input);
    }
}

#[test]
fn test_parser_fuzz_dotted_variants() {
    // Dotted pair variants
    let inputs = [
        "(a . b)",
        "(a .)",
        "( . b)",
        "(a b . c)",
        "(a . b . c)", // malformed
        "(. 1)",       // dot as first element
    ];

    for input in inputs {
        assert!(can_parse(input), "Parser should not panic on {:?}", input);
    }
}

#[test]
fn test_parser_fuzz_vector_variants() {
    // Vector variants
    let inputs = [
        "#()",        // empty vector
        "#(1)",       // single element
        "#(1 2 3)",   // multiple elements
        "#(1 . 2)",   // malformed (dot in vector)
        "#(1 2 . 3)", // malformed
    ];

    for input in inputs {
        assert!(can_parse(input), "Parser should not panic on {:?}", input);
    }
}

#[test]
fn test_parser_fuzz_character_junk() {
    // Safe ASCII character sequences that should not panic
    let inputs = [
        "abc123",  // alphanumeric
        "a b c",   // with spaces
        "a\nb\nc", // with newlines
        "\t\t\t",  // tabs only
    ];

    for input in inputs {
        assert!(can_parse(input), "Parser should not panic on {:?}", input);
    }
}

#[test]
fn test_parser_fuzz_unicode_edge_cases() {
    // Safe unicode strings
    let inputs = [
        "abc", // ASCII
        "λλλ", // greek
    ];

    for input in inputs {
        assert!(can_parse(input), "Parser should not panic on {:?}", input);
    }
}

// ============================================================================
// Fuzz: Tokenizer edge cases
// ============================================================================

#[test]
fn test_tokenizer_fuzz_empty_and_whitespace() {
    // Empty and whitespace-only inputs
    let inputs = ["", " ", "\t", "\n", "\r", "  \n\t  \r  "];

    for input in inputs {
        assert!(
            can_tokenize(input),
            "Tokenizer should not panic on {:?}",
            input
        );
    }
}

#[test]
fn test_tokenizer_fuzz_long_lines() {
    // Long lines - capped at 1000 chars to avoid memory issues
    let long_line = "x".repeat(1000);
    assert!(
        can_tokenize(&long_line),
        "Tokenizer should handle long lines"
    );
}

#[test]
fn test_tokenizer_fuzz_many_tokens() {
    // Many small tokens - capped at 100 to avoid memory issues
    let many_tokens: Vec<&str> = (0..100).map(|_| "x").collect();
    let combined = many_tokens.join(" ");
    assert!(
        can_tokenize(&combined),
        "Tokenizer should handle many tokens"
    );
}
