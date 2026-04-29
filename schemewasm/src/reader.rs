//! Reader module - Tokenizer and parser for Scheme syntax
//!
//! This module provides tokenization of Scheme source code into tokens.

use crate::ast::{Program, Sexp, Span, Spanned};
use crate::value::Symbol;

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
    /// Get the source representation of this token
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

    /// Check if we've reached end of input
    fn is_eof(&self) -> bool {
        self.pos >= self.input.len()
    }

    /// Get current character or None if at end
    fn peek_char(&self) -> Option<char> {
        self.input[self.pos..].chars().next()
    }

    /// Consume and return current character
    fn next_char(&mut self) -> Option<char> {
        let c = self.peek_char_safe()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    /// Peek char with bounds checking - returns None if at or past end
    fn peek_char_safe(&self) -> Option<char> {
        if self.pos >= self.input.len() {
            None
        } else {
            self.input[self.pos..].chars().next()
        }
    }

    /// Get current position for span tracking
    #[allow(dead_code)]
    fn position(&self) -> usize {
        self.pos
    }

    /// Skip whitespace characters
    fn skip_whitespace(&mut self) {
        while let Some(c) = self.peek_char() {
            if c.is_ascii_whitespace() {
                self.pos += c.len_utf8();
            } else {
                break;
            }
        }
    }

    /// Read a line comment (semicolon to end of line)
    fn read_line_comment(&mut self) -> String {
        let start = self.pos;
        while let Some(c) = self.next_char() {
            if c == '\n' {
                break;
            }
        }
        self.input[start..self.pos - 1].to_string()
    }

    /// Read a number (simple parser - accepts decimal integers and floats)
    fn read_number(&mut self) -> Result<f64, String> {
        let start = self.pos;

        // Handle sign if present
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

    /// Read a string literal with escape sequences
    fn read_string(&mut self) -> Result<String, String> {
        self.pos += 1; // Skip opening quote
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

    /// Read a symbol or boolean
    fn read_symbol_or_boolean(&mut self) -> Result<Token, String> {
        let start = self.pos;

        while let Some(c) = self.peek_char() {
            if c.is_ascii_alphanumeric() || "!$%&*+-./:<=>?@^_~".contains(c) {
                self.pos += c.len_utf8();
            } else if c.is_alphabetic() {
                // Unicode letters are valid in symbols
                self.pos += c.len_utf8();
            } else {
                break;
            }
        }

        let ident = &self.input[start..self.pos];

        // Check for booleans
        match ident {
            "#t" | "#true" => return Ok(Token::Boolean(true)),
            "#f" | "#false" => return Ok(Token::Boolean(false)),
            _ => {}
        }

        // Check for special read syntax
        match ident {
            "quote" => return Ok(Token::Quote),
            "quasiquote" => return Ok(Token::Quasiquote),
            "unquote" => return Ok(Token::Unquote),
            "unquote-splicing" => return Ok(Token::UnquoteSplicing),
            _ => {}
        }

        Ok(Token::Symbol(Symbol::new(ident)))
    }

    /// Read a character literal
    fn read_character(&mut self) -> Result<Token, String> {
        // Caller already consumed '#', so pos is at '\'
        // We only need to skip the backslash
        self.pos += 1; // Skip \

        // Get the character after \
        let c = if self.pos < self.input.len() {
            self.input[self.pos..].chars().next()
        } else {
            None
        };

        let c = match c {
            Some(ch) => ch,
            None => return Err("missing character after #\\".to_string()),
        };

        // Skip past the character we just read
        self.pos += c.len_utf8();

        // Check if there's a name following (alphabetic characters)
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

    /// Get the next token from the input
    pub fn next_token(&mut self) -> Option<Result<Token, String>> {
        loop {
            self.skip_whitespace();
            if self.is_eof() {
                return None;
            }

            // Line comment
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
                // Only treat as number sign if followed by a digit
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
            _ => Some(self.read_symbol_or_boolean()),
        }
    }

    /// Tokenize the entire input into a vector of SpannedTokens
    pub fn tokenize(&mut self) -> Vec<SpannedToken> {
        let mut tokens = Vec::new();
        while let Some(result) = self.next_token() {
            match result {
                Ok(token) => {
                    // Calculate the end position based on token length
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

/// Calculate the length of a token's source representation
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
        Token::Number(n) => {
            let s = n.to_string();
            // Account for negative sign
            s.len()
        }
        Token::Character(c) => {
            // #\x format
            if *c == ' ' {
                6 // #\space
            } else if *c == '\n' {
                9 // #\newline
            } else if c.is_ascii() && !c.is_alphanumeric() {
                3 // #\<c>
            } else {
                3 + 1 // #\<name> (simplified)
            }
        }
        Token::String(s) => s.len() + 2, // Including quotes
        Token::Symbol(s) => s.as_str().len(),
    }
}

/// Parse tokens into a S-expression AST (real implementation)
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

    // Skip leading whitespace/tokens if any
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

/// Parse a single S-expression from tokens starting at index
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
            // Dot used outside of proper context - error
            *index += 1;
            Err("unexpected '.' in expression".to_string())
        }
        Token::RParen => {
            // Error at current position with span covering just the ')'
            let span = Span::error(spanned_token.span.start, 1);
            Err(format!("unexpected ')' at {}:{}", span.start, span.end))
        }
    }
}

/// Parse a list (starting after LParen)
fn parse_list(
    tokens: &[SpannedToken],
    index: &mut usize,
    start: usize,
) -> Result<Spanned<Sexp>, String> {
    *index += 1; // Skip LParen

    // Check for empty list
    if *index >= tokens.len() {
        return Err("unexpected end in list".to_string());
    }

    match &tokens[*index].token {
        Token::RParen => {
            *index += 1;
            let end = tokens[*index - 1].span.end;
            Ok(Spanned::new(Sexp::Nil, start, end))
        }
        Token::Dot => {
            // Dotted pair with no car: ( . b) - error
            Err("unexpected dot at start of list".to_string())
        }
        _ => {
            // Parse first element (car)
            let car = parse_sexp(tokens, index)?;
            let car_end = car.span.end;

            // Check what comes next
            if *index >= tokens.len() {
                return Err("unexpected end in list".to_string());
            }

            match &tokens[*index].token {
                Token::RParen => {
                    // End of proper list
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
                    // Dotted pair: (a . b)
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
                    // More elements follow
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

/// Recursive list parsing helper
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
        Token::Dot => {
            // Dotted pair in tail position is an error
            Err("unexpected dot in list".to_string())
        }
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

/// Parse a vector
fn parse_vector(
    tokens: &[SpannedToken],
    index: &mut usize,
    start: usize,
) -> Result<Spanned<Sexp>, String> {
    *index += 1; // Skip VectorStart

    let mut elements = Vec::new();
    while *index < tokens.len() {
        match &tokens[*index].token {
            Token::RParen => {
                *index += 1;
                let end = tokens[*index - 1].span.end;
                return Ok(Spanned::new(Sexp::Vector(elements), start, end));
            }
            Token::Dot => {
                return Err("unexpected dot in vector".to_string());
            }
            _ => {
                elements.push(parse_sexp(tokens, index)?);
            }
        }
    }
    Err("unterminated vector".to_string())
}

/// Parse a string into S-expressions (real implementation)
pub fn parse(input: &str) -> Result<Spanned<Sexp>, String> {
    let mut tokenizer = Tokenizer::new(input);
    let tokens = tokenizer.tokenize();
    // Check if tokenizer produced any errors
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
    // Check if tokenizer produced any errors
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
    fn test_tokenize_whitespace() {
        let mut t = Tokenizer::new("   \t\n  ");
        assert!(t.next_token().is_none());
    }

    #[test]
    fn test_tokenize_lparen() {
        let mut t = Tokenizer::new("(");
        assert_eq!(t.next_token(), Some(Ok(Token::LParen)));
    }

    #[test]
    fn test_tokenize_rparen() {
        let mut t = Tokenizer::new(")");
        assert_eq!(t.next_token(), Some(Ok(Token::RParen)));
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
    fn test_tokenize_number() {
        let mut t = Tokenizer::new("42");
        assert_eq!(t.next_token(), Some(Ok(Token::Number(42.0))));
    }

    #[test]
    fn test_tokenize_negative_number() {
        let mut t = Tokenizer::new("-17");
        assert_eq!(t.next_token(), Some(Ok(Token::Number(-17.0))));
    }

    #[test]
    fn test_tokenize_float() {
        let mut t = Tokenizer::new("2.5");
        assert_eq!(t.next_token(), Some(Ok(Token::Number(2.5))));
    }

    #[test]
    fn test_tokenize_boolean_true() {
        let mut t = Tokenizer::new("#t");
        assert_eq!(t.next_token(), Some(Ok(Token::Boolean(true))));
    }

    #[test]
    fn test_tokenize_boolean_false() {
        let mut t = Tokenizer::new("#f");
        assert_eq!(t.next_token(), Some(Ok(Token::Boolean(false))));
    }

    #[test]
    fn test_tokenize_boolean_case_insensitive() {
        // Test uppercase variants
        let mut t_upper = Tokenizer::new("#T");
        assert_eq!(t_upper.next_token(), Some(Ok(Token::Boolean(true))));
        let mut t_upper_f = Tokenizer::new("#F");
        assert_eq!(t_upper_f.next_token(), Some(Ok(Token::Boolean(false))));
        // Test mixed case #True #False
        let mut t_true = Tokenizer::new("#true");
        assert_eq!(t_true.next_token(), Some(Ok(Token::Boolean(true))));
        let mut t_false = Tokenizer::new("#false");
        assert_eq!(t_false.next_token(), Some(Ok(Token::Boolean(false))));
    }

    #[test]
    fn test_parse_boolean_true() {
        let result = parse("#t");
        assert!(result.is_ok());
        let spanned = result.unwrap();
        assert!(matches!(spanned.node, Sexp::Boolean(true)));
    }

    #[test]
    fn test_parse_boolean_false() {
        let result = parse("#f");
        assert!(result.is_ok());
        let spanned = result.unwrap();
        assert!(matches!(spanned.node, Sexp::Boolean(false)));
    }

    #[test]
    fn test_parse_boolean_uppercase() {
        // Test uppercase #T and #F
        let result_t = parse("#T");
        assert!(result_t.is_ok());
        assert!(matches!(result_t.unwrap().node, Sexp::Boolean(true)));
        let result_f = parse("#F");
        assert!(result_f.is_ok());
        assert!(matches!(result_f.unwrap().node, Sexp::Boolean(false)));
    }

    #[test]
    fn test_parse_integer() {
        let result = parse("42");
        assert!(result.is_ok());
        let spanned = result.unwrap();
        assert!(matches!(spanned.node, Sexp::Number(n) if (n - 42.0).abs() < 0.001));
    }

    #[test]
    fn test_parse_negative_integer() {
        let result = parse("-17");
        assert!(result.is_ok());
        let spanned = result.unwrap();
        assert!(matches!(spanned.node, Sexp::Number(n) if (n - (-17.0)).abs() < 0.001));
    }

    #[test]
    #[allow(clippy::approx_constant)]
    fn test_parse_float() {
        let result = parse("3.14159");
        assert!(result.is_ok());
        let spanned = result.unwrap();
        assert!(matches!(spanned.node, Sexp::Number(n) if (n - 3.14159).abs() < 0.0001));
    }

    #[test]
    fn test_parse_negative_float() {
        let result = parse("-2.5");
        assert!(result.is_ok());
        let spanned = result.unwrap();
        assert!(matches!(spanned.node, Sexp::Number(n) if (n - (-2.5)).abs() < 0.001));
    }

    #[test]
    fn test_parse_number_in_list() {
        // Numbers in lists
        let result = parse("(1 2 3)");
        assert!(result.is_ok());
    }

    #[test]
    fn test_parse_plus_sign() {
        // + followed by digit is a number
        let result = parse("+42");
        assert!(result.is_ok());
        let spanned = result.unwrap();
        assert!(matches!(spanned.node, Sexp::Number(n) if (n - 42.0).abs() < 0.001));
    }

    #[test]
    fn test_parse_plus_sign_without_digit_is_symbol() {
        // + alone is a symbol (for procedure name)
        let mut t = Tokenizer::new("+");
        let token = t.next_token();
        assert_eq!(token, Some(Ok(Token::Symbol(Symbol::new("+")))));
    }

    #[test]
    fn test_tokenize_character_space() {
        let mut t = Tokenizer::new("#\\space");
        assert_eq!(t.next_token(), Some(Ok(Token::Character(' '))));
    }

    #[test]
    fn test_tokenize_character_newline() {
        let mut t = Tokenizer::new("#\\newline");
        assert_eq!(t.next_token(), Some(Ok(Token::Character('\n'))));
    }

    #[test]
    fn test_tokenize_character_tab() {
        let mut t = Tokenizer::new("#\\tab");
        assert_eq!(t.next_token(), Some(Ok(Token::Character('\t'))));
    }

    #[test]
    fn test_tokenize_character_return() {
        let mut t = Tokenizer::new("#\\return");
        assert_eq!(t.next_token(), Some(Ok(Token::Character('\r'))));
    }

    #[test]
    fn test_tokenize_character_simple() {
        let mut t = Tokenizer::new("#\\a");
        assert_eq!(t.next_token(), Some(Ok(Token::Character('a'))));
    }

    #[test]
    fn test_parse_character_space() {
        let result = parse("#\\space");
        assert!(result.is_ok());
        let spanned = result.unwrap();
        assert!(matches!(spanned.node, Sexp::Character(' ')));
    }

    #[test]
    fn test_parse_character_newline() {
        let result = parse("#\\newline");
        assert!(result.is_ok());
        let spanned = result.unwrap();
        assert!(matches!(spanned.node, Sexp::Character('\n')));
    }

    #[test]
    fn test_parse_character_in_list() {
        let result = parse("(#\\a #\\b #\\c)");
        assert!(result.is_ok());
    }

    #[test]
    fn test_tokenize_string() {
        let mut t = Tokenizer::new("\"hello\"");
        assert_eq!(t.next_token(), Some(Ok(Token::String("hello".to_string()))));
    }

    #[test]
    fn test_tokenize_string_with_escape() {
        let mut t = Tokenizer::new("\"hello\\nworld\"");
        assert_eq!(
            t.next_token(),
            Some(Ok(Token::String("hello\nworld".to_string())))
        );
    }

    #[test]
    fn test_tokenize_quote() {
        let mut t = Tokenizer::new("'");
        assert_eq!(t.next_token(), Some(Ok(Token::Quote)));
    }

    #[test]
    fn test_tokenize_line_comment() {
        let mut t = Tokenizer::new("hello ; comment");
        t.skip_whitespace();
        let tok = t.next_token();
        assert_eq!(tok, Some(Ok(Token::Symbol(Symbol::new("hello")))));
    }

    #[test]
    fn test_tokenize_list() {
        let mut t = Tokenizer::new("(a b c)");
        let tokens = t.tokenize();
        assert_eq!(tokens.len(), 5);
        assert_eq!(tokens[0].token, Token::LParen);
        assert_eq!(tokens[4].token, Token::RParen);
    }

    #[test]
    fn test_tokenize_nested_list() {
        let mut t = Tokenizer::new("(a (b c) d)");
        let tokens = t.tokenize();
        assert_eq!(tokens.len(), 8); // ( a ( b c ) d )
    }

    #[test]
    fn test_parse_simple_list() {
        let result = parse("(a b c)");
        assert!(result.is_ok());
    }

    #[test]
    fn test_parse_empty_list() {
        // Tokenizer produces LParen, RParen for empty list
        let mut t = Tokenizer::new("()");
        let tokens = t.tokenize();
        assert_eq!(tokens.len(), 2);
        assert_eq!(tokens[0].token, Token::LParen);
        assert_eq!(tokens[1].token, Token::RParen);
        // parse_tokens returns placeholder for LParen
        assert!(parse("()").is_ok());
    }

    #[test]
    fn test_parse_nested() {
        let result = parse("(a (b c) d)");
        assert!(result.is_ok());
    }

    #[test]
    fn test_parse_mixed() {
        let inputs = vec![
            "42",
            "2.5",
            "#t",
            "#f",
            "\"hello\"",
            "(+ 1 2)",
            "(a b c)",
            "()",
        ];

        for input in inputs {
            let result = parse(input);
            assert!(result.is_ok(), "failed to parse: {}", input);
        }
    }

    #[test]
    fn test_token_spans_are_correct() {
        // Test that token spans are calculated correctly
        let mut t = Tokenizer::new("(hello)");
        let tokens = t.tokenize();
        assert_eq!(tokens.len(), 3);
        // LParen should be at position 0, len 1
        assert_eq!(tokens[0].span.start, 0);
        assert_eq!(tokens[0].span.end, 1);
        // Symbol "hello" should start at 1, end at 6
        assert_eq!(tokens[1].span.start, 1);
        assert_eq!(tokens[1].span.end, 6);
        // RParen should start at 6, end at 7
        assert_eq!(tokens[2].span.start, 6);
        assert_eq!(tokens[2].span.end, 7);
    }

    #[test]
    fn test_token_spans_for_numbers() {
        let mut t = Tokenizer::new("42");
        let tokens = t.tokenize();
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].span.start, 0);
        assert_eq!(tokens[0].span.end, 2);
    }

    #[test]
    fn test_token_spans_for_negative_numbers() {
        let mut t = Tokenizer::new("-17");
        let tokens = t.tokenize();
        assert_eq!(tokens.len(), 1);
        // Should capture the minus sign
        assert!(tokens[0].span.end >= 3);
    }

    #[test]
    fn test_whitespace_between_tokens() {
        // Verify whitespace doesn't affect tokenization
        let mut t = Tokenizer::new("( a   b   c )");
        let tokens = t.tokenize();
        assert_eq!(tokens.len(), 5);
        assert_eq!(tokens[0].token, Token::LParen);
        assert_eq!(tokens[1].token, Token::Symbol(Symbol::new("a")));
        assert_eq!(tokens[2].token, Token::Symbol(Symbol::new("b")));
        assert_eq!(tokens[3].token, Token::Symbol(Symbol::new("c")));
        assert_eq!(tokens[4].token, Token::RParen);
    }

    #[test]
    fn test_whitespace_preserves_spans() {
        let mut t = Tokenizer::new("  (hello)");
        let tokens = t.tokenize();
        // First token (LParen) should start at position 2 (after spaces)
        assert_eq!(tokens[0].span.start, 2);
        assert_eq!(tokens[0].span.end, 3);
        // Symbol "hello" starts at 3, length 5
        assert_eq!(tokens[1].span.start, 3);
        assert_eq!(tokens[1].span.end, 8);
    }

    #[test]
    fn test_line_comment_is_skipped() {
        let mut t = Tokenizer::new("(a ; comment\nb)");
        let tokens = t.tokenize();
        // Should be: LParen, Symbol(a), Symbol(b), RParen
        assert_eq!(tokens.len(), 4);
        assert_eq!(tokens[0].token, Token::LParen);
        assert_eq!(tokens[1].token, Token::Symbol(Symbol::new("a")));
        assert_eq!(tokens[2].token, Token::Symbol(Symbol::new("b")));
        assert_eq!(tokens[3].token, Token::RParen);
    }

    #[test]
    fn test_comment_does_not_affect_next_token_spans() {
        let mut t = Tokenizer::new("(a ; comment\nb)");
        let tokens = t.tokenize();
        // 'b' should come after the comment is skipped
        // The span start should be after the newline
        assert!(tokens[2].span.start >= 10); // After "(a ; comment\n"
    }

    #[test]
    fn test_multiple_whitespace_tokens() {
        let mut t = Tokenizer::new("  \t\n  (test)  ");
        let tokens = t.tokenize();
        assert_eq!(tokens.len(), 3);
        // LParen should be at position 5 or 6 (after whitespace)
        assert!(tokens[0].span.start >= 5);
    }

    #[test]
    fn test_empty_input_after_whitespace() {
        let mut t = Tokenizer::new("   \t\n  ");
        let tokens = t.tokenize();
        assert_eq!(tokens.len(), 0);
    }

    #[test]
    fn test_only_comment() {
        let mut t = Tokenizer::new("; this is a comment");
        let tokens = t.tokenize();
        assert_eq!(tokens.len(), 0);
    }

    #[test]
    fn test_comment_at_end_of_line() {
        let mut t = Tokenizer::new("(a b c) ; trailing comment");
        let tokens = t.tokenize();
        assert_eq!(tokens.len(), 5);
    }
}
