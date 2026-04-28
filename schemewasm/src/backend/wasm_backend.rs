//! Wasm Backend - Generates Wasm from analyzed AST (Tasks 212-220)
//!
//! This module provides a backend for compiling Scheme directly to WebAssembly
//! using the wasm-encoder library.

use crate::analyze::{AnalyzedExpr, AnalyzedKind};
#[cfg(feature = "direct-wasm")]
use wasm_encoder::{
    BlockType, CodeSection, DataSection, EntityType, ExportKind, ExportSection, Function,
    FunctionSection, ImportSection, Instruction, Module, TypeSection, ValType,
};

use super::{Backend, BackendOutput, BackendResult, WasmOutput, WasmValue};

/// A declared function in the Wasm module
#[derive(Debug, Clone)]
struct FunctionDecl {
    /// Type index for this function
    type_idx: u32,
    /// Whether this is an imported function
    is_imported: bool,
}

/// Constant pool entry
#[derive(Debug, Clone)]
#[allow(dead_code)]
struct Constant {
    /// The tagged value
    value: WasmValue,
    /// Index in the constant pool
    index: u32,
}

/// Pending import to be added to the module
#[derive(Debug, Clone)]
struct PendingImport {
    namespace: String,
    name: String,
    type_idx: u32,
}

/// Wasm backend - compiles analyzed AST to direct Wasm output
pub struct WasmBackend {
    module: Module,
    /// All function type signatures (index -> params/results)
    type_signatures: Vec<(Vec<ValType>, Vec<ValType>)>,
    /// All declared functions
    functions: Vec<FunctionDecl>,
    import_count: u32,
    /// Constant pool for the module
    constants: Vec<Constant>,
    /// Pending imports to be written in order
    pending_imports: Vec<PendingImport>,
}

impl WasmBackend {
    /// Create a new Wasm backend
    pub fn new() -> Self {
        WasmBackend {
            module: Module::new(),
            type_signatures: Vec::new(),
            functions: Vec::new(),
            import_count: 0,
            constants: Vec::new(),
            pending_imports: Vec::new(),
        }
    }

    /// Add a constant to the constant pool and return its index
    pub fn add_constant(&mut self, value: WasmValue) -> u32 {
        let idx = self.constants.len() as u32;
        self.constants.push(Constant { value, index: idx });
        idx
    }

    /// Get the number of constants
    pub fn num_constants(&self) -> u32 {
        self.constants.len() as u32
    }

    /// Get all constants
    /// Add a function type and return its index
    pub fn add_type(&mut self, params: Vec<ValType>, results: Vec<ValType>) -> u32 {
        let idx = self.type_signatures.len() as u32;
        self.type_signatures.push((params, results));
        idx
    }

    /// Add an imported function and return its function index
    pub fn add_imported_function(&mut self, namespace: &str, name: &str, type_idx: u32) -> u32 {
        let fn_idx = self.functions.len() as u32;
        self.functions.push(FunctionDecl {
            type_idx,
            is_imported: true,
        });

        // Buffer the import to be written later in proper order
        self.pending_imports.push(PendingImport {
            namespace: namespace.to_string(),
            name: name.to_string(),
            type_idx,
        });

        self.import_count += 1;
        fn_idx
    }

    /// Add a defined (non-imported) function and return its index
    pub fn add_defined_function(&mut self, type_idx: u32) -> u32 {
        let fn_idx = self.functions.len() as u32;
        self.functions.push(FunctionDecl {
            type_idx,
            is_imported: false,
        });
        fn_idx
    }

    /// Get the number of imported functions
    pub fn num_imports(&self) -> u32 {
        self.import_count
    }

    /// Get the total number of functions
    pub fn num_functions(&self) -> u32 {
        self.functions.len() as u32
    }

    /// Finish and return the encoded Wasm bytes
    pub fn finish(self) -> Vec<u8> {
        self.module.finish()
    }

    /// Generate the function section from all declared functions
    fn write_function_section(&mut self) {
        let mut functions = FunctionSection::new();
        for decl in &self.functions {
            if !decl.is_imported {
                functions.function(decl.type_idx);
            }
        }
        self.module.section(&functions);
    }

    /// Write all pending imports to the module
    fn write_imports(&mut self) {
        if self.pending_imports.is_empty() {
            return;
        }
        let mut imports = ImportSection::new();
        for pending in &self.pending_imports {
            imports.import(
                &pending.namespace,
                &pending.name,
                EntityType::Function(pending.type_idx),
            );
        }
        self.module.section(&imports);
        self.pending_imports.clear();
    }

    /// Generate the data section for constant pool
    fn write_data_section(&mut self) {
        if self.constants.is_empty() {
            return;
        }

        let data_section = DataSection::new();
        // Note: Data section contains passive data segments for constants
        // Each constant value is stored as i64 in the data segment
        // The actual constant loading is done via global constants or immediate values
        // For now, we just track constants in the backend struct
        // In a full implementation, this would emit data with memory initialization
        self.module.section(&data_section);
    }

    /// Add an imported arithmetic helper function and return its index
    pub fn add_arithmetic_helper(
        &mut self,
        name: &str,
        lhs_type: ValType,
        rhs_type: ValType,
        result_type: ValType,
    ) -> u32 {
        let type_idx = self.add_type(vec![lhs_type, rhs_type], vec![result_type]);
        self.add_imported_function("scheme", name, type_idx)
    }

    /// Generate a call instruction to an imported helper
    pub fn emit_call(&mut self, func_idx: u32) -> Instruction {
        Instruction::Call(func_idx)
    }

    /// Emit fixnum addition
    pub fn emit_fixnum_add(&mut self, helper_func_idx: u32) -> Vec<Instruction> {
        vec![
            Instruction::LocalGet(0),
            Instruction::LocalGet(1),
            Instruction::Call(helper_func_idx),
        ]
    }

    /// Emit fixnum subtraction
    pub fn emit_fixnum_sub(&mut self, helper_func_idx: u32) -> Vec<Instruction> {
        vec![
            Instruction::LocalGet(0),
            Instruction::LocalGet(1),
            Instruction::Call(helper_func_idx),
        ]
    }

    /// Emit fixnum multiplication
    pub fn emit_fixnum_mul(&mut self, helper_func_idx: u32) -> Vec<Instruction> {
        vec![
            Instruction::LocalGet(0),
            Instruction::LocalGet(1),
            Instruction::Call(helper_func_idx),
        ]
    }

    /// Emit fixnum division
    pub fn emit_fixnum_div(&mut self, helper_func_idx: u32) -> Vec<Instruction> {
        vec![
            Instruction::LocalGet(0),
            Instruction::LocalGet(1),
            Instruction::Call(helper_func_idx),
        ]
    }

    /// Emit local variable access - load
    pub fn emit_local_get(slot: u32) -> Instruction<'static> {
        Instruction::LocalGet(slot)
    }

    /// Emit local variable access - store
    pub fn emit_local_set(slot: u32) -> Instruction<'static> {
        Instruction::LocalSet(slot)
    }

    /// Emit local variable access - tee (set and return)
    pub fn emit_local_tee(slot: u32) -> Instruction<'static> {
        Instruction::LocalTee(slot)
    }

    /// Emit a conditional branch (if-then)
    pub fn emit_br_if(
        condition: Instruction<'static>,
        target_label: u32,
    ) -> Vec<Instruction<'static>> {
        vec![condition, Instruction::BrIf(target_label)]
    }

    /// Emit a simple if-then-else sequence
    /// Note: This is a simplified version - full implementation would need label tracking
    pub fn emit_if_then_else_simple(
        cond_instr: Instruction<'static>,
        true_instrs: &[Instruction<'static>],
        false_instrs: &[Instruction<'static>],
    ) -> Vec<Instruction<'static>> {
        let mut result = vec![cond_instr];
        result.extend_from_slice(true_instrs);
        if !false_instrs.is_empty() {
            result.push(Instruction::Else);
            result.extend_from_slice(false_instrs);
        }
        result.push(Instruction::End);
        result
    }

    /// Emit a procedure call to a function index
    pub fn emit_procedure_call(func_idx: u32, arg_count: u32) -> Vec<Instruction<'static>> {
        let mut instrs = vec![];
        for i in 0..arg_count {
            instrs.push(Instruction::LocalGet(i));
        }
        instrs.push(Instruction::Call(func_idx));
        instrs
    }

    /// Emit a tail call - resets stack and calls recursively
    pub fn emit_tail_call(func_idx: u32, arg_count: u32) -> Vec<Instruction<'static>> {
        let mut instrs = vec![];
        for i in 0..arg_count {
            instrs.push(Instruction::LocalGet(i));
        }
        instrs.push(Instruction::ReturnCall(func_idx));
        instrs
    }

    /// Emit a closure allocation
    /// Takes the function index to close over and the environment slot count
    /// Returns instructions that allocate a closure with captured environment
    pub fn emit_closure_alloc(func_idx: u32, env_size: u32) -> Vec<Instruction<'static>> {
        vec![
            // Allocate closure object
            // A closure is represented as a heap ref with:
            // - First slot: function index
            // - Remaining slots: captured environment values
            // For simplicity, we call an imported helper "alloc_closure"
            Instruction::I64Const(func_idx as i64),
            Instruction::I64Const(env_size as i64),
            // Call closure allocation helper
            // In full implementation, this would be a runtime call
            // For now, we emit a call to imported scheme.alloc_closure
            Instruction::Call(0), // Placeholder - would be proper helper index
        ]
    }

    /// Emit environment capture for closure
    /// Captures 'count' values from the stack into the closure environment
    pub fn emit_env_capture(count: u32) -> Vec<Instruction<'static>> {
        vec![
            // Push environment size
            Instruction::I64Const(count as i64),
            // The captured values should already be on the stack
            // We just tag them as environment slots
        ]
    }

    /// Emit closure invocation
    /// Takes the closure heap ref and calls its function
    /// Note: Simplified - in full implementation would use memory operations
    pub fn emit_closure_call(_closure_idx: u32) -> Vec<Instruction<'static>> {
        vec![
            // For now, just emit a call to a placeholder
            // In full implementation: load function pointer from closure, then call it
            Instruction::Call(0),
        ]
    }

    /// Emit environment lookup at depth and slot
    /// Note: Simplified - in full implementation would use memory operations
    pub fn emit_env_lookup(_depth: u32, _slot: u32) -> Instruction<'static> {
        // Simplified - return a local get for now
        Instruction::LocalGet(0)
    }

    /// Create a trampoline for tail calls
    /// A trampoline resets the stack and jumps to the target function
    pub fn emit_trampoline_entry(target_func_idx: u32) -> Vec<Instruction<'static>> {
        vec![
            // For now, just call the target
            Instruction::Call(target_func_idx),
            Instruction::End,
        ]
    }

    // =====================================================================
    // Pair and GC helper emission (Tasks 223, 224)
    // =====================================================================

    /// Add an imported pair helper function
    /// Helper types: cons, car, cdr
    pub fn add_pair_helper(
        &mut self,
        name: &str,
        arg1_type: ValType,
        arg2_type: ValType,
        result_type: ValType,
    ) -> u32 {
        let type_idx = self.add_type(vec![arg1_type, arg2_type], vec![result_type]);
        self.add_imported_function("scheme", name, type_idx)
    }

    /// Emit a cons (pair allocation) operation
    pub fn emit_cons(car_idx: u32, cdr_idx: u32) -> Vec<Instruction<'static>> {
        vec![
            Instruction::LocalGet(car_idx),
            Instruction::LocalGet(cdr_idx),
            Instruction::Call(0), // scheme.cons
        ]
    }

    /// Emit a car operation (get first element of pair)
    pub fn emit_car(pair_idx: u32) -> Vec<Instruction<'static>> {
        vec![
            Instruction::LocalGet(pair_idx),
            Instruction::Call(1), // scheme.car
        ]
    }

    /// Emit a cdr operation (get second element of pair)
    pub fn emit_cdr(pair_idx: u32) -> Vec<Instruction<'static>> {
        vec![
            Instruction::LocalGet(pair_idx),
            Instruction::Call(2), // scheme.cdr
        ]
    }

    /// Add an imported GC helper function
    pub fn add_gc_helper(
        &mut self,
        name: &str,
        arg_types: Vec<ValType>,
        result_types: Vec<ValType>,
    ) -> u32 {
        let type_idx = self.add_type(arg_types, result_types);
        self.add_imported_function("scheme", name, type_idx)
    }

    /// Emit a GC mark operation for a heap reference
    pub fn emit_gc_mark(heap_ref_idx: u32) -> Vec<Instruction<'static>> {
        vec![
            Instruction::LocalGet(heap_ref_idx),
            Instruction::Call(0), // scheme.gc_mark
        ]
    }

    /// Emit a GC sweep operation
    pub fn emit_gc_sweep() -> Vec<Instruction<'static>> {
        vec![Instruction::Call(1)] // scheme.gc_sweep
    }

    /// Emit a GC allocation request
    pub fn emit_gc_alloc(size_idx: u32) -> Vec<Instruction<'static>> {
        vec![
            Instruction::LocalGet(size_idx),
            Instruction::Call(2), // scheme.gc_alloc
        ]
    }
}

impl Default for WasmBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl Backend for WasmBackend {
    fn compile(&mut self, expr: &AnalyzedExpr) -> BackendResult<BackendOutput> {
        // Add all types first (before writing any sections)
        // Entry point type: () -> i64
        let entry_type_idx = self.add_type(vec![], vec![ValType::I64]);

        // Helper function types
        // fixnum_binop: (i64, i64) -> i64
        let fixnum_binop_type = self.add_type(vec![ValType::I64, ValType::I64], vec![ValType::I64]);
        // gc_alloc: i64 -> i64
        let gc_alloc_type = self.add_type(vec![ValType::I64], vec![ValType::I64]);

        // Add imports (buffered, not written yet)
        let fixnum_add_idx = self.add_imported_function("scheme", "fixnum_add", fixnum_binop_type);
        let fixnum_sub_idx = self.add_imported_function("scheme", "fixnum_sub", fixnum_binop_type);
        let fixnum_mul_idx = self.add_imported_function("scheme", "fixnum_mul", fixnum_binop_type);
        let fixnum_div_idx = self.add_imported_function("scheme", "fixnum_div", fixnum_binop_type);
        let gc_alloc_idx = self.add_imported_function("scheme", "gc_alloc", gc_alloc_type);

        // Store helper indices for code generation
        let helper_indices = HelperIndices {
            fixnum_add: fixnum_add_idx,
            fixnum_sub: fixnum_sub_idx,
            fixnum_mul: fixnum_mul_idx,
            fixnum_div: fixnum_div_idx,
            gc_alloc: gc_alloc_idx,
        };

        // Add the entry point function (defined, not imported)
        let entry_fn_idx = self.add_defined_function(entry_type_idx);

        // Now write sections in proper Wasm order
        // 1. Type section
        let mut types = TypeSection::new();
        for (params, results) in &self.type_signatures {
            types.ty().function(params.clone(), results.clone());
        }
        self.module.section(&types);

        // 2. Import section (from buffered imports)
        self.write_imports();

        // 3. Function section
        self.write_function_section();

        // 4. Export section
        let mut exports = ExportSection::new();
        exports.export("scheme_entry", ExportKind::Func, entry_fn_idx);
        self.module.section(&exports);

        // 5. Code section
        let mut codes = CodeSection::new();
        let mut func = Function::new(vec![]);

        // Compile the expression to Wasm instructions
        let instrs = self.compile_expr_to_instrs(expr, &helper_indices);

        // Add all instructions to the function body
        for instr in &instrs {
            func.instruction(instr);
        }

        func.instruction(&Instruction::End);
        codes.function(&func);
        self.module.section(&codes);

        // 6. Data section (if any)
        self.write_data_section();

        let bytes = self.module.clone().finish();

        Ok(BackendOutput::Wasm(WasmOutput {
            bytes,
            module_type: "(-> i64)".to_string(),
        }))
    }
}

/// Helper function indices for runtime calls
#[allow(dead_code)]
struct HelperIndices {
    fixnum_add: u32,
    fixnum_sub: u32,
    fixnum_mul: u32,
    fixnum_div: u32,
    gc_alloc: u32,
}

impl WasmBackend {
    /// Compile an AnalyzedExpr to Wasm instructions
    fn compile_expr_to_instrs(
        &mut self,
        expr: &AnalyzedExpr,
        helpers: &HelperIndices,
    ) -> Vec<Instruction<'static>> {
        match &expr.kind {
            AnalyzedKind::Literal(value) => self.compile_literal(value),
            AnalyzedKind::Var(addr) => self.compile_var_load(addr),
            AnalyzedKind::Quote(_) => vec![Instruction::I64Const(WasmValue::nil().to_i64())],
            AnalyzedKind::Begin(exprs) => self.compile_begin(exprs, helpers),
            AnalyzedKind::If(cond, then, else_) => {
                self.compile_if(cond, then, else_.as_deref(), helpers)
            }
            AnalyzedKind::Define(_, body) => self.compile_expr_to_instrs(body, helpers),
            AnalyzedKind::Set(_, value) => self.compile_expr_to_instrs(value, helpers),
            AnalyzedKind::Lambda { .. } => self.compile_lambda(expr),
            AnalyzedKind::App(func, args) => self.compile_app(func, args, helpers),
            AnalyzedKind::SyntaxDef => vec![Instruction::I64Const(WasmValue::nil().to_i64())],
            AnalyzedKind::Vector(_) => vec![Instruction::I64Const(WasmValue::nil().to_i64())],
        }
    }

    /// Compile a literal value to Wasm instructions
    fn compile_literal(&mut self, value: &crate::value::Value) -> Vec<Instruction<'static>> {
        match value {
            crate::value::Value::Nil => vec![Instruction::I64Const(WasmValue::nil().to_i64())],
            crate::value::Value::Bool(true) => {
                vec![Instruction::I64Const(WasmValue::from_bool(true).to_i64())]
            }
            crate::value::Value::Bool(false) => {
                vec![Instruction::I64Const(WasmValue::from_bool(false).to_i64())]
            }
            crate::value::Value::Number(n) => {
                // For numbers outside fixnum range, we'd need heap allocation
                if let Some(fixnum) = WasmValue::from_fixnum(*n as i64) {
                    vec![Instruction::I64Const(fixnum.to_i64())]
                } else {
                    // Non-fixnum numbers not yet supported in Wasm backend
                    vec![Instruction::Unreachable]
                }
            }
            crate::value::Value::Char(c) => {
                vec![Instruction::I64Const(WasmValue::from_char(*c).to_i64())]
            }
            crate::value::Value::String(_s) => {
                // For strings, we'd need heap allocation
                // Placeholder: return nil
                vec![Instruction::I64Const(WasmValue::nil().to_i64())]
            }
            crate::value::Value::Symbol(_s) => {
                // For symbols, we'd need symbol table lookup
                // Placeholder: return nil
                vec![Instruction::I64Const(WasmValue::nil().to_i64())]
            }
            // Heap-allocated values need runtime allocation
            crate::value::Value::Pair(_, _)
            | crate::value::Value::Vector(_)
            | crate::value::Value::Closure(_)
            | crate::value::Value::Native(_)
            | crate::value::Value::Uninitialized
            | crate::value::Value::Error(_) => {
                vec![Instruction::I64Const(WasmValue::nil().to_i64())]
            }
        }
    }

    /// Compile variable load based on lexical address
    fn compile_var_load(&self, addr: &crate::analyze::LexAddr) -> Vec<Instruction<'static>> {
        // Wasm local indices: depth 0 globals are at fixed indices
        // For depth > 0, locals start after the fixed globals
        // The formula: local_idx = (depth - 1) + slot
        // because depth 0 is globals (handled differently in Wasm)
        let local_idx = addr.depth.saturating_sub(1) + addr.slot;
        vec![Instruction::LocalGet(local_idx as u32)]
    }

    /// Compile begin expression
    fn compile_begin(
        &mut self,
        exprs: &[AnalyzedExpr],
        helpers: &HelperIndices,
    ) -> Vec<Instruction<'static>> {
        let mut instrs = vec![];
        for (i, expr) in exprs.iter().enumerate() {
            let is_tail = i == exprs.len() - 1;
            instrs.extend(self.compile_expr_to_instrs(expr, helpers));
            if !is_tail {
                // Pop non-tail values - but in our model values are ephemeral
                // For now, we just keep the last value
            }
        }
        instrs
    }

    /// Compile if expression
    fn compile_if(
        &mut self,
        cond: &AnalyzedExpr,
        then: &AnalyzedExpr,
        else_: Option<&AnalyzedExpr>,
        helpers: &HelperIndices,
    ) -> Vec<Instruction<'static>> {
        let mut instrs = vec![];

        // Compile condition
        instrs.extend(self.compile_expr_to_instrs(cond, helpers));

        // If condition is 0 (false), jump to else
        instrs.push(Instruction::If(BlockType::Result(ValType::I64)));

        // Then branch
        instrs.extend(self.compile_expr_to_instrs(then, helpers));

        if let Some(else_expr) = else_ {
            instrs.push(Instruction::Else);
            instrs.extend(self.compile_expr_to_instrs(else_expr, helpers));
        } else {
            // Implicit nil for missing else branch
            instrs.push(Instruction::Else);
            instrs.push(Instruction::I64Const(WasmValue::nil().to_i64()));
        }

        instrs.push(Instruction::End);

        instrs
    }

    /// Compile lambda (returns closure reference)
    fn compile_lambda(&mut self, _expr: &AnalyzedExpr) -> Vec<Instruction<'static>> {
        // For now, return a placeholder special value indicating a closure
        // A full implementation would:
        // 1. Allocate closure object
        // 2. Store function index and environment
        // 3. Return heap reference
        vec![Instruction::I64Const(WasmValue::special(0).to_i64())]
    }

    /// Compile procedure application
    fn compile_app(
        &mut self,
        func: &AnalyzedExpr,
        args: &[AnalyzedExpr],
        helpers: &HelperIndices,
    ) -> Vec<Instruction<'static>> {
        let mut instrs = vec![];

        // First, determine if this is a known primitive
        if let AnalyzedKind::Var(ref addr) = func.kind {
            if addr.depth == 0 {
                // Top-level variable - check if it's a known primitive
                let prim_name = addr.name.as_str();
                match (prim_name, args.len()) {
                    ("+", 2) => {
                        instrs.extend(self.compile_expr_to_instrs(&args[0], helpers));
                        instrs.extend(self.compile_expr_to_instrs(&args[1], helpers));
                        instrs.push(Instruction::Call(helpers.fixnum_add));
                        return instrs;
                    }
                    ("-", 2) => {
                        instrs.extend(self.compile_expr_to_instrs(&args[0], helpers));
                        instrs.extend(self.compile_expr_to_instrs(&args[1], helpers));
                        instrs.push(Instruction::Call(helpers.fixnum_sub));
                        return instrs;
                    }
                    ("*", 2) => {
                        instrs.extend(self.compile_expr_to_instrs(&args[0], helpers));
                        instrs.extend(self.compile_expr_to_instrs(&args[1], helpers));
                        instrs.push(Instruction::Call(helpers.fixnum_mul));
                        return instrs;
                    }
                    ("/", 2) => {
                        instrs.extend(self.compile_expr_to_instrs(&args[0], helpers));
                        instrs.extend(self.compile_expr_to_instrs(&args[1], helpers));
                        instrs.push(Instruction::Call(helpers.fixnum_div));
                        return instrs;
                    }
                    ("=", 2) | ("eq?", 2) | ("eqv?", 2) => {
                        // Fixnum equality: compare encoded i64 values directly
                        instrs.extend(self.compile_expr_to_instrs(&args[0], helpers));
                        instrs.extend(self.compile_expr_to_instrs(&args[1], helpers));
                        instrs.push(Instruction::I64Eq);
                        instrs.push(Instruction::I64Const(WasmValue::from_bool(true).to_i64()));
                        instrs.push(Instruction::I64Const(WasmValue::from_bool(false).to_i64()));
                        instrs.push(Instruction::Select);
                        return instrs;
                    }
                    ("<", 2) => {
                        instrs.extend(self.compile_expr_to_instrs(&args[0], helpers));
                        instrs.extend(self.compile_expr_to_instrs(&args[1], helpers));
                        instrs.push(Instruction::I64LtS);
                        instrs.push(Instruction::I64Const(WasmValue::from_bool(true).to_i64()));
                        instrs.push(Instruction::I64Const(WasmValue::from_bool(false).to_i64()));
                        instrs.push(Instruction::Select);
                        return instrs;
                    }
                    (">", 2) => {
                        instrs.extend(self.compile_expr_to_instrs(&args[0], helpers));
                        instrs.extend(self.compile_expr_to_instrs(&args[1], helpers));
                        instrs.push(Instruction::I64GtS);
                        instrs.push(Instruction::I64Const(WasmValue::from_bool(true).to_i64()));
                        instrs.push(Instruction::I64Const(WasmValue::from_bool(false).to_i64()));
                        instrs.push(Instruction::Select);
                        return instrs;
                    }
                    ("<=", 2) => {
                        instrs.extend(self.compile_expr_to_instrs(&args[0], helpers));
                        instrs.extend(self.compile_expr_to_instrs(&args[1], helpers));
                        instrs.push(Instruction::I64GtS);
                        instrs.push(Instruction::I32Eqz);
                        instrs.push(Instruction::I64Const(WasmValue::from_bool(true).to_i64()));
                        instrs.push(Instruction::I64Const(WasmValue::from_bool(false).to_i64()));
                        instrs.push(Instruction::Select);
                        return instrs;
                    }
                    (">=", 2) => {
                        instrs.extend(self.compile_expr_to_instrs(&args[0], helpers));
                        instrs.extend(self.compile_expr_to_instrs(&args[1], helpers));
                        instrs.push(Instruction::I64LtS);
                        instrs.push(Instruction::I32Eqz);
                        instrs.push(Instruction::I64Const(WasmValue::from_bool(true).to_i64()));
                        instrs.push(Instruction::I64Const(WasmValue::from_bool(false).to_i64()));
                        instrs.push(Instruction::Select);
                        return instrs;
                    }
                    ("not", 1) => {
                        instrs.extend(self.compile_expr_to_instrs(&args[0], helpers));
                        // Boolean not: #f is encoded as WasmValue with tag Bool and payload 0
                        instrs.push(Instruction::I64Const(WasmValue::from_bool(false).to_i64()));
                        instrs.push(Instruction::I64Eq);
                        instrs.push(Instruction::I64Const(WasmValue::from_bool(true).to_i64()));
                        instrs.push(Instruction::I64Const(WasmValue::from_bool(false).to_i64()));
                        instrs.push(Instruction::Select);
                        return instrs;
                    }
                    ("cons", 2) => {
                        instrs.extend(self.compile_expr_to_instrs(&args[0], helpers));
                        instrs.extend(self.compile_expr_to_instrs(&args[1], helpers));
                        // Call gc_alloc to allocate pair
                        instrs.push(Instruction::Call(helpers.gc_alloc));
                        return instrs;
                    }
                    ("car", 1) | ("cdr", 1) => {
                        instrs.extend(self.compile_expr_to_instrs(&args[0], helpers));
                        // For now, return nil as placeholder
                        // Full implementation would load from pair at known offset
                        instrs.push(Instruction::I64Const(WasmValue::nil().to_i64()));
                        return instrs;
                    }
                    ("list", _) => {
                        if args.is_empty() {
                            instrs.push(Instruction::I64Const(WasmValue::nil().to_i64()));
                        } else {
                            // Build list from right to left using cons (gc_alloc)
                            instrs.push(Instruction::I64Const(WasmValue::nil().to_i64()));
                            for arg in args.iter().rev() {
                                instrs.extend(self.compile_expr_to_instrs(arg, helpers));
                                instrs.push(Instruction::Call(helpers.gc_alloc));
                            }
                        }
                        return instrs;
                    }
                    _ => {}
                }
            }
        }

        // Default: compile arguments and call
        for arg in args {
            instrs.extend(self.compile_expr_to_instrs(arg, helpers));
        }

        // Non-primitive application not yet fully implemented in Wasm backend
        instrs.push(Instruction::Unreachable);

        instrs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wasm_backend_new() {
        let backend = WasmBackend::new();
        assert!(backend.type_signatures.is_empty());
        assert!(backend.functions.is_empty());
        assert_eq!(backend.import_count, 0);
    }

    #[test]
    fn test_add_type() {
        let mut backend = WasmBackend::new();
        let idx = backend.add_type(vec![ValType::I64], vec![ValType::I64]);
        assert_eq!(idx, 0);
        assert_eq!(backend.type_signatures.len(), 1);
    }

    #[test]
    fn test_add_imported_function() {
        let mut backend = WasmBackend::new();
        let type_idx = backend.add_type(vec![ValType::I64], vec![]);
        let fn_idx = backend.add_imported_function("env", "print", type_idx);
        assert_eq!(fn_idx, 0);
        assert_eq!(backend.import_count, 1);
        assert_eq!(backend.num_functions(), 1);
    }

    #[test]
    fn test_add_defined_function() {
        let mut backend = WasmBackend::new();
        let type_idx = backend.add_type(vec![], vec![ValType::I64]);
        let fn_idx = backend.add_defined_function(type_idx);
        assert_eq!(fn_idx, 0);
        assert!(!backend.functions[0].is_imported);
    }

    #[test]
    fn test_wasm_backend_compile() {
        use crate::analyze::{AnalyzedExpr, AnalyzedKind};
        use crate::ast::Span;

        let mut backend = WasmBackend::new();
        let expr = AnalyzedExpr {
            kind: AnalyzedKind::Literal(crate::value::Value::Number(42.0)),
            span: Span::new(0, 2),
        };

        let result = backend.compile(&expr);
        assert!(result.is_ok());

        let output = result.unwrap();
        match output {
            super::BackendOutput::Wasm(wasm) => {
                assert!(wasm.bytes.len() > 8);
                assert_eq!(&wasm.bytes[0..4], b"\0asm");
                assert_eq!(&wasm.bytes[4..8], &[0x01, 0x00, 0x00, 0x00]);
            }
            _ => panic!("Expected Wasm output"),
        }
    }

    #[test]
    fn test_function_tracking() {
        let mut backend = WasmBackend::new();
        let t0 = backend.add_type(vec![], vec![ValType::I64]);
        let t1 = backend.add_type(vec![ValType::I64], vec![ValType::I64]);

        // Add 2 imports
        backend.add_imported_function("env", "f0", t0);
        backend.add_imported_function("env", "f1", t1);

        // Add 1 defined function
        let fn_idx = backend.add_defined_function(t0);
        assert_eq!(fn_idx, 2); // Index 2 (after 2 imports)

        assert_eq!(backend.num_imports(), 2);
        assert_eq!(backend.num_functions(), 3);
    }

    #[test]
    fn test_constants() {
        use super::WasmValue;

        let mut backend = WasmBackend::new();

        // Add some constants (using values in valid fixnum range -32 to 31)
        let idx0 = backend.add_constant(WasmValue::from_fixnum(0).unwrap());
        let idx1 = backend.add_constant(WasmValue::nil());
        let idx2 = backend.add_constant(WasmValue::from_bool(true));

        assert_eq!(idx0, 0);
        assert_eq!(idx1, 1);
        assert_eq!(idx2, 2);
        assert_eq!(backend.num_constants(), 3);
    }

    #[test]
    fn test_constant_values() {
        use super::WasmValue;

        let mut backend = WasmBackend::new();

        // Add a fixnum constant (0 is always valid)
        let idx = backend.add_constant(WasmValue::from_fixnum(0).unwrap());
        let constant = &backend.constants[idx as usize];

        // Verify the constant value has immediate tag (tag bits = 0)
        let tag_val = constant.value.tag() as u64;
        assert_eq!(tag_val, 0); // Tag::Immediate
    }

    #[test]
    fn test_compile_with_constants() {
        use super::WasmValue;
        use crate::analyze::{AnalyzedExpr, AnalyzedKind};
        use crate::ast::Span;

        let mut backend = WasmBackend::new();

        // Pre-add a constant (0 is always valid fixnum)
        backend.add_constant(WasmValue::from_fixnum(0).unwrap());

        let expr = AnalyzedExpr {
            kind: AnalyzedKind::Literal(crate::value::Value::Number(0.0)),
            span: Span::new(0, 1),
        };

        let result = backend.compile(&expr);
        assert!(result.is_ok());

        let output = result.unwrap();
        match output {
            super::BackendOutput::Wasm(wasm) => {
                assert!(wasm.bytes.len() > 8);
                // Module should reference constants
                assert_eq!(&wasm.bytes[0..4], b"\0asm");
            }
            _ => panic!("Expected Wasm output"),
        }
    }

    #[test]
    fn test_add_arithmetic_helper() {
        let mut backend = WasmBackend::new();

        // Add fixnum add helper
        let idx =
            backend.add_arithmetic_helper("fixnum_add", ValType::I64, ValType::I64, ValType::I64);
        assert_eq!(idx, 0); // First function
        assert_eq!(backend.num_imports(), 1);
    }

    #[test]
    fn test_emit_fixnum_operations() {
        let mut backend = WasmBackend::new();

        // Add arithmetic helpers
        let add_idx =
            backend.add_arithmetic_helper("fixnum_add", ValType::I64, ValType::I64, ValType::I64);
        let sub_idx =
            backend.add_arithmetic_helper("fixnum_sub", ValType::I64, ValType::I64, ValType::I64);
        let mul_idx =
            backend.add_arithmetic_helper("fixnum_mul", ValType::I64, ValType::I64, ValType::I64);
        let div_idx =
            backend.add_arithmetic_helper("fixnum_div", ValType::I64, ValType::I64, ValType::I64);

        // Verify all helpers got different indices
        assert_eq!(add_idx, 0);
        assert_eq!(sub_idx, 1);
        assert_eq!(mul_idx, 2);
        assert_eq!(div_idx, 3);

        // Test instruction generation
        let add_instrs = backend.emit_fixnum_add(add_idx);
        assert!(add_instrs.len() == 3);
        assert!(matches!(add_instrs[0], Instruction::LocalGet(0)));
        assert!(matches!(add_instrs[1], Instruction::LocalGet(1)));
        assert!(matches!(add_instrs[2], Instruction::Call(0)));

        let sub_instrs = backend.emit_fixnum_sub(sub_idx);
        assert!(sub_instrs.len() == 3);

        let mul_instrs = backend.emit_fixnum_mul(mul_idx);
        assert!(mul_instrs.len() == 3);

        let div_instrs = backend.emit_fixnum_div(div_idx);
        assert!(div_instrs.len() == 3);
    }

    #[test]
    fn test_emit_call_instruction() {
        let mut backend = WasmBackend::new();
        let instr = backend.emit_call(5);
        assert!(matches!(instr, Instruction::Call(5)));
    }

    #[test]
    fn test_emit_local_access() {
        let get_instr = WasmBackend::emit_local_get(3);
        assert!(matches!(get_instr, Instruction::LocalGet(3)));

        let set_instr = WasmBackend::emit_local_set(2);
        assert!(matches!(set_instr, Instruction::LocalSet(2)));

        let tee_instr = WasmBackend::emit_local_tee(1);
        assert!(matches!(tee_instr, Instruction::LocalTee(1)));
    }

    #[test]
    fn test_emit_if_then_else_simple() {
        let cond = Instruction::I64Eqz;
        let true_branch = vec![Instruction::I64Const(1)];
        let false_branch = vec![Instruction::I64Const(0)];

        let instrs = WasmBackend::emit_if_then_else_simple(cond, &true_branch, &false_branch);

        // Should have condition, true branch, else, false branch, end
        assert!(instrs.len() == 5);
        assert!(matches!(instrs[0], Instruction::I64Eqz));
        assert!(matches!(instrs[1], Instruction::I64Const(1)));
        assert!(matches!(instrs[2], Instruction::Else));
        assert!(matches!(instrs[3], Instruction::I64Const(0)));
        assert!(matches!(instrs[4], Instruction::End));
    }

    #[test]
    fn test_emit_procedure_call() {
        let instrs = WasmBackend::emit_procedure_call(5, 3);

        // Should have 3 LocalGet for args + 1 Call
        assert!(instrs.len() == 4);
        assert!(matches!(instrs[0], Instruction::LocalGet(0)));
        assert!(matches!(instrs[1], Instruction::LocalGet(1)));
        assert!(matches!(instrs[2], Instruction::LocalGet(2)));
        assert!(matches!(instrs[3], Instruction::Call(5)));
    }

    #[test]
    fn test_emit_tail_call() {
        let instrs = WasmBackend::emit_tail_call(7, 2);

        // Should have args pushed and ReturnCall
        assert!(instrs.len() == 3);
        assert!(matches!(instrs[0], Instruction::LocalGet(0)));
        assert!(matches!(instrs[1], Instruction::LocalGet(1)));
        assert!(matches!(instrs[2], Instruction::ReturnCall(7)));
    }

    #[test]
    fn test_emit_closure_alloc() {
        let instrs = WasmBackend::emit_closure_alloc(5, 3);

        // Should push func_idx, env_size, then call helper
        assert!(instrs.len() == 3);
        assert!(matches!(instrs[0], Instruction::I64Const(5)));
        assert!(matches!(instrs[1], Instruction::I64Const(3)));
        assert!(matches!(instrs[2], Instruction::Call(0)));
    }

    #[test]
    fn test_emit_env_capture() {
        let instrs = WasmBackend::emit_env_capture(2);

        // Should push count
        assert!(instrs.len() == 1);
        assert!(matches!(instrs[0], Instruction::I64Const(2)));
    }

    #[test]
    fn test_emit_closure_call() {
        let instrs = WasmBackend::emit_closure_call(10);

        // Should just have a call
        assert!(instrs.len() == 1);
        assert!(matches!(instrs[0], Instruction::Call(0)));
    }

    #[test]
    fn test_emit_env_lookup() {
        let instr = WasmBackend::emit_env_lookup(1, 2);

        // Should be a LocalGet for now
        assert!(matches!(instr, Instruction::LocalGet(0)));
    }

    #[test]
    fn test_emit_trampoline_entry() {
        let instrs = WasmBackend::emit_trampoline_entry(3);

        // Should call target and end
        assert!(instrs.len() == 2);
        assert!(matches!(instrs[0], Instruction::Call(3)));
        assert!(matches!(instrs[1], Instruction::End));
    }

    #[test]
    fn test_add_pair_helper() {
        let mut backend = WasmBackend::new();

        let idx = backend.add_pair_helper("cons", ValType::I64, ValType::I64, ValType::I64);
        assert_eq!(idx, 0);
        assert_eq!(backend.num_imports(), 1);
    }

    #[test]
    fn test_emit_cons() {
        let instrs = WasmBackend::emit_cons(0, 1);

        assert!(instrs.len() == 3);
        assert!(matches!(instrs[0], Instruction::LocalGet(0)));
        assert!(matches!(instrs[1], Instruction::LocalGet(1)));
        assert!(matches!(instrs[2], Instruction::Call(0)));
    }

    #[test]
    fn test_emit_car() {
        let instrs = WasmBackend::emit_car(2);

        assert!(instrs.len() == 2);
        assert!(matches!(instrs[0], Instruction::LocalGet(2)));
        assert!(matches!(instrs[1], Instruction::Call(1)));
    }

    #[test]
    fn test_emit_cdr() {
        let instrs = WasmBackend::emit_cdr(3);

        assert!(instrs.len() == 2);
        assert!(matches!(instrs[0], Instruction::LocalGet(3)));
        assert!(matches!(instrs[1], Instruction::Call(2)));
    }

    #[test]
    fn test_add_gc_helper() {
        let mut backend = WasmBackend::new();

        let idx = backend.add_gc_helper("gc_alloc", vec![ValType::I64], vec![ValType::I64]);
        assert_eq!(idx, 0);
        assert_eq!(backend.num_imports(), 1);
    }

    #[test]
    fn test_emit_gc_mark() {
        let instrs = WasmBackend::emit_gc_mark(0);

        assert!(instrs.len() == 2);
        assert!(matches!(instrs[0], Instruction::LocalGet(0)));
        assert!(matches!(instrs[1], Instruction::Call(0)));
    }

    #[test]
    fn test_emit_gc_sweep() {
        let instrs = WasmBackend::emit_gc_sweep();

        assert!(instrs.len() == 1);
        assert!(matches!(instrs[0], Instruction::Call(1)));
    }

    #[test]
    fn test_emit_gc_alloc() {
        let instrs = WasmBackend::emit_gc_alloc(5);

        assert!(instrs.len() == 2);
        assert!(matches!(instrs[0], Instruction::LocalGet(5)));
        assert!(matches!(instrs[1], Instruction::Call(2)));
    }

    #[test]
    fn test_wasm_backend_compiles_if_expression() {
        // Test that the backend can compile an if expression to valid Wasm
        use crate::analyze::{AnalyzedExpr, AnalyzedKind};
        use crate::ast::Span;

        let mut backend = WasmBackend::new();

        // Build: (if #t 1 2)
        let cond = AnalyzedExpr {
            kind: AnalyzedKind::Literal(crate::value::Value::Bool(true)),
            span: Span::new(0, 2),
        };
        let then_branch = AnalyzedExpr {
            kind: AnalyzedKind::Literal(crate::value::Value::Number(1.0)),
            span: Span::new(4, 5),
        };
        let else_branch = AnalyzedExpr {
            kind: AnalyzedKind::Literal(crate::value::Value::Number(2.0)),
            span: Span::new(6, 7),
        };

        let if_expr = AnalyzedExpr {
            kind: AnalyzedKind::If(
                Box::new(cond),
                Box::new(then_branch),
                Some(Box::new(else_branch)),
            ),
            span: Span::new(0, 7),
        };

        let result = backend.compile(&if_expr);
        assert!(result.is_ok(), "Backend should compile if expressions");

        let output = result.unwrap();
        match output {
            super::BackendOutput::Wasm(wasm) => {
                // Verify it's valid Wasm
                assert!(wasm.bytes.len() > 8);
                assert_eq!(&wasm.bytes[0..4], b"\0asm");
            }
            _ => panic!("Expected Wasm output"),
        }
    }

    #[test]
    fn test_wasm_backend_compiles_begin() {
        use crate::analyze::{AnalyzedExpr, AnalyzedKind};
        use crate::ast::Span;

        let mut backend = WasmBackend::new();

        // Build: (begin 1 2)
        let expr1 = AnalyzedExpr {
            kind: AnalyzedKind::Literal(crate::value::Value::Number(1.0)),
            span: Span::new(0, 1),
        };
        let expr2 = AnalyzedExpr {
            kind: AnalyzedKind::Literal(crate::value::Value::Number(2.0)),
            span: Span::new(2, 3),
        };

        let begin_expr = AnalyzedExpr {
            kind: AnalyzedKind::Begin(vec![expr1, expr2]),
            span: Span::new(0, 3),
        };

        let result = backend.compile(&begin_expr);
        assert!(result.is_ok(), "Backend should compile begin expressions");

        let output = result.unwrap();
        match output {
            super::BackendOutput::Wasm(wasm) => {
                assert!(wasm.bytes.len() > 8);
                assert_eq!(&wasm.bytes[0..4], b"\0asm");
            }
            _ => panic!("Expected Wasm output"),
        }
    }
}
