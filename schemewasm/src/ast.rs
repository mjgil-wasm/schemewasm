//! AST module - Abstract Syntax Tree definitions
//!
//! This module defines the AST for parsed Scheme forms.
//! Two AST levels are defined:
//! - Parsed S-expression AST: surface syntax after reading
//! - Core AST: expanded syntax after macro expansion

use crate::value::{Symbol, Value};
use std::fmt;

/// Source span tracking - location in source code
#[derive(Debug, Clone, PartialEq)]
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

impl Spanned<Sexp> {
    /// Convert to source code string (delegates to Sexp::to_source)
    pub fn to_source(&self) -> String {
        self.node.to_source()
    }
}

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

/// A program - a list of top-level S-expressions
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub forms: Vec<Spanned<Sexp>>,
}

impl Sexp {
    /// Convert to Value (for testing - loses span info)
    pub fn to_value(&self) -> Value {
        match self {
            Sexp::Nil => Value::Nil,
            Sexp::Boolean(b) => Value::Bool(*b),
            Sexp::Number(n) => Value::Number(*n),
            Sexp::Character(c) => Value::Char(*c),
            Sexp::String(s) => Value::String(s.clone()),
            Sexp::Symbol(s) => Value::Symbol(s.clone()),
            Sexp::Vector(_) => Value::Vector(vec![]), // Placeholder
            Sexp::Pair(_, _) => Value::Pair(0, 0),    // Placeholder
            Sexp::Quote(_) | Sexp::Quasiquote(_) | Sexp::Unquote(_) | Sexp::UnquoteSplicing(_) => {
                Value::Nil
            }
        }
    }

    /// Convert Sexp to source code string (for round-trip printing)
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
                // Handle proper list notation recursively
                // Build list of elements by traversing the pair chain
                let mut elements = Vec::new();
                elements.push(car.node.to_source());

                // Traverse cdr chain to collect all elements
                let mut current = cdr.as_ref();
                let mut _is_proper_list = true;
                while let Spanned {
                    node: Sexp::Pair(car2, cdr2),
                    ..
                } = current
                {
                    elements.push(car2.node.to_source());
                    current = cdr2.as_ref();
                }

                // Check if we ended on Nil (proper list) or something else (dotted pair)
                if let Spanned {
                    node: Sexp::Nil, ..
                } = current
                {
                    format!("({})", elements.join(" "))
                } else {
                    // Dotted pair: (car . cdr)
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

/// Spanned<T> extension for to_source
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
    // The transformer spec is stored as Sexp (will be expanded later via syntax-rules)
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

/// Tests for AST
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
    fn test_sexp_to_value() {
        assert_eq!(Sexp::Nil.to_value(), Value::Nil);
        assert_eq!(Sexp::Boolean(true).to_value(), Value::Bool(true));
        assert_eq!(Sexp::Number(42.0).to_value(), Value::Number(42.0));
        assert_eq!(
            Sexp::String("hello".to_string()).to_value(),
            Value::String("hello".to_string())
        );
        assert_eq!(
            Sexp::Symbol(Symbol::new("test")).to_value(),
            Value::Symbol(Symbol::new("test"))
        );
    }
}
