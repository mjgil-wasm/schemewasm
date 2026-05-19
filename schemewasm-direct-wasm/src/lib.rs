//! schemewasm-direct-wasm - Direct Scheme-to-WebAssembly backend.
//!
//! The default backend mode is **standalone snapshot**: it evaluates a closed
//! Scheme program with the shared full-subset engine at compile time, then emits
//! a standalone WebAssembly module containing the final value and captured
//! output.  This covers the same documented closed-program Scheme subset as the
//! high-level engine without maintaining a second Scheme runtime inside this
//! code generator.
//!
//! A **runtime-imported** mode is also available for hosts that want to defer
//! evaluation until `scheme_entry` is called.  That module imports a runtime
//! evaluator and passes it the embedded Scheme source bytes.
//!
//! A **standalone-immediate** mode remains for tiny no-import smoke tests that
//! require an immediate `i64` value and deliberately reject heap/procedure forms.

use schemewasm_core::{Core, SchemeError, Sexp, Spanned, Value};
use schemewasm_engine::{Engine, EvalResultDetails};
use schemewasm_expand::Expander;
use schemewasm_reader::parse_program;

/// Default export name for the generated entry function.
pub const ENTRY_EXPORT: &str = "scheme_entry";
/// Export/import name for linear memory.
pub const MEMORY_EXPORT: &str = "memory";
/// Export name returning embedded source pointer in runtime-imported mode.
pub const SOURCE_PTR_EXPORT: &str = "scheme_source_ptr";
/// Export name returning embedded source length in runtime-imported mode.
pub const SOURCE_LEN_EXPORT: &str = "scheme_source_len";
/// Export name returning the embedded result pointer in snapshot modes.
pub const RESULT_PTR_EXPORT: &str = "scheme_result_ptr";
/// Export name returning the embedded result length in snapshot modes.
pub const RESULT_LEN_EXPORT: &str = "scheme_result_len";
/// Export name returning the embedded output pointer in snapshot modes.
pub const OUTPUT_PTR_EXPORT: &str = "scheme_output_ptr";
/// Export name returning the embedded output length in snapshot modes.
pub const OUTPUT_LEN_EXPORT: &str = "scheme_output_len";
/// Default import module used by runtime-imported direct Wasm modules.
pub const RUNTIME_IMPORT_MODULE: &str = "schemewasm_runtime";
/// Default imported evaluator function name.
pub const RUNTIME_EVAL_SOURCE_IMPORT: &str = "eval_source";

const TAG_BITS: u32 = 3;
const TAG_FIXNUM: i64 = 0x0;
const TAG_HEAP_REF: i64 = 0x1;
const TAG_CHAR: i64 = 0x2;
const TAG_BOOL: i64 = 0x3;
const TAG_NIL: i64 = 0x4;
const BOOL_FALSE: i64 = TAG_BOOL;
const BOOL_TRUE: i64 = (1 << TAG_BITS) | TAG_BOOL;
const DEFAULT_DATA_OFFSET: u32 = 1024;

/// Direct Wasm generation mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DirectWasmMode {
    /// Emit a no-import module containing the result of a full-subset closed program.
    #[default]
    StandaloneSnapshot,
    /// Emit a full-subset module that imports a Scheme runtime evaluator.
    RuntimeImported,
    /// Emit a no-import module for immediate-result expressions only.
    StandaloneImmediate,
}

/// Runtime import names used by runtime-imported modules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeImport {
    /// Import module name.
    pub module: String,
    /// Import function name. Signature: `(i32, i32, i32, i32) -> i64`.
    pub eval_source: String,
    /// Import memory name.
    pub memory: String,
}

impl Default for RuntimeImport {
    fn default() -> Self {
        RuntimeImport {
            module: RUNTIME_IMPORT_MODULE.to_string(),
            eval_source: RUNTIME_EVAL_SOURCE_IMPORT.to_string(),
            memory: MEMORY_EXPORT.to_string(),
        }
    }
}

/// Options for direct Wasm generation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectWasmOptions {
    /// Generation mode.
    pub mode: DirectWasmMode,
    /// Maximum engine steps for standalone snapshot, or encoded host hint for runtime-imported mode.
    /// `0` means unlimited/default.
    pub max_steps: u32,
    /// Maximum output bytes for standalone snapshot, or encoded host hint for runtime-imported mode.
    /// `0` means unlimited/default.
    pub max_output_bytes: u32,
    /// Data segment offset used for embedded source/result bytes.
    pub data_offset: u32,
    /// Minimum memory pages for imported/generated memory.
    pub memory_min_pages: u32,
    /// Import names for runtime-imported mode.
    pub runtime_import: RuntimeImport,
}

impl Default for DirectWasmOptions {
    fn default() -> Self {
        DirectWasmOptions {
            mode: DirectWasmMode::StandaloneSnapshot,
            max_steps: 0,
            max_output_bytes: 0,
            data_offset: DEFAULT_DATA_OFFSET,
            memory_min_pages: 1,
            runtime_import: RuntimeImport::default(),
        }
    }
}

/// Output of direct Wasm compilation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectWasmOutput {
    /// Encoded Wasm module bytes.
    pub bytes: Vec<u8>,
    /// Exported entry function name.
    pub entry: String,
    /// Generation mode used to produce this module.
    pub mode: DirectWasmMode,
    /// Embedded source bytes length for runtime-imported mode; zero otherwise.
    pub source_len: u32,
    /// Embedded result bytes length for standalone snapshot modes; zero otherwise.
    pub result_len: u32,
    /// Embedded output bytes length for standalone snapshot modes; zero otherwise.
    pub output_len: u32,
}

/// Direct Wasm backend.
#[derive(Debug, Clone)]
pub struct DirectWasmBackend {
    options: DirectWasmOptions,
}

impl Default for DirectWasmBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl DirectWasmBackend {
    /// Create a backend using the default full-subset standalone snapshot mode.
    pub fn new() -> Self {
        DirectWasmBackend {
            options: DirectWasmOptions::default(),
        }
    }

    /// Create a backend with explicit options.
    pub fn with_options(options: DirectWasmOptions) -> Self {
        DirectWasmBackend { options }
    }

    /// Create a no-import backend for closed full-subset programs.
    pub fn standalone_snapshot() -> Self {
        DirectWasmBackend {
            options: DirectWasmOptions {
                mode: DirectWasmMode::StandaloneSnapshot,
                ..Default::default()
            },
        }
    }

    /// Create a runtime-imported backend for full-subset deferred evaluation.
    pub fn runtime_imported() -> Self {
        DirectWasmBackend {
            options: DirectWasmOptions {
                mode: DirectWasmMode::RuntimeImported,
                ..Default::default()
            },
        }
    }

    /// Create a no-import backend for immediate-result expression smoke tests.
    pub fn standalone_immediate() -> Self {
        DirectWasmBackend {
            options: DirectWasmOptions {
                mode: DirectWasmMode::StandaloneImmediate,
                ..Default::default()
            },
        }
    }

    /// Return the active options.
    pub fn options(&self) -> &DirectWasmOptions {
        &self.options
    }

    /// Mutate the maximum step count.
    pub fn set_max_steps(&mut self, max_steps: u32) {
        self.options.max_steps = max_steps;
    }

    /// Mutate the maximum output buffer length.
    pub fn set_max_output_bytes(&mut self, max_output_bytes: u32) {
        self.options.max_output_bytes = max_output_bytes;
    }

    /// Compile Scheme source into a Wasm module.
    pub fn compile_source(&mut self, source: &str) -> Result<DirectWasmOutput, SchemeError> {
        match self.options.mode {
            DirectWasmMode::StandaloneSnapshot => self.compile_standalone_snapshot_source(source),
            DirectWasmMode::RuntimeImported => self.compile_runtime_imported_source(source),
            DirectWasmMode::StandaloneImmediate => self.compile_standalone_immediate_source(source),
        }
    }

    /// Compile an expanded core expression into a Wasm module.
    pub fn compile_core(&mut self, expr: &Spanned<Core>) -> Result<DirectWasmOutput, SchemeError> {
        self.compile_source(&core_to_source(&expr.node))
    }

    fn configured_engine(&self) -> Engine {
        let mut engine = Engine::new();
        engine.set_max_steps(self.options.max_steps as usize);
        engine.set_max_output_bytes(self.options.max_output_bytes as usize);
        engine
    }

    fn compile_standalone_snapshot_source(
        &self,
        source: &str,
    ) -> Result<DirectWasmOutput, SchemeError> {
        let mut engine = self.configured_engine();
        let result = engine
            .eval_structured(source)
            .map_err(SchemeError::Runtime)?;
        if result.tag == "error" {
            return Err(SchemeError::Runtime(result.value));
        }

        let value_text = result.value;
        let output = result.output.unwrap_or_default();
        let raw = encode_snapshot_result(
            &result.tag,
            result.details.as_ref(),
            &value_text,
            self.options.data_offset,
        )?;
        let bytes = encode_snapshot_module(
            raw,
            value_text.as_bytes(),
            output.as_bytes(),
            self.options.data_offset,
            self.options.memory_min_pages,
        );

        Ok(DirectWasmOutput {
            bytes,
            entry: ENTRY_EXPORT.to_string(),
            mode: DirectWasmMode::StandaloneSnapshot,
            source_len: 0,
            result_len: value_text.len() as u32,
            output_len: output.len() as u32,
        })
    }

    fn compile_runtime_imported_source(
        &self,
        source: &str,
    ) -> Result<DirectWasmOutput, SchemeError> {
        parse_program(source).map_err(|e| SchemeError::Reader(e.to_string()))?;
        let bytes = encode_runtime_imported_module(source.as_bytes(), &self.options);
        Ok(DirectWasmOutput {
            bytes,
            entry: ENTRY_EXPORT.to_string(),
            mode: DirectWasmMode::RuntimeImported,
            source_len: source.len() as u32,
            result_len: 0,
            output_len: 0,
        })
    }

    fn compile_standalone_immediate_source(
        &self,
        source: &str,
    ) -> Result<DirectWasmOutput, SchemeError> {
        validate_standalone_immediate_source(source)?;

        let mut engine = self.configured_engine();
        let result = engine
            .eval_structured(source)
            .map_err(SchemeError::Runtime)?;
        if result.tag == "error" {
            return Err(SchemeError::Runtime(result.value));
        }

        let value_text = result.value;
        let output = result.output.unwrap_or_default();
        let raw = encode_immediate_result(&result.tag, result.details.as_ref(), &value_text)?;
        let bytes = encode_snapshot_module(
            raw,
            value_text.as_bytes(),
            output.as_bytes(),
            self.options.data_offset,
            self.options.memory_min_pages,
        );

        Ok(DirectWasmOutput {
            bytes,
            entry: ENTRY_EXPORT.to_string(),
            mode: DirectWasmMode::StandaloneImmediate,
            source_len: 0,
            result_len: value_text.len() as u32,
            output_len: output.len() as u32,
        })
    }
}

fn validate_standalone_immediate_source(source: &str) -> Result<(), SchemeError> {
    let program = parse_program(source).map_err(|e| SchemeError::Reader(e.to_string()))?;
    let mut expander = Expander::new();
    for form in &program.forms {
        let expanded = expander
            .expand(form)
            .map_err(|e| SchemeError::Expand(e.to_string()))?;
        validate_standalone_immediate_core(&expanded.node)?;
    }
    Ok(())
}

fn validate_standalone_immediate_core(core: &Core) -> Result<(), SchemeError> {
    match core {
        Core::Nil | Core::Boolean(_) | Core::Number(_) | Core::Character(_) => Ok(()),
        Core::Begin(forms) => {
            for form in forms {
                validate_standalone_immediate_core(&form.node)?;
            }
            Ok(())
        }
        Core::If(test, then_expr, else_expr) => {
            validate_standalone_immediate_core(&test.node)?;
            validate_standalone_immediate_core(&then_expr.node)?;
            if let Some(else_expr) = else_expr {
                validate_standalone_immediate_core(&else_expr.node)?;
            }
            Ok(())
        }
        Core::App(func, args) => {
            let Core::Var(name) = &func.node else {
                return Err(standalone_unsupported("non-primitive application"));
            };
            if !is_standalone_primitive(name.as_str()) {
                return Err(standalone_unsupported(name.as_str()));
            }
            for arg in args {
                validate_standalone_immediate_core(&arg.node)?;
            }
            Ok(())
        }
        Core::Var(name) if is_standalone_primitive(name.as_str()) => Ok(()),
        _ => Err(standalone_unsupported(&core_to_source(core))),
    }
}

fn is_standalone_primitive(name: &str) -> bool {
    matches!(
        name,
        "+" | "-" | "*" | "/" | "=" | "<" | ">" | "<=" | ">=" | "not"
    )
}

fn standalone_unsupported(form: &str) -> SchemeError {
    SchemeError::Wasm(format!("standalone-immediate direct Wasm does not support {}; use standalone snapshot or runtime-imported mode for the full Scheme subset", form))
}

fn encode_snapshot_result(
    tag: &str,
    details: Option<&EvalResultDetails>,
    display: &str,
    result_offset: u32,
) -> Result<i64, SchemeError> {
    encode_immediate_result(tag, details, display).or_else(|_| Ok(encode_heapref(result_offset)))
}

fn encode_immediate_result(
    tag: &str,
    details: Option<&EvalResultDetails>,
    display: &str,
) -> Result<i64, SchemeError> {
    match (tag, details) {
        ("nil", _) => Ok(TAG_NIL),
        ("boolean", Some(EvalResultDetails::Boolean(b))) => {
            Ok(if *b { BOOL_TRUE } else { BOOL_FALSE })
        }
        ("number", Some(EvalResultDetails::Number(n))) => encode_fixnum(*n),
        ("character", Some(EvalResultDetails::String(s))) => {
            let mut chars = s.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => Ok(((c as i64) << TAG_BITS) | TAG_CHAR),
                _ => Err(SchemeError::Wasm(
                    "character result details must contain exactly one character".to_string(),
                )),
            }
        }
        _ if display == "()" => Ok(TAG_NIL),
        _ => Err(SchemeError::Wasm(
            "value requires reading the embedded result string".to_string(),
        )),
    }
}

fn encode_heapref(offset: u32) -> i64 {
    ((offset as i64) << TAG_BITS) | TAG_HEAP_REF
}

pub fn encode_value(value: &Value) -> Result<i64, SchemeError> {
    match value {
        Value::Nil => Ok(TAG_NIL),
        Value::Bool(b) => Ok(if *b { BOOL_TRUE } else { BOOL_FALSE }),
        Value::Number(n) => encode_fixnum(*n),
        Value::Char(c) => Ok(((*c as i64) << TAG_BITS) | TAG_CHAR),
        Value::Symbol(_)
        | Value::String(_)
        | Value::Pair(_, _)
        | Value::Vector(_)
        | Value::Closure(_)
        | Value::Native(_)
        | Value::Uninitialized
        | Value::Error(_) => Err(SchemeError::Wasm(
            "compound/procedure values are represented by snapshot result references".to_string(),
        )),
    }
}

pub fn decode_immediate(raw: i64) -> Option<Value> {
    let tag = raw & 0x7;
    match tag {
        0 => Some(Value::Number((raw >> 3) as f64)),
        2 => Some(Value::Char(((raw >> 3) as u32) as u8 as char)),
        3 => Some(Value::Bool((raw >> 3) != 0)),
        4 => Some(Value::Nil),
        _ => None,
    }
}

/// Decode a tagged heap/snapshot reference into a linear-memory offset.
pub fn decode_heapref(raw: i64) -> Option<u32> {
    if (raw & 0x7) == TAG_HEAP_REF {
        Some((raw >> TAG_BITS) as u32)
    } else {
        None
    }
}

/// Compatibility alias for callers that use snake-case heap-ref naming.
pub fn decode_heap_ref(raw: i64) -> Option<u32> {
    decode_heapref(raw)
}

/// Return true if `raw` is a tagged heap/snapshot reference.
pub fn is_snapshot_ref(raw: i64) -> bool {
    decode_heapref(raw).is_some()
}

/// Compatibility alias for tagged heap/snapshot reference checks.
pub fn is_heap_ref(raw: i64) -> bool {
    is_snapshot_ref(raw)
}

fn core_to_source(core: &Core) -> String {
    match core {
        Core::Nil => "()".to_string(),
        Core::Boolean(true) => "#t".to_string(),
        Core::Boolean(false) => "#f".to_string(),
        Core::Number(n) => format_number(*n),
        Core::Character(' ') => "#\\space".to_string(),
        Core::Character('\n') => "#\\newline".to_string(),
        Core::Character(c) => format!("#\\{}", c),
        Core::String(s) => format!("\"{}\"", escape_string(s)),
        Core::Symbol(s) => format!("'{}", s.as_str()),
        Core::Var(s) => s.as_str().to_string(),
        Core::Quote(sexp) => format!("(quote {})", sexp_to_source(sexp)),
        Core::Begin(forms) => {
            let mut s = String::new();
            for form in forms {
                use std::fmt::Write;
                write!(&mut s, " {}", core_to_source(&form.node)).unwrap();
            }
            format!("(begin{})", s)
        }
        Core::If(test, then_expr, else_expr) => match else_expr {
            Some(else_expr) => format!(
                "(if {} {} {})",
                core_to_source(&test.node),
                core_to_source(&then_expr.node),
                core_to_source(&else_expr.node)
            ),
            None => format!(
                "(if {} {})",
                core_to_source(&test.node),
                core_to_source(&then_expr.node)
            ),
        },
        Core::Define(name, value) => {
            format!("(define {} {})", name.as_str(), core_to_source(&value.node))
        }
        Core::Set(name, value) => {
            format!("(set! {} {})", name.as_str(), core_to_source(&value.node))
        }
        Core::Lambda { params, body } => {
            let mut s = String::new();
            for form in body {
                use std::fmt::Write;
                write!(&mut s, " {}", core_to_source(&form.node)).unwrap();
            }
            format!(
                "(lambda ({}){})",
                params
                    .iter()
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join(" "),
                s
            )
        }
        Core::App(func, args) => {
            let mut s = String::new();
            for arg in args {
                use std::fmt::Write;
                write!(&mut s, " {}", core_to_source(&arg.node)).unwrap();
            }
            format!("({}{})", core_to_source(&func.node), s)
        }
        Core::SyntaxDef(name, _) => format!("(define-syntax {} (syntax-rules ()))", name.as_str()),
        Core::Vector(elems) => format!(
            "#({})",
            elems
                .iter()
                .map(|e| sexp_to_source(&e.node))
                .collect::<Vec<_>>()
                .join(" ")
        ),
    }
}

fn sexp_to_source(sexp: &Sexp) -> String {
    match sexp {
        Sexp::Nil => "()".to_string(),
        Sexp::Boolean(true) => "#t".to_string(),
        Sexp::Boolean(false) => "#f".to_string(),
        Sexp::Number(n) => format_number(*n),
        Sexp::Character(' ') => "#\\space".to_string(),
        Sexp::Character('\n') => "#\\newline".to_string(),
        Sexp::Character(c) => format!("#\\{}", c),
        Sexp::String(s) => format!("\"{}\"", escape_string(s)),
        Sexp::Symbol(s) => s.as_str().to_string(),
        Sexp::Quote(inner) => format!("'{}", sexp_to_source(&inner.node)),
        Sexp::Quasiquote(inner) => format!("`{}", sexp_to_source(&inner.node)),
        Sexp::Unquote(inner) => format!(",{}", sexp_to_source(&inner.node)),
        Sexp::UnquoteSplicing(inner) => format!(",@{}", sexp_to_source(&inner.node)),
        Sexp::Vector(elems) => format!(
            "#({})",
            elems
                .iter()
                .map(|e| sexp_to_source(&e.node))
                .collect::<Vec<_>>()
                .join(" ")
        ),
        Sexp::Pair(_, _) => list_to_source(sexp),
    }
}

fn list_to_source(sexp: &Sexp) -> String {
    let mut parts = Vec::new();
    let mut current = sexp;
    loop {
        match current {
            Sexp::Pair(car, cdr) => {
                parts.push(sexp_to_source(&car.node));
                current = &cdr.node;
            }
            Sexp::Nil => return format!("({})", parts.join(" ")),
            other => return format!("({} . {})", parts.join(" "), sexp_to_source(other)),
        }
    }
}

fn format_number(n: f64) -> String {
    if n.is_finite() && n.fract() == 0.0 {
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
            c => out.push(c),
        }
    }
    out
}

fn encode_fixnum(value: f64) -> Result<i64, SchemeError> {
    if !value.is_finite() || value.fract() != 0.0 {
        return Err(SchemeError::Wasm(
            "direct Wasm immediate encoding supports finite integer numbers only".to_string(),
        ));
    }
    let n = value as i64;
    if !(-(0x1FFF_FFFF_i64)..=0x1FFF_FFFF).contains(&n) {
        return Err(SchemeError::Wasm("fixnum overflow".to_string()));
    }
    Ok((n << TAG_BITS) | TAG_FIXNUM)
}

fn encode_snapshot_module(
    entry_value: i64,
    result: &[u8],
    output: &[u8],
    data_offset: u32,
    min_pages: u32,
) -> Vec<u8> {
    let result_offset = data_offset;
    let output_offset = data_offset
        .saturating_add(result.len() as u32)
        .saturating_add(16);
    let required_bytes = output_offset
        .saturating_add(output.len() as u32)
        .max(result_offset.saturating_add(result.len() as u32));
    let pages_needed = required_bytes.saturating_add(65_535) / 65_536;
    let pages = min_pages.max(1).max(pages_needed.max(1));

    let mut module = Vec::new();
    module.extend_from_slice(b"\0asm");
    module.extend_from_slice(&[0x01, 0x00, 0x00, 0x00]);

    section(&mut module, 1, snapshot_type_section());
    section(&mut module, 3, snapshot_function_section());
    section(&mut module, 5, memory_section(pages));
    section(&mut module, 7, snapshot_export_section());
    section(
        &mut module,
        10,
        snapshot_code_section(
            entry_value,
            result_offset,
            result.len() as u32,
            output_offset,
            output.len() as u32,
        ),
    );
    let data = snapshot_data_section(result_offset, result, output_offset, output);
    if !data.is_empty() {
        section(&mut module, 11, data);
    }

    module
}

fn encode_runtime_imported_module(source: &[u8], options: &DirectWasmOptions) -> Vec<u8> {
    let source_offset = options.data_offset;

    let mut module = Vec::new();
    module.extend_from_slice(b"\0asm");
    module.extend_from_slice(&[0x01, 0x00, 0x00, 0x00]);

    section(&mut module, 1, runtime_type_section());
    section(&mut module, 2, runtime_import_section(options));
    section(&mut module, 3, runtime_function_section());
    section(&mut module, 7, runtime_export_section());
    section(
        &mut module,
        10,
        runtime_code_section(
            source_offset,
            source.len() as u32,
            options.max_steps,
            options.max_output_bytes,
        ),
    );
    section(&mut module, 11, data_section(source_offset, source));

    module
}

fn section(module: &mut Vec<u8>, id: u8, payload: Vec<u8>) {
    module.push(id);
    push_u32(module, payload.len() as u32);
    module.extend(payload);
}

fn runtime_type_section() -> Vec<u8> {
    let mut out = Vec::new();
    push_u32(&mut out, 3);
    out.push(0x60);
    push_u32(&mut out, 4);
    out.extend_from_slice(&[0x7f, 0x7f, 0x7f, 0x7f]);
    push_u32(&mut out, 1);
    out.push(0x7e);
    out.push(0x60);
    push_u32(&mut out, 0);
    push_u32(&mut out, 1);
    out.push(0x7e);
    out.push(0x60);
    push_u32(&mut out, 0);
    push_u32(&mut out, 1);
    out.push(0x7f);
    out
}

fn runtime_import_section(options: &DirectWasmOptions) -> Vec<u8> {
    let import = &options.runtime_import;
    let mut out = Vec::new();
    push_u32(&mut out, 2);
    push_name(&mut out, &import.module);
    push_name(&mut out, &import.memory);
    out.push(0x02);
    out.push(0x00);
    push_u32(&mut out, options.memory_min_pages.max(1));
    push_name(&mut out, &import.module);
    push_name(&mut out, &import.eval_source);
    out.push(0x00);
    push_u32(&mut out, 0);
    out
}

fn runtime_function_section() -> Vec<u8> {
    let mut out = Vec::new();
    push_u32(&mut out, 3);
    push_u32(&mut out, 1);
    push_u32(&mut out, 2);
    push_u32(&mut out, 2);
    out
}

fn runtime_export_section() -> Vec<u8> {
    let exports = [
        (ENTRY_EXPORT, 0x00, 1u32),
        (SOURCE_PTR_EXPORT, 0x00, 2u32),
        (SOURCE_LEN_EXPORT, 0x00, 3u32),
        (MEMORY_EXPORT, 0x02, 0u32),
    ];
    let mut out = Vec::new();
    push_u32(&mut out, exports.len() as u32);
    for (name, kind, index) in exports {
        push_name(&mut out, name);
        out.push(kind);
        push_u32(&mut out, index);
    }
    out
}

fn runtime_code_section(
    source_ptr: u32,
    source_len: u32,
    max_steps: u32,
    max_output_bytes: u32,
) -> Vec<u8> {
    let bodies = [
        runtime_entry_body(source_ptr, source_len, max_steps, max_output_bytes),
        func_body_i32(source_ptr as i32),
        func_body_i32(source_len as i32),
    ];
    let mut out = Vec::new();
    push_u32(&mut out, bodies.len() as u32);
    for body in bodies {
        push_u32(&mut out, body.len() as u32);
        out.extend(body);
    }
    out
}

fn runtime_entry_body(
    source_ptr: u32,
    source_len: u32,
    max_steps: u32,
    max_output_bytes: u32,
) -> Vec<u8> {
    let mut out = Vec::new();
    push_u32(&mut out, 0);
    out.push(0x41);
    push_i32(&mut out, source_ptr as i32);
    out.push(0x41);
    push_i32(&mut out, source_len as i32);
    out.push(0x41);
    push_i32(&mut out, max_steps as i32);
    out.push(0x41);
    push_i32(&mut out, max_output_bytes as i32);
    out.push(0x10);
    push_u32(&mut out, 0);
    out.push(0x0b);
    out
}

fn snapshot_type_section() -> Vec<u8> {
    let mut out = Vec::new();
    push_u32(&mut out, 2);
    out.push(0x60);
    push_u32(&mut out, 0);
    push_u32(&mut out, 1);
    out.push(0x7e);
    out.push(0x60);
    push_u32(&mut out, 0);
    push_u32(&mut out, 1);
    out.push(0x7f);
    out
}

fn snapshot_function_section() -> Vec<u8> {
    let mut out = Vec::new();
    push_u32(&mut out, 5);
    push_u32(&mut out, 0);
    for _ in 0..4 {
        push_u32(&mut out, 1);
    }
    out
}

fn memory_section(pages: u32) -> Vec<u8> {
    let mut out = Vec::new();
    push_u32(&mut out, 1);
    out.push(0x00);
    push_u32(&mut out, pages.max(1));
    out
}

fn snapshot_export_section() -> Vec<u8> {
    let exports = [
        (ENTRY_EXPORT, 0x00, 0u32),
        (RESULT_PTR_EXPORT, 0x00, 1u32),
        (RESULT_LEN_EXPORT, 0x00, 2u32),
        (OUTPUT_PTR_EXPORT, 0x00, 3u32),
        (OUTPUT_LEN_EXPORT, 0x00, 4u32),
        (MEMORY_EXPORT, 0x02, 0u32),
    ];
    let mut out = Vec::new();
    push_u32(&mut out, exports.len() as u32);
    for (name, kind, index) in exports {
        push_name(&mut out, name);
        out.push(kind);
        push_u32(&mut out, index);
    }
    out
}

fn snapshot_code_section(
    entry_value: i64,
    result_ptr: u32,
    result_len: u32,
    output_ptr: u32,
    output_len: u32,
) -> Vec<u8> {
    let bodies = [
        func_body_i64(entry_value),
        func_body_i32(result_ptr as i32),
        func_body_i32(result_len as i32),
        func_body_i32(output_ptr as i32),
        func_body_i32(output_len as i32),
    ];
    let mut out = Vec::new();
    push_u32(&mut out, bodies.len() as u32);
    for body in bodies {
        push_u32(&mut out, body.len() as u32);
        out.extend(body);
    }
    out
}

fn func_body_i64(value: i64) -> Vec<u8> {
    let mut out = Vec::new();
    push_u32(&mut out, 0);
    out.push(0x42);
    push_i64(&mut out, value);
    out.push(0x0b);
    out
}

fn func_body_i32(value: i32) -> Vec<u8> {
    let mut out = Vec::new();
    push_u32(&mut out, 0);
    out.push(0x41);
    push_i32(&mut out, value);
    out.push(0x0b);
    out
}

fn data_section(offset: u32, bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    push_u32(&mut out, 1);
    out.push(0x00);
    out.push(0x41);
    push_i32(&mut out, offset as i32);
    out.push(0x0b);
    push_u32(&mut out, bytes.len() as u32);
    out.extend_from_slice(bytes);
    out
}

fn snapshot_data_section(
    result_offset: u32,
    result: &[u8],
    output_offset: u32,
    output: &[u8],
) -> Vec<u8> {
    let mut segments = Vec::new();
    if !result.is_empty() {
        segments.push((result_offset, result));
    }
    if !output.is_empty() {
        segments.push((output_offset, output));
    }

    let mut out = Vec::new();
    push_u32(&mut out, segments.len() as u32);
    for (offset, bytes) in segments {
        out.push(0x00);
        out.push(0x41);
        push_i32(&mut out, offset as i32);
        out.push(0x0b);
        push_u32(&mut out, bytes.len() as u32);
        out.extend_from_slice(bytes);
    }
    out
}

fn push_name(out: &mut Vec<u8>, name: &str) {
    push_u32(out, name.len() as u32);
    out.extend_from_slice(name.as_bytes());
}

fn push_u32(out: &mut Vec<u8>, mut value: u32) {
    loop {
        let mut byte = (value & 0x7f) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if value == 0 {
            break;
        }
    }
}

fn push_i32(out: &mut Vec<u8>, value: i32) {
    push_i64(out, value as i64);
}

fn push_i64(out: &mut Vec<u8>, mut value: i64) {
    loop {
        let byte = (value as u8) & 0x7f;
        value >>= 7;
        let done = (value == 0 && (byte & 0x40) == 0) || (value == -1 && (byte & 0x40) != 0);
        if done {
            out.push(byte);
            break;
        }
        out.push(byte | 0x80);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_snapshot_accepts_full_subset_and_embeds_result() {
        let mut backend = DirectWasmBackend::new();
        let out = backend
            .compile_source(
                "(begin (define (make-adder n) (lambda (x) (+ x n))) ((make-adder 5) 3))",
            )
            .unwrap();
        assert_eq!(&out.bytes[..4], b"\0asm");
        assert_eq!(out.entry, ENTRY_EXPORT);
        assert_eq!(out.mode, DirectWasmMode::StandaloneSnapshot);
        assert_eq!(out.source_len, 0);
        assert_eq!(out.result_len, 1);
        assert!(out
            .bytes
            .windows(RESULT_PTR_EXPORT.len())
            .any(|w| w == RESULT_PTR_EXPORT.as_bytes()));
    }

    #[test]
    fn snapshot_mode_accepts_full_subset_shapes() {
        let mut backend = DirectWasmBackend::standalone_snapshot();
        let programs = [
            "(begin (define xs (list 1 2 3)) (car xs))",
            "(letrec ((even? (lambda (n) (if (= n 0) #t (odd? (- n 1))))) (odd? (lambda (n) (if (= n 0) #f (even? (- n 1)))))) (even? 4))",
            "(begin (define v (vector 1 2 3)) (vector-ref v 1))",
            "(begin (display \"hello\") (newline) 42)",
            "(begin (define s \"abc\") (string-set! s 1 #\\Z) s)",
        ];
        for program in programs {
            let out = backend.compile_source(program).unwrap();
            assert_eq!(out.mode, DirectWasmMode::StandaloneSnapshot);
            assert!(out.result_len > 0);
        }
    }

    #[test]
    fn runtime_mode_emits_imported_full_subset_module() {
        let mut backend = DirectWasmBackend::runtime_imported();
        let out = backend
            .compile_source(
                "(begin (define (make-adder n) (lambda (x) (+ x n))) ((make-adder 5) 3))",
            )
            .unwrap();
        assert_eq!(&out.bytes[..4], b"\0asm");
        assert_eq!(out.entry, ENTRY_EXPORT);
        assert_eq!(out.mode, DirectWasmMode::RuntimeImported);
        assert!(out.source_len > 0);
        assert!(out
            .bytes
            .windows(RUNTIME_IMPORT_MODULE.len())
            .any(|w| w == RUNTIME_IMPORT_MODULE.as_bytes()));
        assert!(out
            .bytes
            .windows(RUNTIME_EVAL_SOURCE_IMPORT.len())
            .any(|w| w == RUNTIME_EVAL_SOURCE_IMPORT.as_bytes()));
    }

    #[test]
    fn standalone_immediate_round_trips_immediates() {
        let mut backend = DirectWasmBackend::standalone_immediate();
        let out = backend.compile_source("(+ 2 5)").unwrap();
        assert_eq!(&out.bytes[..4], b"\0asm");
        assert_eq!(out.mode, DirectWasmMode::StandaloneImmediate);

        let raw = encode_value(&Value::Number(7.0)).unwrap();
        assert_eq!(decode_immediate(raw), Some(Value::Number(7.0)));
        assert_eq!(decode_immediate(BOOL_TRUE), Some(Value::Bool(true)));
        assert_eq!(decode_immediate(TAG_NIL), Some(Value::Nil));
    }

    #[test]
    fn standalone_immediate_rejects_full_subset_features() {
        let mut backend = DirectWasmBackend::standalone_immediate();
        let err = backend
            .compile_source("(begin (define x 1) x)")
            .unwrap_err();
        assert!(format!("{}", err).contains("full Scheme subset"));
    }

    #[test]
    fn heapref_decode_works() {
        let raw = encode_heapref(1024);
        assert_eq!(decode_heapref(raw), Some(1024));
        assert!(is_snapshot_ref(raw));
    }
}
