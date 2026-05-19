//! schemewasm-compiler - Compiler from analyzed AST to bytecode
//!
//! This crate compiles AnalyzedExpr to BytecodeFn.

use std::collections::HashMap;

pub use schemewasm_analyze::{AnalyzedExpr, Analyzer, ExprInfo};
pub use schemewasm_bytecode::{BytecodeFn, Instr, VerifyError};
pub use schemewasm_core::{Core, Sexp, Span, Spanned, Symbol, Value};

/// First global slot available for user definitions.
pub const FIRST_USER_GLOBAL_SLOT: u32 = 42;

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
struct Capture {
    name: String,
}

/// Compiler from AnalyzedExpr to BytecodeFn
#[derive(Debug)]
pub struct Compiler {
    /// Constant pool for values
    constants: Vec<Value>,
    /// Nested functions for closures
    nested_funcs: Vec<BytecodeFn>,
    /// Current function being compiled
    current_fn: Option<BytecodeFn>,
    /// Number of locals in current function
    num_locals: usize,
    /// Global binding indices for primitives (slots 0-41)
    primitives: HashMap<String, u32>,
    /// Global binding indices for user definitions (slots 42+)
    user_globals: HashMap<String, u32>,
    /// Next available slot for user definitions
    next_user_slot: u32,
}

impl Compiler {
    pub fn new() -> Self {
        let mut primitives = HashMap::new();
        // Register primitive indices (slots 0-41). Keep this table in sync
        // with schemewasm-engine::PRIMITIVES and schemewasm-vm::PRIMITIVE_INDICES.
        let primitive_list = [
            ("+", 0),
            ("-", 1),
            ("*", 2),
            ("/", 3),
            ("=", 4),
            ("<", 5),
            (">", 6),
            ("<=", 7),
            (">=", 8),
            ("cons", 9),
            ("car", 10),
            ("cdr", 11),
            ("list", 12),
            ("pair?", 13),
            ("null?", 14),
            ("boolean?", 15),
            ("number?", 16),
            ("symbol?", 17),
            ("string?", 18),
            ("procedure?", 19),
            ("not", 20),
            ("eq?", 21),
            ("equal?", 22),
            ("display", 23),
            ("write", 24),
            ("newline", 25),
            ("error", 26),
            ("char?", 27),
            ("vector?", 28),
            ("eqv?", 29),
            ("vector-length", 30),
            ("string-length", 31),
            ("string-ref", 32),
            ("list?", 33),
            ("vector", 34),
            ("make-vector", 35),
            ("vector-ref", 36),
            ("vector-set!", 37),
            ("set-car!", 38),
            ("set-cdr!", 39),
            ("string=?", 40),
            ("string-set!", 41),
        ];
        for (name, idx) in primitive_list {
            primitives.insert(name.to_string(), idx);
        }
        Compiler {
            constants: Vec::new(),
            nested_funcs: Vec::new(),
            current_fn: None,
            num_locals: 0,
            primitives,
            user_globals: HashMap::new(),
            next_user_slot: FIRST_USER_GLOBAL_SLOT,
        }
    }

    pub fn compile_expr(&mut self, expr: &AnalyzedExpr) -> Result<BytecodeFn, String> {
        self.num_locals = 0;
        self.compile_core(&expr.form)?;
        let mut fn_ = self.current_fn.take().unwrap_or_else(|| BytecodeFn::new(0));
        fn_.set_num_locals(self.num_locals);
        Ok(fn_)
    }

    fn ensure_current_fn(&mut self) {
        if self.current_fn.is_none() {
            self.current_fn = Some(BytecodeFn::new(0));
        }
    }

    fn add_instr(&mut self, instr: Instr) {
        self.ensure_current_fn();
        self.current_fn.as_mut().unwrap().add_instr(instr);
    }

    fn add_constant(&mut self, value: Value) -> u32 {
        self.ensure_current_fn();
        let idx = self
            .current_fn
            .as_mut()
            .unwrap()
            .add_const(self.constants.len() as u32);
        self.constants.push(value);
        idx as u32
    }

    fn compile_core(&mut self, core: &Core) -> Result<(), String> {
        match core {
            Core::Nil => {
                self.add_instr(Instr::Nil);
            }
            Core::Boolean(b) => {
                if *b {
                    self.add_instr(Instr::True);
                } else {
                    self.add_instr(Instr::False);
                }
            }
            Core::Number(n) => {
                let idx = self.add_constant(Value::Number(*n));
                self.add_instr(Instr::Const(idx));
            }
            Core::Character(c) => {
                let idx = self.add_constant(Value::Char(*c));
                self.add_instr(Instr::Const(idx));
            }
            Core::String(s) => {
                let idx = self.add_constant(Value::String(s.clone()));
                self.add_instr(Instr::Const(idx));
            }
            Core::Symbol(s) => {
                // Symbols in quoted data are constants, not variable references
                let idx = self.add_constant(Value::Symbol(s.clone()));
                self.add_instr(Instr::Const(idx));
            }
            Core::Var(s) => {
                let slot = self.find_global(s);
                self.add_instr(Instr::LoadGlobal(slot));
            }
            Core::Quote(sexp) => {
                self.compile_quoted_sexp(sexp.as_ref())?;
            }
            Core::Vector(elems) => {
                self.compile_vector(elems)?;
            }
            Core::Begin(body) => {
                self.compile_begin(body)?;
            }
            Core::If(test, then, else_) => {
                self.compile_if(test, then, else_)?;
            }
            Core::Define(name, body) => {
                self.compile_define(name, body)?;
            }
            Core::Set(name, body) => {
                self.compile_set(name, body)?;
            }
            Core::Lambda { params, body } => {
                self.compile_lambda(params, body)?;
            }
            Core::App(func, args) => {
                self.compile_app(func, args)?;
            }
            Core::SyntaxDef(_, _) => {
                self.add_instr(Instr::Nil);
            }
        }
        Ok(())
    }

    fn find_global(&mut self, name: &Symbol) -> u32 {
        self.find_or_create_global(name)
    }

    fn find_or_create_global(&mut self, name: &Symbol) -> u32 {
        // First check primitives
        if let Some(&idx) = self.primitives.get(name.as_str()) {
            return idx;
        }
        // Then check or create user definitions
        if let Some(&idx) = self.user_globals.get(name.as_str()) {
            return idx;
        }
        let idx = self.next_user_slot;
        self.user_globals.insert(name.as_str().to_string(), idx);
        self.next_user_slot += 1;
        idx
    }

    fn compile_quoted_sexp(&mut self, sexp: &Sexp) -> Result<(), String> {
        match sexp {
            Sexp::Nil => {
                self.add_instr(Instr::Nil);
            }
            Sexp::Boolean(b) => {
                if *b {
                    self.add_instr(Instr::True);
                } else {
                    self.add_instr(Instr::False);
                }
            }
            Sexp::Number(n) => {
                let idx = self.add_constant(Value::Number(*n));
                self.add_instr(Instr::Const(idx));
            }
            Sexp::Character(c) => {
                let idx = self.add_constant(Value::Char(*c));
                self.add_instr(Instr::Const(idx));
            }
            Sexp::String(s) => {
                let idx = self.add_constant(Value::String(s.clone()));
                self.add_instr(Instr::Const(idx));
            }
            Sexp::Symbol(s) => {
                let idx = self.add_constant(Value::Symbol(s.clone()));
                self.add_instr(Instr::Const(idx));
            }
            Sexp::Pair(car, cdr) => {
                self.compile_quoted_sexp(&car.as_ref().node)?;
                self.compile_quoted_sexp(&cdr.as_ref().node)?;
                self.add_instr(Instr::AllocPair);
            }
            Sexp::Vector(elems) => {
                self.compile_quoted_vector(elems)?;
            }
            _ => {
                return Err("unsupported quoted sexp".to_string());
            }
        }
        Ok(())
    }

    fn compile_quoted_vector(&mut self, elems: &[Spanned<Sexp>]) -> Result<(), String> {
        let n = elems.len() as u32;
        for elem in elems {
            self.compile_quoted_sexp(&elem.node)?;
        }
        self.add_instr(Instr::AllocVector(n));
        Ok(())
    }

    fn compile_vector(&mut self, elems: &[Spanned<Sexp>]) -> Result<(), String> {
        self.compile_quoted_vector(elems)
    }

    fn compile_begin(&mut self, body: &[Spanned<Core>]) -> Result<(), String> {
        if body.is_empty() {
            self.add_instr(Instr::Nil);
            return Ok(());
        }

        // Reserve every definition's slot before compiling initializers, so
        // mutually recursive definitions and letrec-expanded blocks resolve.
        for expr in body {
            if let Core::Define(name, _) = &expr.node {
                self.find_or_create_global(name);
            }
        }

        for (i, expr) in body.iter().enumerate() {
            self.compile_core(&expr.node)?;
            if i < body.len() - 1 {
                self.add_instr(Instr::Pop);
            }
        }
        Ok(())
    }

    fn compile_if(
        &mut self,
        test: &Spanned<Core>,
        then: &Spanned<Core>,
        else_: &Option<Box<Spanned<Core>>>,
    ) -> Result<(), String> {
        self.compile_core(&test.node)?;

        let else_jump_idx = self
            .current_fn
            .as_ref()
            .map(|f| f.instructions.len())
            .unwrap_or(0);
        self.add_instr(Instr::JumpIfFalse(0));

        self.compile_core(&then.node)?;
        let after_then_idx = self
            .current_fn
            .as_ref()
            .map(|f| f.instructions.len())
            .unwrap_or(0);
        self.add_instr(Instr::Jump(0));

        // Patch else jump
        if let Some(ref mut fn_) = self.current_fn {
            if let Instr::JumpIfFalse(ref mut target) = fn_.instructions[else_jump_idx] {
                *target = after_then_idx as u32;
            }
        }

        if let Some(else_expr) = else_ {
            self.compile_core(&else_expr.node)?;
        } else {
            self.add_instr(Instr::Nil);
        }

        // Patch end jump
        if let Some(ref mut fn_) = self.current_fn {
            let end = fn_.instructions.len();
            if let Instr::Jump(ref mut target) = fn_.instructions[after_then_idx - 1] {
                *target = end as u32;
            }
        }

        Ok(())
    }

    fn compile_define(&mut self, name: &Symbol, body: &Spanned<Core>) -> Result<(), String> {
        self.compile_core(&body.node)?;
        let slot = self.find_or_create_global(name);
        self.add_instr(Instr::DefineGlobal(slot));
        Ok(())
    }

    fn compile_set(&mut self, name: &Symbol, body: &Spanned<Core>) -> Result<(), String> {
        self.compile_core(&body.node)?;
        let slot = self.find_global(name);
        self.add_instr(Instr::StoreGlobal(slot));
        Ok(())
    }

    fn compile_lambda(&mut self, params: &[Symbol], body: &[Spanned<Core>]) -> Result<(), String> {
        let arity = params.len();
        let nested = self.compile_lambda_body(arity, body)?;

        let fn_idx = self.nested_funcs.len() as u32;
        self.nested_funcs.push(nested);
        self.add_instr(Instr::MakeClosure(fn_idx, 0));

        Ok(())
    }

    fn compile_lambda_body(
        &mut self,
        arity: usize,
        body: &[Spanned<Core>],
    ) -> Result<BytecodeFn, String> {
        let saved_fn = self.current_fn.take();
        let saved_locals = self.num_locals;

        self.current_fn = Some(BytecodeFn::new(arity));
        self.num_locals = arity;

        for i in 0..arity {
            self.add_instr(Instr::LoadLocal(0, i as u8));
        }

        self.compile_begin(body)?;

        if !matches!(
            self.current_fn.as_ref().and_then(|f| f.instructions.last()),
            Some(Instr::Return)
        ) {
            self.add_instr(Instr::Return);
        }

        let mut fn_ = self.current_fn.take().unwrap();
        fn_.set_num_locals(self.num_locals);

        self.current_fn = saved_fn;
        self.num_locals = saved_locals;

        Ok(fn_)
    }

    fn compile_app(&mut self, func: &Spanned<Core>, args: &[Spanned<Core>]) -> Result<(), String> {
        for arg in args {
            self.compile_core(&arg.node)?;
        }
        self.compile_core(&func.node)?;
        let n = args.len() as u8;
        self.add_instr(Instr::Call(n));
        Ok(())
    }

    pub fn constants(&self) -> &[Value] {
        &self.constants
    }

    pub fn nested_funcs(&self) -> &[BytecodeFn] {
        &self.nested_funcs
    }
}

impl Default for Compiler {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use schemewasm_core::{Core, Sexp, Spanned, Symbol};

    fn spanned<T>(node: T, start: usize, end: usize) -> Spanned<T> {
        Spanned::new(node, start, end)
    }

    fn sym(s: &str) -> Symbol {
        Symbol::new(s)
    }

    fn analyzed(core: Core) -> AnalyzedExpr {
        AnalyzedExpr::simple(core)
    }

    // =========================================================================
    // Core Literals
    // =========================================================================

    #[test]
    fn test_compile_nil() {
        let mut compiler = Compiler::new();
        let result = compiler.compile_expr(&analyzed(Core::Nil));
        assert!(result.is_ok());
        let fn_ = result.unwrap();
        assert_eq!(fn_.instructions.len(), 1);
        assert_eq!(fn_.instructions[0], Instr::Nil);
    }

    #[test]
    fn test_compile_boolean_true() {
        let mut compiler = Compiler::new();
        let result = compiler.compile_expr(&analyzed(Core::Boolean(true)));
        assert!(result.is_ok());
        let fn_ = result.unwrap();
        assert_eq!(fn_.instructions.len(), 1);
        assert_eq!(fn_.instructions[0], Instr::True);
    }

    #[test]
    fn test_compile_boolean_false() {
        let mut compiler = Compiler::new();
        let result = compiler.compile_expr(&analyzed(Core::Boolean(false)));
        assert!(result.is_ok());
        let fn_ = result.unwrap();
        assert_eq!(fn_.instructions.len(), 1);
        assert_eq!(fn_.instructions[0], Instr::False);
    }

    #[test]
    fn test_compile_number() {
        let mut compiler = Compiler::new();
        let result = compiler.compile_expr(&analyzed(Core::Number(42.0)));
        assert!(result.is_ok());
        let fn_ = result.unwrap();
        // Const instruction + implicit Return if not present
        assert!(!fn_.instructions.is_empty());
        assert_eq!(fn_.constants.len(), 1);
    }

    #[test]
    fn test_compile_character() {
        let mut compiler = Compiler::new();
        let result = compiler.compile_expr(&analyzed(Core::Character('x')));
        assert!(result.is_ok());
        let fn_ = result.unwrap();
        assert!(!fn_.instructions.is_empty());
        assert_eq!(fn_.constants.len(), 1);
    }

    #[test]
    fn test_compile_string() {
        let mut compiler = Compiler::new();
        let result = compiler.compile_expr(&analyzed(Core::String("hello".to_string())));
        assert!(result.is_ok());
        let fn_ = result.unwrap();
        assert!(!fn_.instructions.is_empty());
        assert_eq!(fn_.constants.len(), 1);
    }

    #[test]
    fn test_compile_symbol() {
        let mut compiler = Compiler::new();
        let result = compiler.compile_expr(&analyzed(Core::Symbol(sym("foo"))));
        assert!(result.is_ok());
        let fn_ = result.unwrap();
        // Symbols are constants in quoted data
        assert_eq!(fn_.constants.len(), 1);
    }

    // =========================================================================
    // Variable Reference
    // =========================================================================

    #[test]
    fn test_compile_var_primitive() {
        let mut compiler = Compiler::new();
        // + is a primitive at slot 0
        let result = compiler.compile_expr(&analyzed(Core::Var(sym("+"))));
        assert!(result.is_ok());
        let fn_ = result.unwrap();
        assert!(!fn_.instructions.is_empty());
        // Should emit LoadGlobal with slot 0
        match fn_.instructions[0] {
            Instr::LoadGlobal(slot) => assert_eq!(slot, 0),
            _ => panic!("expected LoadGlobal"),
        }
    }

    #[test]
    fn test_compile_var_user_defined() {
        let mut compiler = Compiler::new();
        // x is not a primitive, should get a user slot
        let result = compiler.compile_expr(&analyzed(Core::Var(sym("x"))));
        assert!(result.is_ok());
        let fn_ = result.unwrap();
        match fn_.instructions[0] {
            Instr::LoadGlobal(slot) => assert!(slot >= FIRST_USER_GLOBAL_SLOT),
            _ => panic!("expected LoadGlobal"),
        }
    }

    #[test]
    fn test_find_or_create_global() {
        let mut compiler = Compiler::new();

        // First access to x creates it
        let slot1 = compiler.find_or_create_global(&sym("x"));
        assert!(slot1 >= FIRST_USER_GLOBAL_SLOT);

        // Second access returns same slot
        let slot2 = compiler.find_or_create_global(&sym("x"));
        assert_eq!(slot1, slot2);

        // y gets the next slot
        let slot3 = compiler.find_or_create_global(&sym("y"));
        assert_eq!(slot3, slot1 + 1);
    }

    #[test]
    fn test_primitives_registered() {
        let compiler = Compiler::new();
        // All primitives should be in the hashmap
        assert_eq!(compiler.primitives.get("+"), Some(&0));
        assert_eq!(compiler.primitives.get("-"), Some(&1));
        assert_eq!(compiler.primitives.get("*"), Some(&2));
        assert_eq!(compiler.primitives.get("/"), Some(&3));
        assert_eq!(compiler.primitives.get("cons"), Some(&9));
        assert_eq!(compiler.primitives.get("car"), Some(&10));
        assert_eq!(compiler.primitives.get("cdr"), Some(&11));
        assert_eq!(compiler.primitives.get("list"), Some(&12));
        assert_eq!(compiler.primitives.get("null?"), Some(&14));
        assert_eq!(compiler.primitives.get("vector-length"), Some(&30));
        assert_eq!(compiler.primitives.get("string-length"), Some(&31));
    }

    // =========================================================================
    // Quote
    // =========================================================================

    #[test]
    fn test_compile_quote_nil() {
        let mut compiler = Compiler::new();
        let quoted = Sexp::Nil;
        let result = compiler.compile_expr(&analyzed(Core::Quote(Box::new(quoted))));
        assert!(result.is_ok());
        let fn_ = result.unwrap();
        assert!(!fn_.instructions.is_empty());
        // Nil becomes just Nil instruction
    }

    #[test]
    fn test_compile_quote_number() {
        let mut compiler = Compiler::new();
        let quoted = Sexp::Number(42.0);
        let result = compiler.compile_expr(&analyzed(Core::Quote(Box::new(quoted))));
        assert!(result.is_ok());
        let fn_ = result.unwrap();
        assert!(!fn_.instructions.is_empty());
    }

    #[test]
    fn test_compile_quote_symbol() {
        let mut compiler = Compiler::new();
        let quoted = Sexp::Symbol(sym("foo"));
        let result = compiler.compile_expr(&analyzed(Core::Quote(Box::new(quoted))));
        assert!(result.is_ok());
        let fn_ = result.unwrap();
        assert!(!fn_.instructions.is_empty());
    }

    #[test]
    fn test_compile_quote_string() {
        let mut compiler = Compiler::new();
        let quoted = Sexp::String("hello".to_string());
        let result = compiler.compile_expr(&analyzed(Core::Quote(Box::new(quoted))));
        assert!(result.is_ok());
        let fn_ = result.unwrap();
        assert!(!fn_.instructions.is_empty());
    }

    #[test]
    fn test_compile_quote_list() {
        let mut compiler = Compiler::new();
        // '(1 2 3) => Sexp::Pair(1, Sexp::Pair(2, Sexp::Pair(3, Sexp::Nil)))
        let inner = Sexp::Pair(
            Box::new(spanned(Sexp::Number(1.0), 1, 2)),
            Box::new(spanned(
                Sexp::Pair(
                    Box::new(spanned(Sexp::Number(2.0), 3, 4)),
                    Box::new(spanned(
                        Sexp::Pair(
                            Box::new(spanned(Sexp::Number(3.0), 5, 6)),
                            Box::new(spanned(Sexp::Nil, 6, 7)),
                        ),
                        6,
                        7,
                    )),
                ),
                3,
                7,
            )),
        );
        let quoted = Sexp::Pair(
            Box::new(spanned(Sexp::Symbol(sym("quote")), 0, 1)),
            Box::new(spanned(inner, 1, 7)),
        );
        let result = compiler.compile_expr(&analyzed(Core::Quote(Box::new(quoted))));
        assert!(result.is_ok());
        let fn_ = result.unwrap();
        // Should have multiple instructions for building the list
        assert!(fn_.instructions.len() > 1);
    }

    // =========================================================================
    // Begin
    // =========================================================================

    #[test]
    fn test_compile_begin_empty() {
        let mut compiler = Compiler::new();
        let result = compiler.compile_expr(&analyzed(Core::Begin(vec![])));
        assert!(result.is_ok());
        let fn_ = result.unwrap();
        // Empty begin emits Nil
        assert_eq!(fn_.instructions.len(), 1);
        assert_eq!(fn_.instructions[0], Instr::Nil);
    }

    #[test]
    fn test_compile_begin_single() {
        let mut compiler = Compiler::new();
        let body = vec![spanned(Core::Number(42.0), 0, 2)];
        let result = compiler.compile_expr(&analyzed(Core::Begin(body)));
        assert!(result.is_ok());
        let fn_ = result.unwrap();
        assert!(!fn_.instructions.is_empty());
    }

    #[test]
    fn test_compile_begin_multiple() {
        let mut compiler = Compiler::new();
        let body = vec![
            spanned(Core::Number(1.0), 0, 1),
            spanned(Core::Number(2.0), 2, 3),
            spanned(Core::Number(3.0), 4, 5),
        ];
        let result = compiler.compile_expr(&analyzed(Core::Begin(body)));
        assert!(result.is_ok());
        let fn_ = result.unwrap();
        // Should have 3 Const + 2 Pop (after first two)
        assert!(fn_.instructions.len() >= 3);
    }

    #[test]
    fn test_compile_begin_with_defines() {
        let mut compiler = Compiler::new();
        let body = vec![
            spanned(
                Core::Define(sym("x"), Box::new(spanned(Core::Number(10.0), 7, 9))),
                0,
                9,
            ),
            spanned(Core::Var(sym("x")), 10, 11),
        ];
        let result = compiler.compile_expr(&analyzed(Core::Begin(body)));
        assert!(result.is_ok());
        let fn_ = result.unwrap();
        assert!(!fn_.instructions.is_empty());
    }

    // =========================================================================
    // If
    // =========================================================================

    #[test]
    fn test_compile_if_true_only() {
        let mut compiler = Compiler::new();
        let if_expr = Core::If(
            Box::new(spanned(Core::Boolean(true), 0, 1)),
            Box::new(spanned(Core::Number(42.0), 2, 4)),
            None,
        );
        let result = compiler.compile_expr(&analyzed(if_expr));
        assert!(result.is_ok());
        let fn_ = result.unwrap();
        // Should have JumpIfFalse and Jump instructions
        assert!(fn_.instructions.len() > 2);
    }

    #[test]
    fn test_compile_if_with_else() {
        let mut compiler = Compiler::new();
        let if_expr = Core::If(
            Box::new(spanned(Core::Boolean(true), 0, 1)),
            Box::new(spanned(Core::Number(1.0), 2, 3)),
            Some(Box::new(spanned(Core::Number(2.0), 5, 6))),
        );
        let result = compiler.compile_expr(&analyzed(if_expr));
        assert!(result.is_ok());
        let fn_ = result.unwrap();
        assert!(!fn_.instructions.is_empty());
    }

    #[test]
    fn test_compile_if_complex_condition() {
        let mut compiler = Compiler::new();
        // (if (< x 5) 'yes 'no)
        let if_expr = Core::If(
            Box::new(spanned(
                Core::App(
                    Box::new(spanned(Core::Var(sym("<")), 4, 5)),
                    vec![
                        spanned(Core::Var(sym("x")), 6, 7),
                        spanned(Core::Number(5.0), 8, 9),
                    ],
                ),
                4,
                9,
            )),
            Box::new(spanned(Core::Symbol(sym("yes")), 11, 14)),
            Some(Box::new(spanned(Core::Symbol(sym("no")), 16, 18))),
        );
        let result = compiler.compile_expr(&analyzed(if_expr));
        assert!(result.is_ok());
    }

    // =========================================================================
    // Define
    // =========================================================================

    #[test]
    fn test_compile_define_variable() {
        let mut compiler = Compiler::new();
        let def = Core::Define(sym("x"), Box::new(spanned(Core::Number(42.0), 9, 11)));
        let result = compiler.compile_expr(&analyzed(def));
        assert!(result.is_ok());
        let fn_ = result.unwrap();
        // Should emit: Const, DefineGlobal
        assert!(fn_.instructions.len() >= 2);
    }

    #[test]
    fn test_compile_define_creates_global() {
        let mut compiler = Compiler::new();
        let def = Core::Define(sym("y"), Box::new(spanned(Core::Number(10.0), 9, 11)));
        compiler.compile_expr(&analyzed(def)).unwrap();

        // Now x should be in user_globals
        assert!(compiler.user_globals.contains_key("y"));
    }

    // =========================================================================
    // Set!
    // =========================================================================

    #[test]
    fn test_compile_set() {
        let mut compiler = Compiler::new();
        // First define x
        let def = Core::Define(sym("x"), Box::new(spanned(Core::Number(10.0), 9, 11)));
        compiler.compile_expr(&analyzed(def)).unwrap();

        // Then set it
        let set_expr = Core::Set(sym("x"), Box::new(spanned(Core::Number(20.0), 19, 21)));
        let result = compiler.compile_expr(&analyzed(set_expr));
        assert!(result.is_ok());
        let fn_ = result.unwrap();
        // Should emit: Const, StoreGlobal
        assert!(fn_.instructions.len() >= 2);
    }

    // =========================================================================
    // Lambda
    // =========================================================================

    #[test]
    fn test_compile_lambda_no_params() {
        let mut compiler = Compiler::new();
        let lambda = Core::Lambda {
            params: vec![],
            body: vec![spanned(Core::Number(42.0), 11, 13)],
        };
        let result = compiler.compile_expr(&analyzed(lambda));
        assert!(result.is_ok());
        let fn_ = result.unwrap();
        // Should have MakeClosure and potentially nested function
        assert!(!fn_.instructions.is_empty());
    }

    #[test]
    fn test_compile_lambda_single_param() {
        let mut compiler = Compiler::new();
        let lambda = Core::Lambda {
            params: vec![sym("x")],
            body: vec![spanned(Core::Var(sym("x")), 13, 14)],
        };
        let result = compiler.compile_expr(&analyzed(lambda));
        assert!(result.is_ok());
        let fn_ = result.unwrap();
        assert!(!fn_.instructions.is_empty());
    }

    #[test]
    fn test_compile_lambda_multiple_params() {
        let mut compiler = Compiler::new();
        let lambda = Core::Lambda {
            params: vec![sym("x"), sym("y"), sym("z")],
            body: vec![spanned(Core::Number(1.0), 21, 22)],
        };
        let result = compiler.compile_expr(&analyzed(lambda));
        assert!(result.is_ok());
        let fn_ = result.unwrap();
        assert!(!fn_.instructions.is_empty());
    }

    #[test]
    fn test_compile_lambda_with_begin_body() {
        let mut compiler = Compiler::new();
        let lambda = Core::Lambda {
            params: vec![sym("a")],
            body: vec![
                spanned(Core::Number(1.0), 14, 15),
                spanned(Core::Number(2.0), 17, 18),
            ],
        };
        let result = compiler.compile_expr(&analyzed(lambda));
        assert!(result.is_ok());
    }

    #[test]
    fn test_compile_lambda_returns_last() {
        let mut compiler = Compiler::new();
        let lambda = Core::Lambda {
            params: vec![sym("x")],
            body: vec![spanned(Core::Var(sym("x")), 13, 14)],
        };
        let result = compiler.compile_expr(&analyzed(lambda));
        assert!(result.is_ok());
    }

    // =========================================================================
    // Application
    // =========================================================================

    #[test]
    fn test_compile_app_no_args() {
        let mut compiler = Compiler::new();
        let app = Core::App(Box::new(spanned(Core::Var(sym("foo")), 0, 3)), vec![]);
        let result = compiler.compile_expr(&analyzed(app));
        assert!(result.is_ok());
    }

    #[test]
    fn test_compile_app_single_arg() {
        let mut compiler = Compiler::new();
        let app = Core::App(
            Box::new(spanned(Core::Var(sym("foo")), 0, 3)),
            vec![spanned(Core::Number(1.0), 4, 5)],
        );
        let result = compiler.compile_expr(&analyzed(app));
        assert!(result.is_ok());
        let fn_ = result.unwrap();
        assert!(!fn_.instructions.is_empty());
    }

    #[test]
    fn test_compile_app_multiple_args() {
        let mut compiler = Compiler::new();
        let app = Core::App(
            Box::new(spanned(Core::Var(sym("+")), 0, 1)),
            vec![
                spanned(Core::Number(1.0), 2, 3),
                spanned(Core::Number(2.0), 4, 5),
                spanned(Core::Number(3.0), 6, 7),
            ],
        );
        let result = compiler.compile_expr(&analyzed(app));
        assert!(result.is_ok());
        let _fn_ = result.unwrap();
    }

    #[test]
    fn test_compile_nested_app() {
        let mut compiler = Compiler::new();
        // (+ (* 2 3) 4)
        let app = Core::App(
            Box::new(spanned(Core::Var(sym("+")), 0, 1)),
            vec![
                spanned(
                    Core::App(
                        Box::new(spanned(Core::Var(sym("*")), 3, 4)),
                        vec![
                            spanned(Core::Number(2.0), 5, 6),
                            spanned(Core::Number(3.0), 7, 8),
                        ],
                    ),
                    3,
                    8,
                ),
                spanned(Core::Number(4.0), 10, 11),
            ],
        );
        let result = compiler.compile_expr(&analyzed(app));
        assert!(result.is_ok());
    }

    // =========================================================================
    // Vector
    // =========================================================================

    #[test]
    fn test_compile_vector_empty() {
        let mut compiler = Compiler::new();
        let vector = Core::Vector(vec![]);
        let result = compiler.compile_expr(&analyzed(vector));
        assert!(result.is_ok());
    }

    #[test]
    fn test_compile_vector_single_element() {
        let mut compiler = Compiler::new();
        let vector = Core::Vector(vec![spanned(Sexp::Number(1.0), 2, 3)]);
        let result = compiler.compile_expr(&analyzed(vector));
        assert!(result.is_ok());
    }

    #[test]
    fn test_compile_vector_multiple_elements() {
        let mut compiler = Compiler::new();
        let vector = Core::Vector(vec![
            spanned(Sexp::Number(1.0), 2, 3),
            spanned(Sexp::Number(2.0), 4, 5),
            spanned(Sexp::Number(3.0), 6, 7),
        ]);
        let result = compiler.compile_expr(&analyzed(vector));
        assert!(result.is_ok());
    }

    // =========================================================================
    // SyntaxDef
    // =========================================================================

    #[test]
    fn test_compile_syntax_def() {
        let mut compiler = Compiler::new();
        let syntax_def = Core::SyntaxDef(sym("my-macro"), Box::new(Sexp::Nil));
        let result = compiler.compile_expr(&analyzed(syntax_def));
        assert!(result.is_ok());
        let fn_ = result.unwrap();
        // SyntaxDef emits Nil
        assert_eq!(fn_.instructions.len(), 1);
        assert_eq!(fn_.instructions[0], Instr::Nil);
    }

    // =========================================================================
    // Error Cases
    // =========================================================================

    #[test]
    fn test_compile_unsupported_quoted_sexp() {
        let mut compiler = Compiler::new();
        // Quasiquote inside quote is not supported
        let quoted = Sexp::Quasiquote(Box::new(spanned(Sexp::Nil, 1, 2)));
        let result = compiler.compile_expr(&analyzed(Core::Quote(Box::new(quoted))));
        assert!(result.is_err());
    }

    // =========================================================================
    // Compiler State
    // =========================================================================

    #[test]
    fn test_compiler_constants_accumulation() {
        let mut compiler = Compiler::new();
        compiler.compile_expr(&analyzed(Core::Number(1.0))).unwrap();
        compiler.compile_expr(&analyzed(Core::Number(2.0))).unwrap();
        // Constants from each compile are accumulated in the compiler's constant pool
        assert_eq!(compiler.constants.len(), 2);
    }

    #[test]
    fn test_compiler_nested_funcs() {
        let mut compiler = Compiler::new();
        // Lambda creates a nested function
        let lambda = Core::Lambda {
            params: vec![sym("x")],
            body: vec![spanned(Core::Var(sym("x")), 13, 14)],
        };
        compiler.compile_expr(&analyzed(lambda)).unwrap();
        // Should have one nested function
        assert_eq!(compiler.nested_funcs.len(), 1);
    }

    #[test]
    fn test_compiler_multiple_lambdas() {
        let mut compiler = Compiler::new();
        let lambda1 = Core::Lambda {
            params: vec![sym("x")],
            body: vec![spanned(Core::Number(1.0), 14, 15)],
        };
        let lambda2 = Core::Lambda {
            params: vec![sym("y")],
            body: vec![spanned(Core::Number(2.0), 28, 29)],
        };
        compiler.compile_expr(&analyzed(lambda1)).unwrap();
        compiler.compile_expr(&analyzed(lambda2)).unwrap();
        assert_eq!(compiler.nested_funcs.len(), 2);
    }

    #[test]
    fn test_bytecode_fn_basic() {
        let mut fn_ = BytecodeFn::new(0);
        fn_.add_instr(Instr::Nil);
        fn_.add_instr(Instr::Return);
        assert_eq!(fn_.arity, 0);
        assert_eq!(fn_.instructions.len(), 2);
    }

    #[test]
    fn test_stack_effects() {
        let mut fn_ = BytecodeFn::new(0);
        fn_.add_const(0);
        fn_.add_const(0);
        fn_.add_instr(Instr::Const(0));
        fn_.add_instr(Instr::Const(1));
        fn_.add_instr(Instr::Add);
        fn_.add_instr(Instr::Return);
        assert!(schemewasm_bytecode::verify(&fn_).is_ok());
    }

    #[test]
    fn test_constants_and_nested_funcs_accessors() {
        let compiler = Compiler::new();
        assert!(compiler.constants().is_empty());
        assert!(compiler.nested_funcs().is_empty());
    }

    #[test]
    fn test_compiler_default() {
        let compiler = Compiler::default();
        // Default compiler should have primitives registered
        assert!(compiler.primitives.contains_key("+"));
        assert!(compiler.primitives.contains_key("-"));
        assert!(compiler.primitives.contains_key("*"));
        assert!(compiler.primitives.contains_key("/"));
    }
}
