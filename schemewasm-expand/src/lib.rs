//! schemewasm-expand - Macro expansion and desugaring for Scheme WASM
//!
//! This crate provides `Expander`, desugaring, `syntax-rules`, and
//! macro environment types.

pub use schemewasm_core::{Core, Sexp, Span, Spanned, Symbol};

use std::collections::HashMap;

/// Macro environment mapping symbols to transformers
#[derive(Debug, Clone, Default)]
pub struct MacroEnv {
    bindings: HashMap<Symbol, SyntaxRulesTransformer>,
}

impl MacroEnv {
    pub fn new() -> Self {
        MacroEnv {
            bindings: HashMap::new(),
        }
    }

    pub fn insert(&mut self, name: Symbol, transformer: SyntaxRulesTransformer) {
        self.bindings.insert(name, transformer);
    }

    pub fn get(&self, name: &Symbol) -> Option<&SyntaxRulesTransformer> {
        self.bindings.get(name)
    }
}

/// Syntax rules transformer for macro expansion
#[derive(Debug, Clone)]
pub struct SyntaxRulesTransformer {
    pub literals: Vec<Symbol>,
    pub rules: Vec<(Sexp, Sexp)>,
}

/// Expander for macro expansion and desugaring
#[derive(Debug)]
pub struct Expander {
    macro_env: MacroEnv,
    quasiquote_depth: usize,
}

impl Expander {
    pub fn with_macro_env(macro_env: MacroEnv) -> Self {
        Expander {
            macro_env,
            quasiquote_depth: 0,
        }
    }

    pub fn new() -> Self {
        Expander::with_macro_env(MacroEnv::new())
    }

    pub fn expand(&mut self, form: &Spanned<Sexp>) -> Result<Spanned<Core>, ExpandError> {
        let result = self.expand_sexp(&form.node, form.span.clone())?;
        Ok(Spanned::new(result, form.span.start, form.span.end))
    }

    fn expand_sexp(&mut self, sexp: &Sexp, span: Span) -> Result<Core, ExpandError> {
        match sexp {
            Sexp::Nil => Ok(Core::Nil),
            Sexp::Boolean(b) => Ok(Core::Boolean(*b)),
            Sexp::Number(n) => Ok(Core::Number(*n)),
            Sexp::Character(c) => Ok(Core::Character(*c)),
            Sexp::String(s) => Ok(Core::String(s.clone())),
            Sexp::Symbol(s) => Ok(Core::Var(s.clone())),
            Sexp::Vector(elems) => Ok(Core::Vector(elems.clone())),
            Sexp::Quote(inner) => Ok(Core::Quote(Box::new((**inner).node.clone()))),
            Sexp::Quasiquote(inner) => {
                self.quasiquote_depth += 1;
                let result = self.expand_quasiquote_inner(&inner.node);
                self.quasiquote_depth -= 1;
                result
            }
            Sexp::Unquote(_) => Err(ExpandError::new("unquote outside quasiquote", span)),
            Sexp::UnquoteSplicing(_) => Err(ExpandError::new(
                "unquote-splicing outside quasiquote",
                span,
            )),
            Sexp::Pair(_, _) => self.expand_pair(sexp, span),
        }
    }

    fn expand_quasiquote_inner(&mut self, sexp: &Sexp) -> Result<Core, ExpandError> {
        match sexp {
            Sexp::Unquote(inner) => self.expand_sexp(&inner.node, inner.span.clone()),
            _ => Ok(Core::Quote(Box::new(sexp.clone()))),
        }
    }

    fn expand_pair(&mut self, sexp: &Sexp, span: Span) -> Result<Core, ExpandError> {
        let (car, cdr) = match sexp {
            Sexp::Pair(car, cdr) => (car.as_ref(), cdr.as_ref()),
            _ => unreachable!(),
        };

        if let Sexp::Symbol(sym) = &car.node {
            let name = sym.as_str();
            match name {
                "quote" => return self.expand_quote(cdr, span),
                "quasiquote" => return self.expand_quasiquote(cdr, span),
                "unquote" => return self.expand_unquote(cdr, span),
                "unquote-splicing" => return self.expand_unquote_splicing(cdr, span),
                "if" => return self.expand_if(cdr, span),
                "begin" => return self.expand_begin(cdr, span),
                "define" => return self.expand_define(cdr, span),
                "set!" => return self.expand_set(cdr, span),
                "lambda" => return self.expand_lambda(cdr, span),
                "let" => return self.expand_let(cdr, span),
                "let*" => return self.expand_letstar(cdr, span),
                "cond" => return self.expand_cond(cdr, span),
                "and" => return self.expand_and(cdr, span),
                "or" => return self.expand_or(cdr, span),
                "define-syntax" => return self.expand_define_syntax(cdr, span),
                _ => {}
            }
        }

        let expanded_car = self.expand_sexp(&car.node, car.span.clone())?;
        let expanded_args = self.expand_args(cdr)?;

        Ok(Core::App(
            Box::new(Spanned::new(expanded_car, car.span.start, car.span.end)),
            expanded_args,
        ))
    }

    fn expand_args(&mut self, sexp: &Spanned<Sexp>) -> Result<Vec<Spanned<Core>>, ExpandError> {
        let mut result = Vec::new();
        let mut current = sexp;

        loop {
            match &current.node {
                Sexp::Nil => break,
                Sexp::Pair(car, cdr) => {
                    let expanded = self.expand_sexp(&car.node, car.span.clone())?;
                    result.push(Spanned::new(expanded, car.span.start, car.span.end));
                    current = cdr.as_ref();
                }
                _ => {
                    let expanded = self.expand_sexp(&current.node, current.span.clone())?;
                    result.push(Spanned::new(expanded, current.span.start, current.span.end));
                    break;
                }
            }
        }

        Ok(result)
    }

    fn expand_quote(&self, cdr: &Spanned<Sexp>, span: Span) -> Result<Core, ExpandError> {
        if let Sexp::Pair(car, rest) = &cdr.node {
            if let Sexp::Nil = rest.node {
                return Ok(Core::Quote(Box::new(car.node.clone())));
            }
        }
        Err(ExpandError::new("quote expects exactly one argument", span))
    }

    fn expand_quasiquote(&mut self, cdr: &Spanned<Sexp>, span: Span) -> Result<Core, ExpandError> {
        if let Sexp::Pair(car, rest) = &cdr.node {
            if let Sexp::Nil = rest.node {
                self.quasiquote_depth += 1;
                let result = self.expand_quasiquote_inner(&car.node);
                self.quasiquote_depth -= 1;
                result
            } else {
                Err(ExpandError::new(
                    "quasiquote expects exactly one argument",
                    span,
                ))
            }
        } else {
            Err(ExpandError::new(
                "quasiquote expects exactly one argument",
                span,
            ))
        }
    }

    fn expand_unquote(&self, _cdr: &Spanned<Sexp>, span: Span) -> Result<Core, ExpandError> {
        if self.quasiquote_depth == 0 {
            return Err(ExpandError::new("unquote outside quasiquote", span));
        }
        Err(ExpandError::new("unquote not implemented", span))
    }

    fn expand_unquote_splicing(
        &self,
        _cdr: &Spanned<Sexp>,
        span: Span,
    ) -> Result<Core, ExpandError> {
        if self.quasiquote_depth == 0 {
            return Err(ExpandError::new(
                "unquote-splicing outside quasiquote",
                span,
            ));
        }
        Err(ExpandError::new("unquote-splicing not implemented", span))
    }

    fn expand_if(&mut self, cdr: &Spanned<Sexp>, span: Span) -> Result<Core, ExpandError> {
        let mut args = Vec::new();
        let mut current = cdr;

        loop {
            match &current.node {
                Sexp::Nil => break,
                Sexp::Pair(car, cdr) => {
                    args.push((**car).clone());
                    current = cdr.as_ref();
                }
                _ => {
                    args.push(current.clone());
                    break;
                }
            }
        }

        if args.is_empty() {
            return Err(ExpandError::new(
                "if requires at least test and consequent",
                span,
            ));
        }
        if args.len() > 3 {
            return Err(ExpandError::new("if has too many arguments", span));
        }

        let test = args[0].clone();
        let then = args[1].clone();
        let else_ = args.get(2).cloned();

        let test_span = test.span.clone();
        let expanded_test = self.expand_sexp(&test.node, test_span)?;
        let then_span = then.span.clone();
        let expanded_then = self.expand_sexp(&then.node, then_span)?;
        let expanded_else = match else_ {
            Some(e) => {
                let e_span = e.span.clone();
                let expanded = self.expand_sexp(&e.node, e_span)?;
                Some(Box::new(Spanned::new(expanded, e.span.start, e.span.end)))
            }
            None => None,
        };

        Ok(Core::If(
            Box::new(Spanned::new(expanded_test, test.span.start, test.span.end)),
            Box::new(Spanned::new(expanded_then, then.span.start, then.span.end)),
            expanded_else,
        ))
    }

    fn expand_begin(&mut self, cdr: &Spanned<Sexp>, _span: Span) -> Result<Core, ExpandError> {
        let forms = self.expand_args(cdr)?;
        if forms.is_empty() {
            Ok(Core::Nil)
        } else {
            Ok(Core::Begin(forms))
        }
    }

    fn expand_define(&mut self, cdr: &Spanned<Sexp>, span: Span) -> Result<Core, ExpandError> {
        if let Sexp::Pair(name_sexp, rest) = &cdr.node {
            match &name_sexp.node {
                Sexp::Symbol(name) => {
                    if let Sexp::Pair(expr, rest2) = &rest.node {
                        if let Sexp::Nil = rest2.node {
                            let expanded_expr = self.expand_sexp(&expr.node, expr.span.clone())?;
                            return Ok(Core::Define(
                                name.clone(),
                                Box::new(Spanned::new(
                                    expanded_expr,
                                    expr.span.start,
                                    expr.span.end,
                                )),
                            ));
                        }
                    }
                }
                Sexp::Pair(name_and_args, _) => {
                    if let Sexp::Symbol(name) = &name_and_args.node {
                        if let Sexp::Pair(params_sexp, body_rest) = &rest.node {
                            let params = self.extract_params(params_sexp)?;
                            let expanded_body = self.expand_args(body_rest)?;

                            let lambda = Core::Lambda {
                                params,
                                body: expanded_body,
                            };

                            return Ok(Core::Define(
                                name.clone(),
                                Box::new(Spanned::new(lambda, span.start, span.end)),
                            ));
                        }
                    }
                }
                _ => {}
            }
        }
        Err(ExpandError::new("malformed define", span))
    }

    fn extract_params(&self, sexp: &Spanned<Sexp>) -> Result<Vec<Symbol>, ExpandError> {
        let mut params = Vec::new();
        let mut current: &Spanned<Sexp> = sexp;

        loop {
            match &current.node {
                Sexp::Nil => break,
                Sexp::Pair(car, cdr) => {
                    if let Sexp::Symbol(s) = &car.node {
                        params.push(s.clone());
                    } else {
                        return Err(ExpandError::new(
                            "parameter must be a symbol",
                            car.span.clone(),
                        ));
                    }
                    current = cdr.as_ref();
                }
                _ => {
                    return Err(ExpandError::new(
                        "malformed parameter list",
                        current.span.clone(),
                    ));
                }
            }
        }

        Ok(params)
    }

    fn expand_set(&mut self, cdr: &Spanned<Sexp>, span: Span) -> Result<Core, ExpandError> {
        if let Sexp::Pair(var_sexp, rest) = &cdr.node {
            if let Sexp::Symbol(var) = &var_sexp.node {
                if let Sexp::Pair(val, rest2) = &rest.node {
                    if let Sexp::Nil = rest2.node {
                        let expanded_val = self.expand_sexp(&val.node, val.span.clone())?;
                        return Ok(Core::Set(
                            var.clone(),
                            Box::new(Spanned::new(expanded_val, val.span.start, val.span.end)),
                        ));
                    }
                }
            }
        }
        Err(ExpandError::new("malformed set!", span))
    }

    fn expand_lambda(&mut self, cdr: &Spanned<Sexp>, span: Span) -> Result<Core, ExpandError> {
        if let Sexp::Pair(params_sexp, body) = &cdr.node {
            let params = self.extract_params(params_sexp)?;
            if params.is_empty() {
                return Err(ExpandError::new("lambda parameters cannot be empty", span));
            }
            let expanded_body = self.expand_args(body)?;
            if expanded_body.is_empty() {
                return Err(ExpandError::new("lambda body cannot be empty", span));
            }
            Ok(Core::Lambda {
                params,
                body: expanded_body,
            })
        } else {
            Err(ExpandError::new("malformed lambda", span))
        }
    }

    fn expand_let(&mut self, cdr: &Spanned<Sexp>, span: Span) -> Result<Core, ExpandError> {
        // let ((x v)...) body...
        // bindings in cdr: (bindings_list . body)
        // bindings_list is (binding1 binding2 ...)
        // each binding is (name value)

        let (bindings_list, body) = match &cdr.node {
            Sexp::Pair(bl, b) => (bl, b),
            _ => return Err(ExpandError::new("malformed let", span)),
        };

        // Walk the bindings list to collect names and values
        let mut names = Vec::new();
        let mut values = Vec::new();
        let mut current_bindings: &Spanned<Sexp> = bindings_list;

        loop {
            match &current_bindings.node {
                Sexp::Nil => break,
                Sexp::Pair(binding, rest) => {
                    // binding is (name . value)
                    let (name_sexp, val_sexp) = match &binding.node {
                        Sexp::Pair(n, v) => (n, v),
                        _ => {
                            return Err(ExpandError::new(
                                "malformed let binding",
                                binding.span.clone(),
                            ))
                        }
                    };

                    if let Sexp::Symbol(name) = &name_sexp.node {
                        names.push(name.clone());
                        let expanded_val =
                            self.expand_sexp(&val_sexp.node, val_sexp.span.clone())?;
                        values.push(Spanned::new(
                            expanded_val,
                            val_sexp.span.start,
                            val_sexp.span.end,
                        ));
                    } else {
                        return Err(ExpandError::new(
                            "let binding name must be a symbol",
                            name_sexp.span.clone(),
                        ));
                    }

                    current_bindings = rest.as_ref();
                }
                _ => {
                    return Err(ExpandError::new(
                        "malformed let bindings list",
                        current_bindings.span.clone(),
                    ))
                }
            }
        }

        if names.is_empty() {
            return Err(ExpandError::new("let requires at least one binding", span));
        }

        // Build lambda and application
        let expanded_body = self.expand_args(body)?;
        let lambda = Core::Lambda {
            params: names,
            body: expanded_body,
        };

        Ok(Core::App(
            Box::new(Spanned::new(lambda, span.start, span.end)),
            values,
        ))
    }

    fn expand_letstar(&mut self, cdr: &Spanned<Sexp>, span: Span) -> Result<Core, ExpandError> {
        // Simplified let* - just use let for now
        self.expand_let(cdr, span)
    }

    fn expand_cond(&mut self, cdr: &Spanned<Sexp>, span: Span) -> Result<Core, ExpandError> {
        if let Sexp::Nil = &cdr.node {
            return Err(ExpandError::new("cond requires at least one clause", span));
        }

        let mut clauses = Vec::new();
        let mut current = cdr;

        loop {
            match &current.node {
                Sexp::Nil => break,
                Sexp::Pair(clause, rest) => {
                    clauses.push(clause.clone());
                    current = rest.as_ref();
                }
                _ => return Err(ExpandError::new("malformed cond", current.span.clone())),
            }
        }

        if clauses.is_empty() {
            return Err(ExpandError::new("cond requires at least one clause", span));
        }

        let mut result: Option<Core> = None;

        for clause in clauses.into_iter().rev() {
            if let Sexp::Pair(test_sexp, rest) = &clause.node {
                let is_else = if let Sexp::Symbol(s) = &test_sexp.node {
                    s.as_str() == "else"
                } else {
                    false
                };

                let forms = self.expand_args(rest)?;
                let then_branch = if forms.is_empty() {
                    Spanned::new(Core::Nil, clause.span.start, clause.span.end)
                } else if forms.len() == 1 {
                    forms.into_iter().next().unwrap()
                } else {
                    Spanned::new(Core::Begin(forms), clause.span.start, clause.span.end)
                };

                let expanded_test = if is_else {
                    Core::Boolean(true)
                } else {
                    self.expand_sexp(&test_sexp.node, test_sexp.span.clone())?
                };

                let test_spanned =
                    Spanned::new(expanded_test, test_sexp.span.start, test_sexp.span.end);

                result = Some(Core::If(
                    Box::new(test_spanned),
                    Box::new(then_branch),
                    result.map(|r| Box::new(Spanned::new(r, span.start, span.end))),
                ));
            } else {
                return Err(ExpandError::new(
                    "malformed cond clause",
                    clause.span.clone(),
                ));
            }
        }

        Ok(result.unwrap_or(Core::Nil))
    }

    fn expand_and(&mut self, cdr: &Spanned<Sexp>, span: Span) -> Result<Core, ExpandError> {
        let args = self.expand_args(cdr)?;

        if args.is_empty() {
            return Ok(Core::Boolean(true));
        }

        let mut result: Option<Core> = None;
        for arg in args.into_iter().rev() {
            match result {
                None => result = Some(arg.node),
                Some(next) => {
                    result = Some(Core::If(
                        Box::new(arg),
                        Box::new(Spanned::new(next, span.start, span.end)),
                        Some(Box::new(Spanned::new(
                            Core::Boolean(false),
                            span.start,
                            span.end,
                        ))),
                    ));
                }
            }
        }

        Ok(result.unwrap_or(Core::Boolean(true)))
    }

    fn expand_or(&mut self, cdr: &Spanned<Sexp>, span: Span) -> Result<Core, ExpandError> {
        let args = self.expand_args(cdr)?;

        if args.is_empty() {
            return Ok(Core::Boolean(false));
        }

        let mut result: Option<Core> = None;
        for arg in args.into_iter().rev() {
            match result {
                None => result = Some(arg.node),
                Some(next) => {
                    result = Some(Core::If(
                        Box::new(arg),
                        Box::new(Spanned::new(Core::Boolean(true), span.start, span.end)),
                        Some(Box::new(Spanned::new(next, span.start, span.end))),
                    ));
                }
            }
        }

        Ok(result.unwrap_or(Core::Boolean(false)))
    }

    fn expand_define_syntax(
        &mut self,
        cdr: &Spanned<Sexp>,
        span: Span,
    ) -> Result<Core, ExpandError> {
        if let Sexp::Pair(name_sexp, rest) = &cdr.node {
            if let Sexp::Symbol(name) = &name_sexp.node {
                return Ok(Core::SyntaxDef(name.clone(), Box::new(rest.node.clone())));
            }
            return Err(ExpandError::new(
                "define-syntax name must be a symbol",
                name_sexp.span.clone(),
            ));
        }
        Err(ExpandError::new("malformed define-syntax", span))
    }

    pub fn take_macro_env(self) -> MacroEnv {
        self.macro_env
    }

    pub fn macro_env(&self) -> &MacroEnv {
        &self.macro_env
    }

    pub fn register_macro(&mut self, name: Symbol, transformer: SyntaxRulesTransformer) {
        self.macro_env.insert(name, transformer);
    }
}

impl Default for Expander {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub struct ExpandError {
    pub message: String,
    pub span: Span,
}

impl ExpandError {
    pub fn new(message: &str, span: Span) -> Self {
        ExpandError {
            message: message.to_string(),
            span,
        }
    }
}

impl std::fmt::Display for ExpandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} at {}:{}",
            self.message, self.span.start, self.span.end
        )
    }
}

impl std::error::Error for ExpandError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn expand_str(source: &str) -> Result<String, String> {
        let parsed = schemewasm_reader::parse(source).map_err(|e| e.to_string())?;
        let mut expander = Expander::new();
        expander
            .expand(&parsed)
            .map(|e| format!("{}", e.node))
            .map_err(|e| e.to_string())
    }

    #[test]
    fn test_expand_quote() {
        let result = expand_str("'x").unwrap();
        assert_eq!(result, "(quote x)");
    }

    #[test]
    fn test_expand_quote_list() {
        let result = expand_str("'(a b c)").unwrap();
        assert_eq!(result, "(quote (a b c))");
    }

    #[test]
    fn test_expand_number() {
        let result = expand_str("42").unwrap();
        assert_eq!(result, "42");
    }

    #[test]
    fn test_expand_symbol() {
        let result = expand_str("foo").unwrap();
        assert_eq!(result, "var:foo");
    }

    #[test]
    fn test_expand_if() {
        let result = expand_str("(if #t 1 2)").unwrap();
        assert_eq!(result, "(if #t 1 2)");
    }

    #[test]
    fn test_expand_if_no_else() {
        let result = expand_str("(if #t 1)").unwrap();
        assert_eq!(result, "(if #t 1)");
    }

    #[test]
    fn test_expand_begin() {
        let result = expand_str("(begin 1 2 3)").unwrap();
        assert_eq!(result, "(begin 1 2 3)");
    }

    #[test]
    fn test_expand_define_simple() {
        let result = expand_str("(define x 5)").unwrap();
        assert_eq!(result, "(define x 5)");
    }

    #[test]
    fn test_expand_set() {
        let result = expand_str("(set! x 10)").unwrap();
        assert_eq!(result, "(set! x 10)");
    }

    #[test]
    fn test_expand_lambda() {
        let result = expand_str("(lambda (x) x)").unwrap();
        assert!(result.contains("lambda"));
    }

    #[test]
    fn test_expand_application() {
        let result = expand_str("(f a b)").unwrap();
        assert!(result.contains("f"));
        assert!(result.contains("var:a"));
        assert!(result.contains("var:b"));
    }

    #[test]
    fn test_expand_let() {
        let result = expand_str("(let ((x 1)) x)");
        match result {
            Ok(s) => assert!(s.contains("lambda"), "let should contain lambda: {}", s),
            Err(e) => panic!("let expansion failed: {}", e),
        }
    }
}
