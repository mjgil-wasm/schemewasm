//! schemewasm-core - Core data types for Scheme WASM implementation
//!
//! This crate contains the fundamental data types used across all other
//! Scheme WASM crates: Value, Symbol, Handle, Span, Spanned, Sexp, Core,
//! and shared error types.

use std::fmt;

// ============================================================================
// Error Types
// ============================================================================

/// Error types for the Scheme implementation
#[derive(Debug, Clone)]
pub enum SchemeError {
    Reader(String),
    Expand(String),
    Analyze(String),
    Compile(String),
    Runtime(String),
    Wasm(String),
}

impl fmt::Display for SchemeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SchemeError::Reader(s) => write!(f, "reader error: {}", s),
            SchemeError::Expand(s) => write!(f, "expander error: {}", s),
            SchemeError::Analyze(s) => write!(f, "analyzer error: {}", s),
            SchemeError::Compile(s) => write!(f, "compiler error: {}", s),
            SchemeError::Runtime(s) => write!(f, "runtime error: {}", s),
            SchemeError::Wasm(s) => write!(f, "wasm error: {}", s),
        }
    }
}

impl std::error::Error for SchemeError {}

// ============================================================================
// Span and Spanned
// ============================================================================

/// Source span tracking - location in source code
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Span { start, end }
    }

    pub fn merge(&self, other: &Span) -> Span {
        Span {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }

    /// Create a span for an error location (start to start+length)
    pub fn error(start: usize, length: usize) -> Self {
        Span {
            start,
            end: start + length,
        }
    }
}

/// Spanned wrapper - attaches source location to AST node
#[derive(Debug, Clone, PartialEq)]
pub struct Spanned<T> {
    pub node: T,
    pub span: Span,
}

impl<T> Spanned<T> {
    pub fn new(node: T, start: usize, end: usize) -> Self {
        Spanned {
            node,
            span: Span::new(start, end),
        }
    }

    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Spanned<U> {
        Spanned {
            node: f(self.node),
            span: self.span,
        }
    }
}

// ============================================================================
// Symbol
// ============================================================================

/// Symbol representation - interned strings for fast comparison
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Symbol(String);

impl Symbol {
    pub fn new(s: impl Into<String>) -> Self {
        Symbol(s.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Symbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

// ============================================================================
// Handle
// ============================================================================

/// Handle to a heap-allocated Value
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Handle(pub usize);

impl Handle {
    pub fn new(index: usize) -> Self {
        Handle(index)
    }

    pub fn index(&self) -> usize {
        self.0
    }
}

// ============================================================================
// Sexp (Parsed S-expression AST)
// ============================================================================

/// Parsed S-expression AST - represents Scheme forms after parsing
#[derive(Debug, Clone, PartialEq)]
pub enum Sexp {
    // Literals
    Nil,
    Boolean(bool),
    Number(f64),
    Character(char),
    String(String),
    Symbol(Symbol),
    Vector(Vec<Spanned<Sexp>>),

    // Pairs and lists
    Pair(Box<Spanned<Sexp>>, Box<Spanned<Sexp>>),

    // Special forms (quoted, quasiquoted, etc.)
    Quote(Box<Spanned<Sexp>>),
    Quasiquote(Box<Spanned<Sexp>>),
    Unquote(Box<Spanned<Sexp>>),
    UnquoteSplicing(Box<Spanned<Sexp>>),
}

impl Sexp {
    /// Convert to source code string (for round-trip printing)
    pub fn to_source(&self) -> String {
        match self {
            Sexp::Nil => "()".to_string(),
            Sexp::Boolean(true) => "#t".to_string(),
            Sexp::Boolean(false) => "#f".to_string(),
            Sexp::Number(n) => n.to_string(),
            Sexp::Character(c) => {
                if *c == ' ' {
                    "#\\space".to_string()
                } else if *c == '\n' {
                    "#\\newline".to_string()
                } else {
                    format!("#\\{}", c)
                }
            }
            Sexp::String(s) => format!("\"{}\"", s),
            Sexp::Symbol(s) => s.as_str().to_string(),
            Sexp::Vector(elems) => {
                let elem_strs: Vec<String> = elems.iter().map(|e| e.node.to_source()).collect();
                format!("#({})", elem_strs.join(" "))
            }
            Sexp::Pair(car, cdr) => {
                let mut elements = Vec::new();
                elements.push(car.node.to_source());

                let mut current = cdr.as_ref();
                while let Spanned {
                    node: Sexp::Pair(car2, cdr2),
                    ..
                } = current
                {
                    elements.push(car2.node.to_source());
                    current = cdr2.as_ref();
                }

                if let Spanned {
                    node: Sexp::Nil, ..
                } = current
                {
                    format!("({})", elements.join(" "))
                } else {
                    let car_str = car.node.to_source();
                    let cdr_str = current.node.to_source();
                    format!("({} . {})", car_str, cdr_str)
                }
            }
            Sexp::Quote(inner) => format!("'{}", inner.node.to_source()),
            Sexp::Quasiquote(inner) => format!("`{}", inner.node.to_source()),
            Sexp::Unquote(inner) => format!(",{}", inner.node.to_source()),
            Sexp::UnquoteSplicing(inner) => format!(",@{}", inner.node.to_source()),
        }
    }
}

/// A program - a list of top-level S-expressions
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub forms: Vec<Spanned<Sexp>>,
}

impl Spanned<Sexp> {
    /// Convert to source code string
    pub fn to_source(&self) -> String {
        self.node.to_source()
    }
}

// ============================================================================
// Core AST (Expanded forms after macro expansion)
// ============================================================================

/// Core AST - expanded forms after macro expansion
#[derive(Debug, Clone, PartialEq)]
pub enum Core {
    // Core literals
    Nil,
    Boolean(bool),
    Number(f64),
    Character(char),
    String(String),
    Symbol(Symbol),

    // Variable reference
    Var(Symbol),

    // Quote - literal data (argument is Sexp, not evaluated)
    Quote(Box<Sexp>),

    // Sequence (begin)
    Begin(Vec<Spanned<Core>>),

    // Conditional
    If(
        Box<Spanned<Core>>,
        Box<Spanned<Core>>,
        Option<Box<Spanned<Core>>>,
    ),

    // Definition
    Define(Symbol, Box<Spanned<Core>>),

    // Assignment
    Set(Symbol, Box<Spanned<Core>>),

    // Lambda
    Lambda {
        params: Vec<Symbol>,
        body: Vec<Spanned<Core>>,
    },

    // Procedure application
    App(Box<Spanned<Core>>, Vec<Spanned<Core>>),

    // Syntax definition (define-syntax keyword transformer)
    SyntaxDef(Symbol, Box<Sexp>),

    // Vector - runtime allocation for vector literals
    Vector(Vec<Spanned<Sexp>>),
}

impl fmt::Display for Core {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Core::Nil => write!(f, "nil"),
            Core::Boolean(true) => write!(f, "#t"),
            Core::Boolean(false) => write!(f, "#f"),
            Core::Number(n) => write!(f, "{}", n),
            Core::Character(c) => {
                if *c == ' ' {
                    write!(f, "#\\space")
                } else if *c == '\n' {
                    write!(f, "#\\newline")
                } else {
                    write!(f, "#\\{}", c)
                }
            }
            Core::String(s) => write!(f, "\"{}\"", s),
            Core::Symbol(s) => write!(f, "{}", s.as_str()),
            Core::Var(s) => write!(f, "var:{}", s.as_str()),
            Core::Quote(sexp) => write!(f, "(quote {})", sexp.as_ref().to_source()),
            Core::Begin(body) => {
                write!(f, "(begin")?;
                for expr in body {
                    write!(f, " {}", expr.node)?;
                }
                write!(f, ")")
            }
            Core::If(test, then, else_) => {
                write!(f, "(if {} {}", test.node, then.node)?;
                if let Some(e) = else_ {
                    write!(f, " {}", e.node)?;
                }
                write!(f, ")")
            }
            Core::Define(name, body) => write!(f, "(define {} {})", name.as_str(), body.node),
            Core::Set(name, body) => write!(f, "(set! {} {})", name.as_str(), body.node),
            Core::Lambda { params, body } => {
                write!(f, "(lambda (")?;
                let ps: Vec<&str> = params.iter().map(|s| s.as_str()).collect();
                write!(f, "{}))", ps.join(" "))?;
                for expr in body {
                    write!(f, " {}", expr.node)?;
                }
                write!(f, ")")
            }
            Core::App(func, args) => {
                write!(f, "({}", func.node)?;
                for arg in args {
                    write!(f, " {}", arg.node)?;
                }
                write!(f, ")")
            }
            Core::SyntaxDef(name, _) => write!(f, "(syntax-def {})", name.as_str()),
            Core::Vector(elems) => {
                write!(f, "#(")?;
                for (i, elem) in elems.iter().enumerate() {
                    if i > 0 {
                        write!(f, " ")?;
                    }
                    write!(f, "{}", elem.node.to_source())?;
                }
                write!(f, ")")
            }
        }
    }
}

// ============================================================================
// Value (Runtime values)
// ============================================================================

/// Represents all Scheme runtime values
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// The nil value (represented as `()`)
    Nil,
    /// Boolean values (`#t` and `#f`)
    Bool(bool),
    /// Numeric values (f64 for v1)
    Number(f64),
    /// Character values
    Char(char),
    /// Symbol (interned string)
    Symbol(Symbol),
    /// String values
    String(String),
    /// Pair (cons cell) - stored as raw indices for heap slot references
    Pair(usize, usize),
    /// Vector of values - stored as raw indices
    Vector(Vec<usize>),
    /// Closure with code and captured environment
    Closure(Closure),
    /// Native procedure
    Native(NativeProc),
    /// Uninitialized or forward pointer
    Uninitialized,
    /// User error with message
    Error(String),
}

/// Closure representation
#[derive(Debug, Clone, PartialEq)]
pub struct Closure {
    pub arity: usize,
    /// Index into the VM's nested function table (runtime dispatch)
    pub fn_: usize,
    pub env: Vec<usize>,
}

impl Closure {
    pub fn new(arity: usize, fn_: usize, env: Vec<usize>) -> Self {
        Closure { arity, fn_, env }
    }
}

/// Native procedure representation
#[derive(Debug, Clone, PartialEq)]
pub struct NativeProc {
    pub name: String,
    pub arity: Option<usize>,
    pub func: fn(&[Value]) -> Result<Value, String>,
}

impl NativeProc {
    pub fn new(
        name: &str,
        arity: Option<usize>,
        func: fn(&[Value]) -> Result<Value, String>,
    ) -> Self {
        NativeProc {
            name: name.to_string(),
            arity,
            func,
        }
    }
}

impl Value {
    /// Returns true if the value is "truthy" in Scheme semantics
    /// Only #f (Bool(false)) is falsey. Everything else (including nil/(), numbers, strings, symbols, lists) is truthy.
    pub fn is_truthy(&self) -> bool {
        !matches!(self, Value::Bool(false))
    }

    /// Check if this is a proper list (nil-terminated chain of pairs)
    pub fn is_proper_list(&self) -> bool {
        matches!(self, Value::Nil)
    }

    /// Check if this is a pair
    pub fn is_pair(&self) -> bool {
        matches!(self, Value::Pair(_, _))
    }

    /// Check if this is nil
    pub fn is_nil(&self) -> bool {
        matches!(self, Value::Nil)
    }

    /// Check if this is a symbol
    pub fn is_symbol(&self) -> bool {
        matches!(self, Value::Symbol(_))
    }

    /// Check if this is a string
    pub fn is_string(&self) -> bool {
        matches!(self, Value::String(_))
    }

    /// Check if this is a number
    pub fn is_number(&self) -> bool {
        matches!(self, Value::Number(_))
    }

    /// Check if this is a boolean
    pub fn is_bool(&self) -> bool {
        matches!(self, Value::Bool(_))
    }

    /// Check if this is a character
    pub fn is_char(&self) -> bool {
        matches!(self, Value::Char(_))
    }

    /// Check if this is a vector
    pub fn is_vector(&self) -> bool {
        matches!(self, Value::Vector(_))
    }

    /// Check if this is a closure
    pub fn is_closure(&self) -> bool {
        matches!(self, Value::Closure(_))
    }

    /// Check if this is a native procedure
    pub fn is_native(&self) -> bool {
        matches!(self, Value::Native(_))
    }

    /// Get the number value if this is a number
    pub fn as_number(&self) -> Option<f64> {
        match self {
            Value::Number(n) => Some(*n),
            _ => None,
        }
    }

    /// Get the symbol if this is a symbol
    pub fn as_symbol(&self) -> Option<&Symbol> {
        match self {
            Value::Symbol(s) => Some(s),
            _ => None,
        }
    }

    /// Get the string if this is a string
    pub fn as_string(&self) -> Option<&String> {
        match self {
            Value::String(s) => Some(s),
            _ => None,
        }
    }

    /// Get the bool if this is a bool
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// Convert to display string (for human-readable output)
    pub fn to_display(&self) -> String {
        match self {
            Value::Nil => "()".to_string(),
            Value::Bool(true) => "#t".to_string(),
            Value::Bool(false) => "#f".to_string(),
            Value::Number(n) => n.to_string(),
            Value::Char(c) => {
                if *c == ' ' {
                    "#\\space".to_string()
                } else if *c == '\n' {
                    "#\\newline".to_string()
                } else {
                    format!("#\\{}", c)
                }
            }
            Value::String(s) => format!("\"{}\"", Self::escape_string(s)),
            Value::Symbol(sym) => sym.as_str().to_string(),
            Value::Pair(..) => "<pair>".to_string(),
            Value::Vector(..) => "<vector>".to_string(),
            Value::Closure(clo) => format!("<closure arity={}>", clo.arity),
            Value::Native(nat) => format!("<native:{}>", nat.name),
            Value::Uninitialized => "<uninitialized>".to_string(),
            Value::Error(msg) => format!("#<error {}>", msg),
        }
    }

    /// Escape a string for Scheme output
    fn escape_string(s: &str) -> String {
        let mut result = String::new();
        for c in s.chars() {
            match c {
                '"' => result.push_str("\\\""),
                '\\' => result.push_str("\\\\"),
                '\n' => result.push_str("\\n"),
                '\r' => result.push_str("\\r"),
                '\t' => result.push_str("\\t"),
                c if c.is_control() => result.push_str(&format!("\\x{:02x}", c as u8)),
                c => result.push(c),
            }
        }
        result
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_display())
    }
}

// Export bytecode for Closure
pub mod bytecode {
    use serde::{Deserialize, Serialize};

    /// Bytecode function representation
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    pub struct BytecodeFn {
        pub instructions: Vec<u8>,
        pub num_locals: usize,
        pub max_stack: usize,
    }

    impl BytecodeFn {
        pub fn new(num_locals: usize) -> Self {
            BytecodeFn {
                instructions: Vec::new(),
                num_locals,
                max_stack: 0,
            }
        }
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_span_creation() {
        let span = Span::new(0, 10);
        assert_eq!(span.start, 0);
        assert_eq!(span.end, 10);
    }

    #[test]
    fn test_span_merge() {
        let span1 = Span::new(0, 5);
        let span2 = Span::new(3, 10);
        let merged = span1.merge(&span2);
        assert_eq!(merged.start, 0);
        assert_eq!(merged.end, 10);
    }

    #[test]
    fn test_spanned_creation() {
        let spanned = Spanned::new(Sexp::Nil, 0, 2);
        assert!(matches!(spanned.node, Sexp::Nil));
        assert_eq!(spanned.span.start, 0);
        assert_eq!(spanned.span.end, 2);
    }

    #[test]
    fn test_symbol_creation() {
        let sym = Symbol::new("test");
        assert_eq!(sym.as_str(), "test");
    }

    #[test]
    fn test_value_type_checks() {
        assert!(Value::Nil.is_nil());
        assert!(!Value::Nil.is_pair());
        assert!(Value::Bool(true).is_bool());
        assert!(!Value::Bool(true).is_number());
        assert!(Value::Number(42.0).is_number());
        assert!(Value::Symbol(Symbol::new("x")).is_symbol());
        assert!(Value::String("hi".to_string()).is_string());
        assert!(Value::Char('a').is_char());
        assert!(Value::Vector(vec![]).is_vector());
    }

    #[test]
    fn test_value_as_helpers() {
        assert_eq!(Value::Number(3.5).as_number(), Some(3.5));
        assert_eq!(Value::Nil.as_number(), None);
        assert_eq!(
            Value::Symbol(Symbol::new("foo"))
                .as_symbol()
                .map(|s| s.as_str()),
            Some("foo")
        );
        assert_eq!(
            Value::String("bar".to_string()).as_string(),
            Some(&"bar".to_string())
        );
        assert_eq!(Value::Bool(true).as_bool(), Some(true));
    }

    #[test]
    fn test_string_escape_double_quote() {
        let s = Value::String("say \"hello\"".to_string());
        assert_eq!(s.to_display(), "\"say \\\"hello\\\"\"");
    }

    #[test]
    fn test_string_escape_backslash() {
        let s = Value::String("path\\to\\file".to_string());
        assert_eq!(s.to_display(), "\"path\\\\to\\\\file\"");
    }

    #[test]
    fn test_sexp_to_source() {
        assert_eq!(Sexp::Nil.to_source(), "()");
        assert_eq!(Sexp::Boolean(true).to_source(), "#t");
        assert_eq!(Sexp::Boolean(false).to_source(), "#f");
        assert_eq!(Sexp::Number(42.0).to_source(), "42");
        assert_eq!(Sexp::Symbol(Symbol::new("x")).to_source(), "x");
        assert_eq!(Sexp::String("hello".to_string()).to_source(), "\"hello\"");
    }
}
