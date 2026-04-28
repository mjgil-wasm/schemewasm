use schemewasm_reader::{
    parse, parse_program, parse_program_tokens, parse_tokens, SpannedToken, Token, Tokenizer,
};
use schemewasm_reader::{Sexp, Symbol};

#[test]
fn test_lcov_token_to_source_and_spans() {
    let token = SpannedToken::new(Token::String("hello".into()), 4, 11);
    assert_eq!(token.span.start, 4);
    assert_eq!(token.span.end, 11);
    assert_eq!(token.token.to_source(), "\"hello\"");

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
        Token::Number(-3.5),
        Token::Character('x'),
        Token::Symbol(Symbol::new("name")),
    ];
    assert_eq!(tokens[0].to_source(), "(");
    assert_eq!(tokens[6].to_source(), ",@");
    assert_eq!(tokens[11].to_source(), "-3.5");
    assert_eq!(tokens[13].to_source(), "name");
}

#[test]
fn test_lcov_tokenizer_comments_strings_characters_and_errors() {
    let mut tokenizer =
        Tokenizer::new("; skipped\n#\\space #\\newline #\\tab #\\return \"a\\n\\t\\r\\\\\\\"\"");
    assert_eq!(
        tokenizer.next_token().unwrap().unwrap(),
        Token::Character(' ')
    );
    assert_eq!(
        tokenizer.next_token().unwrap().unwrap(),
        Token::Character('\n')
    );
    assert_eq!(
        tokenizer.next_token().unwrap().unwrap(),
        Token::Character('\t')
    );
    assert_eq!(
        tokenizer.next_token().unwrap().unwrap(),
        Token::Character('\r')
    );
    match tokenizer.next_token().unwrap().unwrap() {
        Token::String(s) => assert_eq!(s, "a\n\t\r\\\""),
        other => panic!("expected string, got {other:?}"),
    }

    assert!(Tokenizer::new("#")
        .next_token()
        .unwrap()
        .unwrap_err()
        .contains("incomplete"));
    assert!(Tokenizer::new("#x")
        .next_token()
        .unwrap()
        .unwrap_err()
        .contains("invalid #"));
    assert!(Tokenizer::new("#\\bogus")
        .next_token()
        .unwrap()
        .unwrap_err()
        .contains("unknown character"));
    assert!(Tokenizer::new("\"bad\\q\"")
        .next_token()
        .unwrap()
        .unwrap_err()
        .contains("unknown escape"));
}

#[test]
fn test_lcov_parse_program_lists_vectors_quotes_and_dots() {
    let program = parse_program("42 '(a b) `(,x ,@xs) #(1 2 3)").unwrap();
    assert_eq!(program.forms.len(), 4);
    assert!(matches!(program.forms[1].node, Sexp::Quote(_)));
    assert!(matches!(program.forms[2].node, Sexp::Quasiquote(_)));
    assert!(matches!(program.forms[3].node, Sexp::Vector(_)));

    assert!(matches!(parse("(a . b)").unwrap().node, Sexp::Pair(_, _)));
    assert!(parse("()").is_ok());
    assert!(parse("(a .)").unwrap_err().contains("unexpected"));
    assert!(parse("(a . b c)").unwrap_err().contains("dotted pair"));
    assert!(parse("#(1 . 2)").unwrap_err().contains("dot"));
    assert!(parse("#(1 2").unwrap_err().contains("unterminated vector"));
}

#[test]
fn test_lcov_parse_tokens_manual_inputs() {
    let tokens = vec![
        SpannedToken::new(Token::Quote, 0, 1),
        SpannedToken::new(Token::Symbol(Symbol::new("x")), 1, 2),
    ];
    assert!(matches!(
        parse_tokens(&tokens).unwrap().node,
        Sexp::Quote(_)
    ));

    let empty: Vec<SpannedToken> = vec![];
    assert!(parse_tokens(&empty).unwrap_err().contains("empty input"));
    assert!(parse_program_tokens(&empty)
        .unwrap_err()
        .contains("empty input"));
}
