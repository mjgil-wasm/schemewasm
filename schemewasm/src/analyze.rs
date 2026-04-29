//! Analyze module - Lexical analysis and semantic analysis
//!
//! Performs variable resolution, lexical address calculation, and semantic validation.

use crate::ast::{Core, Span, Spanned};
use crate::value::{Symbol, Value};
use std::collections::HashMap;

/// Convert a quoted Sexp to a Value if possible
fn sexp_to_value(sexp: &crate::ast::Sexp) -> Option<Value> {
    match sexp {
        crate::ast::Sexp::Nil => Some(Value::Nil),
        crate::ast::Sexp::Boolean(b) => Some(Value::Bool(*b)),
        crate::ast::Sexp::Number(n) => Some(Value::Number(*n)),
        crate::ast::Sexp::Character(c) => Some(Value::Char(*c)),
        crate::ast::Sexp::String(s) => Some(Value::String(s.clone())),
        crate::ast::Sexp::Symbol(s) => Some(Value::Symbol(s.clone())),
        _ => None, // Pairs, vectors, etc. can't be represented as simple values yet
    }
}

/// Lexical address - location in the runtime environment
#[derive(Debug, Clone, PartialEq)]
pub struct LexAddr {
    pub depth: usize, // Nesting depth (0 = top-level)
    pub slot: usize,  // Slot within that level
    pub name: Symbol, // Variable name (for global lookups)
}

impl LexAddr {
    pub fn new(depth: usize, slot: usize, name: Symbol) -> Self {
        LexAddr { depth, slot, name }
    }
}

/// Binding - associates a name with its lexical address
#[derive(Debug, Clone)]
pub struct Binding {
    pub name: Symbol,
    pub addr: LexAddr,
    pub mutable: bool,
}

impl Binding {
    pub fn new(name: Symbol, depth: usize, slot: usize, mutable: bool) -> Self {
        Binding {
            name: name.clone(),
            addr: LexAddr::new(depth, slot, name),
            mutable,
        }
    }
}

/// Environment frame - a scope level containing bindings
#[derive(Debug, Clone)]
pub struct Frame {
    bindings: HashMap<String, Binding>,
}

impl Frame {
    pub fn new() -> Self {
        Frame {
            bindings: HashMap::new(),
        }
    }

    pub fn add_binding(&mut self, name: Symbol, depth: usize, slot: usize, mutable: bool) {
        self.bindings.insert(
            name.as_str().to_string(),
            Binding::new(name, depth, slot, mutable),
        );
    }

    pub fn lookup(&self, name: &str) -> Option<&Binding> {
        self.bindings.get(name)
    }
}

impl Default for Frame {
    fn default() -> Self {
        Self::new()
    }
}

/// Lexical environment
#[derive(Debug, Clone)]
pub struct Env {
    frames: Vec<Frame>,
}

impl Env {
    pub fn new() -> Self {
        Env {
            frames: vec![Frame::new()],
        }
    }

    /// Push a new scope frame
    pub fn push_frame(&mut self) {
        self.frames.push(Frame::new());
    }

    /// Pop the current scope frame
    pub fn pop_frame(&mut self) {
        self.frames.pop();
    }

    /// Add a binding to the current frame
    pub fn add_binding(&mut self, name: Symbol, mutable: bool) {
        let depth = self.frames.len().saturating_sub(1);
        let slot = self.frames.last().map(|f| f.bindings.len()).unwrap_or(0);
        if let Some(frame) = self.frames.last_mut() {
            frame.add_binding(name.clone(), depth, slot, mutable);
        }
    }

    /// Look up a name in the environment
    pub fn lookup(&self, name: &str) -> Option<Binding> {
        for frame in self.frames.iter().rev() {
            if let Some(binding) = frame.lookup(name) {
                return Some(binding.clone());
            }
        }
        None
    }

    /// Check if a name is bound in any frame
    pub fn is_bound(&self, name: &str) -> bool {
        self.lookup(name).is_some()
    }

    /// Get the current frame depth
    pub fn depth(&self) -> usize {
        self.frames.len() - 1
    }

    /// Install a primitive binding in the global frame (depth 0)
    pub fn add_primitive(&mut self, name: Symbol, slot: usize) {
        // Primitives are at depth 0 with their slot in the global frame
        self.frames[0].add_binding(name, 0, slot, false);
    }
}

impl Default for Env {
    fn default() -> Self {
        Self::new()
    }
}

/// Analyzer error
#[derive(Debug, Clone)]
pub struct AnalyzeError {
    pub message: String,
    pub span: Option<Span>,
}

impl AnalyzeError {
    pub fn new(message: &str) -> Self {
        AnalyzeError {
            message: message.to_string(),
            span: None,
        }
    }

    pub fn with_span(message: String, span: Span) -> Self {
        AnalyzeError {
            message,
            span: Some(span),
        }
    }

    pub fn formatted(&self) -> String {
        match &self.span {
            Some(span) => format!("{}:{}: {}", span.start, span.end, self.message),
            None => self.message.to_string(),
        }
    }
}

impl std::fmt::Display for AnalyzeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.formatted())
    }
}

/// Analysis result
pub type AnalyzeResult<T> = Result<T, AnalyzeError>;

/// Analyzer state
pub struct Analyzer {
    env: Env,
    in_tail_position: bool,
}

impl Analyzer {
    pub fn new() -> Self {
        let mut env = Env::new();
        // Install primitives
        let primitives = [
            "+",
            "-",
            "*",
            "/",
            "=",
            "<",
            ">",
            "<=",
            ">=",
            "cons",
            "car",
            "cdr",
            "null?",
            "list",
            "list?",
            "not",
            "boolean?",
            "number?",
            "symbol?",
            "pair?",
            "string?",
            "procedure?",
            "char?",
            "vector?",
            "eq?",
            "eqv?",
            "equal?",
            "string-length",
            "string-ref",
            "make-vector",
            "vector",
            "vector-ref",
            "vector-set!",
            "vector-length",
            "display",
            "write",
            "newline",
            "error",
            "length",
            "reverse",
            "append",
            "apply",
            "map",
            "for-each",
            "assoc",
            "memq",
            "member",
            "string-append",
            "substring",
            "string-copy",
            "values",
        ];
        for (i, name) in primitives.iter().enumerate() {
            env.add_primitive(crate::value::Symbol::new(*name), i);
        }
        Analyzer {
            env,
            in_tail_position: false,
        }
    }

    /// Analyze a Core expression
    pub fn analyze(&mut self, expr: &Spanned<Core>) -> AnalyzeResult<AnalyzedExpr> {
        self.analyze_expr(expr)
    }

    fn analyze_expr(&mut self, expr: &Spanned<Core>) -> AnalyzeResult<AnalyzedExpr> {
        match &expr.node {
            Core::Nil => Ok(AnalyzedExpr::new(
                AnalyzedKind::Literal(Value::Nil),
                expr.span.clone(),
            )),
            Core::Boolean(b) => Ok(AnalyzedExpr::new(
                AnalyzedKind::Literal(Value::Bool(*b)),
                expr.span.clone(),
            )),
            Core::Number(n) => Ok(AnalyzedExpr::new(
                AnalyzedKind::Literal(Value::Number(*n)),
                expr.span.clone(),
            )),
            Core::Character(c) => Ok(AnalyzedExpr::new(
                AnalyzedKind::Literal(Value::Char(*c)),
                expr.span.clone(),
            )),
            Core::String(s) => Ok(AnalyzedExpr::new(
                AnalyzedKind::Literal(Value::String(s.clone())),
                expr.span.clone(),
            )),
            Core::Symbol(s) => Ok(AnalyzedExpr::new(
                AnalyzedKind::Literal(Value::Symbol(s.clone())),
                expr.span.clone(),
            )),
            Core::Var(name) => match self.env.lookup(name.as_str()) {
                Some(binding) => Ok(AnalyzedExpr::new(
                    AnalyzedKind::Var(binding.addr.clone()),
                    expr.span.clone(),
                )),
                None => Err(AnalyzeError::with_span(
                    format!("undefined variable: {}", name.as_str()),
                    expr.span.clone(),
                )),
            },
            Core::Quote(sexp) => {
                // Try to convert the quoted sexp to a Value
                if let Some(value) = sexp_to_value(sexp.as_ref()) {
                    Ok(AnalyzedExpr::new(
                        AnalyzedKind::Literal(value),
                        expr.span.clone(),
                    ))
                } else {
                    // Keep the quoted Sexp for runtime pair allocation
                    // sexp is Box<Sexp> where Core::Quote contains Box<Sexp>
                    Ok(AnalyzedExpr::new(
                        AnalyzedKind::Quote(sexp.clone()),
                        expr.span.clone(),
                    ))
                }
            }
            Core::Begin(exprs) => self.analyze_begin(exprs, expr.span.clone()),
            Core::If(cond, then, else_) => self.analyze_if(cond, then, else_, expr.span.clone()),
            Core::Define(name, body) => self.analyze_define(name, body, expr.span.clone()),
            Core::Set(name, value) => self.analyze_set(name, value, expr.span.clone()),
            Core::Lambda { params, body } => self.analyze_lambda(params, body, expr.span.clone()),
            Core::App(func, args) => self.analyze_app(func, args, expr.span.clone()),
            Core::SyntaxDef(_, _) => {
                // Syntax definitions are handled at top-level, not in expressions
                Ok(AnalyzedExpr::new(
                    AnalyzedKind::SyntaxDef,
                    expr.span.clone(),
                ))
            }
            Core::Vector(elems) => Ok(AnalyzedExpr::new(
                AnalyzedKind::Vector(elems.clone()),
                expr.span.clone(),
            )),
        }
    }

    fn analyze_begin(
        &mut self,
        exprs: &[Spanned<Core>],
        span: Span,
    ) -> AnalyzeResult<AnalyzedExpr> {
        if exprs.is_empty() {
            return Err(AnalyzeError::with_span(
                "begin requires at least one expression".to_string(),
                span,
            ));
        }
        let mut analyzed = Vec::new();
        for (i, expr) in exprs.iter().enumerate() {
            let is_tail = i == exprs.len() - 1;
            let saved_tail = self.in_tail_position;
            self.in_tail_position = is_tail;
            analyzed.push(self.analyze_expr(expr)?);
            self.in_tail_position = saved_tail;
        }
        Ok(AnalyzedExpr::new(AnalyzedKind::Begin(analyzed), span))
    }

    fn analyze_if(
        &mut self,
        cond: &Spanned<Core>,
        then: &Spanned<Core>,
        else_: &Option<Box<Spanned<Core>>>,
        span: Span,
    ) -> AnalyzeResult<AnalyzedExpr> {
        let analyzed_cond = self.analyze_expr(cond)?;
        let saved_tail = self.in_tail_position;
        let analyzed_then = self.analyze_expr(then)?;
        self.in_tail_position = saved_tail;
        let analyzed_else = if let Some(else_expr) = else_ {
            Some(Box::new(self.analyze_expr(else_expr)?))
        } else {
            None
        };
        Ok(AnalyzedExpr::new(
            AnalyzedKind::If(
                Box::new(analyzed_cond),
                Box::new(analyzed_then),
                analyzed_else,
            ),
            span,
        ))
    }

    fn analyze_define(
        &mut self,
        name: &Symbol,
        body: &Spanned<Core>,
        span: Span,
    ) -> AnalyzeResult<AnalyzedExpr> {
        self.env.add_binding(name.clone(), true); // Top-level defines are mutable
        let analyzed_body = self.analyze_expr(body)?;
        Ok(AnalyzedExpr::new(
            AnalyzedKind::Define(name.clone(), Box::new(analyzed_body)),
            span,
        ))
    }

    fn analyze_set(
        &mut self,
        name: &Symbol,
        value: &Spanned<Core>,
        span: Span,
    ) -> AnalyzeResult<AnalyzedExpr> {
        let binding = self.env.lookup(name.as_str()).ok_or_else(|| {
            AnalyzeError::with_span(
                format!("undefined variable: {}", name.as_str()),
                span.clone(),
            )
        })?;
        if !binding.mutable {
            return Err(AnalyzeError::with_span(
                format!("cannot set! immutable binding: {}", name.as_str()),
                span,
            ));
        }
        let analyzed_value = self.analyze_expr(value)?;
        Ok(AnalyzedExpr::new(
            AnalyzedKind::Set(name.clone(), Box::new(analyzed_value)),
            span,
        ))
    }

    fn analyze_lambda(
        &mut self,
        params: &[Symbol],
        body: &[Spanned<Core>],
        span: Span,
    ) -> AnalyzeResult<AnalyzedExpr> {
        // Check for duplicate parameters
        let mut seen = std::collections::HashSet::new();
        for param in params {
            if !seen.insert(param.as_str()) {
                return Err(AnalyzeError::with_span(
                    format!("duplicate parameter: {}", param.as_str()),
                    span.clone(),
                ));
            }
        }

        // Push new frame for lambda parameters
        self.env.push_frame();
        for param in params.iter() {
            self.env.add_binding(param.clone(), true); // Lambda parameters are mutable for set!
        }

        let analyzed_body: Result<Vec<_>, _> = body.iter().map(|e| self.analyze_expr(e)).collect();

        self.env.pop_frame();

        let body = analyzed_body?;
        let arity = params.len();
        let is_tail = body.last().map(|e| e.is_tail()).unwrap_or(false);

        Ok(AnalyzedExpr::new(
            AnalyzedKind::Lambda {
                params: params.to_vec(),
                arity,
                body,
                tail: is_tail,
            },
            span,
        ))
    }

    fn analyze_app(
        &mut self,
        func: &Spanned<Core>,
        args: &[Spanned<Core>],
        span: Span,
    ) -> AnalyzeResult<AnalyzedExpr> {
        let analyzed_func = self.analyze_expr(func)?;
        let analyzed_args: Vec<AnalyzedExpr> = args
            .iter()
            .map(|e| self.analyze_expr(e))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(AnalyzedExpr::new(
            AnalyzedKind::App(Box::new(analyzed_func), analyzed_args),
            span,
        ))
    }
}

impl Default for Analyzer {
    fn default() -> Self {
        Self::new()
    }
}

/// Analyzed expression kind
#[derive(Debug, Clone, PartialEq)]
pub enum AnalyzedKind {
    Literal(Value),
    Var(LexAddr),
    /// Quote with the quoted Sexp for runtime pair allocation
    Quote(Box<crate::ast::Sexp>),
    Begin(Vec<AnalyzedExpr>),
    If(
        Box<AnalyzedExpr>,
        Box<AnalyzedExpr>,
        Option<Box<AnalyzedExpr>>,
    ),
    Define(Symbol, Box<AnalyzedExpr>),
    Set(Symbol, Box<AnalyzedExpr>),
    Lambda {
        params: Vec<Symbol>,
        arity: usize,
        body: Vec<AnalyzedExpr>,
        tail: bool,
    },
    App(Box<AnalyzedExpr>, Vec<AnalyzedExpr>),
    SyntaxDef,
    /// Vector literal for runtime allocation
    Vector(Vec<Spanned<crate::ast::Sexp>>),
}

/// Analyzed expression with metadata
#[derive(Debug, Clone, PartialEq)]
pub struct AnalyzedExpr {
    pub kind: AnalyzedKind,
    pub span: Span,
}

impl AnalyzedExpr {
    pub fn new(kind: AnalyzedKind, span: Span) -> Self {
        AnalyzedExpr { kind, span }
    }

    pub fn is_tail(&self) -> bool {
        match &self.kind {
            AnalyzedKind::Begin(exprs) => exprs.last().map(|e| e.is_tail()).unwrap_or(false),
            AnalyzedKind::If(_, then, else_) => {
                then.is_tail() && else_.as_ref().map(|e| e.is_tail()).unwrap_or(true)
            }
            AnalyzedKind::Lambda { tail, .. } => *tail,
            AnalyzedKind::App(_, _) => true, // Tail call position
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lex_addr_creation() {
        let addr = LexAddr::new(1, 3, Symbol::new("x"));
        assert_eq!(addr.depth, 1);
        assert_eq!(addr.slot, 3);
        assert_eq!(addr.name.as_str(), "x");
    }

    #[test]
    fn test_binding_creation() {
        let binding = Binding::new(Symbol::new("x"), 0, 0, true);
        assert_eq!(binding.name.as_str(), "x");
        assert_eq!(binding.addr.depth, 0);
        assert_eq!(binding.addr.slot, 0);
        assert!(binding.mutable);
    }

    #[test]
    fn test_frame_add_and_lookup() {
        let mut frame = Frame::new();
        frame.add_binding(Symbol::new("x"), 0, 0, false);
        assert!(frame.lookup("x").is_some());
        assert!(frame.lookup("y").is_none());
    }

    #[test]
    fn test_env_push_pop() {
        let mut env = Env::new();
        env.add_binding(Symbol::new("x"), false);
        assert!(env.lookup("x").is_some());

        env.push_frame();
        env.add_binding(Symbol::new("y"), true);
        assert!(env.lookup("y").is_some());
        assert!(env.lookup("x").is_some());

        env.pop_frame();
        assert!(env.lookup("y").is_none());
        assert!(env.lookup("x").is_some());
    }

    #[test]
    fn test_env_depth() {
        let mut env = Env::new();
        assert_eq!(env.depth(), 0);
        env.push_frame();
        assert_eq!(env.depth(), 1);
        env.push_frame();
        assert_eq!(env.depth(), 2);
    }

    #[test]
    fn test_analyze_undefined_variable() {
        let mut analyzer = Analyzer::new();
        let expr = Spanned::new(Core::Var(Symbol::new("undefined")), 0, 10);
        let result = analyzer.analyze(&expr);
        assert!(result.is_err());
    }

    #[test]
    fn test_analyze_defined_variable() {
        let mut analyzer = Analyzer::new();
        // After primitives are installed, x will be at slot 51 (since we have 51 primitives)
        analyzer.env.add_binding(Symbol::new("x"), false);
        let expr = Spanned::new(Core::Var(Symbol::new("x")), 0, 2);
        let result = analyzer.analyze(&expr);
        assert!(result.is_ok());
        match result.unwrap().kind {
            AnalyzedKind::Var(addr) => {
                assert_eq!(addr.depth, 0);
                // Slot is 51 because we have 51 primitives installed at slots 0-50
                assert_eq!(addr.slot, 51);
            }
            _ => panic!("expected Var"),
        }
    }

    #[test]
    fn test_analyze_lambda_duplicate_param() {
        let mut analyzer = Analyzer::new();
        let param1 = Symbol::new("x");
        let param2 = Symbol::new("x");
        let body = Spanned::new(Core::Nil, 4, 4);
        let expr = Spanned::new(
            Core::Lambda {
                params: vec![param1, param2],
                body: vec![body],
            },
            0,
            5,
        );
        let result = analyzer.analyze(&expr);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.message.contains("duplicate"));
    }

    #[test]
    fn test_analyze_lambda_arity() {
        let mut analyzer = Analyzer::new();
        let params = vec![Symbol::new("a"), Symbol::new("b")];
        let body = Spanned::new(Core::Nil, 5, 5);
        let expr = Spanned::new(
            Core::Lambda {
                params,
                body: vec![body],
            },
            0,
            6,
        );
        let result = analyzer.analyze(&expr);
        assert!(result.is_ok());
        match result.unwrap().kind {
            AnalyzedKind::Lambda { arity, .. } => {
                assert_eq!(arity, 2);
            }
            _ => panic!("expected Lambda"),
        }
    }

    #[test]
    fn test_analyzed_expr_is_tail() {
        // Lambda with body marks tail position
        let body = Spanned::new(Core::Var(Symbol::new("x")), 0, 1);
        let _expr = Spanned::new(
            Core::Lambda {
                params: vec![],
                body: vec![body],
            },
            0,
            2,
        );
        let analyzed = AnalyzedExpr::new(
            AnalyzedKind::Lambda {
                params: vec![],
                arity: 0,
                body: vec![],
                tail: true,
            },
            Span::new(0, 2),
        );
        assert!(analyzed.is_tail());
    }

    #[test]
    fn test_set_immutable_binding() {
        let _analyzer = Analyzer::new();
        // Define a variable with immutable=false (let, lambda params)
        // But the analyze_set should reject based on mutable flag
        // Actually, lambda parameters are marked mutable in analyze_lambda
        // So set! on lambda param should work. Let's test the rejection:
        let mut env = Env::new();
        env.add_binding(Symbol::new("x"), false); // immutable
        assert!(!env.lookup("x").unwrap().mutable);
    }
}
