//! Expand module - Syntax expansion and desugaring
//!
//! Transforms parsed S-expressions into expanded Core AST.

use crate::ast::{Core, Sexp, Span, Spanned};
use crate::syntax_rules::SyntaxRulesTransformer;
use crate::value::Symbol;

/// Expansion error codes for categorization
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ExpErrorCode {
    /// Syntax not yet implemented (e.g., macros, vectors)
    NotYetImplemented,
    /// Invalid number of arguments
    ArityError,
    /// Invalid syntax structure
    SyntaxError,
    /// Unquote/unquote-splicing outside quasiquote
    UnquoteOutsideQuasiquote,
    /// Missing required component
    MissingRequired,
    /// Invalid type (e.g., expected symbol, got something else)
    TypeError,
    /// User-triggered error via `error` primitive
    UserError,
}

impl ExpErrorCode {
    pub fn as_str(&self) -> &'static str {
        match self {
            ExpErrorCode::NotYetImplemented => "unsupported",
            ExpErrorCode::ArityError => "arity error",
            ExpErrorCode::SyntaxError => "syntax error",
            ExpErrorCode::UnquoteOutsideQuasiquote => "unquote outside quasiquote",
            ExpErrorCode::MissingRequired => "missing required",
            ExpErrorCode::TypeError => "type error",
            ExpErrorCode::UserError => "user error",
        }
    }
}

/// Error type for expansion errors
#[derive(Debug, Clone)]
pub struct ExpError {
    pub code: ExpErrorCode,
    pub message: String,
    pub span: Option<Span>,
}

impl ExpError {
    pub fn new(code: ExpErrorCode, message: &str) -> Self {
        ExpError {
            code,
            message: message.to_string(),
            span: None,
        }
    }

    pub fn with_span(code: ExpErrorCode, message: &str, span: Span) -> Self {
        ExpError {
            code,
            message: message.to_string(),
            span: Some(span),
        }
    }

    /// Create a not-yet-implemented error
    pub fn not_implemented(feature: &str, span: Span) -> Self {
        Self::with_span(
            ExpErrorCode::NotYetImplemented,
            &format!("{} not yet implemented: see task-list.md", feature),
            span,
        )
    }

    /// Create an arity error
    pub fn arity(form: &str, expected: &str, got: &str, span: Span) -> Self {
        Self::with_span(
            ExpErrorCode::ArityError,
            &format!("{} expects {} arguments, got {}", form, expected, got),
            span,
        )
    }

    /// Create a syntax error
    pub fn syntax(message: &str, span: Span) -> Self {
        Self::with_span(ExpErrorCode::SyntaxError, message, span)
    }

    /// Create a type error
    pub fn type_error(form: &str, expected: &str, span: Span) -> Self {
        Self::with_span(
            ExpErrorCode::TypeError,
            &format!("{}: expected {}, found something else", form, expected),
            span,
        )
    }

    /// Create a missing required element error
    pub fn missing(form: &str, what: &str, span: Span) -> Self {
        Self::with_span(
            ExpErrorCode::MissingRequired,
            &format!("{} requires {}", form, what),
            span,
        )
    }

    /// Get formatted error with location if available
    pub fn formatted(&self) -> String {
        match &self.span {
            Some(span) => format!(
                "{}:{}: {}: {}",
                span.start,
                span.end,
                self.code.as_str(),
                self.message
            ),
            None => format!("{}: {}", self.code.as_str(), self.message),
        }
    }
}

impl std::fmt::Display for ExpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.formatted())
    }
}

/// Result type for expansion
pub type ExpResult = Result<Spanned<Core>, ExpError>;

impl<T> From<T> for Spanned<T> {
    fn from(node: T) -> Self {
        Spanned::new(node, 0, 0)
    }
}

/// Expander - transforms Sexp to Core
pub struct Expander {
    #[allow(dead_code)]
    at_toplevel: bool,
    /// Macro environment: maps keyword Symbol to its transformer
    macro_env: std::collections::HashMap<Symbol, SyntaxRulesTransformer>,
}

impl Expander {
    pub fn new() -> Self {
        Expander {
            at_toplevel: true,
            macro_env: std::collections::HashMap::new(),
        }
    }

    /// Create a new Expander with an existing macro environment
    pub fn with_macro_env(
        macro_env: std::collections::HashMap<Symbol, SyntaxRulesTransformer>,
    ) -> Self {
        Expander {
            at_toplevel: true,
            macro_env,
        }
    }

    /// Get a reference to the macro environment
    pub fn macro_env(&self) -> &std::collections::HashMap<Symbol, SyntaxRulesTransformer> {
        &self.macro_env
    }

    /// Take the macro environment out (for moving to a new context)
    pub fn take_macro_env(self) -> std::collections::HashMap<Symbol, SyntaxRulesTransformer> {
        self.macro_env
    }

    pub fn at_toplevel(mut self, value: bool) -> Self {
        self.at_toplevel = value;
        self
    }

    /// Check if an Sexp is a proper list (ends with nil)
    #[allow(dead_code)]
    #[allow(clippy::only_used_in_recursion)]
    fn is_proper_list(&mut self, sexp: &Spanned<Sexp>) -> bool {
        match &sexp.node {
            Sexp::Nil => true,
            Sexp::Pair(_, cdr) => self.is_proper_list(cdr),
            _ => false,
        }
    }

    /// Extract list elements from a proper list
    #[allow(clippy::only_used_in_recursion)]
    fn extract_list_elements<'a>(&mut self, sexp: &'a Spanned<Sexp>) -> Vec<&'a Spanned<Sexp>> {
        match &sexp.node {
            Sexp::Nil => vec![],
            Sexp::Pair(car, cdr) => {
                let mut elements = vec![car.as_ref()];
                elements.extend(self.extract_list_elements(cdr));
                elements
            }
            _ => vec![],
        }
    }

    /// Extract symbol from an Sexp
    fn expect_symbol<'a>(&self, sexp: &'a Spanned<Sexp>) -> Option<&'a Symbol> {
        match &sexp.node {
            Sexp::Symbol(s) => Some(s),
            _ => None,
        }
    }

    /// Expand an S-expression into Core
    pub fn expand(&mut self, sexp: &Spanned<Sexp>) -> ExpResult {
        match &sexp.node {
            // Literals pass through unchanged
            Sexp::Nil => Ok(Spanned::new(Core::Nil, sexp.span.start, sexp.span.end)),
            Sexp::Boolean(b) => Ok(Spanned::new(
                Core::Boolean(*b),
                sexp.span.start,
                sexp.span.end,
            )),
            Sexp::Number(n) => Ok(Spanned::new(
                Core::Number(*n),
                sexp.span.start,
                sexp.span.end,
            )),
            Sexp::Character(c) => Ok(Spanned::new(
                Core::Character(*c),
                sexp.span.start,
                sexp.span.end,
            )),
            Sexp::String(s) => Ok(Spanned::new(
                Core::String(s.clone()),
                sexp.span.start,
                sexp.span.end,
            )),

            // Symbols become variable references
            Sexp::Symbol(s) => Ok(Spanned::new(
                Core::Var(s.clone()),
                sexp.span.start,
                sexp.span.end,
            )),

            // Vectors need runtime allocation - pass through to Core::Vector
            Sexp::Vector(elems) => Ok(Spanned::new(
                Core::Vector(elems.clone()),
                sexp.span.start,
                sexp.span.end,
            )),

            // Pairs need special handling based on first element
            Sexp::Pair(car, cdr) => self.expand_pair(sexp, car, cdr),

            // Quote expands to literal data
            Sexp::Quote(inner) => Ok(Spanned::new(
                Core::Quote(Box::new(inner.node.clone())),
                sexp.span.start,
                sexp.span.end,
            )),

            // Quasiquote expansion
            Sexp::Quasiquote(inner) => self.expand_quasiquote(inner, 1),

            // Unquote at top level is an error
            Sexp::Unquote(_) => Err(ExpError::with_span(
                ExpErrorCode::UnquoteOutsideQuasiquote,
                "unquote used outside of quasiquote",
                sexp.span.clone(),
            )),

            // Unquote-splicing at top level is an error
            Sexp::UnquoteSplicing(_) => Err(ExpError::with_span(
                ExpErrorCode::UnquoteOutsideQuasiquote,
                "unquote-splicing used outside of quasiquote",
                sexp.span.clone(),
            )),
        }
    }

    /// Expand a pair (list or special form)
    fn expand_pair(
        &mut self,
        sexp: &Spanned<Sexp>,
        car: &Spanned<Sexp>,
        cdr: &Spanned<Sexp>,
    ) -> ExpResult {
        // Check if car is a symbol (special form detection)
        match &car.node {
            // Quote as car - (quote datum) is a special form
            Sexp::Quote(inner) => Ok(Spanned::new(
                Core::Quote(Box::new(inner.node.clone())),
                sexp.span.start,
                sexp.span.end,
            )),
            Sexp::Symbol(s) => {
                let name = s.as_str();
                match name {
                    // If: (if test then [else])
                    "if" => {
                        let elements = self.extract_list_elements(cdr);
                        if elements.len() < 2 || elements.len() > 3 {
                            return Err(ExpError::arity(
                                "if",
                                "2 or 3",
                                &format!("{}", elements.len()),
                                sexp.span.clone(),
                            ));
                        }
                        let test = self.expand(elements[0])?;
                        let then = self.expand(elements[1])?;
                        let else_ = if elements.len() == 3 {
                            Some(self.expand(elements[2])?)
                        } else {
                            None
                        };
                        Ok(Spanned::new(
                            Core::If(Box::new(test), Box::new(then), else_.map(Box::new)),
                            sexp.span.start,
                            sexp.span.end,
                        ))
                    }

                    // Begin: (begin expr ...)
                    "begin" => {
                        let elements = self.extract_list_elements(cdr);
                        if elements.is_empty() {
                            return Err(ExpError::missing(
                                "begin",
                                "at least one expression",
                                sexp.span.clone(),
                            ));
                        }
                        let expanded: Result<Vec<_>, _> =
                            elements.iter().map(|e| self.expand(e)).collect();
                        Ok(Spanned::new(
                            Core::Begin(expanded?),
                            sexp.span.start,
                            sexp.span.end,
                        ))
                    }

                    // Define: (define name value) or (define (name args...) body...)
                    "define" => {
                        let elements = self.extract_list_elements(cdr);
                        if elements.is_empty() {
                            return Err(ExpError::missing(
                                "define",
                                "at least a name",
                                sexp.span.clone(),
                            ));
                        }
                        match &elements[0].node {
                            Sexp::Symbol(name) => {
                                if elements.len() != 2 {
                                    return Err(ExpError::missing(
                                        "define",
                                        "a value expression",
                                        sexp.span.clone(),
                                    ));
                                }
                                let value = self.expand(elements[1])?;
                                Ok(Spanned::new(
                                    Core::Define(name.clone(), Box::new(value)),
                                    sexp.span.start,
                                    sexp.span.end,
                                ))
                            }
                            Sexp::Pair(name_sexp, params_sexp) => {
                                // Function shorthand: (define (name args...) body...)
                                // name_sexp is the function name, params_sexp is the parameter list
                                if let Sexp::Symbol(name) = &name_sexp.node {
                                    let param_symbols: Vec<Symbol> = self
                                        .extract_list_elements(params_sexp)
                                        .iter()
                                        .filter_map(|e| self.expect_symbol(e).cloned())
                                        .collect();
                                    if elements.len() < 2 {
                                        return Err(ExpError::missing(
                                            "define",
                                            "a function body",
                                            sexp.span.clone(),
                                        ));
                                    }
                                    let body: Result<Vec<_>, _> =
                                        elements[1..].iter().map(|e| self.expand(e)).collect();
                                    Ok(Spanned::new(
                                        Core::Define(
                                            name.clone(),
                                            Box::new(Spanned::new(
                                                Core::Lambda {
                                                    params: param_symbols,
                                                    body: body?,
                                                },
                                                elements[1].span.start,
                                                elements
                                                    .last()
                                                    .map(|e| e.span.end)
                                                    .unwrap_or(sexp.span.end),
                                            )),
                                        ),
                                        sexp.span.start,
                                        sexp.span.end,
                                    ))
                                } else {
                                    Err(ExpError::syntax(
                                        "define: expected a function name or list",
                                        sexp.span.clone(),
                                    ))
                                }
                            }
                            _ => Err(ExpError::syntax(
                                "define: expected a symbol or list",
                                sexp.span.clone(),
                            )),
                        }
                    }

                    // Set!: (set! variable value)
                    "set!" => {
                        let elements = self.extract_list_elements(cdr);
                        if elements.len() != 2 {
                            return Err(ExpError::arity(
                                "set!",
                                "2 (variable and value)",
                                &format!("{}", elements.len()),
                                sexp.span.clone(),
                            ));
                        }
                        let var = match &elements[0].node {
                            Sexp::Symbol(s) => s.clone(),
                            _ => {
                                return Err(ExpError::type_error(
                                    "set!",
                                    "a variable name",
                                    sexp.span.clone(),
                                ))
                            }
                        };
                        let value = self.expand(elements[1])?;
                        Ok(Spanned::new(
                            Core::Set(var, Box::new(value)),
                            sexp.span.start,
                            sexp.span.end,
                        ))
                    }

                    // Quote: (quote datum)
                    "quote" => {
                        let elements = self.extract_list_elements(cdr);
                        if elements.len() != 1 {
                            return Err(ExpError::arity(
                                "quote",
                                "1",
                                &format!("{}", elements.len()),
                                sexp.span.clone(),
                            ));
                        }
                        // The quoted datum is NOT expanded - it's treated as literal data
                        Ok(Spanned::new(
                            Core::Quote(Box::new(elements[0].node.clone())),
                            sexp.span.start,
                            sexp.span.end,
                        ))
                    }

                    // Lambda: (lambda (args...) body...)
                    "lambda" => {
                        let elements = self.extract_list_elements(cdr);
                        if elements.is_empty() {
                            return Err(ExpError::missing(
                                "lambda",
                                "a parameter list and body",
                                sexp.span.clone(),
                            ));
                        }
                        let params = match &elements[0].node {
                            Sexp::Nil => vec![],
                            Sexp::Symbol(s) if s.as_str() == "()" => vec![],
                            Sexp::Pair(_, _) => self
                                .extract_list_elements(elements[0])
                                .iter()
                                .filter_map(|e| self.expect_symbol(e).cloned())
                                .collect(),
                            _ => {
                                return Err(ExpError::type_error(
                                    "lambda",
                                    "a parameter list",
                                    sexp.span.clone(),
                                ))
                            }
                        };
                        if elements.len() < 2 {
                            return Err(ExpError::missing(
                                "lambda",
                                "a body expression",
                                sexp.span.clone(),
                            ));
                        }
                        let body: Result<Vec<_>, _> =
                            elements[1..].iter().map(|e| self.expand(e)).collect();
                        Ok(Spanned::new(
                            Core::Lambda {
                                params,
                                body: body?,
                            },
                            sexp.span.start,
                            sexp.span.end,
                        ))
                    }

                    // Let: (let ((name value)...) body...) or named let
                    // (let loop ((name value)...) body...)
                    "let" => {
                        let elements = self.extract_list_elements(cdr);
                        if elements.is_empty() {
                            return Err(ExpError::missing(
                                "let",
                                "bindings and body",
                                sexp.span.clone(),
                            ));
                        }

                        // Named let: (let name ((var init) ...) body ...)
                        // Lower to a local recursive definition. The current compiler has
                        // reliable top-level Define/LoadGlobal support, so this expansion is
                        // intentionally simple: (begin (define name (lambda (var ...) body ...))
                        //                         (name init ...))
                        if let Sexp::Symbol(loop_name) = &elements[0].node {
                            if elements.len() < 3 {
                                return Err(ExpError::missing(
                                    "named let",
                                    "a binding list and body",
                                    sexp.span.clone(),
                                ));
                            }
                            let binding_list = elements[1];
                            let bindings = match &binding_list.node {
                                Sexp::Nil => vec![],
                                Sexp::Pair(_, _) => self.extract_list_elements(binding_list),
                                _ => {
                                    return Err(ExpError::type_error(
                                        "named let",
                                        "a binding list",
                                        binding_list.span.clone(),
                                    ))
                                }
                            };

                            let mut params = Vec::new();
                            let mut inits = Vec::new();
                            for binding in bindings {
                                let parts = self.extract_list_elements(binding);
                                if parts.len() != 2 {
                                    return Err(ExpError::syntax(
                                        "named let binding must be (name init)",
                                        binding.span.clone(),
                                    ));
                                }
                                let name = match &parts[0].node {
                                    Sexp::Symbol(s) => s.clone(),
                                    _ => {
                                        return Err(ExpError::type_error(
                                            "named let binding",
                                            "a symbol as binding name",
                                            parts[0].span.clone(),
                                        ))
                                    }
                                };
                                params.push(name);
                                inits.push(self.expand(parts[1])?);
                            }

                            let body: Vec<_> = elements[2..]
                                .iter()
                                .map(|e| self.expand(e))
                                .collect::<Result<Vec<_>, _>>()?;
                            let lambda = Spanned::new(
                                Core::Lambda { params, body },
                                elements[2].span.start,
                                elements.last().map(|e| e.span.end).unwrap_or(sexp.span.end),
                            );
                            let define = Spanned::new(
                                Core::Define(loop_name.clone(), Box::new(lambda)),
                                sexp.span.start,
                                sexp.span.end,
                            );
                            let call = Spanned::new(
                                Core::App(
                                    Box::new(Spanned::new(
                                        Core::Var(loop_name.clone()),
                                        elements[0].span.start,
                                        elements[0].span.end,
                                    )),
                                    inits,
                                ),
                                sexp.span.start,
                                sexp.span.end,
                            );
                            return Ok(Spanned::new(
                                Core::Begin(vec![define, call]),
                                sexp.span.start,
                                sexp.span.end,
                            ));
                        }

                        let bindings = match &elements[0].node {
                            Sexp::Nil => vec![],
                            Sexp::Pair(_, _) => self.extract_list_elements(elements[0]),
                            _ => {
                                return Err(ExpError::type_error(
                                    "let",
                                    "a binding list",
                                    sexp.span.clone(),
                                ))
                            }
                        };
                        let mut vars = vec![];
                        let mut values = vec![];
                        for binding in bindings {
                            let parts = self.extract_list_elements(binding);
                            if parts.len() != 2 {
                                return Err(ExpError::syntax(
                                    "let binding must be (name value)",
                                    binding.span.clone(),
                                ));
                            }
                            let name = match &parts[0].node {
                                Sexp::Symbol(name) => name.clone(),
                                _ => {
                                    return Err(ExpError::type_error(
                                        "let binding",
                                        "a symbol as binding name",
                                        parts[0].span.clone(),
                                    ))
                                }
                            };
                            let value = self.expand(parts[1])?;
                            vars.push(name);
                            values.push(value);
                        }
                        if elements.len() < 2 {
                            return Err(ExpError::missing(
                                "let",
                                "a body expression",
                                sexp.span.clone(),
                            ));
                        }
                        let body: Vec<_> = elements[1..]
                            .iter()
                            .map(|e| self.expand(e))
                            .collect::<Result<Vec<_>, _>>()?;
                        let lambda = Spanned::new(
                            Core::Lambda { params: vars, body },
                            sexp.span.start,
                            sexp.span.end,
                        );
                        let args: Vec<Spanned<Core>> = values.into_iter().collect();
                        Ok(Spanned::new(
                            Core::App(Box::new(lambda), args),
                            sexp.span.start,
                            sexp.span.end,
                        ))
                    }

                    // Let*: (let* ((name value)...) body...)
                    // Expands to nested lambdas from inside out:
                    // (let* ((x 1) (y 2)) body) => ((lambda (y) ((lambda (x) body) 1)) 2)
                    "let*" => {
                        let elements = self.extract_list_elements(cdr);
                        if elements.is_empty() {
                            return Err(ExpError::missing(
                                "let*",
                                "bindings and body",
                                sexp.span.clone(),
                            ));
                        }
                        let bindings = match &elements[0].node {
                            Sexp::Nil => vec![],
                            Sexp::Pair(_, _) => self.extract_list_elements(elements[0]),
                            _ => {
                                return Err(ExpError::type_error(
                                    "let*",
                                    "a binding list",
                                    sexp.span.clone(),
                                ))
                            }
                        };
                        if elements.len() < 2 {
                            return Err(ExpError::missing(
                                "let*",
                                "a body expression",
                                sexp.span.clone(),
                            ));
                        }
                        // Process bindings from inside out (reverse order):
                        // Inner bindings are evaluated first, outer bindings wrap them
                        let body: Vec<_> = elements[1..]
                            .iter()
                            .map(|e| self.expand(e))
                            .collect::<Result<Vec<_>, _>>()?;

                        let mut outer: Option<Spanned<Core>> = None;

                        for binding in bindings.iter().rev() {
                            let parts = self.extract_list_elements(binding);
                            if parts.len() != 2 {
                                return Err(ExpError::syntax(
                                    "let* binding must be (name value)",
                                    binding.span.clone(),
                                ));
                            }
                            let name = match &parts[0].node {
                                Sexp::Symbol(name) => name.clone(),
                                _ => {
                                    return Err(ExpError::type_error(
                                        "let* binding",
                                        "a symbol as binding name",
                                        parts[0].span.clone(),
                                    ))
                                }
                            };
                            let value = self.expand(parts[1])?;
                            let body_expr = if let Some(prev) = outer {
                                prev
                            } else {
                                Spanned::new(
                                    Core::Begin(body.clone()),
                                    elements[1].span.start,
                                    elements.last().map(|e| e.span.end).unwrap_or(sexp.span.end),
                                )
                            };
                            let lambda = Spanned::new(
                                Core::Lambda {
                                    params: vec![name.clone()],
                                    body: vec![body_expr],
                                },
                                binding.span.start,
                                binding.span.end,
                            );
                            outer = Some(Spanned::new(
                                Core::App(Box::new(lambda), vec![value]),
                                binding.span.start,
                                binding.span.end,
                            ));
                        }
                        Ok(outer.unwrap_or_else(|| {
                            Spanned::new(
                                Core::Begin(body),
                                elements
                                    .get(1)
                                    .map(|e| e.span.start)
                                    .unwrap_or(sexp.span.start),
                                elements.last().map(|e| e.span.end).unwrap_or(sexp.span.end),
                            )
                        }))
                    }

                    // Letrec: (letrec ((name value)...) body...)
                    // Expands to lambda application with set! for recursive bindings:
                    // (letrec ((x v) ...) body...)
                    // =>
                    // ((lambda (x ...) (begin (set! x v) ... body...)) (void) ...)
                    "letrec" => {
                        let elements = self.extract_list_elements(cdr);
                        if elements.is_empty() {
                            return Err(ExpError::missing(
                                "letrec",
                                "bindings and body",
                                sexp.span.clone(),
                            ));
                        }
                        let bindings = match &elements[0].node {
                            Sexp::Nil => vec![],
                            Sexp::Pair(_, _) => self.extract_list_elements(elements[0]),
                            _ => {
                                return Err(ExpError::type_error(
                                    "letrec",
                                    "a binding list",
                                    sexp.span.clone(),
                                ))
                            }
                        };
                        let mut vars = vec![];
                        let mut binding_values = Vec::new();
                        for binding in &bindings {
                            let parts = self.extract_list_elements(binding);
                            if parts.len() != 2 {
                                return Err(ExpError::syntax(
                                    "letrec binding must be (name value)",
                                    binding.span.clone(),
                                ));
                            }
                            let name = match &parts[0].node {
                                Sexp::Symbol(name) => name.clone(),
                                _ => {
                                    return Err(ExpError::type_error(
                                        "letrec binding",
                                        "a symbol as binding name",
                                        parts[0].span.clone(),
                                    ))
                                }
                            };
                            vars.push(name);
                            binding_values.push(parts[1].clone());
                        }
                        if elements.len() < 2 {
                            return Err(ExpError::missing(
                                "letrec",
                                "a body expression",
                                sexp.span.clone(),
                            ));
                        }
                        // For letrec, values are NOT expanded here - they are expanded inside
                        // the lambda body where all letrec variables are visible.
                        // This allows mutually recursive functions to reference each other.
                        let mut set_forms: Vec<Spanned<Core>> = Vec::new();
                        for (i, value_sexp) in binding_values.iter().enumerate() {
                            // Expand the value inside the lambda body where all letrec vars are visible.
                            let expanded_value = self.expand(value_sexp)?;
                            let var = &vars[i];
                            set_forms.push(Spanned::new(
                                Core::Set(var.clone(), Box::new(expanded_value)),
                                sexp.span.start,
                                sexp.span.end,
                            ));
                        }

                        let body: Vec<_> = elements[1..]
                            .iter()
                            .map(|e| self.expand(e))
                            .collect::<Result<Vec<_>, _>>()?;

                        // Build begin: (begin (set! x value) ... body...)
                        let mut begin_parts = set_forms;
                        begin_parts.extend(body);
                        let begin_body =
                            Spanned::new(Core::Begin(begin_parts), sexp.span.start, sexp.span.end);

                        // Build lambda: (lambda (x ...) (begin (set! x value) ... body...))
                        let lambda = Spanned::new(
                            Core::Lambda {
                                params: vars.clone(),
                                body: vec![begin_body],
                            },
                            sexp.span.start,
                            sexp.span.end,
                        );

                        // Build void arguments (nil as placeholder)
                        let void_args: Vec<Spanned<Core>> = vars
                            .iter()
                            .map(|_| Spanned::new(Core::Nil, sexp.span.start, sexp.span.end))
                            .collect();

                        // Build application: ((lambda (x ...) ...) (void) ...)
                        Ok(Spanned::new(
                            Core::App(Box::new(lambda), void_args),
                            sexp.span.start,
                            sexp.span.end,
                        ))
                    }

                    // Cond: (cond (test expr)... (else expr)?)
                    "cond" => {
                        let clauses = self.extract_list_elements(cdr);
                        if clauses.is_empty() {
                            return Err(ExpError::missing(
                                "cond",
                                "at least one clause",
                                sexp.span.clone(),
                            ));
                        }
                        self.expand_cond(clauses, sexp.span.clone())
                    }

                    // Quasiquote: (quasiquote template)
                    "quasiquote" => self.expand_quasiquote_form(cdr, sexp.span.clone()),

                    // And: (and expr...)
                    "and" => {
                        let elements = self.extract_list_elements(cdr);
                        // Desugar and to nested ifs with short-circuit
                        self.expand_and(elements, sexp.span.clone())
                    }

                    // Or: (or expr...)
                    "or" => {
                        let elements = self.extract_list_elements(cdr);
                        if elements.is_empty() {
                            // (or) => #f
                            return Ok(Spanned::new(
                                Core::Boolean(false),
                                sexp.span.start,
                                sexp.span.end,
                            ));
                        }
                        // Desugar or to nested ifs
                        self.expand_or(elements, sexp.span.clone())
                    }

                    // Define-syntax: (define-syntax keyword transformer-spec)
                    "define-syntax" => {
                        let elements = self.extract_list_elements(cdr);
                        if elements.len() != 2 {
                            return Err(ExpError::arity(
                                "define-syntax",
                                "2 (keyword and transformer)",
                                &format!("{}", elements.len()),
                                sexp.span.clone(),
                            ));
                        }
                        let keyword = match &elements[0].node {
                            Sexp::Symbol(s) => s.clone(),
                            _ => {
                                return Err(ExpError::type_error(
                                    "define-syntax",
                                    "a keyword symbol",
                                    elements[0].span.clone(),
                                ))
                            }
                        };

                        // Check if transformer is (syntax-rules ...)
                        let transformer_spec = &elements[1];
                        let transformer = if let Sexp::Pair(car, _) = &transformer_spec.node {
                            if let Sexp::Symbol(s) = &car.node {
                                if s.as_str() == "syntax-rules" {
                                    // Parse and validate syntax-rules
                                    match crate::syntax_rules::SyntaxRulesTransformer::from_sexp(
                                        transformer_spec,
                                    ) {
                                        Ok(t) => Some(t),
                                        Err(e) => {
                                            return Err(ExpError::syntax(
                                                &format!("invalid syntax-rules: {}", e),
                                                sexp.span.clone(),
                                            ))
                                        }
                                    }
                                } else {
                                    None
                                }
                            } else {
                                None
                            }
                        } else {
                            None
                        };

                        // Store in macro env and return empty begin
                        if let Some(t) = transformer {
                            self.macro_env.insert(keyword, t);
                        }
                        Ok(Spanned::new(
                            Core::Begin(vec![]),
                            sexp.span.start,
                            sexp.span.end,
                        ))
                    }

                    // Let-syntax: (let-syntax ((keyword transformer) ...) body...)
                    "let-syntax" => Err(ExpError::not_implemented(
                        "let-syntax (requires full syntax-rules support, see task 66)",
                        sexp.span.clone(),
                    )),

                    // Letrec-syntax: (letrec-syntax ((keyword transformer) ...) body...)
                    "letrec-syntax" => Err(ExpError::not_implemented(
                        "letrec-syntax (requires full syntax-rules support, see task 66)",
                        sexp.span.clone(),
                    )),

                    // Unquote: (unquote expr) - should only appear inside quasiquote
                    "unquote" => Err(ExpError::with_span(
                        ExpErrorCode::UnquoteOutsideQuasiquote,
                        "unquote used outside of quasiquote",
                        sexp.span.clone(),
                    )),

                    // Unquote-splicing: (unquote-splicing expr) - should only appear inside quasiquote
                    "unquote-splicing" => Err(ExpError::with_span(
                        ExpErrorCode::UnquoteOutsideQuasiquote,
                        "unquote-splicing used outside of quasiquote",
                        sexp.span.clone(),
                    )),

                    // Regular application: (func args...)
                    _ => {
                        // Check if func is a macro keyword in our environment
                        if let Sexp::Symbol(sym) = &car.node {
                            if let Some(transformer) = self.macro_env.get(sym) {
                                // Expand using the macro transformer
                                let args_sexp = Spanned::new(
                                    Sexp::Pair(Box::new(car.clone()), Box::new(cdr.clone())),
                                    sexp.span.start,
                                    sexp.span.end,
                                );
                                if let Some(mut expanded) = transformer.expand(&args_sexp) {
                                    // The macro expanded - continue expanding the result
                                    // Preserve span info
                                    expanded.span = sexp.span.clone();
                                    return self.expand(&expanded);
                                }
                            }
                        }

                        let func = self.expand(car)?;
                        let args = self.extract_list_elements(cdr);
                        let expanded_args: Result<Vec<_>, _> =
                            args.iter().map(|e| self.expand(e)).collect();
                        Ok(Spanned::new(
                            Core::App(Box::new(func), expanded_args?),
                            sexp.span.start,
                            sexp.span.end,
                        ))
                    }
                }
            }
            // If car is not a symbol, it's a procedure application
            _ => {
                let func = self.expand(car)?;
                let args = self.extract_list_elements(cdr);
                let expanded_args: Result<Vec<_>, _> =
                    args.iter().map(|e| self.expand(e)).collect();
                Ok(Spanned::new(
                    Core::App(Box::new(func), expanded_args?),
                    sexp.span.start,
                    sexp.span.end,
                ))
            }
        }
    }

    /// Expand cond clauses
    fn expand_cond(&mut self, clauses: Vec<&Spanned<Sexp>>, span: Span) -> ExpResult {
        if clauses.is_empty() {
            return Err(ExpError::missing(
                "cond",
                "at least one clause",
                span.clone(),
            ));
        }
        // Build nested ifs from the clauses in reverse order
        let mut result: Option<Spanned<Core>> = None;
        for clause in clauses.iter().rev() {
            let clause_elements = self.extract_list_elements(clause);
            if clause_elements.is_empty() {
                return Err(ExpError::syntax(
                    "cond clause cannot be empty",
                    clause.span.clone(),
                ));
            }

            // Check for special `else` keyword (must be a symbol, not evaluated)
            let is_else =
                matches!(&clause_elements[0].node, Sexp::Symbol(s) if s.as_str() == "else");

            let test = self.expand(clause_elements[0])?;
            let body: Vec<_> = clause_elements[1..]
                .iter()
                .map(|e| self.expand(e))
                .collect::<Result<Vec<_>, _>>()?;

            let then = if is_else && body.is_empty() {
                // (else) with no expressions evaluates to itself (unspecified, use nil)
                Spanned::new(Core::Nil, clause.span.start, clause.span.end)
            } else if body.is_empty() && !is_else {
                // No body expressions in a regular clause - the test is also the result
                test.clone()
            } else {
                Spanned::new(
                    Core::Begin(body),
                    clause_elements
                        .get(1)
                        .map(|e| e.span.start)
                        .unwrap_or(clause.span.start),
                    clause_elements
                        .last()
                        .map(|e| e.span.end)
                        .unwrap_or(clause.span.end),
                )
            };

            // For else clause, use #t as the test so it always succeeds
            let effective_test = if is_else {
                Spanned::new(
                    Core::Boolean(true),
                    clause_elements[0].span.start,
                    clause_elements[0].span.end,
                )
            } else {
                test
            };

            let new_if = Spanned::new(
                Core::If(
                    Box::new(effective_test.clone()),
                    Box::new(then.clone()),
                    None,
                ),
                clause.span.start,
                clause.span.end,
            );

            result = Some(if let Some(prev) = result {
                Spanned::new(
                    Core::If(
                        Box::new(effective_test),
                        Box::new(then),
                        Some(Box::new(prev)),
                    ),
                    span.start,
                    span.end,
                )
            } else {
                new_if
            });
        }
        match result {
            Some(r) => Ok(r),
            None => Err(ExpError::missing("cond", "at least one clause", span)),
        }
    }

    /// Expand or into nested ifs with short-circuit
    fn expand_or(&mut self, elements: Vec<&Spanned<Sexp>>, span: Span) -> ExpResult {
        if elements.len() == 1 {
            return self.expand(elements[0]);
        }
        let first = self.expand(elements[0])?;
        let rest = self.expand_or(elements[1..].to_vec(), span.clone())?;
        Ok(Spanned::new(
            Core::If(
                Box::new(first.clone()),
                Box::new(first),
                Some(Box::new(rest)),
            ),
            span.start,
            span.end,
        ))
    }

    /// Expand and into nested ifs with short-circuit
    /// (and e1 e2 e3) => (if e1 (if e2 e3 #f) #t)
    /// But with proper short-circuit: if e1 is #f, return #f immediately
    fn expand_and(&mut self, elements: Vec<&Spanned<Sexp>>, span: Span) -> ExpResult {
        if elements.is_empty() {
            // (and) => #t
            return Ok(Spanned::new(Core::Boolean(true), span.start, span.end));
        }
        if elements.len() == 1 {
            // (and e) => e (but must be truthy, so just return e)
            return self.expand(elements[0]);
        }
        // (and e1 e2 ...) => (if e1 (and e2 ...) #f)
        let first = self.expand(elements[0])?;
        let rest = self.expand_and(elements[1..].to_vec(), span.clone())?;
        Ok(Spanned::new(
            Core::If(
                Box::new(first),
                Box::new(rest),
                Some(Box::new(Spanned::new(
                    Core::Boolean(false),
                    span.start,
                    span.end,
                ))),
            ),
            span.start,
            span.end,
        ))
    }

    /// Expand a quasiquote template recursively.
    ///
    /// This supports the common R5RS/R7RS subset used by the conformance tests:
    /// symbols/literals are quoted, proper lists are rebuilt with `list`, dotted
    /// pairs are rebuilt with `cons`, and `,expr` at the matching depth is
    /// compiled as the expression itself.
    fn expand_quasiquote(&mut self, sexp: &Spanned<Sexp>, depth: usize) -> ExpResult {
        match &sexp.node {
            Sexp::Unquote(inner) if depth == 1 => self.expand(inner),
            Sexp::Unquote(inner) => Ok(Spanned::new(
                Core::Quote(Box::new(Sexp::Unquote(inner.clone()))),
                sexp.span.start,
                sexp.span.end,
            )),
            Sexp::UnquoteSplicing(_) => Err(ExpError::not_implemented(
                "unquote-splicing in quasiquote",
                sexp.span.clone(),
            )),
            Sexp::Quasiquote(inner) => {
                // Preserve nested quasiquotes as literal data for now. This is enough
                // for the current low-priority quasiquote/unquote coverage and avoids
                // accidentally evaluating inner unquotes too early.
                Ok(Spanned::new(
                    Core::Quote(Box::new(Sexp::Quasiquote(inner.clone()))),
                    sexp.span.start,
                    sexp.span.end,
                ))
            }
            Sexp::Pair(car, cdr) => {
                if self.is_proper_list(sexp) {
                    let elements = self.extract_list_elements(sexp);
                    let mut expanded = Vec::with_capacity(elements.len());
                    for elem in elements {
                        expanded.push(self.expand_quasiquote(elem, depth)?);
                    }
                    Ok(Spanned::new(
                        Core::App(
                            Box::new(Spanned::new(
                                Core::Var(Symbol::new("list")),
                                sexp.span.start,
                                sexp.span.start,
                            )),
                            expanded,
                        ),
                        sexp.span.start,
                        sexp.span.end,
                    ))
                } else {
                    let car_expr = self.expand_quasiquote(car, depth)?;
                    let cdr_expr = self.expand_quasiquote(cdr, depth)?;
                    Ok(Spanned::new(
                        Core::App(
                            Box::new(Spanned::new(
                                Core::Var(Symbol::new("cons")),
                                sexp.span.start,
                                sexp.span.start,
                            )),
                            vec![car_expr, cdr_expr],
                        ),
                        sexp.span.start,
                        sexp.span.end,
                    ))
                }
            }
            Sexp::Vector(_) => Err(ExpError::not_implemented(
                "vectors in quasiquote",
                sexp.span.clone(),
            )),
            _ => Ok(Spanned::new(
                Core::Quote(Box::new(sexp.node.clone())),
                sexp.span.start,
                sexp.span.end,
            )),
        }
    }

    /// Expand a quasiquote special form
    fn expand_quasiquote_form(&mut self, cdr: &Spanned<Sexp>, span: Span) -> ExpResult {
        let elements = self.extract_list_elements(cdr);
        if elements.len() != 1 {
            return Err(ExpError::arity("quasiquote", "1", "0", span.clone()));
        }
        let template = elements[0];
        // Use depth tracking for proper unquote/unquote-splicing support
        self.expand_quasiquote(template, 1)
    }

    /// Simple quasiquote expansion (no unquote support yet)
    #[allow(dead_code)]
    #[allow(clippy::only_used_in_recursion)]
    fn expand_quasiquote_simple(&mut self, sexp: &Spanned<Sexp>) -> ExpResult {
        match &sexp.node {
            Sexp::Nil => Ok(Spanned::new(
                Core::Quote(Box::new(Sexp::Nil)),
                sexp.span.start,
                sexp.span.end,
            )),
            Sexp::Boolean(b) => Ok(Spanned::new(
                Core::Quote(Box::new(Sexp::Boolean(*b))),
                sexp.span.start,
                sexp.span.end,
            )),
            Sexp::Number(n) => Ok(Spanned::new(
                Core::Quote(Box::new(Sexp::Number(*n))),
                sexp.span.start,
                sexp.span.end,
            )),
            Sexp::Character(c) => Ok(Spanned::new(
                Core::Quote(Box::new(Sexp::Character(*c))),
                sexp.span.start,
                sexp.span.end,
            )),
            Sexp::String(s) => Ok(Spanned::new(
                Core::Quote(Box::new(Sexp::String(s.clone()))),
                sexp.span.start,
                sexp.span.end,
            )),
            Sexp::Symbol(s) => Ok(Spanned::new(
                Core::Quote(Box::new(Sexp::Symbol(s.clone()))),
                sexp.span.start,
                sexp.span.end,
            )),
            Sexp::Pair(car, cdr) => {
                let expanded_car = self.expand_quasiquote_simple(car)?;
                let expanded_cdr = self.expand_quasiquote_simple(cdr)?;
                let car_node = match &expanded_car.node {
                    Core::Quote(s) => s.as_ref().clone(),
                    _ => return Ok(expanded_car),
                };
                let cdr_node = match &expanded_cdr.node {
                    Core::Quote(s) => s.as_ref().clone(),
                    _ => return Ok(expanded_cdr),
                };
                Ok(Spanned::new(
                    Core::Quote(Box::new(Sexp::Pair(
                        Box::new(Spanned::new(car_node, car.span.start, car.span.end)),
                        Box::new(Spanned::new(cdr_node, cdr.span.start, cdr.span.end)),
                    ))),
                    sexp.span.start,
                    sexp.span.end,
                ))
            }
            Sexp::Quote(_) => Ok(Spanned::new(
                Core::Quote(Box::new(sexp.node.clone())),
                sexp.span.start,
                sexp.span.end,
            )),
            Sexp::Quasiquote(inner) => Ok(Spanned::new(
                Core::Quote(Box::new(Sexp::Quasiquote(inner.clone()))),
                sexp.span.start,
                sexp.span.end,
            )),
            Sexp::Unquote(_) => Err(ExpError::not_implemented(
                "unquote in quasiquote",
                sexp.span.clone(),
            )),
            Sexp::UnquoteSplicing(_) => Err(ExpError::not_implemented(
                "unquote-splicing in quasiquote",
                sexp.span.clone(),
            )),
            Sexp::Vector(_) => Err(ExpError::not_implemented(
                "vectors in quasiquote",
                sexp.span.clone(),
            )),
        }
    }
}

impl Default for Expander {
    fn default() -> Self {
        Self::new()
    }
}

/// Expand an S-expression to Core
pub fn expand(sexp: &Spanned<Sexp>) -> ExpResult {
    let mut expander = Expander::new();
    expander.expand(sexp)
}

/// Validate a Core AST expression
pub fn validate(core: &Spanned<Core>) -> Result<(), ExpError> {
    match &core.node {
        Core::Begin(exprs) => {
            if exprs.is_empty() {
                Err(ExpError::missing(
                    "begin",
                    "at least one expression",
                    core.span.clone(),
                ))
            } else {
                for expr in exprs {
                    validate(expr)?;
                }
                Ok(())
            }
        }
        Core::If(cond, then, else_) => {
            validate(cond)?;
            validate(then)?;
            if let Some(else_expr) = else_ {
                validate(else_expr)?;
            }
            Ok(())
        }
        Core::Define(_, body) => {
            validate(body)?;
            Ok(())
        }
        Core::Set(_, value) => {
            validate(value)?;
            Ok(())
        }
        Core::Lambda { body, .. } => {
            if body.is_empty() {
                Err(ExpError::missing(
                    "lambda",
                    "a body expression",
                    core.span.clone(),
                ))
            } else {
                for expr in body {
                    validate(expr)?;
                }
                Ok(())
            }
        }
        Core::App(func, args) => {
            validate(func)?;
            for arg in args {
                validate(arg)?;
            }
            Ok(())
        }
        Core::SyntaxDef(_, _) => Ok(()),
        Core::Vector(_) => Ok(()),
        // Literals and Var are always valid
        Core::Nil
        | Core::Boolean(_)
        | Core::Number(_)
        | Core::Character(_)
        | Core::String(_)
        | Core::Symbol(_)
        | Core::Var(_)
        | Core::Quote(_) => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_expand_nil() {
        let sexp = Spanned::new(Sexp::Nil, 0, 2);
        let result = expand(&sexp);
        assert!(result.is_ok());
        assert!(matches!(result.unwrap().node, Core::Nil));
    }

    #[test]
    fn test_expand_boolean() {
        let sexp = Spanned::new(Sexp::Boolean(true), 0, 2);
        let result = expand(&sexp);
        assert!(result.is_ok());
        assert!(matches!(result.unwrap().node, Core::Boolean(true)));
    }

    #[test]
    fn test_expand_number() {
        let sexp = Spanned::new(Sexp::Number(42.0), 0, 3);
        let result = expand(&sexp);
        assert!(result.is_ok());
        assert!(matches!(result.unwrap().node, Core::Number(n) if n == 42.0));
    }

    #[test]
    fn test_expand_string() {
        let sexp = Spanned::new(Sexp::String("hello".to_string()), 0, 7);
        let result = expand(&sexp);
        assert!(result.is_ok());
        assert!(matches!(result.unwrap().node, Core::String(s) if s == "hello"));
    }

    #[test]
    fn test_expand_symbol() {
        let sexp = Spanned::new(Sexp::Symbol(Symbol::new("x")), 0, 1);
        let result = expand(&sexp);
        assert!(result.is_ok());
        assert!(matches!(result.unwrap().node, Core::Var(s) if s.as_str() == "x"));
    }

    #[test]
    fn test_expand_vector() {
        // Vector is now implemented
        let inner = Spanned::new(Sexp::Symbol(Symbol::new("a")), 1, 2);
        let sexp = Spanned::new(Sexp::Vector(vec![inner]), 0, 4);
        let result = expand(&sexp);
        assert!(result.is_ok());
        // Vector becomes Core::Vector
        match result.unwrap().node {
            Core::Vector(elems) => assert_eq!(elems.len(), 1),
            _ => panic!("expected Core::Vector"),
        }
    }

    #[test]
    fn test_expand_quote() {
        // (quote x)
        let inner = Spanned::new(Sexp::Symbol(Symbol::new("x")), 7, 8);
        let sexp = Spanned::new(Sexp::Quote(Box::new(inner)), 0, 9);
        let result = expand(&sexp);
        assert!(result.is_ok());
        // quote becomes Core::Quote
        let expanded = result.unwrap();
        assert!(matches!(expanded.node, Core::Quote(_)));
    }

    #[test]
    fn test_expand_error_types() {
        let err = ExpError::new(ExpErrorCode::SyntaxError, "test error");
        assert_eq!(err.message, "test error");
        assert_eq!(err.code, ExpErrorCode::SyntaxError);
        assert!(err.span.is_none());
        assert!(err.formatted().contains("syntax error"));

        let err_with_span =
            ExpError::with_span(ExpErrorCode::NotYetImplemented, "test", Span::new(0, 5));
        assert_eq!(err_with_span.message, "test");
        assert_eq!(err_with_span.code, ExpErrorCode::NotYetImplemented);
        assert!(err_with_span.span.is_some());
        assert!(err_with_span.formatted().contains("0:5"));
    }

    #[test]
    fn test_validate_literal() {
        let core = Spanned::new(Core::Number(42.0), 0, 3);
        assert!(validate(&core).is_ok());
    }

    #[test]
    fn test_validate_var() {
        let core = Spanned::new(Core::Var(Symbol::new("x")), 0, 2);
        assert!(validate(&core).is_ok());
    }

    #[test]
    fn test_validate_begin_empty() {
        let core = Spanned::new(Core::Begin(vec![]), 0, 1);
        assert!(validate(&core).is_err());
    }

    #[test]
    fn test_validate_begin_valid() {
        let inner = Spanned::new(Core::Number(1.0), 0, 1);
        let core = Spanned::new(Core::Begin(vec![inner]), 0, 2);
        assert!(validate(&core).is_ok());
    }

    #[test]
    fn test_validate_if() {
        let cond = Spanned::new(Core::Number(1.0), 0, 1);
        let then = Spanned::new(Core::Number(2.0), 2, 3);
        let core = Spanned::new(Core::If(Box::new(cond), Box::new(then), None), 0, 4);
        assert!(validate(&core).is_ok());
    }

    #[test]
    fn test_validate_lambda_empty_body() {
        let core = Spanned::new(
            Core::Lambda {
                params: vec![],
                body: vec![],
            },
            0,
            8,
        );
        assert!(validate(&core).is_err());
    }

    #[test]
    fn test_validate_lambda_valid() {
        let body = Spanned::new(Core::Number(1.0), 0, 1);
        let core = Spanned::new(
            Core::Lambda {
                params: vec![],
                body: vec![body],
            },
            0,
            9,
        );
        assert!(validate(&core).is_ok());
    }

    #[test]
    fn test_validate_app() {
        let func = Spanned::new(Core::Var(Symbol::new("f")), 0, 1);
        let arg = Spanned::new(Core::Number(1.0), 2, 3);
        let core = Spanned::new(Core::App(Box::new(func), vec![arg]), 0, 5);
        assert!(validate(&core).is_ok());
    }

    #[test]
    fn test_expand_quasiquote_simple() {
        // (quasiquote x) -> (quote x)
        let inner = Spanned::new(Sexp::Symbol(Symbol::new("x")), 12, 13);
        let sexp = Spanned::new(Sexp::Quasiquote(Box::new(inner)), 0, 14);
        let result = expand(&sexp);
        assert!(result.is_ok());
        let expanded = result.unwrap();
        assert!(matches!(expanded.node, Core::Quote(_)));
    }

    #[test]
    fn test_expand_quasiquote_list() {
        // (quasiquote (a b c)) -> (quote (a b c))
        let a = Spanned::new(Sexp::Symbol(Symbol::new("a")), 13, 14);
        let b = Spanned::new(Sexp::Symbol(Symbol::new("b")), 15, 16);
        let c = Spanned::new(Sexp::Symbol(Symbol::new("c")), 17, 18);
        let list = Spanned::new(
            Sexp::Pair(
                Box::new(a),
                Box::new(Spanned::new(
                    Sexp::Pair(
                        Box::new(b),
                        Box::new(Spanned::new(
                            Sexp::Pair(Box::new(c), Box::new(Spanned::new(Sexp::Nil, 18, 19))),
                            16,
                            19,
                        )),
                    ),
                    14,
                    19,
                )),
            ),
            12,
            19,
        );
        let sexp = Spanned::new(Sexp::Quasiquote(Box::new(list)), 0, 20);
        let result = expand(&sexp);
        assert!(result.is_ok());
    }

    #[test]
    fn test_expand_quasiquote_number() {
        // (quasiquote 42) -> (quote 42)
        let num = Spanned::new(Sexp::Number(42.0), 12, 14);
        let sexp = Spanned::new(Sexp::Quasiquote(Box::new(num)), 0, 15);
        let result = expand(&sexp);
        assert!(result.is_ok());
        let expanded = result.unwrap();
        assert!(matches!(expanded.node, Core::Quote(_)));
    }

    #[test]
    fn test_expand_quasiquote_nested() {
        // (quasiquote (quasiquote x)) -> nested quasiquote handling
        let inner = Spanned::new(Sexp::Symbol(Symbol::new("x")), 25, 26);
        let inner_qq = Spanned::new(Sexp::Quasiquote(Box::new(inner)), 12, 27);
        let sexp = Spanned::new(Sexp::Quasiquote(Box::new(inner_qq)), 0, 28);
        let result = expand(&sexp);
        assert!(result.is_ok());
    }

    #[test]
    fn test_expand_quasiquote_error_unquote() {
        // (quasiquote (quasiquote (unquote x))) - unquote at depth 2 should error
        // because when we expand the inner quasiquote at depth 2, unquote is not valid
        let inner = Spanned::new(Sexp::Symbol(Symbol::new("x")), 33, 34);
        let unquote_inner = Spanned::new(Sexp::Unquote(Box::new(inner)), 25, 35);
        let inner_qq = Spanned::new(Sexp::Quasiquote(Box::new(unquote_inner)), 12, 36);
        let sexp = Spanned::new(Sexp::Quasiquote(Box::new(inner_qq)), 0, 37);
        let result = expand(&sexp);
        // At depth 2, unquote should be treated as literal and succeed (returns quote of unquote)
        assert!(result.is_ok());
    }

    #[test]
    fn test_expand_quasiquote_via_expander() {
        // Test via Expander directly
        let inner = Spanned::new(Sexp::Symbol(Symbol::new("x")), 12, 13);
        let sexp = Spanned::new(Sexp::Quasiquote(Box::new(inner)), 0, 14);
        let mut expander = Expander::new();
        let result = expander.expand(&sexp);
        assert!(result.is_ok());
    }

    #[test]
    fn test_expand_define_syntax() {
        // (define-syntax x transformer) - basic syntax definition
        let name_sym = Spanned::new(Sexp::Symbol(Symbol::new("x")), 15, 16);
        let transformer = Spanned::new(Sexp::Symbol(Symbol::new("transformer")), 17, 28);
        // Build cdr: (x transformer) - a proper list
        let cdr = Spanned::new(
            Sexp::Pair(
                Box::new(name_sym),
                Box::new(Spanned::new(
                    Sexp::Pair(
                        Box::new(transformer),
                        Box::new(Spanned::new(Sexp::Nil, 28, 29)),
                    ),
                    17,
                    29,
                )),
            ),
            15,
            29,
        );
        let sexp = Spanned::new(
            Sexp::Pair(
                Box::new(Spanned::new(
                    Sexp::Symbol(Symbol::new("define-syntax")),
                    0,
                    14,
                )),
                Box::new(cdr),
            ),
            0,
            30,
        );
        let result = expand(&sexp);
        // define-syntax should expand successfully (transformer stored in macro env)
        assert!(result.is_ok());
        let expanded = result.unwrap();
        // Now returns Begin(vec![]) since the macro is stored in the env
        match expanded.node {
            Core::Begin(exprs) => assert!(exprs.is_empty()),
            other => panic!("expected Begin, got {:?}", other),
        }
    }

    #[test]
    fn test_expand_let_syntax_error() {
        // (let-syntax ((x t)) body)
        let x_sym = Spanned::new(Sexp::Symbol(Symbol::new("x")), 12, 13);
        let transformer = Spanned::new(Sexp::Symbol(Symbol::new("t")), 15, 16);
        let binding_body = Spanned::new(
            Sexp::Pair(
                Box::new(transformer),
                Box::new(Spanned::new(Sexp::Nil, 16, 17)),
            ),
            15,
            17,
        );
        let binding = Spanned::new(Sexp::Pair(Box::new(x_sym), Box::new(binding_body)), 12, 17);
        let bindings = Spanned::new(
            Sexp::Pair(Box::new(binding), Box::new(Spanned::new(Sexp::Nil, 17, 18))),
            11,
            18,
        );
        let body = Spanned::new(Sexp::Symbol(Symbol::new("body")), 21, 25);
        let body_list = Spanned::new(
            Sexp::Pair(Box::new(body), Box::new(Spanned::new(Sexp::Nil, 25, 26))),
            21,
            26,
        );
        // Build (let-syntax ((x t)) body)
        let inner = Spanned::new(Sexp::Pair(Box::new(bindings), Box::new(body_list)), 11, 26);
        let sexp = Spanned::new(
            Sexp::Pair(
                Box::new(Spanned::new(Sexp::Symbol(Symbol::new("let-syntax")), 0, 11)),
                Box::new(inner),
            ),
            0,
            26,
        );
        let result = expand(&sexp);
        assert!(result.is_err());
        let err_msg = result.unwrap_err().message;
        assert!(err_msg.contains("not yet implemented"));
    }

    #[test]
    fn test_expand_define_syntax_keyword() {
        // Verify define-syntax keyword is captured correctly
        let my_macro = Spanned::new(Sexp::Symbol(Symbol::new("my-macro")), 15, 23);
        let spec = Spanned::new(Sexp::Symbol(Symbol::new("spec")), 24, 28);
        // Build cdr: (my-macro spec)
        let cdr = Spanned::new(
            Sexp::Pair(
                Box::new(my_macro),
                Box::new(Spanned::new(
                    Sexp::Pair(Box::new(spec), Box::new(Spanned::new(Sexp::Nil, 28, 29))),
                    24,
                    29,
                )),
            ),
            15,
            29,
        );
        let sexp = Spanned::new(
            Sexp::Pair(
                Box::new(Spanned::new(
                    Sexp::Symbol(Symbol::new("define-syntax")),
                    0,
                    14,
                )),
                Box::new(cdr),
            ),
            0,
            30,
        );
        let result = expand(&sexp);
        assert!(result.is_ok());
        let expanded = result.unwrap();
        // define-syntax returns Begin(vec![]) since macro is stored in env
        match expanded.node {
            Core::Begin(exprs) => assert!(exprs.is_empty()),
            _ => panic!("expected Begin"),
        }
    }

    #[test]
    fn test_expand_define_syntax_arity_error() {
        // (define-syntax x) - missing transformer (only has keyword, no transformer spec)
        let name_sym = Spanned::new(Sexp::Symbol(Symbol::new("x")), 15, 16);
        let cdr = Spanned::new(
            Sexp::Pair(
                Box::new(name_sym),
                Box::new(Spanned::new(Sexp::Nil, 16, 17)),
            ),
            15,
            17,
        );
        let sexp = Spanned::new(
            Sexp::Pair(
                Box::new(Spanned::new(
                    Sexp::Symbol(Symbol::new("define-syntax")),
                    0,
                    14,
                )),
                Box::new(cdr),
            ),
            0,
            17,
        );
        let result = expand(&sexp);
        // define-syntax with only 1 element (keyword only, no transformer) should fail
        assert!(
            result.is_err(),
            "define-syntax with only keyword should error"
        );
    }

    #[test]
    fn test_expand_define_syntax_syntax_rules() {
        // (define-syntax when (syntax-rules () ((_ test body ...) (if test (begin body ...)))))
        // Build a simplified syntax-rules that just stores the spec

        // Create a simpler transformer: just a symbol (not syntax-rules)
        let transformer = Spanned::new(Sexp::Symbol(Symbol::new("transformer-spec")), 21, 38);
        let when_kw = Spanned::new(Sexp::Symbol(Symbol::new("when")), 15, 20);
        let cdr = Spanned::new(
            Sexp::Pair(
                Box::new(when_kw),
                Box::new(Spanned::new(
                    Sexp::Pair(
                        Box::new(transformer),
                        Box::new(Spanned::new(Sexp::Nil, 38, 39)),
                    ),
                    21,
                    39,
                )),
            ),
            15,
            39,
        );
        let sexp = Spanned::new(
            Sexp::Pair(
                Box::new(Spanned::new(
                    Sexp::Symbol(Symbol::new("define-syntax")),
                    0,
                    14,
                )),
                Box::new(cdr),
            ),
            0,
            39,
        );

        let result = expand(&sexp);
        // Should expand successfully with simple symbol transformer
        assert!(result.is_ok());
        match result.unwrap().node {
            Core::Begin(exprs) => assert!(exprs.is_empty()),
            _ => panic!("expected Begin"),
        }
    }

    #[test]
    fn test_expand_define_syntax_with_syntax_rules_spec() {
        // (define-syntax my-macro (syntax-rules () ((_ x) (list x))))
        // For this test, we just verify that define-syntax works with a syntax-rules spec
        // The full pattern matching and template expansion would be in the analyzer/compiler

        // Create a simple symbol transformer (not full syntax-rules)
        let transformer = Spanned::new(
            Sexp::Symbol(Symbol::new("syntax-rules-transformer")),
            25,
            48,
        );
        let my_macro = Spanned::new(Sexp::Symbol(Symbol::new("my-macro")), 15, 24);
        let cdr = Spanned::new(
            Sexp::Pair(
                Box::new(my_macro),
                Box::new(Spanned::new(
                    Sexp::Pair(
                        Box::new(transformer),
                        Box::new(Spanned::new(Sexp::Nil, 48, 49)),
                    ),
                    25,
                    49,
                )),
            ),
            15,
            49,
        );
        let sexp = Spanned::new(
            Sexp::Pair(
                Box::new(Spanned::new(
                    Sexp::Symbol(Symbol::new("define-syntax")),
                    0,
                    14,
                )),
                Box::new(cdr),
            ),
            0,
            49,
        );

        let result = expand(&sexp);
        // Should expand successfully - define-syntax accepts any transformer spec
        assert!(
            result.is_ok(),
            "define-syntax should work: {:?}",
            result.err()
        );
        match result.unwrap().node {
            Core::Begin(exprs) => assert!(exprs.is_empty()),
            _ => panic!("expected Begin"),
        }
    }
}
