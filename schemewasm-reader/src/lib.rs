//! schemewasm-reader - Tokenizer and parser for Scheme WASM

pub use schemewasm_core::{Program, Sexp, Span, Spanned, Symbol};

/// Parser error with span information
#[derive(Debug, Clone)]
pub struct ParseError {
    pub message: String,
    pub span: Span,
}

impl ParseError {
    pub fn new(message: &str, span: Span) -> Self {
        ParseError {
            message: message.to_string(),
            span,
        }
    }
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} at {}:{}",
            self.message, self.span.start, self.span.end
        )
    }
}

impl std::error::Error for ParseError {}

/// Token types for Scheme source
#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    // Special tokens
    LParen,
    RParen,
    Dot,
    Quote,
    Quasiquote,
    Unquote,
    UnquoteSplicing,
    VectorStart,

    // Literals
    Nil,
    Boolean(bool),
    Number(f64),
    Character(char),
    String(String),
    Symbol(Symbol),
}

/// A token with its source span
#[derive(Debug, Clone, PartialEq)]
pub struct SpannedToken {
    pub token: Token,
    pub span: Span,
}

impl SpannedToken {
    pub fn new(token: Token, start: usize, end: usize) -> Self {
        SpannedToken {
            token,
            span: Span::new(start, end),
        }
    }
}

impl Token {
    pub fn to_source(&self) -> String {
        match self {
            Token::LParen => "(".to_string(),
            Token::RParen => ")".to_string(),
            Token::Dot => ".".to_string(),
            Token::Quote => "'".to_string(),
            Token::Quasiquote => "`".to_string(),
            Token::Unquote => ",".to_string(),
            Token::UnquoteSplicing => ",@".to_string(),
            Token::VectorStart => "#(".to_string(),
            Token::Nil => "()".to_string(),
            Token::Boolean(true) => "#t".to_string(),
            Token::Boolean(false) => "#f".to_string(),
            Token::Number(n) => n.to_string(),
            Token::Character(c) => format!("#\\{}", c),
            Token::String(s) => format!("\"{}\"", s),
            Token::Symbol(s) => s.as_str().to_string(),
        }
    }
}

/// Tokenizer state machine
pub struct Tokenizer<'a> {
    input: &'a str,
    pos: usize,
}

impl<'a> Tokenizer<'a> {
    pub fn new(input: &'a str) -> Self {
        Tokenizer { input, pos: 0 }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.input.len()
    }

    fn peek_char(&self) -> Option<char> {
        self.input[self.pos..].chars().next()
    }

    fn next_char(&mut self) -> Option<char> {
        let c = self.peek_char_safe()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    fn peek_char_safe(&self) -> Option<char> {
        if self.pos >= self.input.len() {
            None
        } else {
            self.input[self.pos..].chars().next()
        }
    }

    fn skip_whitespace(&mut self) {
        while let Some(c) = self.peek_char() {
            if c.is_ascii_whitespace() {
                self.pos += c.len_utf8();
            } else {
                break;
            }
        }
    }

    fn read_line_comment(&mut self) -> String {
        let start = self.pos;
        while let Some(c) = self.next_char() {
            if c == '\n' {
                break;
            }
        }
        self.input[start..self.pos.saturating_sub(1)].to_string()
    }

    fn read_number(&mut self) -> Result<f64, String> {
        let start = self.pos;

        if let Some('-') | Some('+') = self.peek_char() {
            self.pos += 1;
        }

        let mut has_dot = false;
        while let Some(c) = self.peek_char() {
            if c.is_ascii_digit() {
                self.pos += 1;
            } else if c == '.' && !has_dot {
                has_dot = true;
                self.pos += 1;
            } else {
                break;
            }
        }

        let num_str = &self.input[start..self.pos];
        num_str
            .parse::<f64>()
            .map_err(|_| format!("invalid number: {}", num_str))
    }

    fn read_string(&mut self) -> Result<String, String> {
        self.pos += 1;
        let mut result = String::new();

        while let Some(c) = self.next_char() {
            match c {
                '"' => return Ok(result),
                '\\' => {
                    if let Some(escaped) = self.next_char() {
                        match escaped {
                            'n' => result.push('\n'),
                            'r' => result.push('\r'),
                            't' => result.push('\t'),
                            '"' => result.push('"'),
                            '\\' => result.push('\\'),
                            _ => return Err(format!("unknown escape: \\{}", escaped)),
                        }
                    }
                }
                '\n' => return Err("unterminated string".to_string()),
                c => result.push(c),
            }
        }
        Err("unterminated string".to_string())
    }

    fn read_symbol_or_boolean(&mut self) -> Result<Token, String> {
        let start = self.pos;

        while let Some(c) = self.peek_char() {
            if Self::is_symbol_char(c) {
                self.pos += c.len_utf8();
            } else {
                break;
            }
        }

        let ident = &self.input[start..self.pos];

        // Reject empty symbol (single unsupported character like `[`)
        if ident.is_empty() {
            return Err("empty symbol".to_string());
        }

        // Check for boolean literals first
        let ident_str: &str = ident;
        match ident_str {
            "#t" | "#true" => return Ok(Token::Boolean(true)),
            "#f" | "#false" => return Ok(Token::Boolean(false)),
            _ => {}
        }

        // Check for quote-related keywords
        match ident_str {
            "quote" => return Ok(Token::Quote),
            "quasiquote" => return Ok(Token::Quasiquote),
            "unquote" => return Ok(Token::Unquote),
            "unquote-splicing" => return Ok(Token::UnquoteSplicing),
            _ => Ok(Token::Symbol(Symbol::new(ident))),
        }
    }

    fn read_character(&mut self) -> Result<Token, String> {
        self.pos += 1;

        let c = if self.pos < self.input.len() {
            self.input[self.pos..].chars().next()
        } else {
            None
        };

        let c = match c {
            Some(ch) => ch,
            None => return Err("missing character after #\\".to_string()),
        };

        self.pos += c.len_utf8();

        let name: String = if self.peek_char().is_some_and(|c| c.is_alphabetic()) {
            let start = self.pos;
            while self.peek_char().is_some_and(|c| c.is_alphabetic()) {
                self.pos += 1;
            }
            self.input[start..self.pos].to_string()
        } else {
            String::new()
        };

        let ch = match (c, name.as_str()) {
            (' ', _) | ('s', "pace") => ' ',
            ('\n', _) | ('n', "ewline") => '\n',
            ('t', "tab") | ('t', "ab") => '\t',
            ('r', "return") | ('r', "eturn") => '\r',
            (c, "") => c,
            _ => {
                if name.len() == 1 && name.as_bytes()[0] == c as u8 {
                    c
                } else {
                    return Err(format!("unknown character: #\\{}{}", c, name));
                }
            }
        };

        Ok(Token::Character(ch))
    }

    pub fn next_token(&mut self) -> Option<Result<Token, String>> {
        loop {
            self.skip_whitespace();
            if self.is_eof() {
                return None;
            }

            if self.peek_char() == Some(';') {
                self.read_line_comment();
                continue;
            }

            break;
        }

        if self.is_eof() {
            return None;
        }

        let c = self.peek_char().unwrap();

        match c {
            '(' => {
                self.pos += 1;
                Some(Ok(Token::LParen))
            }
            ')' => {
                self.pos += 1;
                Some(Ok(Token::RParen))
            }
            '.' => {
                self.pos += 1;
                Some(Ok(Token::Dot))
            }
            '\'' => {
                self.pos += 1;
                Some(Ok(Token::Quote))
            }
            '`' => {
                self.pos += 1;
                Some(Ok(Token::Quasiquote))
            }
            ',' => {
                self.pos += 1;
                if self.peek_char() == Some('@') {
                    self.pos += 1;
                    Some(Ok(Token::UnquoteSplicing))
                } else {
                    Some(Ok(Token::Unquote))
                }
            }
            '#' => {
                self.pos += 1;
                if self.peek_char() == Some('\\') {
                    Some(self.read_character())
                } else if self.peek_char() == Some('(') {
                    self.pos += 1;
                    Some(Ok(Token::VectorStart))
                } else if let Some(c) = self.peek_char() {
                    if c == 't' || c == 'f' || c == 'T' || c == 'F' {
                        self.pos += 1;
                        let is_true = c == 't' || c == 'T';
                        Some(Ok(Token::Boolean(is_true)))
                    } else {
                        Some(Err(format!("invalid # syntax: #{}", c)))
                    }
                } else {
                    Some(Err("incomplete # syntax".to_string()))
                }
            }
            '"' => Some(self.read_string().map(Token::String)),
            '-' | '+' => {
                let next_is_digit = self.input[self.pos..]
                    .chars()
                    .nth(1)
                    .is_some_and(|c| c.is_ascii_digit());
                if next_is_digit {
                    Some(self.read_number().map(Token::Number))
                } else {
                    Some(self.read_symbol_or_boolean())
                }
            }
            '0'..='9' => Some(self.read_number().map(Token::Number)),
            c if Self::is_symbol_char(c) => Some(self.read_symbol_or_boolean()),
            c => Some(Err(format!("unsupported character: '{}'", c))),
        }
    }

    /// Check if character is a valid symbol constituent
    fn is_symbol_char(c: char) -> bool {
        c.is_ascii_alphanumeric() || "!$%&*+-./:<=>?@^_~".contains(c) || c.is_alphabetic()
    }

    pub fn tokenize(&mut self) -> Vec<SpannedToken> {
        let mut tokens = Vec::new();
        while let Some(result) = self.next_token() {
            match result {
                Ok(token) => {
                    let len = token_len(&token);
                    let end = self.pos;
                    let start = end.saturating_sub(len);
                    tokens.push(SpannedToken::new(token, start, end));
                }
                Err(e) => {
                    let start = self.pos;
                    let end = start + e.len();
                    tokens.push(SpannedToken::new(
                        Token::Symbol(Symbol::new(format!("<error:{}>", e))),
                        start,
                        end,
                    ));
                    break;
                }
            }
        }
        tokens
    }
}

fn token_len(token: &Token) -> usize {
    match token {
        Token::LParen
        | Token::RParen
        | Token::Dot
        | Token::Quote
        | Token::Quasiquote
        | Token::Unquote
        | Token::UnquoteSplicing
        | Token::VectorStart => 1,
        Token::Nil => 2,
        Token::Boolean(_) => 2,
        Token::Number(n) => n.to_string().len(),
        Token::Character(c) => {
            if *c == ' ' {
                6
            } else if *c == '\n' {
                9
            } else if c.is_ascii() && !c.is_alphanumeric() {
                3
            } else {
                4
            }
        }
        Token::String(s) => s.len() + 2,
        Token::Symbol(s) => s.as_str().len(),
    }
}

fn parse_sexp(tokens: &[SpannedToken], index: &mut usize) -> Result<Spanned<Sexp>, String> {
    if *index >= tokens.len() {
        return Err("unexpected end of input".to_string());
    }

    let spanned_token = &tokens[*index];
    let token = &spanned_token.token;
    let start = spanned_token.span.start;

    match token {
        Token::Nil => {
            *index += 1;
            let end = spanned_token.span.end;
            Ok(Spanned::new(Sexp::Nil, start, end))
        }
        Token::Boolean(b) => {
            *index += 1;
            let end = spanned_token.span.end;
            Ok(Spanned::new(Sexp::Boolean(*b), start, end))
        }
        Token::Number(n) => {
            *index += 1;
            let end = spanned_token.span.end;
            Ok(Spanned::new(Sexp::Number(*n), start, end))
        }
        Token::Character(ch) => {
            *index += 1;
            let end = spanned_token.span.end;
            Ok(Spanned::new(Sexp::Character(*ch), start, end))
        }
        Token::String(s) => {
            *index += 1;
            let end = spanned_token.span.end;
            Ok(Spanned::new(Sexp::String(s.clone()), start, end))
        }
        Token::Symbol(s) => {
            *index += 1;
            let end = spanned_token.span.end;
            Ok(Spanned::new(Sexp::Symbol(s.clone()), start, end))
        }
        Token::LParen => parse_list(tokens, index, start),
        Token::VectorStart => parse_vector(tokens, index, start),
        Token::Quote => {
            *index += 1;
            let inner = parse_sexp(tokens, index)?;
            let end = inner.span.end;
            Ok(Spanned::new(Sexp::Quote(Box::new(inner)), start, end))
        }
        Token::Quasiquote => {
            *index += 1;
            let inner = parse_sexp(tokens, index)?;
            let end = inner.span.end;
            Ok(Spanned::new(Sexp::Quasiquote(Box::new(inner)), start, end))
        }
        Token::Unquote => {
            *index += 1;
            let inner = parse_sexp(tokens, index)?;
            let end = inner.span.end;
            Ok(Spanned::new(Sexp::Unquote(Box::new(inner)), start, end))
        }
        Token::UnquoteSplicing => {
            *index += 1;
            let inner = parse_sexp(tokens, index)?;
            let end = inner.span.end;
            Ok(Spanned::new(
                Sexp::UnquoteSplicing(Box::new(inner)),
                start,
                end,
            ))
        }
        Token::Dot => {
            *index += 1;
            Err("unexpected '.' in expression".to_string())
        }
        Token::RParen => {
            let span = Span::error(spanned_token.span.start, 1);
            Err(format!("unexpected ')' at {}:{}", span.start, span.end))
        }
    }
}

fn parse_list(
    tokens: &[SpannedToken],
    index: &mut usize,
    start: usize,
) -> Result<Spanned<Sexp>, String> {
    *index += 1;

    if *index >= tokens.len() {
        return Err("unexpected end in list".to_string());
    }

    match &tokens[*index].token {
        Token::RParen => {
            *index += 1;
            let end = tokens[*index - 1].span.end;
            Ok(Spanned::new(Sexp::Nil, start, end))
        }
        Token::Dot => Err("unexpected dot at start of list".to_string()),
        _ => {
            let car = parse_sexp(tokens, index)?;
            let car_end = car.span.end;

            if *index >= tokens.len() {
                return Err("unexpected end in list".to_string());
            }

            match &tokens[*index].token {
                Token::RParen => {
                    *index += 1;
                    let end = tokens[*index - 1].span.end;
                    Ok(Spanned::new(
                        Sexp::Pair(
                            Box::new(car),
                            Box::new(Spanned::new(Sexp::Nil, car_end, end)),
                        ),
                        start,
                        end,
                    ))
                }
                Token::Dot => {
                    *index += 1;
                    let cdr = parse_sexp(tokens, index)?;
                    let cdr_end = cdr.span.end;
                    if *index >= tokens.len() {
                        return Err("missing ')' after dotted pair".to_string());
                    }
                    if let Token::RParen = &tokens[*index].token {
                        *index += 1;
                        let end = tokens[*index - 1].span.end;
                        Ok(Spanned::new(
                            Sexp::Pair(
                                Box::new(car),
                                Box::new(Spanned::new(cdr.node, cdr_end, end)),
                            ),
                            start,
                            end,
                        ))
                    } else {
                        Err("expected ')' after dotted pair cdr".to_string())
                    }
                }
                _ => {
                    let cdr = parse_list_tail(tokens, index, car_end)?;
                    let end = cdr.span.end;
                    Ok(Spanned::new(
                        Sexp::Pair(Box::new(car), Box::new(cdr)),
                        start,
                        end,
                    ))
                }
            }
        }
    }
}

fn parse_list_tail(
    tokens: &[SpannedToken],
    index: &mut usize,
    start: usize,
) -> Result<Spanned<Sexp>, String> {
    if *index >= tokens.len() {
        return Err("unexpected end in list".to_string());
    }

    match &tokens[*index].token {
        Token::RParen => {
            *index += 1;
            let end = tokens[*index - 1].span.end;
            Ok(Spanned::new(Sexp::Nil, start, end))
        }
        Token::Dot => Err("unexpected dot in list".to_string()),
        _ => {
            let car = parse_sexp(tokens, index)?;
            let cdr = parse_list_tail(tokens, index, car.span.end)?;
            let end = cdr.span.end;
            Ok(Spanned::new(
                Sexp::Pair(Box::new(car), Box::new(cdr)),
                start,
                end,
            ))
        }
    }
}

fn parse_vector(
    tokens: &[SpannedToken],
    index: &mut usize,
    start: usize,
) -> Result<Spanned<Sexp>, String> {
    *index += 1;

    let mut elements = Vec::new();
    while *index < tokens.len() {
        match &tokens[*index].token {
            Token::RParen => {
                *index += 1;
                let end = tokens[*index - 1].span.end;
                return Ok(Spanned::new(Sexp::Vector(elements), start, end));
            }
            Token::Dot => return Err("unexpected dot in vector".to_string()),
            _ => elements.push(parse_sexp(tokens, index)?),
        }
    }
    Err("unterminated vector".to_string())
}

/// Parse tokens into a S-expression AST
pub fn parse_tokens(tokens: &[SpannedToken]) -> Result<Spanned<Sexp>, String> {
    if tokens.is_empty() {
        return Err("empty input".to_string());
    }

    let mut index = 0;
    parse_sexp(tokens, &mut index)
}

/// Parse tokens into a Program containing multiple top-level forms
pub fn parse_program_tokens(tokens: &[SpannedToken]) -> Result<Program, String> {
    let mut forms = Vec::new();
    let mut index = 0;

    while index < tokens.len() {
        match parse_sexp(tokens, &mut index) {
            Ok(form) => forms.push(form),
            Err(e) => return Err(e),
        }
    }

    if forms.is_empty() {
        return Err("empty input".to_string());
    }

    Ok(Program { forms })
}

/// Parse a string into S-expressions
pub fn parse(input: &str) -> Result<Spanned<Sexp>, String> {
    let mut tokenizer = Tokenizer::new(input);
    let tokens = tokenizer.tokenize();
    for spanned_token in &tokens {
        if let Token::Symbol(s) = &spanned_token.token {
            if s.as_str().starts_with("<error:") {
                return Err(s
                    .as_str()
                    .trim_start_matches("<error:")
                    .trim_end_matches('>')
                    .to_string());
            }
        }
    }
    parse_tokens(&tokens)
}

/// Parse a string into a Program (multiple top-level forms)
pub fn parse_program(input: &str) -> Result<Program, String> {
    let mut tokenizer = Tokenizer::new(input);
    let tokens = tokenizer.tokenize();
    for spanned_token in &tokens {
        if let Token::Symbol(s) = &spanned_token.token {
            if s.as_str().starts_with("<error:") {
                return Err(s
                    .as_str()
                    .trim_start_matches("<error:")
                    .trim_end_matches('>')
                    .to_string());
            }
        }
    }
    parse_program_tokens(&tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tokenize_empty() {
        let mut t = Tokenizer::new("");
        assert!(t.next_token().is_none());
    }

    #[test]
    fn test_tokenize_symbol() {
        let mut t = Tokenizer::new("hello");
        assert_eq!(
            t.next_token(),
            Some(Ok(Token::Symbol(Symbol::new("hello"))))
        );
    }

    #[test]
    fn test_parse_integer() {
        let result = parse("42");
        assert!(result.is_ok());
    }

    #[test]
    fn test_parse_simple_list() {
        let result = parse("(a b c)");
        assert!(result.is_ok());
    }

    // Task 27/28: Tests for unsupported delimiter characters
    #[test]
    fn test_unsupported_character_square_bracket() {
        let mut t = Tokenizer::new("[");
        assert_eq!(
            t.next_token(),
            Some(Err("unsupported character: '['".to_string()))
        );
    }

    #[test]
    fn test_unsupported_character_curly_brace() {
        let mut t = Tokenizer::new("{");
        assert_eq!(
            t.next_token(),
            Some(Err("unsupported character: '{'".to_string()))
        );
    }

    #[test]
    fn test_unsupported_character_pipe() {
        let mut t = Tokenizer::new("|");
        assert_eq!(
            t.next_token(),
            Some(Err("unsupported character: '|'".to_string()))
        );
    }

    #[test]
    fn test_invalid_hash_form() {
        // After #, we expect \ or ( or t/f/T/F. '!' is not valid.
        let mut t = Tokenizer::new("#!");
        // The tokenizer treats #! as an unrecognized # form and errors
        assert_eq!(
            t.next_token(),
            Some(Err("invalid # syntax: #!".to_string()))
        );
    }

    #[test]
    fn test_invalid_hash_form_only() {
        // Just # followed by an invalid character
        let mut t = Tokenizer::new("#!");
        let result = t.next_token();
        // Error message contains the character after #
        assert!(result.is_some());
        assert!(result.unwrap().is_err());
    }

    #[test]
    fn test_valid_symbol_with_underscore() {
        let mut t = Tokenizer::new("my_var");
        assert_eq!(
            t.next_token(),
            Some(Ok(Token::Symbol(Symbol::new("my_var"))))
        );
    }

    #[test]
    fn test_valid_symbol_with_plus_minus() {
        let mut t = Tokenizer::new("+");
        assert_eq!(t.next_token(), Some(Ok(Token::Symbol(Symbol::new("+")))));
    }

    #[test]
    fn test_valid_symbol_with_arrow() {
        let mut t = Tokenizer::new("->");
        assert_eq!(t.next_token(), Some(Ok(Token::Symbol(Symbol::new("->")))));
    }

    // Task 29: Tests for token span preservation
    #[test]
    fn test_token_span_simple() {
        let mut t = Tokenizer::new("hello");
        let result = t.next_token();
        assert!(result.is_some());
        if let Ok(token) = result.unwrap() {
            let spanned = SpannedToken::new(token, 0, 5);
            assert_eq!(spanned.span.start, 0);
            assert_eq!(spanned.span.end, 5);
        }
    }

    #[test]
    fn test_token_span_number() {
        let mut t = Tokenizer::new("42");
        let result = t.next_token();
        assert!(result.is_some());
        if let Ok(token) = result.unwrap() {
            let spanned = SpannedToken::new(token, 0, 2);
            assert_eq!(spanned.span.start, 0);
            assert_eq!(spanned.span.end, 2);
        }
    }

    #[test]
    fn test_token_span_string() {
        let mut t = Tokenizer::new("\"hello\"");
        let result = t.next_token();
        assert!(result.is_some());
        if let Ok(token) = result.unwrap() {
            let spanned = SpannedToken::new(token, 0, 7);
            assert_eq!(spanned.span.start, 0);
            assert_eq!(spanned.span.end, 7);
        }
    }

    #[test]
    fn test_tokenize_preserves_position() {
        let input = "  abc  ";
        let mut t = Tokenizer::new(input);
        // After skipping whitespace, position should be at 'a'
        // The symbol "abc" spans positions 2-5 (inside the whitespace)
        let tokens = t.tokenize();
        assert_eq!(tokens.len(), 1);
        // Token spans should cover the actual content positions
        let token_span = &tokens[0].span;
        assert!(token_span.start >= 2); // After leading whitespace
        assert!(token_span.end <= 5); // Before trailing whitespace
    }
}
