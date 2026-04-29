//! Scheme Wasm public API
//!
//! Exposes the Scheme evaluator to JavaScript/Wasm hosts.

use crate::analyze::Analyzer;
use crate::compiler::Compiler;
use crate::expand::Expander;
use crate::heap::Heap;
use crate::reader::{parse, parse_program};
use crate::value::Value;
use crate::vm::Vm;
use serde::Serialize;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;

#[derive(Serialize)]
pub struct SchemeResult {
    pub tag: String,
    pub value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<SchemeResultDetails>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
}

#[derive(Serialize)]
#[serde(tag = "type", content = "value")]
pub enum SchemeResultDetails {
    Number(f64),
    Boolean(bool),
    String(String),
    List(Vec<String>),
    Error { message: String },
}

pub use SchemeResultDetails as SchemeErrorDetails;

#[wasm_bindgen]
pub struct Scheme {
    heap: Rc<RefCell<Heap>>,
    vm: Vm,
    /// Persistent analyzer state - persists across eval calls
    analyzer: Analyzer,
    /// Macro environment for syntax-rules transformers
    macro_env: std::collections::HashMap<
        crate::value::Symbol,
        crate::syntax_rules::SyntaxRulesTransformer,
    >,
}

impl Scheme {
    /// Run the full eval pipeline: parse → expand → analyze → compile → VM
    fn eval_internal(&mut self, source: &str) -> Result<Value, String> {
        // Clear output buffer before evaluation
        self.vm.clear_output();

        // 1. Parse the source into Sexp
        let parsed = parse(source).map_err(|e| format!("parse error: {}", e))?;

        // 2. Expand Sexp to Core
        let mut expander = Expander::with_macro_env(self.macro_env.clone());
        let expanded = expander
            .expand(&parsed)
            .map_err(|e| format!("expand error: {}", e))?;
        // Update macro_env with any new macro definitions
        self.macro_env = expander.take_macro_env();

        // 3. Analyze Core to AnalyzedExpr using persistent analyzer state
        let analyzed = self
            .analyzer
            .analyze(&expanded)
            .map_err(|e| format!("analyze error: {}", e))?;

        // 4. Compile to bytecode
        let mut compiler = Compiler::new();
        let bytecode = compiler
            .compile_expr(&analyzed)
            .map_err(|e| format!("compile error: {}", e))?;

        // 5. Run bytecode with nested functions
        let constants = compiler.constants().to_vec();
        let nested_funcs = compiler.nested_funcs().to_vec();
        self.run_bytecode(bytecode, constants, nested_funcs)
    }

    /// Run a simple bytecode function
    fn run_bytecode(
        &mut self,
        fn_: crate::bytecode::BytecodeFn,
        constants: Vec<Value>,
        nested_funcs: Vec<crate::bytecode::BytecodeFn>,
    ) -> Result<Value, String> {
        self.run_bytecode_internal(fn_, constants, nested_funcs)
    }
    /// Convert a Value to SchemeResult with structured details
    fn value_to_result(&self, value: &Value) -> SchemeResult {
        match value {
            Value::Nil => SchemeResult {
                tag: "nil".to_string(),
                value: "()".to_string(),
                details: None,
                output: None,
            },
            Value::Bool(b) => SchemeResult {
                tag: "boolean".to_string(),
                value: if *b {
                    "#t".to_string()
                } else {
                    "#f".to_string()
                },
                details: Some(SchemeResultDetails::Boolean(*b)),
                output: None,
            },
            Value::Number(n) => SchemeResult {
                tag: "number".to_string(),
                value: n.to_string(),
                details: Some(SchemeResultDetails::Number(*n)),
                output: None,
            },
            Value::Char(c) => SchemeResult {
                tag: "character".to_string(),
                value: format!("#\\{}", c),
                details: Some(SchemeResultDetails::String(c.to_string())),
                output: None,
            },
            Value::Symbol(s) => SchemeResult {
                tag: "symbol".to_string(),
                value: s.as_str().to_string(),
                details: Some(SchemeResultDetails::String(s.as_str().to_string())),
                output: None,
            },
            Value::String(s) => SchemeResult {
                tag: "string".to_string(),
                value: format!("\"{}\"", s),
                details: Some(SchemeResultDetails::String(s.clone())),
                output: None,
            },
            Value::Pair(_, _) => SchemeResult {
                tag: "pair".to_string(),
                value: value.to_string(),
                details: None, // Could expand to list representation
                output: None,
            },
            Value::Vector(_) => SchemeResult {
                tag: "vector".to_string(),
                value: value.to_string(),
                details: None,
                output: None,
            },
            Value::Closure(_) => SchemeResult {
                tag: "closure".to_string(),
                value: "#<closure>".to_string(),
                details: None,
                output: None,
            },
            Value::Native(_) => SchemeResult {
                tag: "native".to_string(),
                value: "#<native>".to_string(),
                details: None,
                output: None,
            },
            Value::Uninitialized => SchemeResult {
                tag: "uninitialized".to_string(),
                value: "#<uninitialized>".to_string(),
                details: None,
                output: None,
            },
            Value::Error(msg) => SchemeResult {
                tag: "error".to_string(),
                value: format!("error: {}", msg),
                details: Some(SchemeResultDetails::Error {
                    message: msg.clone(),
                }),
                output: None,
            },
        }
    }

    /// Convert an error to SchemeResult
    fn error_to_result(&self, message: &str) -> SchemeResult {
        SchemeResult {
            tag: "error".to_string(),
            value: format!("error: {}", message),
            details: Some(SchemeResultDetails::Error {
                message: message.to_string(),
            }),
            output: None,
        }
    }
}

impl Default for Scheme {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
impl Scheme {
    /// Create a new Scheme interpreter (wasm_bindgen constructor)
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        let heap = Rc::new(RefCell::new(Heap::new()));
        let mut vm = crate::vm::Vm::new();
        vm.set_heap(heap.clone());

        Scheme {
            heap,
            vm,
            analyzer: Analyzer::new(),
            macro_env: std::collections::HashMap::new(),
        }
    }

    /// Run a REPL-like eval loop: parse all forms, expand/compile/eval sequentially
    /// Use this instead of `eval` for programs with multiple definitions
    #[wasm_bindgen]
    pub fn eval_program(&mut self, source: &str) -> Result<String, JsValue> {
        // Clear output buffer before evaluation
        self.vm.clear_output();

        let parsed =
            parse_program(source).map_err(|e| JsValue::from_str(&format!("Parse error: {}", e)))?;

        let mut final_value = Value::Nil;

        for form in parsed.forms {
            // Expand using current macro environment
            let macro_env = std::mem::take(&mut self.macro_env);
            let mut expander = Expander::with_macro_env(macro_env);
            let expanded = expander
                .expand(&form)
                .map_err(|e| JsValue::from_str(&format!("Expand error: {}", e)))?;

            // Update macro_env with any new macro definitions
            self.macro_env = expander.take_macro_env();

            // Analyze using persistent analyzer state
            let analyzed = self
                .analyzer
                .analyze(&expanded)
                .map_err(|e| JsValue::from_str(&format!("Analyze error: {}", e)))?;

            // Compile
            let mut compiler = Compiler::new();
            let bc = compiler
                .compile_expr(&analyzed)
                .map_err(|e| JsValue::from_str(&format!("Compile error: {}", e)))?;

            // Get constants and nested functions for VM
            let constants = compiler.constants().to_vec();
            let nested_funcs = compiler.nested_funcs().to_vec();

            // Run bytecode
            final_value = self
                .run_bytecode_internal(bc, constants, nested_funcs)
                .map_err(|e| JsValue::from_str(&format!("Runtime error: {}", e)))?;
        }

        Ok(final_value.to_string())
    }

    /// Run bytecode function (used by both eval and eval_program)
    fn run_bytecode_internal(
        &mut self,
        fn_: crate::bytecode::BytecodeFn,
        constants: Vec<Value>,
        nested_funcs: Vec<crate::bytecode::BytecodeFn>,
    ) -> Result<Value, String> {
        // Reset execution state for fresh evaluation
        self.vm.clear_constants();
        self.vm.clear_stack();
        // Set up constants
        for c in constants {
            self.vm.add_constant(c);
        }
        self.vm.set_functions(nested_funcs);
        self.vm.install_primitives();

        // Run and return result
        self.vm.run(fn_).map_err(|e| e.to_string())
    }

    /// Evaluate Scheme source code and return the result as a string.
    /// Errors are converted to JsValue and thrown as JS exceptions.
    #[wasm_bindgen]
    pub fn eval(&mut self, source: &str) -> Result<String, JsValue> {
        let result = self
            .eval_internal(source)
            .map_err(|e| JsValue::from_str(&e))?;
        // Use heap for proper pair/vector display, display_form for unquoted strings
        let heap = self.heap.borrow();
        Ok(result.to_display_form_with_heap(Some(&heap)))
    }

    /// Evaluate Scheme source code and return a structured result as JSON.
    /// The result contains tag, value, and optional details for programmatic access.
    /// Also includes any output produced during evaluation.
    #[wasm_bindgen]
    pub fn eval_structured(&mut self, source: &str) -> Result<String, JsValue> {
        let result = self.eval_internal(source).map_err(|e| {
            let r = self.error_to_result(&e);
            JsValue::from_str(&serde_json::to_string(&r).unwrap_or_default())
        })?;
        let mut structured = self.value_to_result(&result);
        // Capture output from VM
        let output = self.vm.take_output();
        if !output.is_empty() {
            structured.output = Some(output);
        }
        Ok(serde_json::to_string(&structured)
            .unwrap_or_else(|_| r#"{"tag":"error","value":"serialization failed"}"#.to_string()))
    }

    /// Reset the Scheme interpreter to its initial state.
    /// Clears all globals, heap, VM state, and analyzer state.
    #[wasm_bindgen]
    pub fn reset(&mut self) {
        // Reinitialize the heap first
        self.heap = Rc::new(RefCell::new(Heap::new()));
        // Reinitialize the VM with the new heap
        let mut vm = crate::vm::Vm::new();
        vm.set_heap(self.heap.clone());
        self.vm = vm;
        // Reinitialize analyzer state
        self.analyzer = Analyzer::new();
        // Clear macro environment
        self.macro_env.clear();
    }

    /// Get any output accumulated from display/write/newline calls.
    /// Returns the output string and clears the output buffer.
    #[wasm_bindgen]
    pub fn get_output(&mut self) -> String {
        self.vm.take_output()
    }

    /// Set the maximum number of execution steps before forcing a halt.
    /// Setting to 0 means unlimited steps (default).
    #[wasm_bindgen]
    pub fn set_max_steps(&mut self, max: usize) {
        self.vm.set_max_steps(max);
    }

    /// Get the current step limit setting.
    /// Returns 0 for unlimited steps.
    #[wasm_bindgen]
    pub fn get_max_steps(&self) -> usize {
        self.vm.max_steps()
    }

    /// Get the current step count since the last reset/run.
    #[wasm_bindgen]
    pub fn get_step_count(&self) -> usize {
        self.vm.get_step_count()
    }

    /// Reset the step counter to 0.
    #[wasm_bindgen]
    pub fn reset_step_count(&mut self) {
        self.vm.reset_step_count();
    }
}
