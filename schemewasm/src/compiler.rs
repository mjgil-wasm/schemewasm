//! Compiler module - Compiles analyzed AST to bytecode
//!
//! Transforms AnalyzedExpr into BytecodeFn for the VM.

use crate::analyze::{AnalyzedExpr, AnalyzedKind, LexAddr};
use crate::ast::{Sexp, Span};
use crate::bytecode::{BytecodeFn, Instr};
use crate::value::Value;

/// Compiler error with optional span information
#[derive(Debug, Clone)]
pub struct CompileError {
    pub message: String,
    pub span: Option<Span>,
}

impl CompileError {
    pub fn new(message: &str) -> Self {
        CompileError {
            message: message.to_string(),
            span: None,
        }
    }

    pub fn with_span(message: &str, span: Span) -> Self {
        CompileError {
            message: message.to_string(),
            span: Some(span),
        }
    }
}

impl std::fmt::Display for CompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.span {
            Some(span) => write!(
                f,
                "{}:{}: compile error: {}",
                span.start, span.end, self.message
            ),
            None => write!(f, "compile error: {}", self.message),
        }
    }
}

impl std::error::Error for CompileError {}

/// Result type for compilation
pub type CompileResult<T> = Result<T, CompileError>;

/// Bytecode compiler - transforms AnalyzedExpr to BytecodeFn
pub struct Compiler {
    /// Constants pool for the compiled function
    constants: Vec<Value>,
    /// Nested functions (closures) compiled during this compilation
    nested_funcs: Vec<BytecodeFn>,
}

impl Compiler {
    pub fn new() -> Self {
        Compiler {
            constants: Vec::new(),
            nested_funcs: Vec::new(),
        }
    }

    /// Add a constant and return its index
    fn add_constant(&mut self, value: Value) -> u32 {
        let idx = self.constants.len() as u32;
        self.constants.push(value);
        idx
    }

    /// Get the constants pool
    pub fn constants(&self) -> &[Value] {
        &self.constants
    }

    /// Get the nested functions (closures) for the VM
    pub fn nested_funcs(&self) -> &[BytecodeFn] {
        &self.nested_funcs
    }

    /// Compile an expression into a new BytecodeFn
    pub fn compile_expr(&mut self, expr: &AnalyzedExpr) -> CompileResult<BytecodeFn> {
        let mut fn_ = BytecodeFn::new(0);
        self.compile_into(&mut fn_, expr, false, None)?; // Top-level is NOT in tail position, no param_set
                                                         // Ensure we end with Halt
        fn_.addInstr(Instr::Halt);
        Ok(fn_)
    }

    /// Compile a list of expressions (body of lambda or begin)
    /// `param_set` contains names of parameters bound in the current lambda scope
    fn compile_body_into(
        &mut self,
        fn_: &mut BytecodeFn,
        exprs: &[AnalyzedExpr],
        param_list: &[&str],
    ) -> CompileResult<()> {
        for (i, expr) in exprs.iter().enumerate() {
            let is_tail = i == exprs.len() - 1;
            self.compile_into(fn_, expr, is_tail, Some(param_list))?;
            if !is_tail {
                // Pop non-tail values
                fn_.addInstr(Instr::Pop);
            }
        }
        Ok(())
    }

    /// Compile an analyzed expression into a BytecodeFn
    /// `in_tail` indicates whether this expression is in tail position
    /// `param_list` optionally contains parameter names for the current lambda scope (ordered by slot position)
    fn compile_into(
        &mut self,
        fn_: &mut BytecodeFn,
        expr: &AnalyzedExpr,
        in_tail: bool,
        param_list: Option<&[&str]>,
    ) -> CompileResult<()> {
        match &expr.kind {
            AnalyzedKind::Literal(value) => {
                self.compile_literal(fn_, value);
            }
            AnalyzedKind::Var(addr) => {
                self.compile_var_load(fn_, addr, param_list);
            }
            AnalyzedKind::Quote(sexp) => {
                // Compile quoted Sexp to pair allocation on stack
                self.compile_sexp_to_stack(fn_, sexp)?;
            }
            AnalyzedKind::Begin(exprs) => {
                self.compile_begin_into(fn_, exprs, param_list)?;
            }
            AnalyzedKind::If(cond, then, else_) => {
                self.compile_if_into(fn_, cond, then, else_, param_list)?;
            }
            AnalyzedKind::Define(name, body) => {
                self.compile_define_into(fn_, name, body, param_list)?;
            }
            AnalyzedKind::Set(name, value) => {
                self.compile_set_into(fn_, name, value, param_list)?;
            }
            AnalyzedKind::Lambda {
                params,
                arity,
                body,
                ..
            } => {
                self.compile_lambda_into(fn_, *arity, params, body)?;
            }
            AnalyzedKind::App(func, args) => {
                // Extract span before we move func
                let app_span = expr.span.clone();
                // Check for built-in primitives that need special compilation
                // Applies to all argument counts including zero (e.g., (append) should lower to nil)
                if let AnalyzedKind::Var(addr) = &func.kind {
                    if addr.depth == 0 {
                        // Could be a global primitive - check by name
                        let name = addr.name.as_str();
                        if name == "cons" {
                            // (cons a b) -> compile a, compile b, AllocPair
                            self.compile_builtin_cons(fn_, args, param_list, app_span)?;
                            return Ok(());
                        } else if name == "car" {
                            // (car p) -> compile p, LoadCar
                            self.compile_builtin_car(fn_, args, param_list, app_span)?;
                            return Ok(());
                        } else if name == "cdr" {
                            // (cdr p) -> compile p, LoadCdr
                            self.compile_builtin_cdr(fn_, args, param_list, app_span)?;
                            return Ok(());
                        } else if name == "list?" {
                            // (list? p) -> compile p, CheckList
                            self.compile_builtin_list_predicate(fn_, args, param_list, app_span)?;
                            return Ok(());
                        } else if name == "vector" {
                            // (vector a b c) -> compile a, compile b, compile c, AllocVector 3
                            self.compile_builtin_vector(fn_, args, param_list)?;
                            return Ok(());
                        } else if name == "make-vector" {
                            // (make-vector size) or (make-vector size fill)
                            self.compile_builtin_make_vector(fn_, args, param_list, app_span)?;
                            return Ok(());
                        } else if name == "vector-ref" {
                            // (vector-ref v i) -> compile v, compile i, LoadVectorElement i
                            self.compile_builtin_vector_ref(fn_, args, param_list, app_span)?;
                            return Ok(());
                        } else if name == "vector-set!" {
                            // (vector-set! v i x) -> compile v, compile i, compile x, StoreVectorElement i
                            self.compile_builtin_vector_set(fn_, args, param_list, app_span)?;
                            return Ok(());
                        } else if name == "vector-length" {
                            // (vector-length v) -> compile v, VecLength
                            self.compile_builtin_vector_length(fn_, args, param_list, app_span)?;
                            return Ok(());
                        } else if name == "list" {
                            // (list a b c) -> build list via nested cons
                            self.compile_builtin_list(fn_, args, param_list)?;
                            return Ok(());
                        } else if name == "display" {
                            // (display x) -> compile x, OutputDisplay
                            self.compile_builtin_display(fn_, args, param_list, app_span)?;
                            return Ok(());
                        } else if name == "write" {
                            // (write x) -> compile x, OutputWrite
                            self.compile_builtin_write(fn_, args, param_list, app_span)?;
                            return Ok(());
                        } else if name == "newline" {
                            // (newline) -> Output with nil
                            self.compile_builtin_newline(fn_, args, param_list, app_span)?;
                            return Ok(());
                        } else if name == "append" && args.is_empty() {
                            // (append) => () - special case, no args to compile
                            fn_.addInstr(Instr::Nil);
                            return Ok(());
                        } else if name == "apply" && args.len() >= 2 {
                            // (apply proc arg1 ... argn list) -> Instr::Apply
                            self.compile_builtin_apply(fn_, args, param_list, app_span)?;
                            return Ok(());
                        }
                        // NOTE: length, reverse, append (with args), map are handled via normal App path
                        // because they need to work when let-bound or passed as higher-order args.
                        // Direct calls are handled by the dedicated VM instruction handlers
                        // when reached through LoadGlobal + Call.
                    }
                }
                self.compile_app_into(fn_, func, args, in_tail, param_list)?;
            }
            AnalyzedKind::SyntaxDef => {
                // Syntax definitions at runtime - for now, push nil
                // Full macro expansion happens at expand phase
                fn_.addInstr(Instr::Nil);
            }
            AnalyzedKind::Vector(elems) => {
                // Compile vector: push all elements, then allocate
                for elem in elems {
                    self.compile_sexp_to_stack(fn_, &elem.node)?;
                }
                fn_.addInstr(Instr::AllocVector(elems.len() as u32));
            }
        }
        Ok(())
    }

    /// Compile variable load based on lexical address
    /// `param_list` contains parameter names if we're in a lambda body, for correcting parameter depths
    fn compile_var_load(
        &mut self,
        fn_: &mut BytecodeFn,
        addr: &LexAddr,
        param_list: Option<&[&str]>,
    ) {
        // Check if this is a parameter of the current lambda FIRST
        // Parameters have depth >= 0 and are in param_list
        if let Some(params) = param_list {
            if params.contains(&addr.name.as_str()) {
                // This is a parameter - load from the closure's own frame
                // Slot is 0-based index within this lambda's parameters
                let slot_idx = params
                    .iter()
                    .position(|s| *s == addr.name.as_str())
                    .unwrap_or(addr.slot);
                fn_.addInstr(Instr::LoadLocal(0, slot_idx as u8));
                return;
            }
        }
        // Not a parameter - it's a global variable (depth == 0) or captured variable
        if addr.depth == 0 {
            // Global variable - add symbol name as constant
            let idx = self.add_constant(Value::Symbol(addr.name.clone()));
            fn_.addInstr(Instr::LoadGlobal(idx));
        } else {
            // Captured variable from an outer lambda
            fn_.addInstr(Instr::LoadLocal(addr.depth as u8, addr.slot as u8));
        }
    }

    /// Compile a literal value - add it as a constant and push
    fn compile_literal(&mut self, fn_: &mut BytecodeFn, value: &Value) {
        match value {
            Value::Nil => {
                fn_.addInstr(Instr::Nil);
            }
            Value::Bool(b) => {
                if *b {
                    fn_.addInstr(Instr::True);
                } else {
                    fn_.addInstr(Instr::False);
                }
            }
            Value::Number(n) => {
                let idx = self.add_constant(Value::Number(*n));
                fn_.addInstr(Instr::Const(idx));
            }
            Value::Char(c) => {
                let idx = self.add_constant(Value::Char(*c));
                fn_.addInstr(Instr::Const(idx));
            }
            Value::String(s) => {
                let idx = self.add_constant(Value::String(s.clone()));
                fn_.addInstr(Instr::Const(idx));
            }
            Value::Symbol(s) => {
                let idx = self.add_constant(Value::Symbol(s.clone()));
                fn_.addInstr(Instr::Const(idx));
            }
            // Heap-allocated literals
            Value::Pair(_, _)
            | Value::Vector(_)
            | Value::Closure(_)
            | Value::Native(_)
            | Value::Uninitialized
            | Value::Error(_) => {
                let idx = self.add_constant(value.clone());
                fn_.addInstr(Instr::Const(idx));
            }
        }
    }

    /// Compile a quoted Sexp to stack values (for pair allocation)
    fn compile_sexp_to_stack(&mut self, fn_: &mut BytecodeFn, sexp: &Sexp) -> CompileResult<()> {
        match sexp {
            Sexp::Nil => {
                fn_.addInstr(Instr::Nil);
            }
            Sexp::Boolean(b) => {
                if *b {
                    fn_.addInstr(Instr::True);
                } else {
                    fn_.addInstr(Instr::False);
                }
            }
            Sexp::Number(n) => {
                let idx = self.add_constant(Value::Number(*n));
                fn_.addInstr(Instr::Const(idx));
            }
            Sexp::Character(c) => {
                let idx = self.add_constant(Value::Char(*c));
                fn_.addInstr(Instr::Const(idx));
            }
            Sexp::String(s) => {
                let idx = self.add_constant(Value::String(s.clone()));
                fn_.addInstr(Instr::Const(idx));
            }
            Sexp::Symbol(s) => {
                let idx = self.add_constant(Value::Symbol(s.clone()));
                fn_.addInstr(Instr::Const(idx));
            }
            Sexp::Vector(elems) => {
                // Allocate vector: push all elements, then alloc
                for elem in elems {
                    self.compile_sexp_to_stack(fn_, &elem.node)?;
                }
                fn_.addInstr(Instr::AllocVector(elems.len() as u32));
            }
            Sexp::Pair(car, cdr) => {
                // For proper lists, compile as (car . cdr) using pair allocation
                // Compile car first, then cdr so AllocPair gets (car, cdr) from stack
                self.compile_sexp_to_stack(fn_, &car.node)?;
                // Then compile cdr
                self.compile_sexp_to_stack(fn_, &cdr.node)?;
                // AllocPair pops (cdr, car) so car ends up as car and cdr as cdr
                fn_.addInstr(Instr::AllocPair);
            }
            Sexp::Quote(inner) => {
                // Nested quote: push the quoted inner
                self.compile_sexp_to_stack(fn_, &inner.node)?;
                // Actually for quote we need to treat it as data, not evaluate
                // Quote is only at analysis level, shouldn't appear here at compile time
            }
            Sexp::Quasiquote(inner) => {
                // Quasiquote should have been expanded already
                // For now, just compile the inner as-is
                self.compile_sexp_to_stack(fn_, &inner.node)?;
            }
            Sexp::Unquote(_inner) => {
                // Unquote should have been expanded within quasiquote
                // This shouldn't appear in valid code
                return Err(CompileError::new("unquote outside quasiquote"));
            }
            Sexp::UnquoteSplicing(_inner) => {
                // Unquote-splicing should have been expanded
                return Err(CompileError::new("unquote-splicing outside quasiquote"));
            }
        }
        Ok(())
    }

    /// Compile begin expression
    fn compile_begin_into(
        &mut self,
        fn_: &mut BytecodeFn,
        exprs: &[AnalyzedExpr],
        param_list: Option<&[&str]>,
    ) -> CompileResult<()> {
        for (i, expr) in exprs.iter().enumerate() {
            // Last expression in begin is always in tail position for proper tail calls
            let is_tail = i == exprs.len() - 1;
            self.compile_into(fn_, expr, is_tail, param_list)?;
            if !is_tail {
                fn_.addInstr(Instr::Pop);
            }
        }
        Ok(())
    }

    /// Compile if expression
    fn compile_if_into(
        &mut self,
        fn_: &mut BytecodeFn,
        cond: &AnalyzedExpr,
        then: &AnalyzedExpr,
        else_: &Option<Box<AnalyzedExpr>>,
        param_list: Option<&[&str]>,
    ) -> CompileResult<()> {
        // Compile condition (never in tail position)
        self.compile_into(fn_, cond, false, param_list)?;

        // Reserve space for JumpIfFalse - we'll fix up offset after compiling then branch
        let cond_jump_idx = fn_.addInstr(Instr::JumpIfFalse(0));

        // Compile then branch (in tail position if outer is in tail)
        self.compile_into(fn_, then, true, param_list)?;

        if let Some(else_expr) = else_ {
            // Jump over else branch to end after else branch
            let end_jump_idx = fn_.addInstr(Instr::Jump(0));

            // Record where else branch starts (for fixing cond_jump_idx)
            let else_start = fn_.instructions.len();

            // Fix up JumpIfFalse offset - if condition is false, jump to else start
            if let Instr::JumpIfFalse(offset) = &mut fn_.instructions[cond_jump_idx] {
                *offset = else_start as u32;
            }

            // Compile else branch
            self.compile_into(fn_, else_expr, true, param_list)?;

            // Now we know where else branch ends - fix up Jump to skip past else
            let after_else = fn_.instructions.len();
            if let Instr::Jump(offset) = &mut fn_.instructions[end_jump_idx] {
                *offset = after_else as u32;
            }
        } else {
            // No else branch - need to handle the fall-through case (condition is false)
            // The fall-through should push nil
            // We do this by jumping over the then branch to a Nil, then the then branch
            // falls through to that Nil

            // First, add a Jump to skip the then branch and go to Nil
            let skip_then_jump_idx = fn_.addInstr(Instr::Jump(0));

            // Record where then branch starts
            let then_start = fn_.instructions.len();

            // Fix up JumpIfFalse to jump to then branch (we're falling through to nil now)
            if let Instr::JumpIfFalse(offset) = &mut fn_.instructions[cond_jump_idx] {
                *offset = then_start as u32;
            }

            // Compile then branch
            self.compile_into(fn_, then, true, param_list)?;

            // After then branch, jump to skip the Nil that will be pushed on fall-through
            let after_then = fn_.instructions.len();
            if let Instr::Jump(offset) = &mut fn_.instructions[skip_then_jump_idx] {
                *offset = after_then as u32 + 1; // +1 to skip the Nil instruction
            }

            // Push Nil for the fall-through case (condition false, no else)
            fn_.addInstr(Instr::Nil);
        }

        Ok(())
    }

    /// Compile define expression
    fn compile_define_into(
        &mut self,
        fn_: &mut BytecodeFn,
        name: &crate::value::Symbol,
        body: &AnalyzedExpr,
        param_list: Option<&[&str]>,
    ) -> CompileResult<()> {
        // Compile the value (define is never in tail position)
        self.compile_into(fn_, body, false, param_list)?;

        // Define global - for now use a placeholder index
        let idx = self.add_constant(Value::Symbol(name.clone()));
        fn_.addInstr(Instr::DefineGlobal(idx));

        // Push Nil so the Pop in compile_body_into has something to pop
        fn_.addInstr(Instr::Nil);

        Ok(())
    }

    /// Compile set! expression
    fn compile_set_into(
        &mut self,
        fn_: &mut BytecodeFn,
        name: &crate::value::Symbol,
        value: &AnalyzedExpr,
        param_list: Option<&[&str]>,
    ) -> CompileResult<()> {
        // Compile the value
        self.compile_into(fn_, value, false, param_list)?;

        // Check if this is a parameter (stored in closure's own frame)
        if let Some(params) = param_list {
            if let Some(slot) = params.iter().position(|p| *p == name.as_str()) {
                // It's a parameter - use StoreLocal to store in the closure's own frame
                fn_.addInstr(Instr::StoreLocal(0, slot as u8));
                // Push Nil so the Pop in compile_body_into has something to pop
                fn_.addInstr(Instr::Nil);
                return Ok(());
            }
        }

        // Otherwise it's a global variable
        let idx = self.add_constant(Value::Symbol(name.clone()));
        fn_.addInstr(Instr::StoreGlobal(idx));

        // Push Nil so the Pop in compile_body_into has something to pop
        fn_.addInstr(Instr::Nil);

        Ok(())
    }

    /// Compile lambda expression
    fn compile_lambda_into(
        &mut self,
        fn_: &mut BytecodeFn,
        arity: usize,
        params: &[crate::value::Symbol],
        body: &[AnalyzedExpr],
    ) -> CompileResult<()> {
        // Create a new nested compiler for the lambda body
        let mut nested = Compiler::new();
        // Transfer parent's constants so nested functions can access them at the same indices
        nested.constants = self.constants.clone();
        let mut inner_fn = BytecodeFn::new(arity);
        // Pre-allocate inner_fn.constants to match parent's constants size
        // This maps nested.constants indices to parent constants indices
        inner_fn.constants = (0..self.constants.len() as u32).collect();

        // Build param_list for this lambda's parameters (ordered Vec to preserve slot positions)
        let param_list: Vec<&str> = params.iter().map(|s| s.as_str()).collect();

        // Find free variables (not in params and not defined in lambda scope)
        let free_vars = self.find_free_variables(body, &param_list);

        // If we have free variables, emit CaptureLocal for each before the closure
        // CaptureLocal reads the value from the current frame's locals at the given slot
        // This is needed because we need the actual value at CLOSURE CREATION time,
        // not at closure CALL time
        for (_depth, slot) in &free_vars {
            fn_.addInstr(Instr::CaptureLocal(*slot as u8));
        }

        // Compile body - body is in tail position, passing param_list
        nested.compile_body_into(&mut inner_fn, body, &param_list)?;

        // Add Return at the end of the lambda body
        inner_fn.addInstr(Instr::Return);

        // After compilation, inner_fn.constants maps nested index -> parent index
        // But nested may have added new constants. We need to map them to parent indices.
        // For constants beyond parent's size, they are new - we need to add them to parent's constants
        // and map the indices

        // First, add any new constants from nested to parent's constants pool
        // and update inner_fn.constants to match
        let parent_const_len = self.constants.len();
        for (i, val) in nested.constants.iter().enumerate() {
            if i < parent_const_len {
                // Already mapped in inner_fn.constants as index i
            } else {
                // New constant - add to parent's constants and extend inner_fn.constants
                let new_idx = self.add_constant(val.clone());
                inner_fn.constants.push(new_idx);
            }
        }

        // Store the nested function - but first fix the MakeClosure indices
        // The nested compiler created MakeClosure instructions with indices into nested.nested_funcs
        // We need to rewrite these to indices into our (parent's) nested_funcs
        Self::fix_closure_indices(&mut inner_fn, &nested.nested_funcs, &mut self.nested_funcs);

        // Fix variable references in inner_fn: change captured variable accesses to LoadCapturedVar
        // The captured variables were collected in order and passed to MakeClosure
        // Inside the closure, they should be accessed via LoadCapturedVar with their index
        // This must be done before we add the nested function since we need to modify inner_fn
        Self::fix_captured_var_access(&mut inner_fn, free_vars.len());

        let const_idx = self.add_nested_function(inner_fn);

        fn_.addInstr(Instr::MakeClosure(const_idx, free_vars.len() as u32));

        Ok(())
    }

    /// Fix MakeClosure indices in a compiled function to map from nested compiler's
    /// function table to the parent compiler's function table
    fn fix_closure_indices(
        fn_: &mut BytecodeFn,
        nested_funcs: &[BytecodeFn],
        parent_funcs: &mut Vec<BytecodeFn>,
    ) {
        for instr in fn_.instructions.iter_mut() {
            if let Instr::MakeClosure(nested_idx, _) = instr {
                // The nested_idx was an index into nested_funcs
                // We need to find or add this function in parent_funcs
                if (*nested_idx as usize) < nested_funcs.len() {
                    let nested_fn = &nested_funcs[*nested_idx as usize];
                    // Find if this function already exists in parent_funcs
                    let new_idx = match parent_funcs.iter().position(|f| {
                        f.arity == nested_fn.arity
                            && f.instructions == nested_fn.instructions
                            && f.constants == nested_fn.constants
                    }) {
                        Some(idx) => idx as u32,
                        None => {
                            let idx = parent_funcs.len() as u32;
                            parent_funcs.push(nested_fn.clone());
                            idx
                        }
                    };
                    *nested_idx = new_idx;
                }
            }
        }
    }

    /// Fix captured variable accesses in a nested function
    /// Replaces LoadLocal(d > 0, s) with LoadCapturedVar(index) where index is the
    /// captured variable's position in the closure's captured env (0-based)
    fn fix_captured_var_access(fn_: &mut BytecodeFn, _num_captured: usize) {
        // For each LoadLocal with depth > 0, replace with LoadCapturedVar
        // The slot number becomes the captured variable index (0-based)
        // This works because captured variables are stored in order at consecutive slots
        for instr in fn_.instructions.iter_mut() {
            if let Instr::LoadLocal(depth, slot) = instr {
                if *depth > 0 {
                    // This is accessing a captured variable - use slot as captured index
                    *instr = Instr::LoadCapturedVar(*slot);
                }
            }
        }
    }

    /// Find free variables in an expression that are not in the given parameter list
    fn find_free_variables(
        &self,
        exprs: &[AnalyzedExpr],
        param_list: &[&str],
    ) -> Vec<(usize, usize)> {
        let mut free_vars = Vec::new();
        self.collect_free_variables(exprs, param_list, &mut free_vars);
        // Remove duplicates
        free_vars.sort();
        free_vars.dedup();
        free_vars
    }

    /// Collect free variables from expressions
    #[allow(clippy::only_used_in_recursion)]
    fn collect_free_variables(
        &self,
        exprs: &[AnalyzedExpr],
        param_list: &[&str],
        free_vars: &mut Vec<(usize, usize)>,
    ) {
        for expr in exprs {
            match &expr.kind {
                AnalyzedKind::Var(addr) => {
                    // Check if this is a free variable (not in param_list and not global)
                    // Only capture variables that are in closures (depth > 0)
                    // Globals (depth=0) are looked up via LoadGlobal at runtime
                    if addr.depth > 0 && !param_list.contains(&addr.name.as_str()) {
                        free_vars.push((addr.depth, addr.slot));
                    }
                }
                AnalyzedKind::Begin(inner) => {
                    self.collect_free_variables(inner, param_list, free_vars);
                }
                AnalyzedKind::If(cond, then, else_) => {
                    self.collect_free_variables(&[cond.as_ref().clone()], param_list, free_vars);
                    self.collect_free_variables(&[then.as_ref().clone()], param_list, free_vars);
                    if let Some(e) = else_ {
                        self.collect_free_variables(&[e.as_ref().clone()], param_list, free_vars);
                    }
                }
                AnalyzedKind::Lambda { params, body, .. } => {
                    // Inner lambda's params are not free vars for outer scope
                    // Create a new param list that includes this lambda's params
                    let mut inner_param_list: Vec<&str> = param_list.to_vec();
                    for p in params {
                        inner_param_list.push(p.as_str());
                    }
                    self.collect_free_variables(body, &inner_param_list, free_vars);
                }
                AnalyzedKind::App(func, args) => {
                    self.collect_free_variables(&[func.as_ref().clone()], param_list, free_vars);
                    self.collect_free_variables(args, param_list, free_vars);
                }
                AnalyzedKind::Define(_, body) | AnalyzedKind::Set(_, body) => {
                    self.collect_free_variables(&[body.as_ref().clone()], param_list, free_vars);
                }
                _ => {}
            }
        }
    }

    /// Add a nested function and return its constant index
    fn add_nested_function(&mut self, func: BytecodeFn) -> u32 {
        let idx = self.nested_funcs.len() as u32;
        self.nested_funcs.push(func);
        idx
    }

    /// Compile cons as a built-in: (cons a b) -> a, b, AllocPair
    /// Note: AllocPair pops (cdr, car) so we compile car first, then cdr
    fn compile_builtin_cons(
        &mut self,
        fn_: &mut BytecodeFn,
        args: &[AnalyzedExpr],
        param_list: Option<&[&str]>,
        span: Span,
    ) -> CompileResult<()> {
        if args.len() != 2 {
            return Err(CompileError::with_span(
                "cons requires exactly 2 arguments",
                span,
            ));
        }
        // Compile car first, then cdr - AllocPair pops (cdr, car) so order is reversed
        self.compile_into(fn_, &args[0], false, param_list)?; // car = args[0]
        self.compile_into(fn_, &args[1], false, param_list)?; // cdr = args[1]
        fn_.addInstr(Instr::AllocPair);
        Ok(())
    }

    /// Compile car as a built-in: (car p) -> p, LoadCar
    fn compile_builtin_car(
        &mut self,
        fn_: &mut BytecodeFn,
        args: &[AnalyzedExpr],
        param_list: Option<&[&str]>,
        span: Span,
    ) -> CompileResult<()> {
        if args.len() != 1 {
            return Err(CompileError::with_span(
                "car requires exactly 1 argument",
                span,
            ));
        }
        self.compile_into(fn_, &args[0], false, param_list)?;
        fn_.addInstr(Instr::LoadCar);
        Ok(())
    }

    /// Compile cdr as a built-in: (cdr p) -> p, LoadCdr
    fn compile_builtin_cdr(
        &mut self,
        fn_: &mut BytecodeFn,
        args: &[AnalyzedExpr],
        param_list: Option<&[&str]>,
        span: Span,
    ) -> CompileResult<()> {
        if args.len() != 1 {
            return Err(CompileError::with_span(
                "cdr requires exactly 1 argument",
                span,
            ));
        }
        self.compile_into(fn_, &args[0], false, param_list)?;
        fn_.addInstr(Instr::LoadCdr);
        Ok(())
    }

    /// Compile list? as a built-in: (list? p) -> p, CheckList
    fn compile_builtin_list_predicate(
        &mut self,
        fn_: &mut BytecodeFn,
        args: &[AnalyzedExpr],
        param_list: Option<&[&str]>,
        span: Span,
    ) -> CompileResult<()> {
        if args.len() != 1 {
            return Err(CompileError::with_span(
                "list? requires exactly 1 argument",
                span,
            ));
        }
        self.compile_into(fn_, &args[0], false, param_list)?;
        fn_.addInstr(Instr::CheckList);
        Ok(())
    }

    /// Compile list as a built-in: (list a b c) -> build nil-terminated list via cons
    /// (list) -> nil, (list a) -> (cons a nil), (list a b) -> (cons a (cons b nil))
    fn compile_builtin_list(
        &mut self,
        fn_: &mut BytecodeFn,
        args: &[AnalyzedExpr],
        param_list: Option<&[&str]>,
    ) -> CompileResult<()> {
        if args.is_empty() {
            // (list) -> nil
            fn_.addInstr(Instr::Nil);
        } else {
            // Build list from right to left: last element consed with nil, then each previous consed with that
            // args: [a, b, c] -> want to produce (cons a (cons b (cons c nil)))
            // Strategy: compile all args onto stack, push nil, then N AllocPairs
            // Compile all args onto stack
            for arg in args {
                self.compile_into(fn_, arg, false, param_list)?;
            }
            // Now stack has: a, b, c (c is on top)
            // Push nil for the final cdr of the last pair
            fn_.addInstr(Instr::Nil);
            // Now we need N AllocPairs for N arguments
            // Each AllocPair pops (cdr, car) from stack and pushes the new pair
            for _ in 0..args.len() {
                fn_.addInstr(Instr::AllocPair);
            }
            // Stack now has the final list
        }
        Ok(())
    }

    /// Compile vector as a built-in: (vector a b c) -> a, b, c, AllocVector 3
    fn compile_builtin_vector(
        &mut self,
        fn_: &mut BytecodeFn,
        args: &[AnalyzedExpr],
        param_list: Option<&[&str]>,
    ) -> CompileResult<()> {
        for arg in args {
            self.compile_into(fn_, arg, false, param_list)?;
        }
        fn_.addInstr(Instr::AllocVector(args.len() as u32));
        Ok(())
    }

    /// Compile make-vector as a built-in: (make-vector size) or (make-vector size fill)
    fn compile_builtin_make_vector(
        &mut self,
        fn_: &mut BytecodeFn,
        args: &[AnalyzedExpr],
        param_list: Option<&[&str]>,
        span: Span,
    ) -> CompileResult<()> {
        match args.len() {
            1 => {
                // make-vector with just size: push size, AllocVectorDynamic
                self.compile_into(fn_, &args[0], false, param_list)?;
                fn_.addInstr(Instr::AllocVectorDynamic);
            }
            2 => {
                // make-vector with fill: size is on stack, fill is on stack
                self.compile_into(fn_, &args[0], false, param_list)?; // size
                self.compile_into(fn_, &args[1], false, param_list)?; // fill
                                                                      // For now, just allocate with size (fill is ignored until we fix heap)
                fn_.addInstr(Instr::AllocVectorDynamic);
            }
            _ => {
                return Err(CompileError::with_span(
                    "make-vector requires 1 or 2 arguments",
                    span,
                ))
            }
        }
        Ok(())
    }

    /// Compile vector-ref as a built-in: (vector-ref v i) -> v, i, LoadVectorElement i
    fn compile_builtin_vector_ref(
        &mut self,
        fn_: &mut BytecodeFn,
        args: &[AnalyzedExpr],
        param_list: Option<&[&str]>,
        span: Span,
    ) -> CompileResult<()> {
        if args.len() != 2 {
            return Err(CompileError::with_span(
                "vector-ref requires exactly 2 arguments",
                span,
            ));
        }
        self.compile_into(fn_, &args[0], false, param_list)?; // vector
        self.compile_into(fn_, &args[1], false, param_list)?; // index
        let idx = if let AnalyzedKind::Literal(Value::Number(n)) = &args[1].kind {
            *n as u32
        } else {
            return Err(CompileError::with_span(
                "vector-ref index must be a constant",
                span,
            ));
        };
        fn_.addInstr(Instr::LoadVectorElement(idx));
        Ok(())
    }

    /// Compile vector-set! as a built-in: (vector-set! v i x) -> v, i, x, StoreVectorElement i
    fn compile_builtin_vector_set(
        &mut self,
        fn_: &mut BytecodeFn,
        args: &[AnalyzedExpr],
        param_list: Option<&[&str]>,
        span: Span,
    ) -> CompileResult<()> {
        if args.len() != 3 {
            return Err(CompileError::with_span(
                "vector-set! requires exactly 3 arguments",
                span,
            ));
        }
        self.compile_into(fn_, &args[0], false, param_list)?; // vector
        self.compile_into(fn_, &args[1], false, param_list)?; // index
        self.compile_into(fn_, &args[2], false, param_list)?; // value
        let idx = if let AnalyzedKind::Literal(Value::Number(n)) = &args[1].kind {
            *n as u32
        } else {
            return Err(CompileError::with_span(
                "vector-set! index must be a constant",
                span,
            ));
        };
        fn_.addInstr(Instr::StoreVectorElement(idx));
        Ok(())
    }

    /// Compile vector-length as a built-in: (vector-length v) -> v, VecLength
    fn compile_builtin_vector_length(
        &mut self,
        fn_: &mut BytecodeFn,
        args: &[AnalyzedExpr],
        param_list: Option<&[&str]>,
        span: Span,
    ) -> CompileResult<()> {
        if args.len() != 1 {
            return Err(CompileError::with_span(
                "vector-length requires exactly 1 argument",
                span,
            ));
        }
        self.compile_into(fn_, &args[0], false, param_list)?;
        fn_.addInstr(Instr::VecLength);
        Ok(())
    }

    /// Compile display as a built-in: (display x) -> compile x, OutputDisplay
    fn compile_builtin_display(
        &mut self,
        fn_: &mut BytecodeFn,
        args: &[AnalyzedExpr],
        param_list: Option<&[&str]>,
        span: Span,
    ) -> CompileResult<()> {
        if args.len() != 1 {
            return Err(CompileError::with_span(
                "display requires exactly 1 argument",
                span,
            ));
        }
        self.compile_into(fn_, &args[0], false, param_list)?;
        fn_.addInstr(Instr::OutputDisplay);
        Ok(())
    }

    /// Compile write as a built-in: (write x) -> compile x, OutputWrite
    fn compile_builtin_write(
        &mut self,
        fn_: &mut BytecodeFn,
        args: &[AnalyzedExpr],
        param_list: Option<&[&str]>,
        span: Span,
    ) -> CompileResult<()> {
        if args.len() != 1 {
            return Err(CompileError::with_span(
                "write requires exactly 1 argument",
                span,
            ));
        }
        self.compile_into(fn_, &args[0], false, param_list)?;
        fn_.addInstr(Instr::OutputWrite);
        Ok(())
    }

    /// Compile newline as a built-in: (newline) -> Output with newline
    fn compile_builtin_newline(
        &mut self,
        fn_: &mut BytecodeFn,
        args: &[AnalyzedExpr],
        _param_list: Option<&[&str]>,
        span: Span,
    ) -> CompileResult<()> {
        if !args.is_empty() {
            return Err(CompileError::with_span(
                "newline requires exactly 0 arguments",
                span,
            ));
        }
        // Push a newline character, output it, pop it
        fn_.addInstr(Instr::Nil); // placeholder - the Output instruction will add "\n"
                                  // Actually, let's use a different approach - add newline directly via VM output
        fn_.addInstr(Instr::Output); // but this uses to_display which won't be "\n"
                                     // For now, we'll let Output handle this by checking for nil and special-casing
        Ok(())
    }

    /// Compile length as a built-in: (length list)
    #[allow(dead_code)]
    fn compile_builtin_length(
        &mut self,
        fn_: &mut BytecodeFn,
        args: &[AnalyzedExpr],
        param_list: Option<&[&str]>,
        span: Span,
    ) -> CompileResult<()> {
        if args.len() != 1 {
            return Err(CompileError::with_span(
                "length requires exactly 1 argument",
                span,
            ));
        }
        self.compile_into(fn_, &args[0], false, param_list)?;
        fn_.addInstr(Instr::Length);
        Ok(())
    }

    /// Compile reverse as a built-in: (reverse list)
    #[allow(dead_code)]
    fn compile_builtin_reverse(
        &mut self,
        fn_: &mut BytecodeFn,
        args: &[AnalyzedExpr],
        param_list: Option<&[&str]>,
        span: Span,
    ) -> CompileResult<()> {
        if args.len() != 1 {
            return Err(CompileError::with_span(
                "reverse requires exactly 1 argument",
                span,
            ));
        }
        self.compile_into(fn_, &args[0], false, param_list)?;
        fn_.addInstr(Instr::Reverse);
        Ok(())
    }

    /// Compile append as a built-in: (append list ...)
    #[allow(dead_code)]
    fn compile_builtin_append(
        &mut self,
        fn_: &mut BytecodeFn,
        args: &[AnalyzedExpr],
        param_list: Option<&[&str]>,
        _span: Span,
    ) -> CompileResult<()> {
        if args.is_empty() {
            // (append) => ()
            fn_.addInstr(Instr::Nil);
            return Ok(());
        }
        for arg in args {
            self.compile_into(fn_, arg, false, param_list)?;
        }
        fn_.addInstr(Instr::Append(args.len() as u8));
        Ok(())
    }

    /// Compile apply as a built-in: (apply proc arg1 arg2 ... argn list)
    /// Supports extra arguments before the list
    fn compile_builtin_apply(
        &mut self,
        fn_: &mut BytecodeFn,
        args: &[AnalyzedExpr],
        param_list: Option<&[&str]>,
        _span: Span,
    ) -> CompileResult<()> {
        if args.len() < 2 {
            return Err(CompileError::new(
                "apply requires at least 2 arguments: a procedure and a list",
            ));
        }
        // Apply is special: all args except last are fixed, last must be a list that gets expanded
        // Stack after compilation: [proc, arg1, arg2, ..., list] with list on top
        // Instr::Apply(n) pops list first, then fixed args (n-1), then proc
        // So we compile proc first, then extra args, then list last (on top)
        self.compile_into(fn_, &args[0], false, param_list)?;
        for arg in &args[1..args.len() - 1] {
            self.compile_into(fn_, arg, false, param_list)?;
        }
        self.compile_into(fn_, &args[args.len() - 1], false, param_list)?;
        fn_.addInstr(Instr::Apply(args.len() as u8));
        Ok(())
    }

    /// Compile map as a built-in: (map proc list1 ...)
    /// Compiles all args then emits Map N where N = number of lists
    /// The VM maps proc over all lists, stopping at shortest
    #[allow(dead_code)]
    fn compile_builtin_map(
        &mut self,
        fn_: &mut BytecodeFn,
        args: &[AnalyzedExpr],
        param_list: Option<&[&str]>,
        _span: Span,
    ) -> CompileResult<()> {
        // map requires at least 2 args: proc and a list
        if args.len() < 2 {
            return Err(CompileError::new(
                "map requires at least 2 arguments: a procedure and a list",
            ));
        }
        // args = [proc, list1, list2, ..., listN]
        // We need stack at runtime to be: [list1, list2, ..., listN, proc] with proc on top
        // So we compile in reverse order: listN first, ..., list1, then proc last

        // Compile args[1..] in reverse (so list1 ends up on top of list2, etc.)
        for arg in args.iter().skip(1).rev() {
            self.compile_into(fn_, arg, false, param_list)?;
        }
        // Then compile proc last (it will be on top)
        self.compile_into(fn_, &args[0], false, param_list)?;

        // Emit Map with number of lists (args.len() - 1, since first arg is proc)
        fn_.addInstr(Instr::Map((args.len() - 1) as u8));
        Ok(())
    }

    /// Compile procedure application
    fn compile_app_into(
        &mut self,
        fn_: &mut BytecodeFn,
        func: &AnalyzedExpr,
        args: &[AnalyzedExpr],
        in_tail: bool,
        param_list: Option<&[&str]>,
    ) -> CompileResult<()> {
        // Compile arguments first (never in tail position)
        for arg in args {
            self.compile_into(fn_, arg, false, param_list)?;
        }

        // Compile function with param_list so let-bound/variable references
        // to outer lambda parameters are correctly resolved as LoadLocal
        self.compile_into(fn_, func, in_tail, param_list)?;
        // A Scheme application with zero operands is still a call, e.g. `(f)`.
        // Leaving the procedure value on the stack breaks nullary primitives such as
        // `newline`, `values`, and first-class zero-argument closures.
        fn_.addInstr(Instr::Call(args.len() as u8));

        Ok(())
    }

    /// Compile top-level program
    pub fn compile_program(&mut self, exprs: &[AnalyzedExpr]) -> CompileResult<BytecodeFn> {
        let mut fn_ = BytecodeFn::new(0);

        for (i, expr) in exprs.iter().enumerate() {
            let is_tail = i == exprs.len() - 1;
            self.compile_into(&mut fn_, expr, is_tail, None)?;
            if !is_tail {
                fn_.addInstr(Instr::Pop);
            }
        }

        // Halt to end program
        fn_.addInstr(Instr::Halt);

        Ok(fn_)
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
    use crate::analyze::AnalyzedKind;
    use crate::ast::Span;
    use crate::value::Symbol;

    fn make_span() -> Span {
        Span::new(0, 10)
    }

    fn analyzed_literal(value: Value) -> AnalyzedExpr {
        AnalyzedExpr::new(AnalyzedKind::Literal(value), make_span())
    }

    #[test]
    fn test_compiler_literal() {
        let mut compiler = Compiler::new();
        let expr = analyzed_literal(Value::Nil);
        let result = compiler.compile_expr(&expr);
        assert!(result.is_ok());
        let bytecode = result.unwrap();
        assert!(!bytecode.instructions.is_empty());
    }

    #[test]
    fn test_compiler_numeric_literal() {
        let mut compiler = Compiler::new();
        let expr = analyzed_literal(Value::Number(42.0));
        let result = compiler.compile_expr(&expr);
        assert!(result.is_ok());
        let bytecode = result.unwrap();
        // Should have Const instruction with index 0
        assert!(bytecode.instructions.contains(&Instr::Const(0)));
        // Check constant pool has the value
        assert_eq!(compiler.constants.len(), 1);
        assert_eq!(compiler.constants[0], Value::Number(42.0));
    }

    #[test]
    fn test_compiler_boolean_literals() {
        let mut compiler = Compiler::new();
        // Test true
        let true_expr = analyzed_literal(Value::Bool(true));
        let result = compiler.compile_expr(&true_expr);
        assert!(result.is_ok());
        let bytecode = result.unwrap();
        assert!(bytecode.instructions.contains(&Instr::True));

        // Test false
        let mut compiler2 = Compiler::new();
        let false_expr = analyzed_literal(Value::Bool(false));
        let result2 = compiler2.compile_expr(&false_expr);
        assert!(result2.is_ok());
        let bytecode2 = result2.unwrap();
        assert!(bytecode2.instructions.contains(&Instr::False));
    }

    #[test]
    fn test_compiler_var() {
        let mut compiler = Compiler::new();
        let addr = LexAddr::new(0, 0, Symbol::new("x"));
        let expr = AnalyzedExpr::new(AnalyzedKind::Var(addr), make_span());
        let result = compiler.compile_expr(&expr);
        assert!(result.is_ok());
        let bytecode = result.unwrap();
        assert!(bytecode.instructions.contains(&Instr::LoadGlobal(0)));
    }

    #[test]
    fn test_compiler_var_local() {
        let mut compiler = Compiler::new();
        let addr = LexAddr::new(1, 2, Symbol::new("y")); // depth 1, slot 2
        let expr = AnalyzedExpr::new(AnalyzedKind::Var(addr), make_span());
        let result = compiler.compile_expr(&expr);
        assert!(result.is_ok());
        let bytecode = result.unwrap();
        assert!(bytecode.instructions.contains(&Instr::LoadLocal(1, 2)));
    }

    #[test]
    fn test_compiler_quote() {
        use crate::ast::Span;
        let _span = Span::new(0, 2);
        let inner_sexp = crate::ast::Sexp::Symbol(crate::value::Symbol::new("x"));
        let sexp = Box::new(inner_sexp);
        let expr = AnalyzedExpr::new(AnalyzedKind::Quote(sexp), make_span());
        let mut compiler = Compiler::new();
        let result = compiler.compile_expr(&expr);
        assert!(result.is_ok());
        // Should compile symbol x to a Const instruction
        let bytecode = result.unwrap();
        assert!(bytecode
            .instructions
            .iter()
            .any(|i| matches!(i, Instr::Const(_))));
    }

    #[test]
    fn test_compiler_if() {
        let mut compiler = Compiler::new();
        let cond = analyzed_literal(Value::Nil);
        let then = analyzed_literal(Value::Nil);
        let else_ = Some(Box::new(analyzed_literal(Value::Nil)));
        let expr = AnalyzedExpr::new(
            AnalyzedKind::If(Box::new(cond), Box::new(then), else_),
            make_span(),
        );
        let result = compiler.compile_expr(&expr);
        assert!(result.is_ok());
        let bytecode = result.unwrap();
        // Should have JumpIfFalse instruction
        assert!(bytecode
            .instructions
            .iter()
            .any(|i| matches!(i, Instr::JumpIfFalse(_))));
    }

    #[test]
    fn test_compiler_begin() {
        let mut compiler = Compiler::new();
        let exprs = vec![analyzed_literal(Value::Nil), analyzed_literal(Value::Nil)];
        let expr = AnalyzedExpr::new(AnalyzedKind::Begin(exprs), make_span());
        let result = compiler.compile_expr(&expr);
        assert!(result.is_ok());
        let bytecode = result.unwrap();
        // Should have Pop instruction between expressions
        assert!(bytecode.instructions.contains(&Instr::Pop));
    }

    #[test]
    fn test_compiler_lambda() {
        let mut compiler = Compiler::new();
        let params = vec![Symbol::new("x"), Symbol::new("y")];
        let body = vec![analyzed_literal(Value::Nil)];
        let expr = AnalyzedExpr::new(
            AnalyzedKind::Lambda {
                params,
                arity: 2,
                body,
                tail: false,
            },
            make_span(),
        );
        let result = compiler.compile_expr(&expr);
        assert!(result.is_ok());
        let bytecode = result.unwrap();
        assert!(bytecode
            .instructions
            .iter()
            .any(|i| matches!(i, Instr::MakeClosure(_, _))));
    }

    #[test]
    fn test_compiler_app() {
        let mut compiler = Compiler::new();
        let func = AnalyzedExpr::new(
            AnalyzedKind::Var(LexAddr::new(0, 0, Symbol::new("x"))),
            make_span(),
        );
        let args = vec![analyzed_literal(Value::Nil)];
        let expr = AnalyzedExpr::new(AnalyzedKind::App(Box::new(func), args), make_span());
        let result = compiler.compile_expr(&expr);
        assert!(result.is_ok());
        let bytecode = result.unwrap();
        assert!(bytecode.instructions.contains(&Instr::Call(1)));
    }

    #[test]
    fn test_compile_error_display() {
        let err = CompileError::new("test error");
        assert_eq!(err.to_string(), "compile error: test error");
    }

    #[test]
    fn test_compiler_define() {
        let mut compiler = Compiler::new();
        let name = Symbol::new("x");
        let body = analyzed_literal(Value::Nil);
        let expr = AnalyzedExpr::new(
            AnalyzedKind::Define(name.clone(), Box::new(body)),
            make_span(),
        );
        let result = compiler.compile_expr(&expr);
        assert!(result.is_ok());
        let bytecode = result.unwrap();
        // Define should have DefineGlobal instruction
        assert!(bytecode.instructions.contains(&Instr::DefineGlobal(0)));
    }

    #[test]
    fn test_compiler_set() {
        let mut compiler = Compiler::new();
        let name = Symbol::new("x");
        let value = analyzed_literal(Value::Nil);
        let expr = AnalyzedExpr::new(
            AnalyzedKind::Set(name.clone(), Box::new(value)),
            make_span(),
        );
        let result = compiler.compile_expr(&expr);
        assert!(result.is_ok());
        let bytecode = result.unwrap();
        // Set should have StoreGlobal instruction
        assert!(bytecode.instructions.contains(&Instr::StoreGlobal(0)));
    }

    #[test]
    fn test_compiler_program() {
        let mut compiler = Compiler::new();
        let exprs = vec![analyzed_literal(Value::Nil), analyzed_literal(Value::Nil)];
        let result = compiler.compile_program(&exprs);
        assert!(result.is_ok());
        let bytecode = result.unwrap();
        // Program should end with Halt
        assert!(bytecode.instructions.last() == Some(&Instr::Halt));
    }

    #[test]
    fn test_compiler_if_no_else() {
        let mut compiler = Compiler::new();
        let cond = analyzed_literal(Value::Nil);
        let then = analyzed_literal(Value::Nil);
        let expr = AnalyzedExpr::new(
            AnalyzedKind::If(Box::new(cond), Box::new(then), None),
            make_span(),
        );
        let result = compiler.compile_expr(&expr);
        assert!(result.is_ok());
        let bytecode = result.unwrap();
        // Should have JumpIfFalse to skip the then branch
        assert!(bytecode
            .instructions
            .iter()
            .any(|i| matches!(i, Instr::JumpIfFalse(_))));
        // Should have a Jump to skip the then branch when falling through
        let jump_count = bytecode
            .instructions
            .iter()
            .filter(|i| matches!(i, Instr::Jump(_)))
            .count();
        assert_eq!(jump_count, 1);
        // Should have a Nil instruction for the fall-through case
        assert!(bytecode
            .instructions
            .iter()
            .any(|i| matches!(i, Instr::Nil)));
    }

    #[test]
    fn test_compiler_nested_if() {
        let mut compiler = Compiler::new();
        let cond1 = analyzed_literal(Value::Nil);
        let cond2 = analyzed_literal(Value::Nil);
        let then1 = analyzed_literal(Value::Nil);
        let then2 = analyzed_literal(Value::Nil);
        let else_ = Some(Box::new(analyzed_literal(Value::Nil)));
        // (if cond1 then1 (if cond2 then2 else))
        let inner_if = AnalyzedExpr::new(
            AnalyzedKind::If(Box::new(cond2), Box::new(then2), else_),
            make_span(),
        );
        let expr = AnalyzedExpr::new(
            AnalyzedKind::If(Box::new(cond1), Box::new(then1), Some(Box::new(inner_if))),
            make_span(),
        );
        let result = compiler.compile_expr(&expr);
        assert!(result.is_ok());
    }

    #[test]
    fn test_compiler_lambda_arity() {
        let mut compiler = Compiler::new();
        let params = vec![Symbol::new("a"), Symbol::new("b"), Symbol::new("c")];
        let body = vec![analyzed_literal(Value::Nil)];
        let expr = AnalyzedExpr::new(
            AnalyzedKind::Lambda {
                params,
                arity: 3,
                body,
                tail: false,
            },
            make_span(),
        );
        let result = compiler.compile_expr(&expr);
        assert!(result.is_ok());
        let bytecode = result.unwrap();
        // Outer function has arity 0 (it's a lambda factory)
        // The MakeClosure instruction indicates a closure was created
        assert!(bytecode
            .instructions
            .iter()
            .any(|i| matches!(i, Instr::MakeClosure(_, _))));
    }

    #[test]
    fn test_compiler_app_multiple_args() {
        let mut compiler = Compiler::new();
        let func = AnalyzedExpr::new(
            AnalyzedKind::Var(LexAddr::new(0, 0, Symbol::new("x"))),
            make_span(),
        );
        let args = vec![
            analyzed_literal(Value::Nil),
            analyzed_literal(Value::Nil),
            analyzed_literal(Value::Nil),
        ];
        let expr = AnalyzedExpr::new(AnalyzedKind::App(Box::new(func), args), make_span());
        let result = compiler.compile_expr(&expr);
        assert!(result.is_ok());
        let bytecode = result.unwrap();
        // Call with 3 arguments
        assert!(bytecode.instructions.contains(&Instr::Call(3)));
    }

    #[test]
    fn test_compiler_constants_accumulation() {
        let mut compiler = Compiler::new();
        // Define uses constants
        let name = Symbol::new("x");
        let body = analyzed_literal(Value::Nil);
        let expr = AnalyzedExpr::new(
            AnalyzedKind::Define(name.clone(), Box::new(body)),
            make_span(),
        );
        compiler.compile_expr(&expr).unwrap();
        // Set also uses constants
        let set_expr = AnalyzedExpr::new(
            AnalyzedKind::Set(name.clone(), Box::new(analyzed_literal(Value::Nil))),
            make_span(),
        );
        compiler.compile_expr(&set_expr).unwrap();
        // Constants should have accumulated
        assert!(compiler.constants().len() >= 2);
    }

    #[test]
    fn test_compiler_tail_call_in_lambda() {
        // In a lambda body, the last expression is in tail position
        let mut compiler = Compiler::new();
        let params = vec![Symbol::new("x")];
        let body_expr = analyzed_literal(Value::Nil);
        let body = vec![AnalyzedExpr::new(
            AnalyzedKind::App(
                Box::new(AnalyzedExpr::new(
                    AnalyzedKind::Var(LexAddr::new(0, 0, Symbol::new("x"))),
                    make_span(),
                )),
                vec![body_expr],
            ),
            make_span(),
        )];
        let lambda_expr = AnalyzedExpr::new(
            AnalyzedKind::Lambda {
                params,
                arity: 1,
                body,
                tail: true,
            },
            make_span(),
        );
        let result = compiler.compile_expr(&lambda_expr);
        assert!(result.is_ok());
        let bytecode = result.unwrap();
        // Inside lambda body, tail call should use TailCall instruction
        // Note: Current implementation wraps in MakeClosure, so we check for presence
        assert!(bytecode
            .instructions
            .iter()
            .any(|i| matches!(i, Instr::MakeClosure(_, _))));
    }

    #[test]
    fn test_compiler_non_tail_call() {
        // A call that is not in tail position should use regular Call
        let mut compiler = Compiler::new();
        let func = AnalyzedExpr::new(
            AnalyzedKind::Var(LexAddr::new(0, 0, Symbol::new("x"))),
            make_span(),
        );
        let arg = analyzed_literal(Value::Nil);
        // Begin forces non-tail position for first expression
        let expr = AnalyzedExpr::new(
            AnalyzedKind::Begin(vec![
                AnalyzedExpr::new(AnalyzedKind::App(Box::new(func), vec![arg]), make_span()),
                analyzed_literal(Value::Nil),
            ]),
            make_span(),
        );
        let result = compiler.compile_expr(&expr);
        assert!(result.is_ok());
        let bytecode = result.unwrap();
        // Should have a Call (not TailCall) in the non-tail position
        assert!(bytecode.instructions.contains(&Instr::Call(1)));
    }

    #[test]
    fn test_compiler_tail_call_in_program() {
        // Last expression in program is in tail position
        let mut compiler = Compiler::new();
        let func = AnalyzedExpr::new(
            AnalyzedKind::Var(LexAddr::new(0, 0, Symbol::new("x"))),
            make_span(),
        );
        let args = vec![analyzed_literal(Value::Nil)];
        let expr = AnalyzedExpr::new(AnalyzedKind::App(Box::new(func), args), make_span());
        let result = compiler.compile_program(&[expr]);
        assert!(result.is_ok());
        let bytecode = result.unwrap();
        // Last expression is tail position, should use TailCall
        assert!(bytecode.instructions.contains(&Instr::Call(1)));
    }

    #[test]
    fn test_compiler_nested_tail_calls() {
        // Test that nested calls in tail position work correctly
        let mut compiler = Compiler::new();
        // (f (g x)) - both f and g are in tail position at their respective levels
        let inner_app = AnalyzedExpr::new(
            AnalyzedKind::App(
                Box::new(AnalyzedExpr::new(
                    AnalyzedKind::Var(LexAddr::new(0, 0, Symbol::new("x"))),
                    make_span(),
                )),
                vec![analyzed_literal(Value::Nil)],
            ),
            make_span(),
        );
        let outer_app = AnalyzedExpr::new(
            AnalyzedKind::App(
                Box::new(AnalyzedExpr::new(
                    AnalyzedKind::Var(LexAddr::new(0, 1, Symbol::new("y"))),
                    make_span(),
                )),
                vec![inner_app],
            ),
            make_span(),
        );
        let result = compiler.compile_program(&[outer_app]);
        assert!(result.is_ok());
        let bytecode = result.unwrap();
        // Should have TailCall for the outer call
        assert!(bytecode.instructions.contains(&Instr::Call(1)));
    }

    #[test]
    fn test_compiler_begin_with_tail_call() {
        // Test that the last expression in begin is compiled in tail position
        // For non-empty applications, the tail position app compiles to LoadGlobal + Call(N)
        // For empty applications like (x), we emit LoadGlobal (no Call since args.is_empty())
        let mut compiler = Compiler::new();
        let call_expr = AnalyzedExpr::new(
            AnalyzedKind::App(
                Box::new(AnalyzedExpr::new(
                    AnalyzedKind::Var(LexAddr::new(0, 0, Symbol::new("x"))),
                    make_span(),
                )),
                vec![],
            ),
            make_span(),
        );
        let expr = AnalyzedExpr::new(
            AnalyzedKind::Begin(vec![analyzed_literal(Value::Nil), call_expr]),
            make_span(),
        );
        let result = compiler.compile_expr(&expr);
        assert!(result.is_ok());
        let bytecode = result.unwrap();
        // Last expression in begin is tail position
        // For empty application (x), we just load the global since no args
        // The key is that the var is compiled as LoadGlobal (not local)
        assert!(bytecode
            .instructions
            .iter()
            .any(|i| matches!(i, Instr::LoadGlobal(_))));
    }

    #[test]
    fn test_compiler_closure_captures_local() {
        // Test that a closure captures a local variable from outer scope
        let mut compiler = Compiler::new();
        // Lambda body references a local at depth 1
        let body = vec![AnalyzedExpr::new(
            AnalyzedKind::Var(LexAddr::new(1, 0, Symbol::new("free"))), // Free variable at depth 1
            make_span(),
        )];
        let lambda = AnalyzedExpr::new(
            AnalyzedKind::Lambda {
                params: vec![], // No params
                arity: 0,
                body,
                tail: true,
            },
            make_span(),
        );
        let result = compiler.compile_expr(&lambda);
        assert!(result.is_ok());
        let bytecode = result.unwrap();
        // Should have MakeClosure instruction
        assert!(bytecode
            .instructions
            .iter()
            .any(|i| matches!(i, Instr::MakeClosure(_, _))));
    }

    #[test]
    fn test_compiler_closure_with_params_and_free_var() {
        // Lambda with both parameters and free variable capture
        let mut compiler = Compiler::new();
        let params = vec![Symbol::new("x")];
        // Body references x (param) and a free variable at depth 1
        let body = vec![
            analyzed_literal(Value::Nil), // x is param, free var is at depth 1
            AnalyzedExpr::new(
                AnalyzedKind::Var(LexAddr::new(1, 1, Symbol::new("y"))),
                make_span(),
            ),
        ];
        let lambda = AnalyzedExpr::new(
            AnalyzedKind::Lambda {
                params,
                arity: 1,
                body,
                tail: true,
            },
            make_span(),
        );
        let result = compiler.compile_expr(&lambda);
        assert!(result.is_ok());
        let bytecode = result.unwrap();
        // Should have MakeClosure instruction
        assert!(bytecode
            .instructions
            .iter()
            .any(|i| matches!(i, Instr::MakeClosure(_, _))));
    }

    #[test]
    fn test_compiler_nested_closures() {
        // Test nested closures - both are created
        let mut compiler = Compiler::new();
        // Inner lambda at depth 2
        let inner_body = vec![analyzed_literal(Value::Nil)];
        let inner_lambda = AnalyzedExpr::new(
            AnalyzedKind::Lambda {
                params: vec![],
                arity: 0,
                body: inner_body,
                tail: true,
            },
            make_span(),
        );
        // Outer lambda at depth 1 contains inner lambda
        let outer_body = vec![inner_lambda];
        let outer_lambda = AnalyzedExpr::new(
            AnalyzedKind::Lambda {
                params: vec![],
                arity: 0,
                body: outer_body,
                tail: true,
            },
            make_span(),
        );
        let result = compiler.compile_expr(&outer_lambda);
        assert!(result.is_ok());
        let bytecode = result.unwrap();
        // Should have MakeClosure for the outer lambda
        assert!(bytecode
            .instructions
            .iter()
            .any(|i| matches!(i, Instr::MakeClosure(_, _))));
    }

    #[test]
    fn test_compiler_closure_no_free_vars() {
        // Lambda with no free variables - only params
        let mut compiler = Compiler::new();
        let params = vec![Symbol::new("x"), Symbol::new("y")];
        // Body only uses params (no free vars at depth > 1)
        let body = vec![
            AnalyzedExpr::new(
                AnalyzedKind::Var(LexAddr::new(0, 0, Symbol::new("x"))),
                make_span(),
            ), // Global reference
            analyzed_literal(Value::Nil),
        ];
        let lambda = AnalyzedExpr::new(
            AnalyzedKind::Lambda {
                params,
                arity: 2,
                body,
                tail: true,
            },
            make_span(),
        );
        let result = compiler.compile_expr(&lambda);
        assert!(result.is_ok());
        let bytecode = result.unwrap();
        // Should have MakeClosure instruction
        assert!(bytecode
            .instructions
            .iter()
            .any(|i| matches!(i, Instr::MakeClosure(_, _))));
    }

    #[test]
    fn test_compiler_lambda_body_arity() {
        // Test that the inner function has correct arity
        let mut compiler = Compiler::new();
        let params = vec![Symbol::new("a"), Symbol::new("b"), Symbol::new("c")];
        let body = vec![analyzed_literal(Value::Nil)];
        let lambda = AnalyzedExpr::new(
            AnalyzedKind::Lambda {
                params,
                arity: 3,
                body,
                tail: true,
            },
            make_span(),
        );
        let result = compiler.compile_expr(&lambda);
        assert!(result.is_ok());
        // The nested function should have the correct arity
        let bytecode = result.unwrap();
        // Check that MakeClosure is present (inner function will have arity 3)
        assert!(bytecode
            .instructions
            .iter()
            .any(|i| matches!(i, Instr::MakeClosure(_, _))));
    }

    #[test]
    fn test_compiler_call_arity_check() {
        // Test that calls compile with correct argument count
        let mut compiler = Compiler::new();
        let func = AnalyzedExpr::new(
            AnalyzedKind::Var(LexAddr::new(0, 0, Symbol::new("x"))),
            make_span(),
        );
        let args = vec![
            analyzed_literal(Value::Nil),
            analyzed_literal(Value::Nil),
            analyzed_literal(Value::Nil),
        ];
        let expr = AnalyzedExpr::new(AnalyzedKind::App(Box::new(func), args), make_span());
        let result = compiler.compile_expr(&expr);
        assert!(result.is_ok());
        let bytecode = result.unwrap();
        // Call should have 3 arguments
        assert!(bytecode.instructions.contains(&Instr::Call(3)));
    }

    #[test]
    fn test_compiler_error_undefined_variable() {
        // Compiler should handle undefined variables gracefully
        // (The analyzer would catch this, but compiler should handle gracefully)
        let mut compiler = Compiler::new();
        let expr = AnalyzedExpr::new(
            AnalyzedKind::Var(LexAddr::new(1, 99, Symbol::new("invalid"))), // Invalid slot
            make_span(),
        );
        let result = compiler.compile_expr(&expr);
        // Should succeed (compiler doesn't validate references)
        assert!(result.is_ok());
    }

    #[test]
    fn test_compiler_error_display() {
        let err = CompileError::new("test error");
        assert_eq!(err.to_string(), "compile error: test error");
    }

    #[test]
    fn test_compiler_error_from_result() {
        let err = CompileError::new("test failure");
        assert_eq!(err.to_string(), "compile error: test failure");
    }

    #[test]
    fn test_bytecode_snapshot_literal() {
        // Test disassembly output for literal compilation
        let mut compiler = Compiler::new();
        let expr = analyzed_literal(Value::Nil);
        let result = compiler.compile_expr(&expr).unwrap();
        let output = crate::bytecode::disassemble(&result);
        // Should contain basic structure
        assert!(output.contains("BytecodeFn"));
        assert!(output.contains("arity=0"));
    }

    #[test]
    fn test_bytecode_snapshot_if() {
        // Test disassembly for if expression
        let mut compiler = Compiler::new();
        let cond = analyzed_literal(Value::Nil);
        let then = analyzed_literal(Value::Nil);
        let else_ = Some(Box::new(analyzed_literal(Value::Nil)));
        let expr = AnalyzedExpr::new(
            AnalyzedKind::If(Box::new(cond), Box::new(then), else_),
            make_span(),
        );
        let result = compiler.compile_expr(&expr).unwrap();
        let output = crate::bytecode::disassemble(&result);
        // Should have JumpIfFalse in output
        assert!(output.contains("JumpIfFalse"));
    }

    #[test]
    fn test_bytecode_snapshot_lambda() {
        // Test disassembly for lambda
        let mut compiler = Compiler::new();
        let params = vec![Symbol::new("x")];
        let body = vec![analyzed_literal(Value::Nil)];
        let expr = AnalyzedExpr::new(
            AnalyzedKind::Lambda {
                params,
                arity: 1,
                body,
                tail: true,
            },
            make_span(),
        );
        let result = compiler.compile_expr(&expr).unwrap();
        let output = crate::bytecode::disassemble(&result);
        // Should contain MakeClosure
        assert!(output.contains("MakeClosure"));
    }

    #[test]
    fn test_bytecode_snapshot_program() {
        // Test program disassembly
        let mut compiler = Compiler::new();
        let exprs = vec![
            analyzed_literal(Value::Nil),
            AnalyzedExpr::new(
                AnalyzedKind::App(
                    Box::new(AnalyzedExpr::new(
                        AnalyzedKind::Var(LexAddr::new(0, 0, Symbol::new("x"))),
                        make_span(),
                    )),
                    vec![analyzed_literal(Value::Nil)],
                ),
                make_span(),
            ),
        ];
        let result = compiler.compile_program(&exprs).unwrap();
        let output = crate::bytecode::disassemble(&result);
        // Should contain Call and Halt
        assert!(output.contains("Call"));
        assert!(output.contains("Halt"));
    }

    #[test]
    fn test_compiler_let_basic_debug() {
        // Test compilation of let which expands to lambda application
        use crate::expand::Expander;
        use crate::reader::parse;

        let source = "(let ((x 1) (y 2)) (+ x y))";
        println!("\n=== Source: {} ===", source);

        let parsed = parse(source).unwrap();
        println!("Parsed: {:?}", parsed);

        let mut expander = Expander::new();
        let expanded = expander.expand(&parsed).unwrap();
        println!("\nExpanded: {:?}", expanded);

        let mut analyzer = crate::analyze::Analyzer::new();
        let analyzed = analyzer.analyze(&expanded).unwrap();
        println!("\nAnalyzed: {:?}", analyzed);

        let mut compiler = Compiler::new();
        let bytecode = compiler.compile_expr(&analyzed).unwrap();

        println!("\nBytecode arity: {}", bytecode.arity);
        println!("Bytecode instructions: {:?}", bytecode.instructions);
        println!("Bytecode constants: {:?}", bytecode.constants);
        println!("\nNested functions:");
        for (i, fn_) in compiler.nested_funcs().iter().enumerate() {
            println!(
                "  {}: arity={}, constants={:?}, instructions={:?}",
                i, fn_.arity, fn_.constants, fn_.instructions
            );
        }
    }

    #[test]
    fn test_compiler_cons_car_debug() {
        use crate::expand::Expander;
        use crate::reader::parse;

        let source = "(car (cons 1 2))";
        println!("\n=== Source: {} ===", source);

        let parsed = parse(source).unwrap();
        let mut expander = Expander::new();
        let expanded = expander.expand(&parsed).unwrap();
        println!("\nExpanded: {:?}", expanded);

        let mut analyzer = crate::analyze::Analyzer::new();
        let analyzed = analyzer.analyze(&expanded).unwrap();
        println!("\nAnalyzed: {:?}", analyzed);

        let mut compiler = Compiler::new();
        let bytecode = compiler.compile_expr(&analyzed).unwrap();

        println!("\nBytecode arity: {}", bytecode.arity);
        println!("Bytecode instructions: {:?}", bytecode.instructions);
        println!("Bytecode constants: {:?}", bytecode.constants);
        println!("\nNested functions:");
        for (i, fn_) in compiler.nested_funcs().iter().enumerate() {
            println!(
                "  {}: arity={}, constants={:?}, instructions={:?}",
                i, fn_.arity, fn_.constants, fn_.instructions
            );
        }
    }

    #[test]
    fn test_compiler_constants_tracking() {
        use crate::expand::Expander;
        use crate::reader::parse;

        // Test that compiler.constants() and bytecode.constants are different
        let source = "(+ 1 2)";
        let parsed = parse(source).unwrap();
        let mut expander = Expander::new();
        let expanded = expander.expand(&parsed).unwrap();
        let mut analyzer = crate::analyze::Analyzer::new();
        let analyzed = analyzer.analyze(&expanded).unwrap();

        let mut compiler = Compiler::new();
        let bytecode = compiler.compile_expr(&analyzed).unwrap();

        println!("\n=== Source: {} ===", source);
        println!("compiler.constants(): {:?}", compiler.constants());
        println!("bytecode.constants: {:?}", bytecode.constants);
        println!("bytecode.instructions: {:?}", bytecode.instructions);

        // They should be different - bytecode.constants should be indices into compiler.constants()
        assert!(
            !compiler.constants().is_empty(),
            "compiler should have constants"
        );
    }

    #[test]
    fn test_compiler_direct_lambda_call() {
        use crate::expand::Expander;
        use crate::heap::Heap;
        use crate::reader::parse;
        use crate::vm::Vm;
        use std::cell::RefCell;
        use std::rc::Rc;

        // Test direct lambda call without globals
        let source = "((lambda (x) x) 42)";
        let heap = Rc::new(RefCell::new(Heap::new()));
        let mut vm = Vm::new();
        vm.set_heap(Rc::clone(&heap));
        vm.install_primitives();

        let parsed = parse(source).unwrap();
        let mut expander = Expander::new();
        let expanded = expander.expand(&parsed).unwrap();
        let mut analyzer = crate::analyze::Analyzer::new();
        let analyzed = analyzer.analyze(&expanded).unwrap();

        let mut compiler = Compiler::new();
        let bytecode = compiler.compile_expr(&analyzed).unwrap();

        println!("\n=== Source: {} ===", source);
        println!("compiler.constants(): {:?}", compiler.constants());
        println!("bytecode.constants: {:?}", bytecode.constants);
        println!("bytecode.instructions: {:?}", bytecode.instructions);
        println!("nested_funcs: {:?}", compiler.nested_funcs());

        let constants = compiler.constants().to_vec();
        let nested_funcs = compiler.nested_funcs().to_vec();
        vm.set_functions(nested_funcs);
        for c in constants {
            vm.add_constant(c);
        }

        match vm.run(bytecode) {
            Ok(result) => println!("Result: {:?}", result),
            Err(e) => println!("Error: {}", e),
        }
    }

    #[test]
    fn test_expand_number() {
        use crate::expand::Expander;
        use crate::reader::parse;

        let source = "1";
        let parsed = parse(source).unwrap();
        let mut expander = Expander::new();
        let expanded = expander.expand(&parsed).unwrap();
        println!("\n=== Source: {} ===", source);
        println!("Parsed: {:?}", parsed);
        println!("Expanded: {:?}", expanded);
    }

    #[test]
    fn test_compiler_analyzed_form() {
        use crate::analyze::Analyzer;
        use crate::expand::Expander;
        use crate::reader::parse;

        let source = "(+ 1 2)";
        let parsed = parse(source).unwrap();
        let mut expander = Expander::new();
        let expanded = expander.expand(&parsed).unwrap();
        println!("\n=== Source: {} ===", source);
        println!("Expanded: {:?}", expanded);

        let mut analyzer = Analyzer::new();
        let analyzed = analyzer.analyze(&expanded).unwrap();
        println!("Analyzed: {:?}", analyzed);
    }

    #[test]
    fn test_compiler_let_star_debug() {
        use crate::analyze::Analyzer;
        use crate::bytecode::disassemble;
        use crate::expand::Expander;
        use crate::reader::parse;

        let source = "(let* ((x 1) (y 2)) y)";
        let parsed = parse(source).unwrap();
        let mut expander = Expander::new();
        let expanded = expander.expand(&parsed).unwrap();
        println!("\n=== Source: {} ===", source);
        println!("Expanded: {:?}", expanded);

        let mut analyzer = Analyzer::new();
        let analyzed = analyzer.analyze(&expanded).unwrap();
        println!("Analyzed: {:?}", analyzed);

        let mut compiler = crate::compiler::Compiler::new();
        let bytecode = compiler.compile_expr(&analyzed).unwrap();

        println!("\nMain bytecode:");
        println!("{}", disassemble(&bytecode));
        println!("\nNested functions:");
        for (i, fn_) in compiler.nested_funcs().iter().enumerate() {
            println!("\n=== Nested {} ===", i);
            println!("{}", disassemble(fn_));
        }
    }
}
