mod test_allocator;

/// Parser API Tests (Task 21)
///
/// Tests that the parser returns Spanned<Sexp> not Value placeholders.
use schemewasm::ast::Sexp;
use schemewasm::reader::parse;

#[test]
fn test_parse_returns_spanned_sexp() {
    let result = parse("42");
    assert!(result.is_ok());
    let spanned = result.unwrap();
    assert!(matches!(spanned.node, Sexp::Number(_)));
}

#[test]
fn test_parse_simple_number() {
    let result = parse("123");
    assert!(result.is_ok());
    match result.unwrap().node {
        Sexp::Number(n) => assert_eq!(n, 123.0),
        _ => panic!("expected Number"),
    }
}

#[test]
fn test_parse_boolean_true() {
    let result = parse("#t");
    assert!(result.is_ok());
    match result.unwrap().node {
        Sexp::Boolean(true) => {}
        _ => panic!("expected Boolean(true)"),
    }
}

#[test]
fn test_parse_boolean_false() {
    let result = parse("#f");
    assert!(result.is_ok());
    match result.unwrap().node {
        Sexp::Boolean(false) => {}
        _ => panic!("expected Boolean(false)"),
    }
}

#[test]
fn test_parse_symbol() {
    let result = parse("hello");
    assert!(result.is_ok());
    match result.unwrap().node {
        Sexp::Symbol(s) => assert_eq!(s.as_str(), "hello"),
        _ => panic!("expected Symbol"),
    }
}

#[test]
fn test_parse_string() {
    let result = parse("\"hello\"");
    assert!(result.is_ok());
    match result.unwrap().node {
        Sexp::String(s) => assert_eq!(s, "hello"),
        _ => panic!("expected String"),
    }
}

#[test]
fn test_parse_character() {
    let result = parse("#\\a");
    assert!(result.is_ok());
    match result.unwrap().node {
        Sexp::Character('a') => {}
        _ => panic!("expected Character('a')"),
    }
}

#[test]
fn test_parse_empty_list() {
    let result = parse("()");
    assert!(result.is_ok());
    match result.unwrap().node {
        Sexp::Nil => {}
        _ => panic!("expected Nil"),
    }
}

#[test]
fn test_parse_proper_list() {
    let result = parse("(a b c)");
    assert!(result.is_ok());
    match result.unwrap().node {
        Sexp::Pair(car, cdr) => {
            match car.node {
                Sexp::Symbol(s) => assert_eq!(s.as_str(), "a"),
                _ => panic!("expected first element to be symbol 'a'"),
            }
            // cdr should be a pair (b c)
            match cdr.node {
                Sexp::Pair(_, _) => {}
                _ => panic!("expected cdr to be a pair"),
            }
        }
        _ => panic!("expected Pair"),
    }
}

#[test]
fn test_parse_nested_list() {
    let result = parse("(a (b c) d)");
    assert!(result.is_ok());
    match result.unwrap().node {
        Sexp::Pair(car, cdr) => {
            match car.node {
                Sexp::Symbol(s) => assert_eq!(s.as_str(), "a"),
                _ => panic!("expected 'a'"),
            }
            // cdr should be ((b c) d)
            match cdr.node {
                Sexp::Pair(inner, cdr2) => {
                    match inner.node {
                        Sexp::Pair(_, _) => {} // (b c)
                        _ => panic!("expected inner pair (b c)"),
                    }
                    match cdr2.node {
                        Sexp::Pair(car2, _) => match car2.node {
                            Sexp::Symbol(s) => assert_eq!(s.as_str(), "d"),
                            _ => panic!("expected 'd'"),
                        },
                        _ => panic!("expected d as last element"),
                    }
                }
                _ => panic!("expected nested structure"),
            }
        }
        _ => panic!("expected top-level Pair"),
    }
}

#[test]
fn test_parse_dotted_pair() {
    let result = parse("(a . b)");
    assert!(result.is_ok());
    match result.unwrap().node {
        Sexp::Pair(car, cdr) => {
            match car.node {
                Sexp::Symbol(s) => assert_eq!(s.as_str(), "a"),
                _ => panic!("expected 'a'"),
            }
            match cdr.node {
                Sexp::Symbol(s) => assert_eq!(s.as_str(), "b"),
                _ => panic!("expected 'b' in cdr"),
            }
        }
        _ => panic!("expected Pair"),
    }
}

#[test]
fn test_parse_quote_shorthand() {
    let result = parse("'x");
    assert!(result.is_ok());
    match result.unwrap().node {
        Sexp::Quote(inner) => match inner.node {
            Sexp::Symbol(s) => assert_eq!(s.as_str(), "x"),
            _ => panic!("expected quoted symbol 'x'"),
        },
        _ => panic!("expected Quote"),
    }
}

#[test]
fn test_parse_quasiquote_shorthand() {
    let result = parse("`x");
    assert!(result.is_ok());
    match result.unwrap().node {
        Sexp::Quasiquote(inner) => match inner.node {
            Sexp::Symbol(s) => assert_eq!(s.as_str(), "x"),
            _ => panic!("expected quasiquoted symbol 'x'"),
        },
        _ => panic!("expected Quasiquote"),
    }
}

#[test]
fn test_parse_unquote_shorthand() {
    let result = parse(",x");
    assert!(result.is_ok());
    match result.unwrap().node {
        Sexp::Unquote(inner) => match inner.node {
            Sexp::Symbol(s) => assert_eq!(s.as_str(), "x"),
            _ => panic!("expected unquoted symbol 'x'"),
        },
        _ => panic!("expected Unquote"),
    }
}

#[test]
fn test_parse_vector() {
    let result = parse("#(1 2 3)");
    assert!(result.is_ok());
    match result.unwrap().node {
        Sexp::Vector(elements) => {
            assert_eq!(elements.len(), 3);
        }
        _ => panic!("expected Vector"),
    }
}

#[test]
fn test_parse_multi_form() {
    // Multi-form programs are handled at a higher level
    // Single parse returns first form
    let result = parse("42");
    assert!(result.is_ok());
    match result.unwrap().node {
        Sexp::Number(n) => assert_eq!(n, 42.0),
        _ => panic!("expected Number"),
    }
}

#[test]
fn test_parse_with_whitespace() {
    let result = parse("  42  ");
    assert!(result.is_ok());
    match result.unwrap().node {
        Sexp::Number(n) => assert_eq!(n, 42.0),
        _ => panic!("expected Number"),
    }
}

#[test]
fn test_parse_with_comments() {
    let result = parse("42 ; comment");
    assert!(result.is_ok());
    match result.unwrap().node {
        Sexp::Number(n) => assert_eq!(n, 42.0),
        _ => panic!("expected Number"),
    }
}

#[test]
fn test_parse_error_unmatched_paren() {
    let result = parse("(()");
    assert!(result.is_err());
}

#[test]
fn test_parse_error_empty() {
    let result = parse("");
    assert!(result.is_err());
}

#[test]
fn test_parse_negative_number() {
    let result = parse("-17");
    assert!(result.is_ok());
    match result.unwrap().node {
        Sexp::Number(n) => assert_eq!(n, -17.0),
        _ => panic!("expected Number(-17)"),
    }
}

#[test]
#[allow(clippy::approx_constant)]
fn test_parse_float() {
    let result = parse("3.14159");
    assert!(result.is_ok());
    match result.unwrap().node {
        Sexp::Number(n) => assert_eq!(n, 3.14159),
        _ => panic!("expected Number(3.14159)"),
    }
}

// ============================================================================
// Multi-form Program Parser Tests (Task 35)
// ============================================================================

use schemewasm::reader::parse_program;

#[test]
fn test_parse_program_single_form() {
    let result = parse_program("42");
    assert!(result.is_ok());
    let program = result.unwrap();
    assert_eq!(program.forms.len(), 1);
    match program.forms[0].node {
        Sexp::Number(n) => assert_eq!(n, 42.0),
        _ => panic!("expected Number"),
    }
}

#[test]
fn test_parse_program_two_forms() {
    let result = parse_program("42 43");
    assert!(result.is_ok());
    let program = result.unwrap();
    assert_eq!(program.forms.len(), 2);
    match program.forms[0].node {
        Sexp::Number(n) => assert_eq!(n, 42.0),
        _ => panic!("expected first form to be Number"),
    }
    match program.forms[1].node {
        Sexp::Number(n) => assert_eq!(n, 43.0),
        _ => panic!("expected second form to be Number"),
    }
}

#[test]
fn test_parse_program_three_forms() {
    let result = parse_program("(+ 1 2) (* 3 4) (define x 5)");
    assert!(result.is_ok());
    let program = result.unwrap();
    assert_eq!(program.forms.len(), 3);
}

#[test]
fn test_parse_program_with_whitespace_between_forms() {
    let result = parse_program("42\n\n43");
    assert!(result.is_ok());
    let program = result.unwrap();
    assert_eq!(program.forms.len(), 2);
}

#[test]
fn test_parse_program_empty_error() {
    let result = parse_program("");
    assert!(result.is_err());
}

#[test]
fn test_parse_program_single_list() {
    let result = parse_program("(a b c)");
    assert!(result.is_ok());
    let program = result.unwrap();
    assert_eq!(program.forms.len(), 1);
}

#[test]
fn test_parse_program_mixed_forms() {
    let result = parse_program("42 '(a b) #(1 2 3)");
    assert!(result.is_ok());
    let program = result.unwrap();
    assert_eq!(program.forms.len(), 3);
}
