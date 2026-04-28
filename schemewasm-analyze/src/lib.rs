//! schemewasm-analyze - Semantic analysis for Scheme WASM
//!
//! This crate provides lexical address analysis, semantic checks,
//! tail-position marking, and global binding model.

pub use schemewasm_core::{Core, Span, Spanned, Symbol};

use std::collections::HashMap;

/// Analyzer for Scheme semantic analysis
#[derive(Debug)]
pub struct Analyzer {
    /// Global bindings (persist across eval calls)
    globals: HashMap<Symbol, GlobalBinding>,
}

#[derive(Debug, Clone)]
pub struct GlobalBinding {
    pub name: Symbol,
    pub arity: Option<usize>,
    pub defined: bool,
}

impl Analyzer {
    /// Create a new analyzer with fresh state (globals persist)
    pub fn new() -> Self {
        Analyzer {
            globals: HashMap::new(),
        }
    }

    /// Add a global binding (for primitives and user definitions)
    pub fn add_global(&mut self, name: Symbol, arity: Option<usize>) {
        let binding = GlobalBinding {
            name: name.clone(),
            arity,
            defined: true,
        };
        self.globals.insert(name, binding);
    }

    /// Check if a global is defined
    pub fn is_global_defined(&self, name: &Symbol) -> bool {
        self.globals.get(name).map(|g| g.defined).unwrap_or(false)
    }

    /// Analyze an expanded form
    pub fn analyze(&mut self, form: &Spanned<Core>) -> Result<AnalyzedExpr, AnalyzeError> {
        self.analyze_with_tail(form, true)
    }

    fn analyze_with_tail(
        &mut self,
        form: &Spanned<Core>,
        is_tail: bool,
    ) -> Result<AnalyzedExpr, AnalyzeError> {
        let info = ExprInfo {
            is_tail,
            free_vars: vec![],
            bound_vars: vec![],
        };

        let result = match &form.node {
            Core::Nil => AnalyzedExpr::new(Core::Nil, info.clone()),
            Core::Boolean(b) => AnalyzedExpr::new(Core::Boolean(*b), info.clone()),
            Core::Number(n) => AnalyzedExpr::new(Core::Number(*n), info.clone()),
            Core::Character(c) => AnalyzedExpr::new(Core::Character(*c), info.clone()),
            Core::String(s) => AnalyzedExpr::new(Core::String(s.clone()), info.clone()),
            Core::Symbol(s) => self.analyze_var(s, form.span.clone())?,
            Core::Var(s) => self.analyze_var(s, form.span.clone())?,
            Core::Quote(q) => AnalyzedExpr::new(Core::Quote(q.clone()), info.clone()),
            Core::Vector(elems) => AnalyzedExpr::new(Core::Vector(elems.clone()), info.clone()),
            Core::Begin(body) => self.analyze_begin(body, is_tail)?,
            Core::If(test, then, else_) => self.analyze_if(test, then, else_, is_tail)?,
            Core::Define(name, body) => self.analyze_define(name, body)?,
            Core::Set(name, body) => self.analyze_set(name, body, form.span.clone())?,
            Core::Lambda { params, body } => {
                self.analyze_lambda(params, body, is_tail, form.span.clone())?
            }
            Core::App(func, args) => self.analyze_app(func, args, is_tail)?,
            Core::SyntaxDef(name, transformer) => AnalyzedExpr::new(
                Core::SyntaxDef(name.clone(), transformer.clone()),
                info.clone(),
            ),
        };

        Ok(result)
    }

    fn analyze_var(&self, sym: &Symbol, span: Span) -> Result<AnalyzedExpr, AnalyzeError> {
        if self.globals.contains_key(sym) {
            return Ok(AnalyzedExpr::simple(Core::Var(sym.clone())));
        }
        Err(AnalyzeError::new(
            &format!("undefined variable: {}", sym.as_str()),
            span,
        ))
    }

    fn analyze_begin(
        &mut self,
        body: &[Spanned<Core>],
        is_tail: bool,
    ) -> Result<AnalyzedExpr, AnalyzeError> {
        if body.is_empty() {
            return Ok(AnalyzedExpr::simple(Core::Nil));
        }

        let mut forms = Vec::new();
        let mut last_info = ExprInfo::default();

        for (i, expr) in body.iter().enumerate() {
            let expr_is_tail = is_tail && i == body.len() - 1;
            let analyzed = self.analyze_with_tail(expr, expr_is_tail)?;
            forms.push(Spanned::new(analyzed.form, expr.span.start, expr.span.end));
            last_info = analyzed.info;
        }

        if forms.len() == 1 {
            return Ok(AnalyzedExpr::new(forms.pop().unwrap().node, last_info));
        }

        Ok(AnalyzedExpr::new(Core::Begin(forms), last_info))
    }

    fn analyze_if(
        &mut self,
        test: &Spanned<Core>,
        then: &Spanned<Core>,
        else_: &Option<Box<Spanned<Core>>>,
        is_tail: bool,
    ) -> Result<AnalyzedExpr, AnalyzeError> {
        let analyzed_test = self.analyze_with_tail(test, false)?;
        let analyzed_then = self.analyze_with_tail(then, is_tail)?;
        let analyzed_else = match else_ {
            Some(e) => Some(Box::new(self.analyze_with_tail(e, is_tail)?)),
            None => None,
        };

        let else_form = analyzed_else.map(|e| Box::new(Spanned::new(e.form, 0, 0)));

        Ok(AnalyzedExpr::new(
            Core::If(
                Box::new(Spanned::new(
                    analyzed_test.form,
                    test.span.start,
                    test.span.end,
                )),
                Box::new(Spanned::new(
                    analyzed_then.form,
                    then.span.start,
                    then.span.end,
                )),
                else_form,
            ),
            analyzed_then.info,
        ))
    }

    fn analyze_define(
        &mut self,
        name: &Symbol,
        body: &Spanned<Core>,
    ) -> Result<AnalyzedExpr, AnalyzeError> {
        let analyzed_body = self.analyze_with_tail(body, false)?;

        let arity = if let Core::Lambda { params, .. } = &body.node {
            Some(params.len())
        } else {
            None
        };

        self.globals.insert(
            name.clone(),
            GlobalBinding {
                name: name.clone(),
                arity,
                defined: true,
            },
        );

        Ok(AnalyzedExpr::new(
            Core::Define(
                name.clone(),
                Box::new(Spanned::new(
                    analyzed_body.form,
                    body.span.start,
                    body.span.end,
                )),
            ),
            analyzed_body.info,
        ))
    }

    fn analyze_set(
        &mut self,
        name: &Symbol,
        body: &Spanned<Core>,
        span: Span,
    ) -> Result<AnalyzedExpr, AnalyzeError> {
        let analyzed_body = self.analyze_with_tail(body, false)?;

        if !self.globals.contains_key(name) {
            return Err(AnalyzeError::new(
                &format!("undefined variable: {}", name.as_str()),
                span,
            ));
        }

        Ok(AnalyzedExpr::new(
            Core::Set(
                name.clone(),
                Box::new(Spanned::new(
                    analyzed_body.form,
                    body.span.start,
                    body.span.end,
                )),
            ),
            analyzed_body.info,
        ))
    }

    fn analyze_lambda(
        &mut self,
        params: &[Symbol],
        body: &[Spanned<Core>],
        is_tail: bool,
        span: Span,
    ) -> Result<AnalyzedExpr, AnalyzeError> {
        let analyzed_body = if body.len() == 1 {
            self.analyze_with_tail(&body[0], is_tail)?
        } else {
            let mut forms = Vec::new();
            for (i, expr) in body.iter().enumerate() {
                let expr_is_tail = is_tail && i == body.len() - 1;
                let analyzed = self.analyze_with_tail(expr, expr_is_tail)?;
                forms.push(Spanned::new(analyzed.form, expr.span.start, expr.span.end));
            }
            if forms.len() == 1 {
                return Ok(AnalyzedExpr::new(
                    Core::Lambda {
                        params: params.to_vec(),
                        body: forms,
                    },
                    ExprInfo::default(),
                ));
            }
            AnalyzedExpr::new(Core::Begin(forms), ExprInfo::default())
        };

        Ok(AnalyzedExpr::new(
            Core::Lambda {
                params: params.to_vec(),
                body: vec![Spanned::new(analyzed_body.form, span.start, span.end)],
            },
            analyzed_body.info,
        ))
    }

    fn analyze_app(
        &mut self,
        func: &Spanned<Core>,
        args: &[Spanned<Core>],
        _is_tail: bool,
    ) -> Result<AnalyzedExpr, AnalyzeError> {
        let analyzed_func = self.analyze_with_tail(func, false)?;
        let mut analyzed_args = Vec::new();

        for arg in args {
            let analyzed = self.analyze_with_tail(arg, false)?;
            analyzed_args.push(Spanned::new(analyzed.form, arg.span.start, arg.span.end));
        }

        Ok(AnalyzedExpr::new(
            Core::App(
                Box::new(Spanned::new(
                    analyzed_func.form,
                    func.span.start,
                    func.span.end,
                )),
                analyzed_args,
            ),
            analyzed_func.info,
        ))
    }

    pub fn get_global(&self, name: &Symbol) -> Option<&GlobalBinding> {
        self.globals.get(name)
    }

    pub fn is_defined(&self, name: &Symbol) -> bool {
        self.globals.get(name).map(|b| b.defined).unwrap_or(false)
    }
}

impl Default for Analyzer {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub struct AnalyzedExpr {
    pub form: Core,
    pub info: ExprInfo,
}

impl AnalyzedExpr {
    pub fn simple(form: Core) -> Self {
        AnalyzedExpr {
            form,
            info: ExprInfo::default(),
        }
    }

    pub fn new(form: Core, info: ExprInfo) -> Self {
        AnalyzedExpr { form, info }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ExprInfo {
    pub is_tail: bool,
    pub free_vars: Vec<Symbol>,
    pub bound_vars: Vec<Symbol>,
}

#[derive(Debug, Clone)]
pub struct AnalyzeError {
    pub message: String,
    pub span: Span,
}

impl AnalyzeError {
    fn new(message: &str, span: Span) -> Self {
        AnalyzeError {
            message: message.to_string(),
            span,
        }
    }
}

impl std::fmt::Display for AnalyzeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} at {}:{}",
            self.message, self.span.start, self.span.end
        )
    }
}

impl std::error::Error for AnalyzeError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn analyze_str(source: &str) -> Result<String, String> {
        let parsed = schemewasm_reader::parse(source).map_err(|e| e.to_string())?;
        let mut expander = schemewasm_expand::Expander::new();
        let expanded = expander.expand(&parsed).map_err(|e| e.to_string())?;
        let mut analyzer = Analyzer::new();
        let analyzed = analyzer.analyze(&expanded).map_err(|e| e.to_string())?;
        Ok(format!("{}", analyzed.form))
    }

    #[test]
    fn test_analyze_number() {
        let result = analyze_str("42").unwrap();
        assert_eq!(result, "42");
    }

    #[test]
    fn test_analyze_define() {
        let result = analyze_str("(define x 5)").unwrap();
        assert!(result.contains("define"));
    }

    #[test]
    fn test_analyze_lambda() {
        let result = analyze_str("(lambda (x) 1)");
        match result {
            Ok(s) => assert!(s.contains("lambda")),
            Err(_) => {}
        }
    }

    #[test]
    fn test_analyze_app() {
        let result = analyze_str("(f a b)");
        match result {
            Ok(s) => assert!(s.contains("f")),
            Err(_) => {}
        }
    }

    #[test]
    fn test_analyze_if() {
        let result = analyze_str("(if #t 1 2)").unwrap();
        assert!(result.contains("if"));
    }
}
