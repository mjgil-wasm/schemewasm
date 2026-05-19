//! schemewasm-engine - Full-subset Scheme evaluator orchestration.
//!
//! The engine is the stable high-level runtime used by the wasm-bindgen API,
//! the raw ABI, and the full-subset direct-Wasm compatibility backend.  It
//! intentionally evaluates the documented Scheme subset directly instead of
//! depending on the experimental split bytecode compiler/VM for semantics.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::rc::Rc;

use schemewasm_core::{Sexp, Spanned, Symbol};
use schemewasm_reader::parse_program;

/// Engine configuration options.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct EngineOptions {
    /// Maximum interpreter steps per evaluation (0 = unlimited).
    pub max_steps: usize,
    /// Maximum output buffer size in bytes (0 = unlimited).
    pub max_output_bytes: usize,
    /// Enable macro support.  Reserved for future macro expansion policy.
    pub enable_macros: bool,
}

/// Evaluation result.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct EvalResult {
    /// Result tag (nil, boolean, number, string, etc.).
    pub tag: String,
    /// Scheme `write` representation of the value.
    pub value: String,
    /// Structured details, when the value can be represented without heap context.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<EvalResultDetails>,
    /// Output accumulated during evaluation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", content = "value")]
pub enum EvalResultDetails {
    Number(f64),
    Boolean(bool),
    String(String),
    Error { message: String },
}

type Cell = Rc<RefCell<RuntimeValue>>;
type Env = Rc<EnvFrame>;

type NativeFn = fn(&mut Engine, &[RuntimeValue]) -> Result<RuntimeValue, String>;

#[derive(Clone)]
struct NativeProc {
    name: &'static str,
    min_args: usize,
    max_args: Option<usize>,
    func: NativeFn,
}

impl NativeProc {
    fn fixed(name: &'static str, arity: usize, func: NativeFn) -> Self {
        NativeProc {
            name,
            min_args: arity,
            max_args: Some(arity),
            func,
        }
    }

    fn at_least(name: &'static str, min_args: usize, func: NativeFn) -> Self {
        NativeProc {
            name,
            min_args,
            max_args: None,
            func,
        }
    }

    fn range(name: &'static str, min_args: usize, max_args: usize, func: NativeFn) -> Self {
        NativeProc {
            name,
            min_args,
            max_args: Some(max_args),
            func,
        }
    }

    fn any(name: &'static str, func: NativeFn) -> Self {
        NativeProc {
            name,
            min_args: 0,
            max_args: None,
            func,
        }
    }

    fn check_arity(&self, argc: usize) -> Result<(), String> {
        if argc < self.min_args {
            return Err(format!(
                "{} expects at least {} argument(s), got {}",
                self.name, self.min_args, argc
            ));
        }
        if let Some(max) = self.max_args {
            if argc > max {
                return Err(format!(
                    "{} expects {} argument(s), got {}",
                    self.name, max, argc
                ));
            }
        }
        Ok(())
    }
}

impl fmt::Debug for NativeProc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NativeProc")
            .field("name", &self.name)
            .field("min_args", &self.min_args)
            .field("max_args", &self.max_args)
            .finish()
    }
}

#[derive(Clone, Debug)]
struct Params {
    required: Vec<String>,
    rest: Option<String>,
}

impl Params {
    fn fixed(required: Vec<String>) -> Self {
        Params {
            required,
            rest: None,
        }
    }

    fn bind(&self, env: &Env, args: Vec<RuntimeValue>) -> Result<(), String> {
        if self.rest.is_none() && args.len() != self.required.len() {
            return Err(format!(
                "wrong number of arguments: expected {}, got {}",
                self.required.len(),
                args.len()
            ));
        }
        if self.rest.is_some() && args.len() < self.required.len() {
            return Err(format!(
                "wrong number of arguments: expected at least {}, got {}",
                self.required.len(),
                args.len()
            ));
        }
        for (name, value) in self.required.iter().zip(args.iter().cloned()) {
            env_define(env, name, value);
        }
        if let Some(rest_name) = &self.rest {
            let rest_values = args
                .into_iter()
                .skip(self.required.len())
                .collect::<Vec<_>>();
            env_define(env, rest_name, list_from_values(rest_values));
        }
        Ok(())
    }
}

#[derive(Clone)]
struct ClosureValue {
    params: Params,
    body: Vec<Spanned<Sexp>>,
    env: Env,
}

impl fmt::Debug for ClosureValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClosureValue")
            .field("params", &self.params)
            .field("body_len", &self.body.len())
            .finish()
    }
}

#[derive(Clone, Debug)]
struct PairCell {
    car: RuntimeValue,
    cdr: RuntimeValue,
}

#[derive(Clone, Debug)]
enum RuntimeValue {
    Nil,
    Bool(bool),
    Number(f64),
    Char(char),
    Symbol(Symbol),
    String(Rc<RefCell<String>>),
    Pair(Rc<RefCell<PairCell>>),
    Vector(Rc<RefCell<Vec<RuntimeValue>>>),
    Closure(Rc<ClosureValue>),
    Native(NativeProc),
    Uninitialized,
}

impl RuntimeValue {
    fn is_truthy(&self) -> bool {
        !matches!(self, RuntimeValue::Bool(false) | RuntimeValue::Nil)
    }

    fn tag(&self) -> &'static str {
        match self {
            RuntimeValue::Nil => "nil",
            RuntimeValue::Bool(_) => "boolean",
            RuntimeValue::Number(_) => "number",
            RuntimeValue::Char(_) => "character",
            RuntimeValue::Symbol(_) => "symbol",
            RuntimeValue::String(_) => "string",
            RuntimeValue::Pair(_) => "pair",
            RuntimeValue::Vector(_) => "vector",
            RuntimeValue::Closure(_) => "closure",
            RuntimeValue::Native(_) => "native",
            RuntimeValue::Uninitialized => "uninitialized",
        }
    }
}

#[derive(Debug)]
struct EnvFrame {
    parent: Option<Env>,
    bindings: RefCell<HashMap<String, Cell>>,
}

impl EnvFrame {
    fn new(parent: Option<Env>) -> Env {
        Rc::new(EnvFrame {
            parent,
            bindings: RefCell::new(HashMap::new()),
        })
    }
}

fn env_define(env: &Env, name: &str, value: RuntimeValue) -> Cell {
    let cell = Rc::new(RefCell::new(value));
    env.bindings
        .borrow_mut()
        .insert(name.to_string(), cell.clone());
    cell
}

fn env_lookup(env: &Env, name: &str) -> Option<Cell> {
    let mut current = Some(env.clone());
    while let Some(frame) = current {
        if let Some(cell) = frame.bindings.borrow().get(name) {
            return Some(cell.clone());
        }
        current = frame.parent.clone();
    }
    None
}

fn env_lookup_current(env: &Env, name: &str) -> Option<Cell> {
    env.bindings.borrow().get(name).cloned()
}

fn list_from_values(values: Vec<RuntimeValue>) -> RuntimeValue {
    values
        .into_iter()
        .rev()
        .fold(RuntimeValue::Nil, |cdr, car| {
            RuntimeValue::Pair(Rc::new(RefCell::new(PairCell { car, cdr })))
        })
}

fn list_to_values(value: &RuntimeValue) -> Result<Vec<RuntimeValue>, String> {
    let mut result = Vec::new();
    let mut current = value.clone();
    let mut seen = HashSet::new();
    loop {
        match current {
            RuntimeValue::Nil => return Ok(result),
            RuntimeValue::Pair(pair) => {
                let ptr = Rc::as_ptr(&pair) as usize;
                if !seen.insert(ptr) {
                    return Err("expected a proper list, found a cyclic list".to_string());
                }
                let pair = pair.borrow();
                result.push(pair.car.clone());
                current = pair.cdr.clone();
            }
            _ => return Err("expected a proper list".to_string()),
        }
    }
}

/// Main Scheme engine.
pub struct Engine {
    options: EngineOptions,
    global_env: Env,
    step_count: usize,
    last_output: String,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for Engine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Engine")
            .field("options", &self.options)
            .field("step_count", &self.step_count)
            .field("output_len", &self.last_output.len())
            .finish()
    }
}

impl Engine {
    /// Create a new engine with default options.
    pub fn new() -> Self {
        Engine::with_options(EngineOptions::default())
    }

    /// Create a new engine with custom options.
    pub fn with_options(options: EngineOptions) -> Self {
        let global_env = EnvFrame::new(None);
        let mut engine = Engine {
            options,
            global_env,
            step_count: 0,
            last_output: String::new(),
        };
        engine.install_primitives();
        engine
    }

    /// Evaluate source and return the Scheme `write` representation.
    pub fn eval_str(&mut self, source: &str) -> Result<String, String> {
        let value = self.eval_program(source)?;
        Ok(self.write_value(&value))
    }

    /// Evaluate source and return a structured result.
    pub fn eval_structured(&mut self, source: &str) -> Result<EvalResult, String> {
        match self.eval_program(source) {
            Ok(value) => Ok(self.value_to_result(&value)),
            Err(message) => Ok(EvalResult {
                tag: "error".to_string(),
                value: format!("error: {}", message),
                details: Some(EvalResultDetails::Error {
                    message: message.clone(),
                }),
                output: self.output_field(),
            }),
        }
    }

    fn eval_program(&mut self, source: &str) -> Result<RuntimeValue, String> {
        let program = parse_program(source).map_err(|e| format!("parse error: {}", e))?;
        self.last_output.clear();
        self.step_count = 0;

        let mut result = RuntimeValue::Nil;
        for form in &program.forms {
            result = self.eval_sexp(form, self.global_env.clone())?;
        }
        Ok(result)
    }

    fn check_step(&mut self) -> Result<(), String> {
        self.step_count = self.step_count.saturating_add(1);
        if self.options.max_steps > 0 && self.step_count > self.options.max_steps {
            return Err("step limit exceeded".to_string());
        }
        Ok(())
    }

    fn eval_sexp(&mut self, form: &Spanned<Sexp>, env: Env) -> Result<RuntimeValue, String> {
        self.check_step()?;
        match &form.node {
            Sexp::Nil => Ok(RuntimeValue::Nil),
            Sexp::Boolean(b) => Ok(RuntimeValue::Bool(*b)),
            Sexp::Number(n) => Ok(RuntimeValue::Number(*n)),
            Sexp::Character(c) => Ok(RuntimeValue::Char(*c)),
            Sexp::String(s) => Ok(RuntimeValue::String(Rc::new(RefCell::new(s.clone())))),
            Sexp::Symbol(s) => self.lookup_variable(s.as_str(), &env),
            Sexp::Vector(elems) => {
                let mut values = Vec::with_capacity(elems.len());
                for elem in elems {
                    values.push(self.datum_to_value(&elem.node)?);
                }
                Ok(RuntimeValue::Vector(Rc::new(RefCell::new(values))))
            }
            Sexp::Quote(inner) => self.datum_to_value(&inner.node),
            Sexp::Quasiquote(inner) => self.eval_quasiquote(&inner.node, env, 1),
            Sexp::Unquote(_) => Err("unquote outside quasiquote".to_string()),
            Sexp::UnquoteSplicing(_) => Err("unquote-splicing outside quasiquote".to_string()),
            Sexp::Pair(car, cdr) => self.eval_pair(car.as_ref(), cdr.as_ref(), env),
        }
    }

    fn lookup_variable(&self, name: &str, env: &Env) -> Result<RuntimeValue, String> {
        let cell = env_lookup(env, name).ok_or_else(|| format!("undefined variable: {}", name))?;
        let value = cell.borrow().clone();
        if matches!(value, RuntimeValue::Uninitialized) {
            Err(format!("uninitialized variable: {}", name))
        } else {
            Ok(value)
        }
    }

    fn eval_pair(
        &mut self,
        car: &Spanned<Sexp>,
        cdr: &Spanned<Sexp>,
        env: Env,
    ) -> Result<RuntimeValue, String> {
        if let Sexp::Symbol(sym) = &car.node {
            let name = sym.as_str();
            match name {
                "quote" => return self.eval_quote_form(cdr),
                "quasiquote" => return self.eval_quasiquote_form(cdr, env),
                "if" => return self.eval_if_form(cdr, env),
                "begin" => return self.eval_begin_form(cdr, env),
                "define" => return self.eval_define_form(cdr, env),
                "set!" => return self.eval_set_form(cdr, env),
                "lambda" => return self.eval_lambda_form(cdr, env),
                "let" => return self.eval_let_form(cdr, env),
                "let*" => return self.eval_letstar_form(cdr, env),
                "letrec" => return self.eval_letrec_form(cdr, env),
                "cond" => return self.eval_cond_form(cdr, env),
                "and" => return self.eval_and_form(cdr, env),
                "or" => return self.eval_or_form(cdr, env),
                "define-syntax" => return Ok(RuntimeValue::Nil),
                _ => {}
            }
        }

        let proc = self.eval_sexp(car, env.clone())?;
        let arg_forms = collect_list(cdr)?;
        let mut args = Vec::with_capacity(arg_forms.len());
        for arg in &arg_forms {
            args.push(self.eval_sexp(arg, env.clone())?);
        }
        self.apply(proc, args)
    }

    fn eval_quote_form(&mut self, cdr: &Spanned<Sexp>) -> Result<RuntimeValue, String> {
        let args = collect_list(cdr)?;
        if args.len() != 1 {
            return Err("quote expects exactly one argument".to_string());
        }
        self.datum_to_value(&args[0].node)
    }

    fn eval_quasiquote_form(
        &mut self,
        cdr: &Spanned<Sexp>,
        env: Env,
    ) -> Result<RuntimeValue, String> {
        let args = collect_list(cdr)?;
        if args.len() != 1 {
            return Err("quasiquote expects exactly one argument".to_string());
        }
        self.eval_quasiquote(&args[0].node, env, 1)
    }

    fn eval_if_form(&mut self, cdr: &Spanned<Sexp>, env: Env) -> Result<RuntimeValue, String> {
        let args = collect_list(cdr)?;
        if args.len() < 2 || args.len() > 3 {
            return Err("if expects two or three arguments".to_string());
        }
        let test = self.eval_sexp(&args[0], env.clone())?;
        if test.is_truthy() {
            self.eval_sexp(&args[1], env)
        } else if args.len() == 3 {
            self.eval_sexp(&args[2], env)
        } else {
            Ok(RuntimeValue::Nil)
        }
    }

    fn eval_begin_form(&mut self, cdr: &Spanned<Sexp>, env: Env) -> Result<RuntimeValue, String> {
        let forms = collect_list(cdr)?;
        self.eval_sequence(&forms, env)
    }

    fn eval_sequence(&mut self, forms: &[Spanned<Sexp>], env: Env) -> Result<RuntimeValue, String> {
        let mut result = RuntimeValue::Nil;
        for form in forms {
            result = self.eval_sexp(form, env.clone())?;
        }
        Ok(result)
    }

    fn eval_define_form(&mut self, cdr: &Spanned<Sexp>, env: Env) -> Result<RuntimeValue, String> {
        let args = collect_list(cdr)?;
        if args.len() < 2 {
            return Err("define expects a name and value".to_string());
        }

        match &args[0].node {
            Sexp::Symbol(name) => {
                if args.len() != 2 {
                    return Err("variable define expects exactly one value expression".to_string());
                }
                let name = name.as_str().to_string();
                let cell = env_lookup_current(&env, &name)
                    .unwrap_or_else(|| env_define(&env, &name, RuntimeValue::Uninitialized));
                let value = self.eval_sexp(&args[1], env.clone())?;
                *cell.borrow_mut() = value;
                Ok(RuntimeValue::Nil)
            }
            Sexp::Pair(fn_name, params_tail) => {
                let fn_symbol = match &fn_name.node {
                    Sexp::Symbol(s) => s.as_str().to_string(),
                    _ => return Err("function define name must be a symbol".to_string()),
                };
                let params = parse_params(params_tail.as_ref())?;
                let body = args[1..].to_vec();
                if body.is_empty() {
                    return Err("function define requires a body".to_string());
                }
                let cell = env_lookup_current(&env, &fn_symbol)
                    .unwrap_or_else(|| env_define(&env, &fn_symbol, RuntimeValue::Uninitialized));
                let closure = RuntimeValue::Closure(Rc::new(ClosureValue {
                    params,
                    body,
                    env: env.clone(),
                }));
                *cell.borrow_mut() = closure;
                Ok(RuntimeValue::Nil)
            }
            _ => Err("define name must be a symbol or function signature".to_string()),
        }
    }

    fn eval_set_form(&mut self, cdr: &Spanned<Sexp>, env: Env) -> Result<RuntimeValue, String> {
        let args = collect_list(cdr)?;
        if args.len() != 2 {
            return Err("set! expects a name and a value".to_string());
        }
        let name = match &args[0].node {
            Sexp::Symbol(s) => s.as_str().to_string(),
            _ => return Err("set! target must be a symbol".to_string()),
        };
        let value = self.eval_sexp(&args[1], env.clone())?;
        let cell =
            env_lookup(&env, &name).ok_or_else(|| format!("undefined variable: {}", name))?;
        *cell.borrow_mut() = value;
        Ok(RuntimeValue::Nil)
    }

    fn eval_lambda_form(&mut self, cdr: &Spanned<Sexp>, env: Env) -> Result<RuntimeValue, String> {
        let args = collect_list(cdr)?;
        if args.len() < 2 {
            return Err("lambda expects a parameter list and body".to_string());
        }
        let params = parse_params(&args[0])?;
        let body = args[1..].to_vec();
        Ok(RuntimeValue::Closure(Rc::new(ClosureValue {
            params,
            body,
            env,
        })))
    }

    fn eval_let_form(&mut self, cdr: &Spanned<Sexp>, env: Env) -> Result<RuntimeValue, String> {
        let args = collect_list(cdr)?;
        if args.len() < 2 {
            return Err("let expects bindings and a body".to_string());
        }

        if let Sexp::Symbol(name) = &args[0].node {
            // Named let
            if args.len() < 3 {
                return Err("named let expects a name, bindings, and body".to_string());
            }
            let bindings = parse_bindings(&args[1])?;
            let params = Params::fixed(bindings.iter().map(|(name, _)| name.clone()).collect());
            let body = args[2..].to_vec();
            let cell = env_define(&env, name.as_str(), RuntimeValue::Uninitialized);
            let closure = RuntimeValue::Closure(Rc::new(ClosureValue {
                params,
                body,
                env: env.clone(),
            }));
            *cell.borrow_mut() = closure.clone();
            let mut values = Vec::with_capacity(bindings.len());
            for (_, init) in bindings {
                values.push(self.eval_sexp(&init, env.clone())?);
            }
            return self.apply(closure, values);
        }

        let bindings = parse_bindings(&args[0])?;
        let child = EnvFrame::new(Some(env.clone()));
        let mut values = Vec::with_capacity(bindings.len());
        for (_, init) in &bindings {
            values.push(self.eval_sexp(init, env.clone())?);
        }
        for ((name, _), value) in bindings.iter().zip(values) {
            env_define(&child, name, value);
        }
        self.eval_sequence(&args[1..], child)
    }

    fn eval_letstar_form(&mut self, cdr: &Spanned<Sexp>, env: Env) -> Result<RuntimeValue, String> {
        let args = collect_list(cdr)?;
        if args.len() < 2 {
            return Err("let* expects bindings and a body".to_string());
        }
        let bindings = parse_bindings(&args[0])?;
        let child = EnvFrame::new(Some(env));
        for (name, init) in bindings {
            let value = self.eval_sexp(&init, child.clone())?;
            env_define(&child, &name, value);
        }
        self.eval_sequence(&args[1..], child)
    }

    fn eval_letrec_form(&mut self, cdr: &Spanned<Sexp>, env: Env) -> Result<RuntimeValue, String> {
        let args = collect_list(cdr)?;
        if args.len() < 2 {
            return Err("letrec expects bindings and a body".to_string());
        }
        let bindings = parse_bindings(&args[0])?;
        let child = EnvFrame::new(Some(env));
        let mut cells = Vec::with_capacity(bindings.len());
        for (name, _) in &bindings {
            cells.push(env_define(&child, name, RuntimeValue::Uninitialized));
        }
        for ((_, init), cell) in bindings.iter().zip(cells.iter()) {
            let value = self.eval_sexp(init, child.clone())?;
            *cell.borrow_mut() = value;
        }
        self.eval_sequence(&args[1..], child)
    }

    fn eval_cond_form(&mut self, cdr: &Spanned<Sexp>, env: Env) -> Result<RuntimeValue, String> {
        let clauses = collect_list(cdr)?;
        for clause in clauses {
            let parts = collect_list(&clause)?;
            if parts.is_empty() {
                return Err("cond clause cannot be empty".to_string());
            }
            let is_else = matches!(&parts[0].node, Sexp::Symbol(s) if s.as_str() == "else");
            let test_value = if is_else {
                RuntimeValue::Bool(true)
            } else {
                self.eval_sexp(&parts[0], env.clone())?
            };
            if test_value.is_truthy() {
                if parts.len() == 1 {
                    return Ok(test_value);
                }
                return self.eval_sequence(&parts[1..], env);
            }
        }
        Ok(RuntimeValue::Nil)
    }

    fn eval_and_form(&mut self, cdr: &Spanned<Sexp>, env: Env) -> Result<RuntimeValue, String> {
        let args = collect_list(cdr)?;
        let mut result = RuntimeValue::Bool(true);
        for arg in args {
            result = self.eval_sexp(&arg, env.clone())?;
            if !result.is_truthy() {
                return Ok(result);
            }
        }
        Ok(result)
    }

    fn eval_or_form(&mut self, cdr: &Spanned<Sexp>, env: Env) -> Result<RuntimeValue, String> {
        let args = collect_list(cdr)?;
        for arg in args {
            let value = self.eval_sexp(&arg, env.clone())?;
            if value.is_truthy() {
                return Ok(value);
            }
        }
        Ok(RuntimeValue::Bool(false))
    }

    fn apply(
        &mut self,
        proc: RuntimeValue,
        args: Vec<RuntimeValue>,
    ) -> Result<RuntimeValue, String> {
        self.check_step()?;
        match proc {
            RuntimeValue::Native(native) => {
                native.check_arity(args.len())?;
                (native.func)(self, &args)
            }
            RuntimeValue::Closure(closure) => {
                let child = EnvFrame::new(Some(closure.env.clone()));
                closure.params.bind(&child, args)?;
                self.eval_sequence(&closure.body, child)
            }
            _ => Err("attempted to call a non-procedure".to_string()),
        }
    }

    #[allow(clippy::only_used_in_recursion)]
    fn datum_to_value(&mut self, sexp: &Sexp) -> Result<RuntimeValue, String> {
        match sexp {
            Sexp::Nil => Ok(RuntimeValue::Nil),
            Sexp::Boolean(b) => Ok(RuntimeValue::Bool(*b)),
            Sexp::Number(n) => Ok(RuntimeValue::Number(*n)),
            Sexp::Character(c) => Ok(RuntimeValue::Char(*c)),
            Sexp::String(s) => Ok(RuntimeValue::String(Rc::new(RefCell::new(s.clone())))),
            Sexp::Symbol(s) => Ok(RuntimeValue::Symbol(s.clone())),
            Sexp::Vector(elems) => {
                let mut values = Vec::with_capacity(elems.len());
                for elem in elems {
                    values.push(self.datum_to_value(&elem.node)?);
                }
                Ok(RuntimeValue::Vector(Rc::new(RefCell::new(values))))
            }
            Sexp::Pair(car, cdr) => {
                let car_val = self.datum_to_value(&car.node)?;
                let cdr_val = self.datum_to_value(&cdr.node)?;
                Ok(RuntimeValue::Pair(Rc::new(RefCell::new(PairCell {
                    car: car_val,
                    cdr: cdr_val,
                }))))
            }
            Sexp::Quote(inner) => {
                let quote = RuntimeValue::Symbol(Symbol::new("quote"));
                let value = self.datum_to_value(&inner.node)?;
                Ok(list_from_values(vec![quote, value]))
            }
            Sexp::Quasiquote(inner) => {
                let qq = RuntimeValue::Symbol(Symbol::new("quasiquote"));
                let value = self.datum_to_value(&inner.node)?;
                Ok(list_from_values(vec![qq, value]))
            }
            Sexp::Unquote(inner) => {
                let uq = RuntimeValue::Symbol(Symbol::new("unquote"));
                let value = self.datum_to_value(&inner.node)?;
                Ok(list_from_values(vec![uq, value]))
            }
            Sexp::UnquoteSplicing(inner) => {
                let uqs = RuntimeValue::Symbol(Symbol::new("unquote-splicing"));
                let value = self.datum_to_value(&inner.node)?;
                Ok(list_from_values(vec![uqs, value]))
            }
        }
    }

    fn eval_quasiquote(
        &mut self,
        sexp: &Sexp,
        env: Env,
        depth: usize,
    ) -> Result<RuntimeValue, String> {
        match sexp {
            Sexp::Unquote(inner) if depth == 1 => self.eval_sexp(inner, env),
            Sexp::Unquote(inner) => {
                let value = self.eval_quasiquote(&inner.node, env, depth.saturating_sub(1))?;
                Ok(list_from_values(vec![
                    RuntimeValue::Symbol(Symbol::new("unquote")),
                    value,
                ]))
            }
            Sexp::Quasiquote(inner) => {
                let value = self.eval_quasiquote(&inner.node, env, depth + 1)?;
                Ok(list_from_values(vec![
                    RuntimeValue::Symbol(Symbol::new("quasiquote")),
                    value,
                ]))
            }
            Sexp::Pair(_, _) => self.eval_quasiquote_list(sexp, env, depth),
            Sexp::Vector(elems) => {
                let mut values = Vec::with_capacity(elems.len());
                for elem in elems {
                    values.push(self.eval_quasiquote(&elem.node, env.clone(), depth)?);
                }
                Ok(RuntimeValue::Vector(Rc::new(RefCell::new(values))))
            }
            _ => self.datum_to_value(sexp),
        }
    }

    fn eval_quasiquote_list(
        &mut self,
        sexp: &Sexp,
        env: Env,
        depth: usize,
    ) -> Result<RuntimeValue, String> {
        let spanned = Spanned::new(sexp.clone(), 0, 0);
        let elems = collect_list(&spanned)?;
        let mut values = Vec::new();
        for elem in elems {
            if let Sexp::UnquoteSplicing(inner) = &elem.node {
                if depth == 1 {
                    let splice_value = self.eval_sexp(inner, env.clone())?;
                    values.extend(list_to_values(&splice_value)?);
                    continue;
                }
            }
            values.push(self.eval_quasiquote(&elem.node, env.clone(), depth)?);
        }
        Ok(list_from_values(values))
    }

    fn install_primitives(&mut self) {
        let env = self.global_env.clone();
        let prims = [
            NativeProc::any("+", primitive_add),
            NativeProc::at_least("-", 1, primitive_sub),
            NativeProc::any("*", primitive_mul),
            NativeProc::at_least("/", 1, primitive_div),
            NativeProc::at_least("=", 2, primitive_num_eq),
            NativeProc::at_least("<", 2, primitive_num_lt),
            NativeProc::at_least(">", 2, primitive_num_gt),
            NativeProc::at_least("<=", 2, primitive_num_le),
            NativeProc::at_least(">=", 2, primitive_num_ge),
            NativeProc::fixed("cons", 2, primitive_cons),
            NativeProc::fixed("car", 1, primitive_car),
            NativeProc::fixed("cdr", 1, primitive_cdr),
            NativeProc::fixed("set-car!", 2, primitive_set_car),
            NativeProc::fixed("set-cdr!", 2, primitive_set_cdr),
            NativeProc::any("list", primitive_list),
            NativeProc::fixed("list?", 1, primitive_list_predicate),
            NativeProc::fixed("pair?", 1, primitive_pair_predicate),
            NativeProc::fixed("null?", 1, primitive_null_predicate),
            NativeProc::fixed("boolean?", 1, primitive_boolean_predicate),
            NativeProc::fixed("number?", 1, primitive_number_predicate),
            NativeProc::fixed("symbol?", 1, primitive_symbol_predicate),
            NativeProc::fixed("string?", 1, primitive_string_predicate),
            NativeProc::fixed("char?", 1, primitive_char_predicate),
            NativeProc::fixed("vector?", 1, primitive_vector_predicate),
            NativeProc::fixed("procedure?", 1, primitive_procedure_predicate),
            NativeProc::fixed("not", 1, primitive_not),
            NativeProc::fixed("eq?", 2, primitive_eq),
            NativeProc::fixed("eqv?", 2, primitive_eqv),
            NativeProc::fixed("equal?", 2, primitive_equal),
            NativeProc::range("make-vector", 1, 2, primitive_make_vector),
            NativeProc::any("vector", primitive_vector),
            NativeProc::fixed("vector-ref", 2, primitive_vector_ref),
            NativeProc::fixed("vector-set!", 3, primitive_vector_set),
            NativeProc::fixed("vector-length", 1, primitive_vector_length),
            NativeProc::fixed("string-length", 1, primitive_string_length),
            NativeProc::fixed("string-ref", 2, primitive_string_ref),
            NativeProc::fixed("string-set!", 3, primitive_string_set),
            NativeProc::fixed("string=?", 2, primitive_string_eq),
            NativeProc::fixed("display", 1, primitive_display),
            NativeProc::fixed("write", 1, primitive_write),
            NativeProc::any("newline", primitive_newline),
            NativeProc::at_least("error", 1, primitive_error),
        ];
        for prim in prims {
            env_define(&env, prim.name, RuntimeValue::Native(prim));
        }
    }

    fn append_output(&mut self, text: &str) -> Result<(), String> {
        if self.options.max_output_bytes != 0
            && self.last_output.len().saturating_add(text.len()) > self.options.max_output_bytes
        {
            return Err("output limit exceeded".to_string());
        }
        self.last_output.push_str(text);
        Ok(())
    }

    fn value_to_result(&self, value: &RuntimeValue) -> EvalResult {
        let display = self.write_value(value);
        let details = match value {
            RuntimeValue::Bool(b) => Some(EvalResultDetails::Boolean(*b)),
            RuntimeValue::Number(n) => Some(EvalResultDetails::Number(*n)),
            RuntimeValue::Char(c) => Some(EvalResultDetails::String(c.to_string())),
            RuntimeValue::Symbol(s) => Some(EvalResultDetails::String(s.as_str().to_string())),
            RuntimeValue::String(s) => Some(EvalResultDetails::String(s.borrow().clone())),
            RuntimeValue::Nil
            | RuntimeValue::Pair(_)
            | RuntimeValue::Vector(_)
            | RuntimeValue::Closure(_)
            | RuntimeValue::Native(_)
            | RuntimeValue::Uninitialized => None,
        };
        EvalResult {
            tag: value.tag().to_string(),
            value: display,
            details,
            output: self.output_field(),
        }
    }

    fn output_field(&self) -> Option<String> {
        if self.last_output.is_empty() {
            None
        } else {
            Some(self.last_output.clone())
        }
    }

    fn display_value(&self, value: &RuntimeValue) -> String {
        match value {
            RuntimeValue::String(s) => s.borrow().clone(),
            RuntimeValue::Char(c) => c.to_string(),
            _ => self.write_value(value),
        }
    }

    fn write_value(&self, value: &RuntimeValue) -> String {
        let mut seen = HashSet::new();
        self.write_value_seen(value, &mut seen)
    }

    fn write_value_seen(&self, value: &RuntimeValue, seen: &mut HashSet<usize>) -> String {
        match value {
            RuntimeValue::Nil => "()".to_string(),
            RuntimeValue::Bool(true) => "#t".to_string(),
            RuntimeValue::Bool(false) => "#f".to_string(),
            RuntimeValue::Number(n) => format_number(*n),
            RuntimeValue::Char(' ') => "#\\space".to_string(),
            RuntimeValue::Char('\n') => "#\\newline".to_string(),
            RuntimeValue::Char(c) => format!("#\\{}", c),
            RuntimeValue::Symbol(s) => s.as_str().to_string(),
            RuntimeValue::String(s) => format!("\"{}\"", escape_string(&s.borrow())),
            RuntimeValue::Pair(pair) => self.write_pair(pair, seen),
            RuntimeValue::Vector(vec) => {
                let ptr = Rc::as_ptr(vec) as usize;
                if !seen.insert(ptr) {
                    return "#(#<cycle>)".to_string();
                }
                let values = vec.borrow().clone();
                let parts = values
                    .iter()
                    .map(|v| self.write_value_seen(v, seen))
                    .collect::<Vec<_>>();
                seen.remove(&ptr);
                format!("#({})", parts.join(" "))
            }
            RuntimeValue::Closure(_) => "#<closure>".to_string(),
            RuntimeValue::Native(native) => format!("#<native:{}>", native.name),
            RuntimeValue::Uninitialized => "#<uninitialized>".to_string(),
        }
    }

    fn write_pair(&self, pair: &Rc<RefCell<PairCell>>, seen: &mut HashSet<usize>) -> String {
        let mut parts = Vec::new();
        let mut current = RuntimeValue::Pair(pair.clone());
        loop {
            match current {
                RuntimeValue::Nil => break,
                RuntimeValue::Pair(p) => {
                    let ptr = Rc::as_ptr(&p) as usize;
                    if !seen.insert(ptr) {
                        parts.push("#<cycle>".to_string());
                        break;
                    }
                    let (car, cdr) = {
                        let borrowed = p.borrow();
                        (borrowed.car.clone(), borrowed.cdr.clone())
                    };
                    parts.push(self.write_value_seen(&car, seen));
                    current = cdr;
                }
                other => {
                    let cdr = self.write_value_seen(&other, seen);
                    return format!("({} . {})", parts.join(" "), cdr);
                }
            }
        }
        format!("({})", parts.join(" "))
    }

    /// Reset the engine to initial state.
    pub fn reset(&mut self) {
        let options = self.options.clone();
        *self = Engine::with_options(options);
    }

    /// Get current options.
    pub fn options(&self) -> &EngineOptions {
        &self.options
    }

    /// Set maximum interpreter steps.
    pub fn set_max_steps(&mut self, max_steps: usize) {
        self.options.max_steps = max_steps;
    }

    /// Get the last evaluation step count.
    pub fn get_step_count(&self) -> Option<usize> {
        Some(self.step_count)
    }

    /// Set maximum output bytes.
    pub fn set_max_output_bytes(&mut self, max_output_bytes: usize) {
        self.options.max_output_bytes = max_output_bytes;
    }

    /// Return and clear output accumulated by display/write/newline.
    pub fn take_output(&mut self) -> String {
        std::mem::take(&mut self.last_output)
    }
}

fn collect_list(sexp: &Spanned<Sexp>) -> Result<Vec<Spanned<Sexp>>, String> {
    let mut result = Vec::new();
    let mut current = sexp;
    loop {
        match &current.node {
            Sexp::Nil => return Ok(result),
            Sexp::Pair(car, cdr) => {
                result.push((**car).clone());
                current = cdr.as_ref();
            }
            _ => return Err("expected a proper list".to_string()),
        }
    }
}

fn parse_params(sexp: &Spanned<Sexp>) -> Result<Params, String> {
    let mut required = Vec::new();
    let mut rest = None;
    let mut seen = HashSet::new();
    let mut current = sexp;
    loop {
        match &current.node {
            Sexp::Nil => break,
            Sexp::Symbol(s) => {
                if !seen.insert(s.as_str().to_string()) {
                    return Err(format!("duplicate parameter: {}", s.as_str()));
                }
                rest = Some(s.as_str().to_string());
                break;
            }
            Sexp::Pair(car, cdr) => {
                let param = match &car.node {
                    Sexp::Symbol(s) => s.as_str().to_string(),
                    _ => return Err("lambda parameter must be a symbol".to_string()),
                };
                if !seen.insert(param.clone()) {
                    return Err(format!("duplicate parameter: {}", param));
                }
                required.push(param);
                current = cdr.as_ref();
            }
            _ => return Err("malformed parameter list".to_string()),
        }
    }
    Ok(Params { required, rest })
}

fn parse_bindings(sexp: &Spanned<Sexp>) -> Result<Vec<(String, Spanned<Sexp>)>, String> {
    let bindings = collect_list(sexp)?;
    let mut result = Vec::with_capacity(bindings.len());
    let mut seen = HashSet::new();
    for binding in bindings {
        let parts = collect_list(&binding)?;
        if parts.len() != 2 {
            return Err("binding must contain exactly a name and expression".to_string());
        }
        let name = match &parts[0].node {
            Sexp::Symbol(s) => s.as_str().to_string(),
            _ => return Err("binding name must be a symbol".to_string()),
        };
        if !seen.insert(name.clone()) {
            return Err(format!("duplicate binding: {}", name));
        }
        result.push((name, parts[1].clone()));
    }
    Ok(result)
}

fn format_number(n: f64) -> String {
    if n.fract() == 0.0 && n.is_finite() {
        format!("{}", n as i64)
    } else {
        n.to_string()
    }
}

fn escape_string(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\x{:02x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn expect_number(value: &RuntimeValue, who: &str) -> Result<f64, String> {
    match value {
        RuntimeValue::Number(n) => Ok(*n),
        _ => Err(format!("{} expects numbers", who)),
    }
}

fn expect_nonnegative_integer(value: &RuntimeValue, who: &str) -> Result<usize, String> {
    let n = expect_number(value, who)?;
    if !n.is_finite() || n.fract() != 0.0 || n < 0.0 {
        return Err(format!("{} expects a non-negative integer index", who));
    }
    Ok(n as usize)
}

fn primitive_add(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    let mut sum = 0.0;
    for arg in args {
        sum += expect_number(arg, "+")?;
    }
    Ok(RuntimeValue::Number(sum))
}

fn primitive_sub(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    let first = expect_number(&args[0], "-")?;
    if args.len() == 1 {
        return Ok(RuntimeValue::Number(-first));
    }
    let mut result = first;
    for arg in &args[1..] {
        result -= expect_number(arg, "-")?;
    }
    Ok(RuntimeValue::Number(result))
}

fn primitive_mul(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    let mut product = 1.0;
    for arg in args {
        product *= expect_number(arg, "*")?;
    }
    Ok(RuntimeValue::Number(product))
}

fn primitive_div(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    let first = expect_number(&args[0], "/")?;
    if args.len() == 1 {
        if first == 0.0 {
            return Err("division by zero".to_string());
        }
        return Ok(RuntimeValue::Number(1.0 / first));
    }
    let mut result = first;
    for arg in &args[1..] {
        let n = expect_number(arg, "/")?;
        if n == 0.0 {
            return Err("division by zero".to_string());
        }
        result /= n;
    }
    Ok(RuntimeValue::Number(result))
}

fn compare_numbers(
    args: &[RuntimeValue],
    who: &str,
    pred: impl Fn(f64, f64) -> bool,
) -> Result<RuntimeValue, String> {
    for pair in args.windows(2) {
        let a = expect_number(&pair[0], who)?;
        let b = expect_number(&pair[1], who)?;
        if !pred(a, b) {
            return Ok(RuntimeValue::Bool(false));
        }
    }
    Ok(RuntimeValue::Bool(true))
}

fn primitive_num_eq(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    compare_numbers(args, "=", |a, b| a == b)
}
fn primitive_num_lt(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    compare_numbers(args, "<", |a, b| a < b)
}
fn primitive_num_gt(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    compare_numbers(args, ">", |a, b| a > b)
}
fn primitive_num_le(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    compare_numbers(args, "<=", |a, b| a <= b)
}
fn primitive_num_ge(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    compare_numbers(args, ">=", |a, b| a >= b)
}

fn primitive_cons(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    Ok(RuntimeValue::Pair(Rc::new(RefCell::new(PairCell {
        car: args[0].clone(),
        cdr: args[1].clone(),
    }))))
}

fn primitive_car(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    match &args[0] {
        RuntimeValue::Pair(pair) => Ok(pair.borrow().car.clone()),
        _ => Err("car expects a pair".to_string()),
    }
}

fn primitive_cdr(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    match &args[0] {
        RuntimeValue::Pair(pair) => Ok(pair.borrow().cdr.clone()),
        _ => Err("cdr expects a pair".to_string()),
    }
}

fn primitive_set_car(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    match &args[0] {
        RuntimeValue::Pair(pair) => {
            pair.borrow_mut().car = args[1].clone();
            Ok(RuntimeValue::Nil)
        }
        _ => Err("set-car! expects a pair".to_string()),
    }
}

fn primitive_set_cdr(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    match &args[0] {
        RuntimeValue::Pair(pair) => {
            pair.borrow_mut().cdr = args[1].clone();
            Ok(RuntimeValue::Nil)
        }
        _ => Err("set-cdr! expects a pair".to_string()),
    }
}

fn primitive_list(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    Ok(list_from_values(args.to_vec()))
}

fn is_proper_list(value: &RuntimeValue) -> bool {
    list_to_values(value).is_ok()
}

fn primitive_list_predicate(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    Ok(RuntimeValue::Bool(is_proper_list(&args[0])))
}
fn primitive_pair_predicate(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    Ok(RuntimeValue::Bool(matches!(args[0], RuntimeValue::Pair(_))))
}
fn primitive_null_predicate(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    Ok(RuntimeValue::Bool(matches!(args[0], RuntimeValue::Nil)))
}
fn primitive_boolean_predicate(
    _: &mut Engine,
    args: &[RuntimeValue],
) -> Result<RuntimeValue, String> {
    Ok(RuntimeValue::Bool(matches!(args[0], RuntimeValue::Bool(_))))
}
fn primitive_number_predicate(
    _: &mut Engine,
    args: &[RuntimeValue],
) -> Result<RuntimeValue, String> {
    Ok(RuntimeValue::Bool(matches!(
        args[0],
        RuntimeValue::Number(_)
    )))
}
fn primitive_symbol_predicate(
    _: &mut Engine,
    args: &[RuntimeValue],
) -> Result<RuntimeValue, String> {
    Ok(RuntimeValue::Bool(matches!(
        args[0],
        RuntimeValue::Symbol(_)
    )))
}
fn primitive_string_predicate(
    _: &mut Engine,
    args: &[RuntimeValue],
) -> Result<RuntimeValue, String> {
    Ok(RuntimeValue::Bool(matches!(
        args[0],
        RuntimeValue::String(_)
    )))
}
fn primitive_char_predicate(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    Ok(RuntimeValue::Bool(matches!(args[0], RuntimeValue::Char(_))))
}
fn primitive_vector_predicate(
    _: &mut Engine,
    args: &[RuntimeValue],
) -> Result<RuntimeValue, String> {
    Ok(RuntimeValue::Bool(matches!(
        args[0],
        RuntimeValue::Vector(_)
    )))
}
fn primitive_procedure_predicate(
    _: &mut Engine,
    args: &[RuntimeValue],
) -> Result<RuntimeValue, String> {
    Ok(RuntimeValue::Bool(matches!(
        args[0],
        RuntimeValue::Closure(_) | RuntimeValue::Native(_)
    )))
}
fn primitive_not(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    Ok(RuntimeValue::Bool(!args[0].is_truthy()))
}

fn runtime_eqv(a: &RuntimeValue, b: &RuntimeValue) -> bool {
    match (a, b) {
        (RuntimeValue::Nil, RuntimeValue::Nil) => true,
        (RuntimeValue::Bool(a), RuntimeValue::Bool(b)) => a == b,
        (RuntimeValue::Number(a), RuntimeValue::Number(b)) => a == b,
        (RuntimeValue::Char(a), RuntimeValue::Char(b)) => a == b,
        (RuntimeValue::Symbol(a), RuntimeValue::Symbol(b)) => a == b,
        (RuntimeValue::String(a), RuntimeValue::String(b)) => Rc::ptr_eq(a, b),
        (RuntimeValue::Pair(a), RuntimeValue::Pair(b)) => Rc::ptr_eq(a, b),
        (RuntimeValue::Vector(a), RuntimeValue::Vector(b)) => Rc::ptr_eq(a, b),
        (RuntimeValue::Closure(a), RuntimeValue::Closure(b)) => Rc::ptr_eq(a, b),
        (RuntimeValue::Native(a), RuntimeValue::Native(b)) => a.name == b.name,
        _ => false,
    }
}

fn runtime_equal(a: &RuntimeValue, b: &RuntimeValue, seen: &mut HashSet<(usize, usize)>) -> bool {
    match (a, b) {
        (RuntimeValue::String(a), RuntimeValue::String(b)) => *a.borrow() == *b.borrow(),
        (RuntimeValue::Pair(a), RuntimeValue::Pair(b)) => {
            let key = (Rc::as_ptr(a) as usize, Rc::as_ptr(b) as usize);
            if !seen.insert(key) {
                return true;
            }
            let (acar, acdr) = {
                let p = a.borrow();
                (p.car.clone(), p.cdr.clone())
            };
            let (bcar, bcdr) = {
                let p = b.borrow();
                (p.car.clone(), p.cdr.clone())
            };
            runtime_equal(&acar, &bcar, seen) && runtime_equal(&acdr, &bcdr, seen)
        }
        (RuntimeValue::Vector(a), RuntimeValue::Vector(b)) => {
            let av = a.borrow().clone();
            let bv = b.borrow().clone();
            av.len() == bv.len()
                && av
                    .iter()
                    .zip(bv.iter())
                    .all(|(x, y)| runtime_equal(x, y, seen))
        }
        _ => runtime_eqv(a, b),
    }
}

fn primitive_eq(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    Ok(RuntimeValue::Bool(runtime_eqv(&args[0], &args[1])))
}
fn primitive_eqv(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    Ok(RuntimeValue::Bool(runtime_eqv(&args[0], &args[1])))
}
fn primitive_equal(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    Ok(RuntimeValue::Bool(runtime_equal(
        &args[0],
        &args[1],
        &mut HashSet::new(),
    )))
}

fn primitive_make_vector(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    let len = expect_nonnegative_integer(&args[0], "make-vector")?;
    let fill = args.get(1).cloned().unwrap_or(RuntimeValue::Nil);
    Ok(RuntimeValue::Vector(Rc::new(RefCell::new(vec![fill; len]))))
}

fn primitive_vector(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    Ok(RuntimeValue::Vector(Rc::new(RefCell::new(args.to_vec()))))
}

fn primitive_vector_ref(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    let idx = expect_nonnegative_integer(&args[1], "vector-ref")?;
    match &args[0] {
        RuntimeValue::Vector(v) => v
            .borrow()
            .get(idx)
            .cloned()
            .ok_or_else(|| "vector-ref index out of bounds".to_string()),
        _ => Err("vector-ref expects a vector".to_string()),
    }
}

fn primitive_vector_set(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    let idx = expect_nonnegative_integer(&args[1], "vector-set!")?;
    match &args[0] {
        RuntimeValue::Vector(v) => {
            let mut borrowed = v.borrow_mut();
            if idx >= borrowed.len() {
                return Err("vector-set! index out of bounds".to_string());
            }
            borrowed[idx] = args[2].clone();
            Ok(RuntimeValue::Nil)
        }
        _ => Err("vector-set! expects a vector".to_string()),
    }
}

fn primitive_vector_length(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    match &args[0] {
        RuntimeValue::Vector(v) => Ok(RuntimeValue::Number(v.borrow().len() as f64)),
        _ => Err("vector-length expects a vector".to_string()),
    }
}

fn primitive_string_length(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    match &args[0] {
        RuntimeValue::String(s) => Ok(RuntimeValue::Number(s.borrow().chars().count() as f64)),
        _ => Err("string-length expects a string".to_string()),
    }
}

fn primitive_string_ref(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    let idx = expect_nonnegative_integer(&args[1], "string-ref")?;
    match &args[0] {
        RuntimeValue::String(s) => s
            .borrow()
            .chars()
            .nth(idx)
            .map(RuntimeValue::Char)
            .ok_or_else(|| "string-ref index out of bounds".to_string()),
        _ => Err("string-ref expects a string".to_string()),
    }
}

fn primitive_string_set(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    let idx = expect_nonnegative_integer(&args[1], "string-set!")?;
    let ch = match &args[2] {
        RuntimeValue::Char(c) => *c,
        _ => return Err("string-set! expects a character".to_string()),
    };
    match &args[0] {
        RuntimeValue::String(s) => {
            let mut chars = s.borrow().chars().collect::<Vec<_>>();
            if idx >= chars.len() {
                return Err("string-set! index out of bounds".to_string());
            }
            chars[idx] = ch;
            *s.borrow_mut() = chars.into_iter().collect();
            Ok(RuntimeValue::Nil)
        }
        _ => Err("string-set! expects a string".to_string()),
    }
}

fn primitive_string_eq(_: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    match (&args[0], &args[1]) {
        (RuntimeValue::String(a), RuntimeValue::String(b)) => {
            Ok(RuntimeValue::Bool(*a.borrow() == *b.borrow()))
        }
        _ => Err("string=? expects strings".to_string()),
    }
}

fn primitive_display(engine: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    let text = engine.display_value(&args[0]);
    engine.append_output(&text)?;
    Ok(RuntimeValue::Nil)
}

fn primitive_write(engine: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    let text = engine.write_value(&args[0]);
    engine.append_output(&text)?;
    Ok(RuntimeValue::Nil)
}

fn primitive_newline(engine: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    if !args.is_empty() {
        return Err("newline expects no arguments".to_string());
    }
    engine.append_output("\n")?;
    Ok(RuntimeValue::Nil)
}

fn primitive_error(engine: &mut Engine, args: &[RuntimeValue]) -> Result<RuntimeValue, String> {
    let parts = args
        .iter()
        .map(|v| engine.display_value(v))
        .collect::<Vec<_>>();
    Err(parts.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_engine_new() {
        let engine = Engine::new();
        assert_eq!(engine.options.max_steps, 0);
    }

    #[test]
    fn test_engine_eval_str_numbers() {
        let mut engine = Engine::new();
        let result = engine.eval_str("42");
        match result {
            Ok(v) => assert_eq!(v, "42"),
            Err(e) => panic!("eval_str failed: {}", e),
        }
    }

    #[test]
    fn test_engine_eval_str_addition() {
        let mut engine = Engine::new();
        let result = engine.eval_str("(+ 3 4)");
        assert!(result.is_ok(), "eval_str failed: {:?}", result);
        assert_eq!(result.unwrap(), "7");
    }

    #[test]
    fn test_engine_eval_str_simple_lambda() {
        let mut engine = Engine::new();
        let result = engine.eval_str("((lambda (x) x) 5)");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "5");
    }

    #[test]
    fn test_engine_eval_str_nested_lambda() {
        let mut engine = Engine::new();
        let result = engine.eval_str("((lambda (x) ((lambda (y) y) x)) 10)");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "10");
    }

    #[test]
    fn test_engine_eval_str_if_true() {
        let mut engine = Engine::new();
        let result = engine.eval_str("(if #t 1 2)");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "1");
    }

    #[test]
    fn test_engine_eval_str_if_false() {
        let mut engine = Engine::new();
        let result = engine.eval_str("(if #f 1 2)");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "2");
    }

    #[test]
    fn test_engine_eval_str_begin() {
        let mut engine = Engine::new();
        let result = engine.eval_str("(begin 1 2 3)");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "3");
    }

    #[test]
    fn test_engine_eval_str_define() {
        let mut engine = Engine::new();
        let result = engine.eval_str("(define x 42)");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "()");
    }

    #[test]
    fn test_engine_eval_str_define_and_use() {
        let mut engine = Engine::new();
        let _ = engine.eval_str("(define x 42)");
        let result = engine.eval_str("x");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "42");
    }

    #[test]
    fn test_engine_eval_str_set() {
        let mut engine = Engine::new();
        let _ = engine.eval_str("(define x 10)");
        let result = engine.eval_str("(set! x 20)");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "()");
    }

    #[test]
    fn test_engine_eval_structured() {
        let mut engine = Engine::new();
        let result = engine.eval_structured("42");
        assert!(result.is_ok());
        let eval_result = result.unwrap();
        assert_eq!(eval_result.tag, "number");
        assert_eq!(eval_result.value, "42");
    }

    #[test]
    fn test_engine_reset() {
        let mut engine = Engine::new();
        let _ = engine.eval_str("(define x 42)");
        engine.reset();
        let result = engine.eval_str("x");
        assert!(result.is_err());
    }

    #[test]
    fn test_engine_multi_form() {
        let mut engine = Engine::new();
        let result = engine.eval_str("(define a 1) (define b 2) (+ a b)");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "3");
    }

    #[test]
    fn test_engine_step_limit() {
        let mut engine = Engine::new();
        engine.set_max_steps(1000);
        let result = engine.eval_str("(+ 1 2)");
        assert!(result.is_ok());
    }

    #[test]
    fn test_engine_error_parse() {
        let mut engine = Engine::new();
        let result = engine.eval_str("(define x");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("parse error"));
    }
}
