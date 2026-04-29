//! Backend module - Compiler backend abstraction
//!
//! Provides an abstraction layer for compiling analyzed AST to different
//! target backends (bytecode VM, direct Wasm, etc.).

use crate::analyze::AnalyzedExpr;
use crate::error::SchemeError;

/// Result type for backend compilation
pub type BackendResult<T> = Result<T, SchemeError>;

/// Trait for compiler backends
pub trait Backend {
    /// Compile an analyzed expression to the target format
    fn compile(&mut self, expr: &AnalyzedExpr) -> BackendResult<BackendOutput>;
}

/// Output from a backend - can be bytecode functions or Wasm bytes
#[derive(Debug, Clone)]
pub enum BackendOutput {
    /// Bytecode VM output
    Bytecode(BytecodeOutput),
    /// Direct Wasm output (future)
    Wasm(WasmOutput),
}

/// Bytecode backend output
#[derive(Debug, Clone)]
pub struct BytecodeOutput {
    /// Compiled bytecode functions
    pub functions: Vec<crate::bytecode::BytecodeFn>,
    /// Constants pool
    pub constants: Vec<crate::value::Value>,
}

/// Wasm backend output (for future direct Scheme->Wasm compilation)
#[derive(Debug, Clone)]
pub struct WasmOutput {
    /// Raw Wasm bytes
    pub bytes: Vec<u8>,
    /// Module type information
    pub module_type: String,
}

use crate::bytecode::BytecodeFn;
use crate::value::Value;

impl BytecodeOutput {
    /// Create a new bytecode output
    pub fn new() -> Self {
        BytecodeOutput {
            functions: Vec::new(),
            constants: Vec::new(),
        }
    }

    /// Add a function to the output
    pub fn add_function(&mut self, fn_: BytecodeFn) {
        self.functions.push(fn_);
    }

    /// Add a constant to the constants pool
    pub fn add_constant(&mut self, value: Value) -> u32 {
        let idx = self.constants.len() as u32;
        self.constants.push(value);
        idx
    }
}

impl Default for BytecodeOutput {
    fn default() -> Self {
        Self::new()
    }
}

/// Bytecode backend - compiles analyzed AST to bytecode VM format
pub struct BytecodeBackend {
    /// Constants pool
    constants: Vec<Value>,
    /// Nested functions
    nested_funcs: Vec<BytecodeFn>,
}

impl BytecodeBackend {
    pub fn new() -> Self {
        BytecodeBackend {
            constants: Vec::new(),
            nested_funcs: Vec::new(),
        }
    }

    /// Get the constants pool
    pub fn constants(&self) -> &[Value] {
        &self.constants
    }

    /// Get nested functions
    pub fn nested_funcs(&self) -> &[BytecodeFn] {
        &self.nested_funcs
    }
}

impl Default for BytecodeBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl Backend for BytecodeBackend {
    fn compile(&mut self, expr: &AnalyzedExpr) -> BackendResult<BackendOutput> {
        // Delegate to the existing compiler logic
        let mut compiler = crate::compiler::Compiler::new();
        let fn_ = compiler
            .compile_expr(expr)
            .map_err(|e| SchemeError::Compile(e.message.clone()))?;

        let constants = compiler.constants().to_vec();

        let mut output = BytecodeOutput::new();
        output.functions.push(fn_);
        output.constants.clone_from(&constants);

        Ok(BackendOutput::Bytecode(output))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bytecode_output_new() {
        let output = BytecodeOutput::new();
        assert!(output.functions.is_empty());
        assert!(output.constants.is_empty());
    }

    #[test]
    fn test_bytecode_output_add_constant() {
        let mut output = BytecodeOutput::new();
        let idx = output.add_constant(Value::Number(42.0));
        assert_eq!(idx, 0);
        assert_eq!(output.constants.len(), 1);
    }

    #[test]
    fn test_bytecode_backend_new() {
        let backend = BytecodeBackend::new();
        assert!(backend.constants().is_empty());
        assert!(backend.nested_funcs().is_empty());
    }
}
