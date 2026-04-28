//! VM module - Virtual machine for executing bytecode
//!
//! Implements a stack-based virtual machine for executing compiled Scheme bytecode.

use crate::bytecode::{BytecodeFn, Instr};
use crate::heap::Heap;
use crate::value::{NativeProc, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::ops::DerefMut;
use std::rc::Rc;

/// VM runtime error
#[derive(Debug, Clone)]
pub struct VmError {
    pub message: String,
}

impl VmError {
    pub fn new(message: &str) -> Self {
        VmError {
            message: message.to_string(),
        }
    }
}

impl fmt::Display for VmError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "VmError: {}", self.message)
    }
}

impl std::error::Error for VmError {}

/// Result of VM execution
pub type VmResult = Result<Value, VmError>;

/// Unit result type for VM operations
pub type VmUnitResult = Result<(), VmError>;

/// Value stack for the VM
#[derive(Debug, Clone)]
pub struct Stack {
    slots: Vec<Value>,
}

impl Stack {
    pub fn new() -> Self {
        Stack { slots: Vec::new() }
    }

    pub fn push(&mut self, value: Value) {
        self.slots.push(value);
    }

    pub fn pop(&mut self) -> VmResult {
        self.slots
            .pop()
            .ok_or_else(|| VmError::new("stack underflow"))
    }

    pub fn peek(&self) -> VmResult {
        self.slots
            .last()
            .cloned()
            .ok_or_else(|| VmError::new("stack underflow"))
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    pub fn clear(&mut self) {
        self.slots.clear();
    }
}

impl Default for Stack {
    fn default() -> Self {
        Self::new()
    }
}

/// Call frame - represents a function call on the stack
#[derive(Debug, Clone)]
pub struct Frame {
    /// Bytecode function being executed
    pub fn_: BytecodeFn,
    /// Instruction pointer in the bytecode
    pub ip: usize,
    /// Number of local slots in this frame
    pub num_locals: usize,
    /// Captured environment from the closure that created this frame (for LoadLocal depth > 0)
    pub captured_env: Vec<Value>,
}

impl Frame {
    pub fn new(fn_: BytecodeFn) -> Self {
        let num_locals = fn_.num_locals;
        Frame {
            fn_,
            ip: 0,
            num_locals,
            captured_env: Vec::new(),
        }
    }
}

/// Global environment - maps names to values
#[derive(Debug, Clone)]
pub struct GlobalEnv {
    bindings: HashMap<String, Value>,
}

impl GlobalEnv {
    pub fn new() -> Self {
        GlobalEnv {
            bindings: HashMap::new(),
        }
    }

    pub fn define(&mut self, name: String, value: Value) {
        self.bindings.insert(name, value);
    }

    pub fn lookup(&self, name: &str) -> Option<&Value> {
        self.bindings.get(name)
    }

    pub fn set(&mut self, name: &str, value: Value) -> VmUnitResult {
        if self.bindings.contains_key(name) {
            self.bindings.insert(name.to_string(), value);
            Ok(())
        } else {
            Err(VmError::new(&format!("undefined global: {}", name)))
        }
    }

    /// Get all bindings as a vector of values for GC tracing
    pub fn all_values(&self) -> Vec<Value> {
        self.bindings.values().cloned().collect()
    }

    /// Check if the global environment has no bindings
    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }
}

impl Default for GlobalEnv {
    fn default() -> Self {
        Self::new()
    }
}

// =============================================================================
// Primitive procedures
// =============================================================================

/// Helper to extract numbers from values for arithmetic
fn extract_numbers(values: &[Value]) -> Result<Vec<f64>, String> {
    values
        .iter()
        .map(|v| {
            v.as_number()
                .ok_or_else(|| format!("expected number, got {}", v))
        })
        .collect()
}

/// Helper to extract two numbers for binary ops
fn extract_two_numbers(values: &[Value]) -> Result<(f64, f64), String> {
    if values.len() != 2 {
        return Err(format!("expected 2 arguments, got {}", values.len()));
    }
    let a = values[0]
        .as_number()
        .ok_or_else(|| format!("expected number, got {}", values[0]))?;
    let b = values[1]
        .as_number()
        .ok_or_else(|| format!("expected number, got {}", values[1]))?;
    Ok((a, b))
}

/// Primitive: +
fn prim_add(args: &[Value]) -> Result<Value, String> {
    if args.is_empty() {
        return Ok(Value::Number(0.0));
    }
    let nums = extract_numbers(args)?;
    Ok(Value::Number(nums.iter().sum()))
}

/// Primitive: length - only used for non-builtin path (let-bound/higher-order)
fn prim_length(args: &[Value]) -> Result<Value, String> {
    if args.len() != 1 {
        return Err("length expects 1 argument".to_string());
    }
    match &args[0] {
        Value::Nil => Ok(Value::Number(0.0)),
        Value::Pair(_, _) => Err("length requires VM heap access".to_string()),
        _ => Err("length expects a list".to_string()),
    }
}

/// Primitive: reverse - reverses a list (for let-bound/higher-order use)
fn prim_reverse(args: &[Value]) -> Result<Value, String> {
    if args.len() != 1 {
        return Err("reverse expects 1 argument".to_string());
    }
    Err("reverse requires VM heap access".to_string())
}

/// Primitive: append - variadic list concatenation (for let-bound/higher-order use)
fn prim_append(args: &[Value]) -> Result<Value, String> {
    if args.len() < 2 {
        return Err("append expects at least 2 arguments".to_string());
    }
    Err("append requires VM heap access".to_string())
}

/// Primitive: apply - apply procedure to arguments from list (for let-bound/higher-order use)
fn prim_apply(_args: &[Value]) -> Result<Value, String> {
    Err("apply requires VM heap access".to_string())
}

/// Primitive: map - map procedure over lists (for let-bound/higher-order use)
fn prim_map(_args: &[Value]) -> Result<Value, String> {
    Err("map requires VM heap access".to_string())
}

/// Primitive: list - build a list from arguments
/// Used when list is passed as a first-class value (e.g., to apply)
/// Note: list is primarily a compiler built-in via compile_builtin_list.
/// This runtime fallback handles edge cases where list is passed as a value.
fn prim_list(_args: &[Value]) -> Result<Value, String> {
    // This should not be reached in normal operation since list is compiled
    // via compile_builtin_list. If reached, it means list was passed as
    // a first-class value to something like (apply list '(1 2 3)).
    // Since we don't have VM heap access here, we cannot build the list.
    Err("list is a compiler built-in and cannot be called at runtime".to_string())
}

/// Primitive: -
fn prim_sub(args: &[Value]) -> Result<Value, String> {
    if args.is_empty() {
        return Err("- requires at least 1 argument".to_string());
    }
    if args.len() == 1 {
        let n = args[0]
            .as_number()
            .ok_or_else(|| format!("expected number, got {}", args[0]))?;
        return Ok(Value::Number(-n));
    }
    let nums = extract_numbers(args)?;
    // Left associative: (- 10 3 2) = ((10 - 3) - 2) = 5
    let mut result = nums[0];
    for n in &nums[1..] {
        result -= n;
    }
    Ok(Value::Number(result))
}

/// Primitive: *
fn prim_mul(args: &[Value]) -> Result<Value, String> {
    if args.is_empty() {
        return Ok(Value::Number(1.0));
    }
    let nums = extract_numbers(args)?;
    Ok(Value::Number(nums.iter().product()))
}

/// Primitive: /
fn prim_div(args: &[Value]) -> Result<Value, String> {
    if args.is_empty() {
        return Err("/ requires at least 1 argument".to_string());
    }
    if args.len() == 1 {
        let n = args[0]
            .as_number()
            .ok_or_else(|| format!("expected number, got {}", args[0]))?;
        return Ok(Value::Number(1.0 / n));
    }
    let nums = extract_numbers(args)?;
    // Left associative: (/ 24 2 3) = ((24 / 2) / 3) = 4
    let mut result = nums[0];
    for n in &nums[1..] {
        if *n == 0.0 {
            return Err("division by zero".to_string());
        }
        result /= n;
    }
    Ok(Value::Number(result))
}

/// Primitive: = (numeric equality)
fn prim_eq(args: &[Value]) -> Result<Value, String> {
    let (a, b) = extract_two_numbers(args)?;
    Ok(Value::Bool(a == b))
}

/// Primitive: < (less than)
fn prim_lt(args: &[Value]) -> Result<Value, String> {
    let (a, b) = extract_two_numbers(args)?;
    Ok(Value::Bool(a < b))
}

/// Primitive: > (greater than)
fn prim_gt(args: &[Value]) -> Result<Value, String> {
    let (a, b) = extract_two_numbers(args)?;
    Ok(Value::Bool(a > b))
}

/// Primitive: <= (less than or equal)
fn prim_le(args: &[Value]) -> Result<Value, String> {
    let (a, b) = extract_two_numbers(args)?;
    Ok(Value::Bool(a <= b))
}

/// Primitive: >= (greater than or equal)
fn prim_ge(args: &[Value]) -> Result<Value, String> {
    let (a, b) = extract_two_numbers(args)?;
    Ok(Value::Bool(a >= b))
}

/// Primitive: cons
fn prim_cons(args: &[Value]) -> Result<Value, String> {
    if args.len() != 2 {
        return Err("cons expects exactly 2 arguments".to_string());
    }
    let _cdr = &args[1];
    let _car = &args[0];
    Err("cons should be compiled to AllocPair, not called as primitive".to_string())
}

/// Primitive: car
fn prim_car(args: &[Value]) -> Result<Value, String> {
    if args.len() != 1 {
        return Err("car expects exactly 1 argument".to_string());
    }
    let pair = &args[0];
    match pair {
        Value::Pair(_, _) => {
            Err("car should be compiled to LoadCar, not called as primitive".to_string())
        }
        _ => Err("car expects a pair".to_string()),
    }
}

/// Primitive: cdr
fn prim_cdr(args: &[Value]) -> Result<Value, String> {
    if args.len() != 1 {
        return Err("cdr expects exactly 1 argument".to_string());
    }
    let pair = &args[0];
    match pair {
        Value::Pair(_, _) => {
            Err("cdr should be compiled to LoadCdr, not called as primitive".to_string())
        }
        _ => Err("cdr expects a pair".to_string()),
    }
}

/// Install all standard primitives into the global environment
fn install_primitives(globals: &mut GlobalEnv) {
    use crate::value::NativeProc;

    globals.define(
        "+".to_string(),
        Value::Native(NativeProc::new("+", None, prim_add)),
    );
    globals.define(
        "-".to_string(),
        Value::Native(NativeProc::new("-", None, prim_sub)),
    );
    globals.define(
        "*".to_string(),
        Value::Native(NativeProc::new("*", None, prim_mul)),
    );
    globals.define(
        "/".to_string(),
        Value::Native(NativeProc::new("/", None, prim_div)),
    );
    globals.define(
        "=".to_string(),
        Value::Native(NativeProc::new("=", None, prim_eq)),
    );
    globals.define(
        "<".to_string(),
        Value::Native(NativeProc::new("<", None, prim_lt)),
    );
    globals.define(
        ">".to_string(),
        Value::Native(NativeProc::new(">", None, prim_gt)),
    );
    globals.define(
        "<=".to_string(),
        Value::Native(NativeProc::new("<=", None, prim_le)),
    );
    globals.define(
        ">=".to_string(),
        Value::Native(NativeProc::new(">=", None, prim_ge)),
    );

    // List primitives
    globals.define(
        "cons".to_string(),
        Value::Native(NativeProc::new("cons", Some(2), prim_cons)),
    );
    globals.define(
        "car".to_string(),
        Value::Native(NativeProc::new("car", Some(1), prim_car)),
    );
    globals.define(
        "cdr".to_string(),
        Value::Native(NativeProc::new("cdr", Some(1), prim_cdr)),
    );
    globals.define(
        "length".to_string(),
        Value::Native(NativeProc::new("length", Some(1), prim_length)),
    );
    globals.define(
        "reverse".to_string(),
        Value::Native(NativeProc::new("reverse", Some(1), prim_reverse)),
    );
    globals.define(
        "append".to_string(),
        Value::Native(NativeProc::new("append", None, prim_append)),
    );
    globals.define(
        "apply".to_string(),
        Value::Native(NativeProc::new("apply", None, prim_apply)),
    );
    globals.define(
        "map".to_string(),
        Value::Native(NativeProc::new("map", None, prim_map)),
    );
    globals.define(
        "list".to_string(),
        Value::Native(NativeProc::new("list", None, prim_list)),
    );
    globals.define(
        "for-each".to_string(),
        Value::Native(NativeProc::new("for-each", None, |_args| {
            Err("for-each requires VM heap access".to_string())
        })),
    );
    globals.define(
        "assoc".to_string(),
        Value::Native(NativeProc::new("assoc", Some(2), |_args| {
            Err("assoc requires VM heap access".to_string())
        })),
    );
    globals.define(
        "memq".to_string(),
        Value::Native(NativeProc::new("memq", Some(2), |_args| {
            Err("memq requires VM heap access".to_string())
        })),
    );
    globals.define(
        "member".to_string(),
        Value::Native(NativeProc::new("member", Some(2), |_args| {
            Err("member requires VM heap access".to_string())
        })),
    );
    globals.define(
        "values".to_string(),
        Value::Native(NativeProc::new("values", None, |_args| {
            Err("values requires VM dispatch".to_string())
        })),
    );
    globals.define(
        "null?".to_string(),
        Value::Native(NativeProc::new("null?", Some(1), |args| {
            if args.len() != 1 {
                return Err("null? expects 1 argument".to_string());
            }
            Ok(Value::Bool(args[0].is_nil()))
        })),
    );
    globals.define(
        "not".to_string(),
        Value::Native(NativeProc::new("not", Some(1), |args| {
            if args.len() != 1 {
                return Err("not expects 1 argument".to_string());
            }
            Ok(Value::Bool(args[0].as_bool() == Some(false)))
        })),
    );

    // Type predicates
    globals.define(
        "boolean?".to_string(),
        Value::Native(NativeProc::new("boolean?", Some(1), |args| {
            if args.len() != 1 {
                return Err("boolean? expects 1 argument".to_string());
            }
            Ok(Value::Bool(args[0].is_bool()))
        })),
    );
    globals.define(
        "number?".to_string(),
        Value::Native(NativeProc::new("number?", Some(1), |args| {
            if args.len() != 1 {
                return Err("number? expects 1 argument".to_string());
            }
            Ok(Value::Bool(args[0].is_number()))
        })),
    );
    globals.define(
        "symbol?".to_string(),
        Value::Native(NativeProc::new("symbol?", Some(1), |args| {
            if args.len() != 1 {
                return Err("symbol? expects 1 argument".to_string());
            }
            Ok(Value::Bool(args[0].is_symbol()))
        })),
    );
    globals.define(
        "pair?".to_string(),
        Value::Native(NativeProc::new("pair?", Some(1), |args| {
            if args.len() != 1 {
                return Err("pair? expects 1 argument".to_string());
            }
            Ok(Value::Bool(args[0].is_pair()))
        })),
    );
    globals.define(
        "string?".to_string(),
        Value::Native(NativeProc::new("string?", Some(1), |args| {
            if args.len() != 1 {
                return Err("string? expects 1 argument".to_string());
            }
            Ok(Value::Bool(args[0].is_string()))
        })),
    );
    globals.define(
        "procedure?".to_string(),
        Value::Native(NativeProc::new("procedure?", Some(1), |args| {
            if args.len() != 1 {
                return Err("procedure? expects 1 argument".to_string());
            }
            Ok(Value::Bool(matches!(
                args[0],
                Value::Closure(_) | Value::Native(_)
            )))
        })),
    );
    globals.define(
        "char?".to_string(),
        Value::Native(NativeProc::new("char?", Some(1), |args| {
            if args.len() != 1 {
                return Err("char? expects 1 argument".to_string());
            }
            Ok(Value::Bool(args[0].is_char()))
        })),
    );
    globals.define(
        "vector?".to_string(),
        Value::Native(NativeProc::new("vector?", Some(1), |args| {
            if args.len() != 1 {
                return Err("vector? expects 1 argument".to_string());
            }
            Ok(Value::Bool(args[0].is_vector()))
        })),
    );

    // String primitives
    globals.define(
        "string-length".to_string(),
        Value::Native(NativeProc::new("string-length", Some(1), |args| {
            if args.len() != 1 {
                return Err("string-length expects 1 argument".to_string());
            }
            match args[0].as_string() {
                Some(s) => Ok(Value::Number(s.len() as f64)),
                None => Err("string-length expects a string".to_string()),
            }
        })),
    );
    globals.define(
        "string-ref".to_string(),
        Value::Native(NativeProc::new("string-ref", Some(2), |args| {
            if args.len() != 2 {
                return Err("string-ref expects 2 arguments".to_string());
            }
            let s = match args[0].as_string() {
                Some(s) => s,
                None => return Err("string-ref expects a string as first argument".to_string()),
            };
            let idx = args[1]
                .as_number()
                .ok_or("string-ref expects a number as second argument")?;
            let idx = idx as usize;
            if idx >= s.len() {
                return Err("string-ref index out of bounds".to_string());
            }
            let ch = s.chars().nth(idx).ok_or("string-ref index out of bounds")?;
            Ok(Value::Char(ch))
        })),
    );

    globals.define(
        "string-append".to_string(),
        Value::Native(NativeProc::new("string-append", None, |_args| {
            Err("string-append requires VM dispatch".to_string())
        })),
    );
    globals.define(
        "substring".to_string(),
        Value::Native(NativeProc::new("substring", Some(3), |_args| {
            Err("substring requires VM dispatch".to_string())
        })),
    );
    globals.define(
        "string-copy".to_string(),
        Value::Native(NativeProc::new("string-copy", Some(1), |_args| {
            Err("string-copy requires VM dispatch".to_string())
        })),
    );

    // Equality primitives
    globals.define(
        "eq?".to_string(),
        Value::Native(NativeProc::new("eq?", Some(2), |args| {
            if args.len() != 2 {
                return Err("eq? expects 2 arguments".to_string());
            }
            Ok(Value::Bool(args[0] == args[1]))
        })),
    );
    globals.define(
        "eqv?".to_string(),
        Value::Native(NativeProc::new("eqv?", Some(2), |args| {
            if args.len() != 2 {
                return Err("eqv? expects 2 arguments".to_string());
            }
            Ok(Value::Bool(args[0] == args[1]))
        })),
    );
    globals.define(
        "equal?".to_string(),
        Value::Native(NativeProc::new("equal?", Some(2), |args| {
            if args.len() != 2 {
                return Err("equal? expects 2 arguments".to_string());
            }
            Ok(Value::Bool(args[0] == args[1]))
        })),
    );

    // Vector primitives
    globals.define(
        "make-vector".to_string(),
        Value::Native(NativeProc::new("make-vector", None, |args| {
            match args.len() {
                1 => {
                    let size = args[0].as_number().ok_or("make-vector expects a number")? as usize;
                    let indices = vec![0; size]; // Allocate slots but leave uninitialized
                    Ok(Value::Vector(indices))
                }
                2 => {
                    let size = args[0].as_number().ok_or("make-vector expects a number")? as usize;
                    let fill = args[1].clone();
                    let mut indices = Vec::with_capacity(size);
                    // We need to allocate 'size' slots filled with 'fill'
                    // For simplicity, we'll use a vector of handle indices
                    if let Some(heap) = &mut None::<&Rc<RefCell<Heap>>> {
                        for _ in 0..size {
                            let handle = heap.borrow_mut().alloc(fill.clone());
                            indices.push(handle.index());
                        }
                    }
                    // Since we don't have heap access here, return a vector with size slots
                    // The VM will handle initialization via instructions
                    indices = vec![0; size];
                    Ok(Value::Vector(indices))
                }
                _ => Err("make-vector expects 1 or 2 arguments".to_string()),
            }
        })),
    );

    globals.define(
        "vector".to_string(),
        Value::Native(NativeProc::new("vector", None, |_args| {
            // Vector literal: elements are already on stack, just need to package them
            // This is called at runtime where the elements are on the VM stack
            // For native call, we'd need a different approach - return a marker
            // that the compiler handles specially
            Err("vector should be called via bytecode, not directly".to_string())
        })),
    );

    globals.define(
        "vector-ref".to_string(),
        Value::Native(NativeProc::new("vector-ref", Some(2), |args| {
            if args.len() != 2 {
                return Err("vector-ref expects 2 arguments".to_string());
            }
            let idx = args[1]
                .as_number()
                .ok_or("vector-ref expects a number as index")? as usize;
            match &args[0] {
                Value::Vector(indices) => {
                    if idx >= indices.len() {
                        return Err("vector-ref index out of bounds".to_string());
                    }
                    // For now, return a placeholder - actual element access needs heap
                    Ok(Value::Number(idx as f64)) // Placeholder
                }
                _ => Err("vector-ref expects a vector".to_string()),
            }
        })),
    );

    globals.define(
        "vector-set!".to_string(),
        Value::Native(NativeProc::new("vector-set!", Some(3), |args| {
            if args.len() != 3 {
                return Err("vector-set! expects 3 arguments".to_string());
            }
            let idx = args[1]
                .as_number()
                .ok_or("vector-set! expects a number as index")? as usize;
            match &args[0] {
                Value::Vector(indices) => {
                    if idx >= indices.len() {
                        return Err("vector-set! index out of bounds".to_string());
                    }
                    Ok(Value::Nil) // Placeholder - actual mutation needs heap
                }
                _ => Err("vector-set! expects a vector".to_string()),
            }
        })),
    );

    globals.define(
        "vector-length".to_string(),
        Value::Native(NativeProc::new("vector-length", Some(1), |args| {
            if args.len() != 1 {
                return Err("vector-length expects 1 argument".to_string());
            }
            match &args[0] {
                Value::Vector(indices) => Ok(Value::Number(indices.len() as f64)),
                _ => Err("vector-length expects a vector".to_string()),
            }
        })),
    );

    // Output primitives - write to the output buffer
    globals.define(
        "display".to_string(),
        Value::Native(NativeProc::new("display", Some(1), |args| {
            if args.len() != 1 {
                return Err("display expects 1 argument".to_string());
            }
            // display returns the value unchanged (for chaining) but also appends to output
            // The actual output routing happens via VM's output mechanism
            Ok(args[0].clone())
        })),
    );

    globals.define(
        "write".to_string(),
        Value::Native(NativeProc::new("write", Some(1), |args| {
            if args.len() != 1 {
                return Err("write expects 1 argument".to_string());
            }
            // write returns the value unchanged but outputs in external representation
            Ok(args[0].clone())
        })),
    );

    globals.define(
        "newline".to_string(),
        Value::Native(NativeProc::new("newline", Some(0), |_args| Ok(Value::Nil))),
    );

    // Error primitive
    globals.define(
        "error".to_string(),
        Value::Native(NativeProc::new("error", None, |args| {
            if args.is_empty() {
                return Err("error expects at least a message".to_string());
            }
            // Build error message from arguments
            let msg = args
                .iter()
                .map(|v| v.to_display())
                .collect::<Vec<_>>()
                .join(" ");
            Ok(Value::Error(msg))
        })),
    );
}

/// Local environment - accesses locals within a frame
#[derive(Debug, Clone)]
pub struct LocalEnv {
    /// Values stored as locals (first num_params are args, rest are locals)
    locals: Vec<Value>,
}

impl LocalEnv {
    pub fn new(num_locals: usize) -> Self {
        LocalEnv {
            locals: vec![Value::Uninitialized; num_locals],
        }
    }

    pub fn get(&self, slot: usize) -> VmResult {
        self.locals
            .get(slot)
            .cloned()
            .ok_or_else(|| VmError::new("invalid local slot"))
    }

    pub fn set(&mut self, slot: usize, value: Value) -> VmUnitResult {
        if slot < self.locals.len() {
            self.locals[slot] = value;
            Ok(())
        } else {
            Err(VmError::new("invalid local slot"))
        }
    }
}

/// Closure - a function with its captured environment
#[derive(Debug, Clone)]
pub struct VmClosure {
    pub fn_: BytecodeFn,
    pub env: Vec<Value>, // Captured values for free variables
}

impl VmClosure {
    pub fn new(fn_: BytecodeFn, env: Vec<Value>) -> Self {
        VmClosure { fn_, env }
    }
}

/// VM state
#[allow(dead_code)]
pub struct Vm {
    /// Value stack
    stack: Stack,
    /// Call frames
    frames: Vec<Frame>,
    /// Local environments for each frame
    locals: Vec<LocalEnv>,
    /// Captured environment stack (for LoadLocal depth > 0)
    /// Each entry corresponds to a frame in the call stack
    capt_env_stack: Vec<Vec<Value>>,
    /// Global environment
    globals: GlobalEnv,
    /// Value constants
    constants: Vec<Value>,
    /// Nested functions (BytecodeFn) for closures
    functions: Vec<BytecodeFn>,
    /// Heap for allocation (wrapped in `Rc<RefCell>` for shared access)
    heap: Option<Rc<RefCell<Heap>>>,
    /// Output buffer for display/write/newline
    output_buffer: String,
    /// Whether the VM is running
    running: bool,
    /// Execution step counter (for detecting infinite loops)
    step_count: usize,
    /// Maximum steps before forced halt (0 = unlimited)
    max_steps: usize,
    /// Frame-depth barrier used for synchronous closure invocation from native helpers
    return_barrier: Option<usize>,
}

impl Vm {
    pub fn new() -> Self {
        let mut globals = GlobalEnv::new();
        install_primitives(&mut globals);
        Vm {
            stack: Stack::new(),
            frames: Vec::new(),
            locals: Vec::new(),
            capt_env_stack: Vec::new(),
            globals,
            constants: Vec::new(),
            functions: Vec::new(),
            heap: None,
            output_buffer: String::new(),
            running: false,
            step_count: 0,
            max_steps: 0, // 0 = unlimited
            return_barrier: None,
        }
    }

    /// Define a global value
    pub fn define_global(&mut self, name: String, value: Value) {
        self.globals.define(name, value);
    }

    /// Install standard primitives into the global environment
    pub fn install_primitives(&mut self) {
        install_primitives(&mut self.globals);
    }

    /// Load a global by name
    pub fn load_global(&self, name: &str) -> VmResult {
        self.globals
            .lookup(name)
            .cloned()
            .ok_or_else(|| VmError::new(&format!("undefined global: {}", name)))
    }

    /// Store to a global by name
    pub fn store_global(&mut self, name: &str, value: Value) -> VmUnitResult {
        self.globals.set(name, value)
    }

    /// Get the output buffer and clear it
    pub fn take_output(&mut self) -> String {
        std::mem::take(&mut self.output_buffer)
    }

    /// Clear the output buffer
    pub fn clear_output(&mut self) {
        self.output_buffer.clear();
    }

    /// Clear the constants pool
    pub fn clear_constants(&mut self) {
        self.constants.clear();
    }

    /// Clear the value stack
    pub fn clear_stack(&mut self) {
        self.stack.clear();
    }

    /// Add a constant value
    pub fn add_constant(&mut self, value: Value) -> u32 {
        let idx = self.constants.len() as u32;
        self.constants.push(value);
        idx
    }

    /// Set nested functions for closure resolution
    pub fn set_functions(&mut self, funcs: Vec<BytecodeFn>) {
        self.functions = funcs;
    }

    /// Allocate a value on the VM's heap (if available)
    pub fn alloc(&mut self, value: Value) -> Option<crate::value::Handle> {
        self.heap.as_ref().map(|h| h.borrow_mut().alloc(value))
    }

    /// Set the heap for this VM
    pub fn set_heap(&mut self, heap: Rc<RefCell<Heap>>) {
        self.heap = Some(heap);
    }

    /// Get reference to the heap
    pub fn heap(&self) -> Option<&Rc<RefCell<Heap>>> {
        self.heap.as_ref()
    }

    /// Get current frame's locals as a slice (for GC root collection)
    pub fn get_frame_locals(&self) -> &[Value] {
        self.locals
            .last()
            .map(|env| env.locals.as_slice())
            .unwrap_or(&[])
    }

    /// Get the global environment reference (for GC root collection)
    pub fn get_globals(&self) -> &GlobalEnv {
        &self.globals
    }

    /// Get the constants table (for GC root collection)
    pub fn get_constants(&self) -> &[Value] {
        &self.constants
    }

    /// Get the captured environment stack (for GC root collection)
    pub fn get_capt_env_stack(&self) -> &[Vec<Value>] {
        &self.capt_env_stack
    }

    /// Set maximum execution steps (0 = unlimited)
    pub fn set_max_steps(&mut self, max: usize) {
        self.max_steps = max;
    }

    /// Get current step count
    pub fn get_step_count(&self) -> usize {
        self.step_count
    }

    /// Get current max_steps setting
    pub fn max_steps(&self) -> usize {
        self.max_steps
    }

    /// Reset step counter (typically called before execution)
    pub fn reset_step_count(&mut self) {
        self.step_count = 0;
    }

    /// Set global environment
    #[allow(dead_code)]
    pub fn set_globals(&mut self, globals: GlobalEnv) {
        self.globals = globals;
    }

    /// Load a function into the VM (for direct execution)
    #[allow(dead_code)]
    pub fn load_function(&mut self, mut fn_: BytecodeFn) {
        fn_.setNumLocals(0);
        let frame = Frame::new(fn_);
        self.frames.push(frame);
        self.locals.push(LocalEnv::new(0));
    }

    /// Run the currently loaded function (must call load_function first)
    #[allow(dead_code)]
    pub fn run_loaded(&mut self) -> VmResult {
        self.running = true;
        let result = self.execute_inner();
        self.running = false;
        self.frames.pop();
        self.locals.pop();
        result
    }

    /// Run a bytecode function (convenience wrapper)
    #[allow(dead_code)]
    pub fn run_with_bytecode(&mut self, fn_: BytecodeFn) -> VmResult {
        self.load_function(fn_);
        self.run_loaded()
    }

    /// Pop the result from the stack
    pub fn pop_result(&mut self) -> Value {
        self.stack.pop().unwrap_or(Value::Nil)
    }

    /// Run a bytecode function
    pub fn run(&mut self, fn_: BytecodeFn) -> VmResult {
        self.run_with_args(fn_, vec![])
    }

    /// Run a bytecode function with arguments
    pub fn run_with_args(&mut self, mut fn_: BytecodeFn, args: Vec<Value>) -> VmResult {
        // Set up initial frame
        self.return_barrier = None;
        fn_.setNumLocals(args.len() + (fn_.num_locals.saturating_sub(fn_.arity)));
        let frame = Frame::new(fn_);
        let num_locals = frame.num_locals;

        self.frames.push(frame);
        self.locals.push(LocalEnv::new(num_locals));

        // Reset step counter for fresh execution
        self.step_count = 0;

        // Initialize arguments as locals
        for (i, arg) in args.into_iter().enumerate() {
            if let Some(local_env) = self.locals.last_mut() {
                local_env.set(i, arg)?;
            }
        }

        // Execute until Halt
        let result = self.execute();

        self.running = false;
        self.frames.pop();
        self.locals.pop();

        result
    }

    /// Execute the current frame until Halt
    fn execute(&mut self) -> VmResult {
        self.running = true;
        let result = self.execute_inner();
        self.running = false;
        self.frames.pop();
        self.locals.pop();
        result
    }

    /// Inner execute loop
    fn execute_inner(&mut self) -> VmResult {
        loop {
            // Check step limit
            if self.max_steps > 0 {
                self.step_count += 1;
                if self.step_count > self.max_steps {
                    return Err(VmError::new("execution step limit exceeded"));
                }
            }

            let frame = self
                .frames
                .last_mut()
                .ok_or_else(|| VmError::new("no frame"))?;
            let ip = frame.ip;

            if ip >= frame.fn_.instructions.len() {
                return Err(VmError::new("fell off end of bytecode"));
            }

            let instr = &frame.fn_.instructions[ip].clone();
            frame.ip += 1;

            match instr {
                Instr::Halt => {
                    return self.stack.pop();
                }

                Instr::Const(idx) => {
                    let idx = *idx as usize;
                    if idx < self.constants.len() {
                        self.stack.push(self.constants[idx].clone());
                    } else {
                        return Err(VmError::new("constant out of bounds"));
                    }
                }

                Instr::Nil => self.stack.push(Value::Nil),
                Instr::True => self.stack.push(Value::Bool(true)),
                Instr::False => self.stack.push(Value::Bool(false)),

                Instr::LoadGlobal(idx) => {
                    // LoadGlobal(idx) uses idx to look up a Symbol in the constants table,
                    // then looks up that symbol's name in the globals environment
                    let idx = *idx as usize;
                    if let Some(Value::Symbol(sym)) = self.constants.get(idx) {
                        let name = sym.as_str();
                        match self.globals.lookup(name) {
                            Some(v) => self.stack.push(v.clone()),
                            None => {
                                return Err(VmError::new(&format!("undefined global: {}", name)))
                            }
                        }
                    } else {
                        return Err(VmError::new(&format!(
                            "LoadGlobal: index {} does not contain a symbol",
                            idx
                        )));
                    }
                }

                Instr::StoreGlobal(idx) | Instr::DefineGlobal(idx) => {
                    // StoreGlobal/DefineGlobal pop a value and store it in globals
                    // idx points to a Symbol in the constants table
                    let value = self.stack.pop()?;
                    let idx = *idx as usize;
                    if let Some(Value::Symbol(sym)) = self.constants.get(idx) {
                        let name = sym.as_str();
                        if self.globals.lookup(name).is_some() {
                            self.globals.set(name, value)?;
                        } else {
                            self.globals.define(name.to_string(), value);
                        }
                    } else {
                        return Err(VmError::new(&format!(
                            "Store/DefineGlobal: index {} does not contain a symbol",
                            idx
                        )));
                    }
                }

                Instr::LoadLocal(depth, slot) => {
                    let depth = *depth as usize;
                    let slot = *slot as usize;
                    if depth == 0 {
                        if let Some(local_env) = self.locals.last() {
                            let value = local_env.get(slot)?.clone();
                            self.stack.push(value);
                        } else {
                            self.stack.push(Value::Nil);
                        }
                    } else {
                        // Load from captured environment stack
                        // depth 1 = capt_env_stack[0], depth 2 = capt_env_stack[1], etc.
                        let stack_depth = depth - 1;
                        if stack_depth < self.capt_env_stack.len()
                            && slot < self.capt_env_stack[stack_depth].len()
                        {
                            self.stack
                                .push(self.capt_env_stack[stack_depth][slot].clone());
                        } else {
                            self.stack.push(Value::Nil);
                        }
                    }
                }

                Instr::CaptureLocal(slot) => {
                    // Capture a local value at closure creation time
                    // Reads from the current frame's locals at the given slot
                    let slot = *slot as usize;
                    if let Some(local_env) = self.locals.last() {
                        if slot < local_env.locals.len() {
                            self.stack.push(local_env.locals[slot].clone());
                        } else {
                            self.stack.push(Value::Nil);
                        }
                    } else {
                        self.stack.push(Value::Nil);
                    }
                }

                Instr::LoadCapturedVar(slot) => {
                    // Load from current frame's captured environment (closure's env)
                    let slot = *slot as usize;
                    if let Some(frame) = self.frames.last() {
                        if slot < frame.captured_env.len() {
                            self.stack.push(frame.captured_env[slot].clone());
                        } else {
                            self.stack.push(Value::Nil);
                        }
                    } else {
                        self.stack.push(Value::Nil);
                    }
                }

                Instr::StoreLocal(depth, slot) => {
                    let depth = *depth as usize;
                    let slot = *slot as usize;
                    let value = self.stack.pop()?;
                    if depth == 0 {
                        if let Some(local_env) = self.locals.last_mut() {
                            local_env.set(slot, value)?;
                        }
                    }
                }

                Instr::Call(num_args) => {
                    let num_args = *num_args as usize;
                    self.call(num_args)?;
                }

                Instr::TailCall(num_args) => {
                    let num_args = *num_args as usize;
                    self.tail_call(num_args)?;
                }

                Instr::Return => {
                    let _frame = self
                        .frames
                        .pop()
                        .ok_or_else(|| VmError::new("no frame to return from"))?;
                    self.locals.pop();
                    // Only pop capt_env_stack if we pushed one (i.e., if we called a closure)
                    if !self.capt_env_stack.is_empty() {
                        self.capt_env_stack.pop();
                    }
                    let result = self.stack.pop()?;

                    if let Some(barrier) = self.return_barrier {
                        if self.frames.len() == barrier {
                            return Ok(result);
                        }
                    }

                    if self.frames.is_empty() {
                        return Ok(result);
                    }
                    self.stack.push(result);
                    continue;
                }

                Instr::Jump(offset) => {
                    let offset = *offset as usize;
                    let frame = self
                        .frames
                        .last_mut()
                        .ok_or_else(|| VmError::new("no frame"))?;
                    frame.ip = offset;
                }

                Instr::JumpIfFalse(offset) => {
                    let offset = *offset as usize;
                    let frame = self
                        .frames
                        .last_mut()
                        .ok_or_else(|| VmError::new("no frame"))?;
                    let cond = self.stack.pop()?;
                    if !cond.is_truthy() {
                        frame.ip = offset;
                    }
                }

                Instr::Pop => {
                    self.stack.pop()?;
                }

                Instr::MakeClosure(func_idx, num_captured) => {
                    let func_idx = *func_idx as usize;
                    let num_captured = *num_captured as usize;
                    // Pop captured values from stack (free variables)
                    let mut captured = Vec::new();
                    for _ in 0..num_captured {
                        captured.push(self.stack.pop()?);
                    }
                    captured.reverse();

                    // Look up the BytecodeFn in VM's functions table directly
                    // func_idx is the index into the nested functions table set via set_functions()
                    if func_idx >= self.functions.len() {
                        return Err(VmError::new("closure function index out of bounds"));
                    }
                    let nested_fn = self.functions[func_idx].clone();

                    // Create closure with captured environment
                    let closure = Value::Closure(crate::value::Closure::new(
                        nested_fn.arity,
                        nested_fn,
                        captured.clone(),
                    ));

                    // Push closure value onto stack
                    self.stack.push(closure);
                }

                Instr::Add => {
                    let b = self.stack.pop()?;
                    let a = self.stack.pop()?;
                    match (a, b) {
                        (Value::Number(n1), Value::Number(n2)) => {
                            self.stack.push(Value::Number(n1 + n2));
                        }
                        _ => return Err(VmError::new("add expects two numbers")),
                    }
                }

                Instr::Sub => {
                    let b = self.stack.pop()?;
                    let a = self.stack.pop()?;
                    match (a, b) {
                        (Value::Number(n1), Value::Number(n2)) => {
                            self.stack.push(Value::Number(n1 - n2));
                        }
                        _ => return Err(VmError::new("sub expects two numbers")),
                    }
                }

                Instr::Mul => {
                    let b = self.stack.pop()?;
                    let a = self.stack.pop()?;
                    match (a, b) {
                        (Value::Number(n1), Value::Number(n2)) => {
                            self.stack.push(Value::Number(n1 * n2));
                        }
                        _ => return Err(VmError::new("mul expects two numbers")),
                    }
                }

                Instr::Div => {
                    let b = self.stack.pop()?;
                    let a = self.stack.pop()?;
                    match (a, b) {
                        (Value::Number(n1), Value::Number(n2)) => {
                            if n2 == 0.0 {
                                return Err(VmError::new("division by zero"));
                            }
                            self.stack.push(Value::Number(n1 / n2));
                        }
                        _ => return Err(VmError::new("div expects two numbers")),
                    }
                }

                Instr::NumEq => {
                    let b = self.stack.pop()?;
                    let a = self.stack.pop()?;
                    let result = a == b;
                    self.stack.push(Value::Bool(result));
                }

                Instr::NumLt => {
                    let b = self.stack.pop()?;
                    let a = self.stack.pop()?;
                    match (a, b) {
                        (Value::Number(n1), Value::Number(n2)) => {
                            self.stack.push(Value::Bool(n1 < n2));
                        }
                        _ => return Err(VmError::new("NumLt expects two numbers")),
                    }
                }

                Instr::NumGt => {
                    let b = self.stack.pop()?;
                    let a = self.stack.pop()?;
                    match (a, b) {
                        (Value::Number(n1), Value::Number(n2)) => {
                            self.stack.push(Value::Bool(n1 > n2));
                        }
                        _ => return Err(VmError::new("NumGt expects two numbers")),
                    }
                }

                Instr::NumLe => {
                    let b = self.stack.pop()?;
                    let a = self.stack.pop()?;
                    match (a, b) {
                        (Value::Number(n1), Value::Number(n2)) => {
                            self.stack.push(Value::Bool(n1 <= n2));
                        }
                        _ => return Err(VmError::new("NumLe expects two numbers")),
                    }
                }

                Instr::NumGe => {
                    let b = self.stack.pop()?;
                    let a = self.stack.pop()?;
                    match (a, b) {
                        (Value::Number(n1), Value::Number(n2)) => {
                            self.stack.push(Value::Bool(n1 >= n2));
                        }
                        _ => return Err(VmError::new("NumGe expects two numbers")),
                    }
                }

                Instr::AllocPair => {
                    let cdr = self.stack.pop()?;
                    let car = self.stack.pop()?;
                    // Allocate pair on heap: store car and cdr values separately
                    // Use alloc_with_gc to trigger GC at allocation points
                    match self.heap.as_mut() {
                        Some(heap) => {
                            let car_handle = heap.borrow_mut().alloc_with_gc(car.clone());
                            let cdr_handle = heap.borrow_mut().alloc_with_gc(cdr.clone());
                            // Value::Pair stores indices to the heap locations
                            self.stack
                                .push(Value::Pair(car_handle.index(), cdr_handle.index()));
                        }
                        None => return Err(VmError::new("no heap available for allocation")),
                    }
                }

                Instr::LoadCar => {
                    let pair = self.stack.pop()?;
                    match pair {
                        Value::Pair(car_idx, _) => match self.heap.as_mut() {
                            Some(heap) => {
                                if car_idx < heap.borrow_mut().len() {
                                    let handle = crate::value::Handle(car_idx);
                                    let car_value = (*heap.borrow_mut().get(&handle)).clone();
                                    self.stack.push(car_value);
                                } else {
                                    return Err(VmError::new("car index out of bounds"));
                                }
                            }
                            None => return Err(VmError::new("no heap available")),
                        },
                        _ => return Err(VmError::new("car expects a pair")),
                    }
                }

                Instr::LoadCdr => {
                    let pair = self.stack.pop()?;
                    match pair {
                        Value::Pair(_, cdr_idx) => match self.heap.as_mut() {
                            Some(heap) => {
                                if cdr_idx < heap.borrow_mut().len() {
                                    let handle = crate::value::Handle(cdr_idx);
                                    let cdr_value = (*heap.borrow_mut().get(&handle)).clone();
                                    self.stack.push(cdr_value);
                                } else {
                                    return Err(VmError::new("cdr index out of bounds"));
                                }
                            }
                            None => return Err(VmError::new("no heap available")),
                        },
                        _ => return Err(VmError::new("cdr expects a pair")),
                    }
                }

                Instr::StoreCar => {
                    let new_car = self.stack.pop()?;
                    let pair = self.stack.pop()?;
                    match pair {
                        Value::Pair(car_idx, cdr_idx) => {
                            match self.heap.as_mut() {
                                Some(heap) => {
                                    if car_idx < heap.borrow_mut().len() {
                                        let handle = crate::value::Handle(car_idx);
                                        *heap.borrow_mut().get_mut(&handle).deref_mut() = new_car;
                                        // Push the pair back (set-car! returns the pair)
                                        self.stack.push(Value::Pair(car_idx, cdr_idx));
                                    } else {
                                        return Err(VmError::new("car index out of bounds"));
                                    }
                                }
                                None => return Err(VmError::new("no heap available")),
                            }
                        }
                        _ => return Err(VmError::new("set-car! expects a pair")),
                    }
                }

                Instr::StoreCdr => {
                    let new_cdr = self.stack.pop()?;
                    let pair = self.stack.pop()?;
                    match pair {
                        Value::Pair(car_idx, cdr_idx) => {
                            match self.heap.as_mut() {
                                Some(heap) => {
                                    if cdr_idx < heap.borrow_mut().len() {
                                        let handle = crate::value::Handle(cdr_idx);
                                        *heap.borrow_mut().get_mut(&handle).deref_mut() = new_cdr;
                                        // Push the pair back (set-cdr! returns the pair)
                                        self.stack.push(Value::Pair(car_idx, cdr_idx));
                                    } else {
                                        return Err(VmError::new("cdr index out of bounds"));
                                    }
                                }
                                None => return Err(VmError::new("no heap available")),
                            }
                        }
                        _ => return Err(VmError::new("set-cdr! expects a pair")),
                    }
                }

                Instr::CheckList => {
                    let value = self.stack.pop()?;
                    let is_list = self.is_proper_list(&value);
                    self.stack.push(Value::Bool(is_list));
                }

                Instr::AllocVector(n) => {
                    let n = *n as usize;
                    let mut indices = Vec::with_capacity(n);
                    for _ in 0..n {
                        let value = self.stack.pop()?;
                        match self.heap.as_mut() {
                            Some(heap) => {
                                let handle = heap.borrow_mut().alloc_with_gc(value);
                                indices.push(handle.index());
                            }
                            None => return Err(VmError::new("no heap available for allocation")),
                        }
                    }
                    indices.reverse();
                    self.stack.push(Value::Vector(indices));
                }

                Instr::AllocVectorDynamic => {
                    // Stack has: size (as Number)
                    let size_val = self.stack.pop()?;
                    let size = size_val
                        .as_number()
                        .ok_or_else(|| VmError::new("AllocVectorDynamic expects a number"))?
                        as usize;
                    let mut indices = Vec::with_capacity(size);
                    for _ in 0..size {
                        match self.heap.as_mut() {
                            Some(heap) => {
                                let handle = heap.borrow_mut().alloc_with_gc(Value::Nil); // Initialize with Nil
                                indices.push(handle.index());
                            }
                            None => return Err(VmError::new("no heap available for allocation")),
                        }
                    }
                    self.stack.push(Value::Vector(indices));
                }

                Instr::LoadVectorElement(idx) => {
                    let idx = *idx as usize;
                    let vector = self.stack.pop()?;
                    match vector {
                        Value::Vector(indices) => {
                            if idx < indices.len() {
                                let elem_idx = indices[idx];
                                match self.heap.as_mut() {
                                    Some(heap) => {
                                        let handle = crate::value::Handle(elem_idx);
                                        let elem_value = heap
                                            .borrow_mut()
                                            .replace(&handle, Value::Uninitialized);
                                        self.stack.push(elem_value);
                                    }
                                    None => return Err(VmError::new("no heap available")),
                                }
                            } else {
                                return Err(VmError::new("vector index out of bounds"));
                            }
                        }
                        _ => return Err(VmError::new("vector-ref expects a vector")),
                    }
                }

                Instr::StoreVectorElement(idx) => {
                    let idx = *idx as usize;
                    let value = self.stack.pop()?;
                    let vector = self.stack.pop()?;
                    match vector {
                        Value::Vector(indices) => {
                            if idx < indices.len() {
                                let elem_idx = indices[idx];
                                match self.heap.as_mut() {
                                    Some(heap) => {
                                        let handle = crate::value::Handle(elem_idx);
                                        *heap.borrow_mut().get_mut(&handle).deref_mut() = value;
                                    }
                                    None => return Err(VmError::new("no heap available")),
                                }
                                self.stack.push(Value::Vector(indices));
                            } else {
                                return Err(VmError::new("vector index out of bounds"));
                            }
                        }
                        _ => return Err(VmError::new("vector-set! expects a vector")),
                    }
                }

                Instr::VecLength => {
                    let vector = self.stack.pop()?;
                    match vector {
                        Value::Vector(indices) => {
                            self.stack.push(Value::Number(indices.len() as f64));
                        }
                        _ => return Err(VmError::new("vector-length expects a vector")),
                    }
                }

                Instr::Length => {
                    let value = self.stack.pop()?;
                    let len = self.list_to_vec(&value, "Length")?.len();
                    self.stack.push(Value::Number(len as f64));
                }

                Instr::Reverse => {
                    let value = self.stack.pop()?;
                    let mut elements = self.list_to_vec(&value, "Reverse")?;
                    elements.reverse();
                    let result = self.build_list_from_values(&elements)?;
                    self.stack.push(result);
                }

                Instr::Append(n) => {
                    let n = *n as usize;
                    let mut lists = Vec::with_capacity(n);
                    for _ in 0..n {
                        lists.push(self.stack.pop()?);
                    }
                    lists.reverse();
                    let result = self.primitive_append(lists)?;
                    self.stack.push(result);
                }

                Instr::Apply(n) => {
                    let n = *n as usize;
                    if n < 2 {
                        return Err(VmError::new(
                            "Apply expects a procedure and final argument list",
                        ));
                    }
                    let list_arg = self.stack.pop()?;
                    let mut fixed_args = Vec::with_capacity(n - 2);
                    for _ in 0..(n - 2) {
                        fixed_args.push(self.stack.pop()?);
                    }
                    fixed_args.reverse();
                    let proc = self.stack.pop()?;
                    let mut call_args = fixed_args;
                    call_args.extend(self.list_to_vec(&list_arg, "Apply")?);
                    let result = self.invoke_callable(proc, call_args)?;
                    self.stack.push(result);
                }

                Instr::Map(n) => {
                    let n = *n as usize;
                    let proc = self.stack.pop()?;
                    let mut lists = Vec::with_capacity(n);
                    for _ in 0..n {
                        lists.push(self.stack.pop()?);
                    }
                    lists.reverse();
                    let result = self.primitive_map(proc, lists, true)?;
                    self.stack.push(result);
                }

                Instr::Output => {
                    let value = self.stack.pop()?;
                    // Append display representation to output buffer
                    match &value {
                        Value::Nil => self.output_buffer.push('\n'),
                        _ => self.output_buffer.push_str(&value.to_display()),
                    }
                    // Push value back (for chaining in display expressions)
                    self.stack.push(value);
                }

                Instr::OutputDisplay => {
                    let value = self.stack.pop()?;
                    // Append display representation (no quotes on strings) to output buffer
                    match &value {
                        Value::Nil => self.output_buffer.push('\n'),
                        _ => {
                            let display_str = if let Some(heap_ref) = self.heap() {
                                let heap = heap_ref.borrow();
                                value.to_display_form_with_heap(Some(&heap))
                            } else {
                                value.to_display_form()
                            };
                            self.output_buffer.push_str(&display_str);
                        }
                    }
                    // Push value back (for chaining in display expressions)
                    self.stack.push(value);
                }

                Instr::OutputWrite => {
                    let value = self.stack.pop()?;
                    // Append write representation (quoted strings) to output buffer
                    match &value {
                        Value::Nil => self.output_buffer.push('\n'),
                        _ => {
                            let write_str = if let Some(heap_ref) = self.heap() {
                                let heap = heap_ref.borrow();
                                value.to_write_with_heap(Some(&heap))
                            } else {
                                value.to_write()
                            };
                            self.output_buffer.push_str(&write_str);
                        }
                    }
                    // Push value back (for chaining in write expressions)
                    self.stack.push(value);
                }
            }
        }
    }

    fn heap_ref(&self, context: &str) -> Result<Rc<RefCell<Heap>>, VmError> {
        self.heap
            .as_ref()
            .cloned()
            .ok_or_else(|| VmError::new(&format!("{}: no heap", context)))
    }

    fn heap_value(&self, idx: usize, context: &str) -> VmResult {
        let heap = self.heap_ref(context)?;
        if idx >= heap.borrow().len() {
            return Err(VmError::new(&format!(
                "{}: invalid heap reference",
                context
            )));
        }
        let value = {
            let heap_borrow = heap.borrow();
            let value_ref = heap_borrow.get(&crate::value::Handle(idx));
            (*value_ref).clone()
        };
        Ok(value)
    }

    fn build_list_from_values(&mut self, values: &[Value]) -> VmResult {
        let heap = self.heap_ref("list")?;
        let mut result = Value::Nil;
        for value in values.iter().rev() {
            let car = heap.borrow_mut().alloc_with_gc(value.clone());
            let cdr = heap.borrow_mut().alloc_with_gc(result);
            result = Value::Pair(car.index(), cdr.index());
        }
        Ok(result)
    }

    fn list_to_vec(&self, value: &Value, context: &str) -> Result<Vec<Value>, VmError> {
        let mut result = Vec::new();
        let mut current = value.clone();
        loop {
            match current {
                Value::Nil => return Ok(result),
                Value::Pair(car_idx, cdr_idx) => {
                    result.push(self.heap_value(car_idx, context)?);
                    current = self.heap_value(cdr_idx, context)?;
                }
                _ => {
                    return Err(VmError::new(&format!(
                        "{}: expected a proper list",
                        context
                    )))
                }
            }
        }
    }

    fn list_step(&self, value: &Value, context: &str) -> Result<Option<(Value, Value)>, VmError> {
        match value {
            Value::Nil => Ok(None),
            Value::Pair(car_idx, cdr_idx) => {
                let car = self.heap_value(*car_idx, context)?;
                let cdr = self.heap_value(*cdr_idx, context)?;
                Ok(Some((car, cdr)))
            }
            _ => Err(VmError::new(&format!(
                "{}: expected a proper list",
                context
            ))),
        }
    }

    fn primitive_append(&mut self, args: Vec<Value>) -> VmResult {
        if args.is_empty() {
            return Ok(Value::Nil);
        }
        if args.len() == 1 {
            // Scheme append with one argument returns that argument unchanged.
            self.list_to_vec(&args[0], "append")?;
            return Ok(args[0].clone());
        }

        let mut elements = Vec::new();
        for arg in &args {
            elements.extend(self.list_to_vec(arg, "append")?);
        }
        self.build_list_from_values(&elements)
    }

    fn primitive_apply(&mut self, args: Vec<Value>) -> VmResult {
        if args.len() < 2 {
            return Err(VmError::new(
                "apply expects a procedure and a final argument list",
            ));
        }
        let proc = args[0].clone();
        let mut call_args = args[1..args.len() - 1].to_vec();
        let final_list = args.last().cloned().unwrap_or(Value::Nil);
        call_args.extend(self.list_to_vec(&final_list, "apply")?);
        self.invoke_callable(proc, call_args)
    }

    fn primitive_map(
        &mut self,
        proc: Value,
        mut lists: Vec<Value>,
        collect_results: bool,
    ) -> VmResult {
        if lists.is_empty() {
            return Err(VmError::new("map expects at least one list"));
        }

        let mut results = Vec::new();
        loop {
            let mut call_args = Vec::with_capacity(lists.len());
            let mut next_lists = Vec::with_capacity(lists.len());
            for list in &lists {
                match self.list_step(list, "map")? {
                    Some((car, cdr)) => {
                        call_args.push(car);
                        next_lists.push(cdr);
                    }
                    None => {
                        return if collect_results {
                            self.build_list_from_values(&results)
                        } else {
                            Ok(Value::Nil)
                        };
                    }
                }
            }

            let value = self.invoke_callable(proc.clone(), call_args)?;
            if collect_results {
                results.push(value);
            }
            lists = next_lists;
        }
    }

    fn primitive_assoc(&self, key: &Value, alist: &Value) -> VmResult {
        let mut current = alist.clone();
        loop {
            match self.list_step(&current, "assoc")? {
                Some((entry, next)) => match entry.clone() {
                    Value::Pair(car_idx, _) => {
                        let entry_key = self.heap_value(car_idx, "assoc")?;
                        if self.scheme_equal(&entry_key, key) {
                            return Ok(entry);
                        }
                        current = next;
                    }
                    _ => return Err(VmError::new("assoc expects an association list")),
                },
                None => return Ok(Value::Bool(false)),
            }
        }
    }

    fn primitive_member(&self, key: &Value, list: &Value, use_equal: bool) -> VmResult {
        let mut current = list.clone();
        loop {
            match self.list_step(&current, "member")? {
                Some((item, next)) => {
                    let matches = if use_equal {
                        self.scheme_equal(&item, key)
                    } else {
                        item == *key
                    };
                    if matches {
                        return Ok(current);
                    }
                    current = next;
                }
                None => return Ok(Value::Bool(false)),
            }
        }
    }

    fn scheme_equal(&self, a: &Value, b: &Value) -> bool {
        match (a, b) {
            (Value::Pair(_, _), Value::Pair(_, _)) => {
                match (self.list_to_vec(a, "equal?"), self.list_to_vec(b, "equal?")) {
                    (Ok(left), Ok(right)) => {
                        left.len() == right.len()
                            && left
                                .iter()
                                .zip(right.iter())
                                .all(|(x, y)| self.scheme_equal(x, y))
                    }
                    _ => a == b,
                }
            }
            (Value::Vector(left), Value::Vector(right)) => {
                left.len() == right.len()
                    && left.iter().zip(right.iter()).all(|(x, y)| {
                        match (self.heap_value(*x, "equal?"), self.heap_value(*y, "equal?")) {
                            (Ok(xv), Ok(yv)) => self.scheme_equal(&xv, &yv),
                            _ => false,
                        }
                    })
            }
            _ => a == b,
        }
    }

    fn invoke_native(&mut self, native: NativeProc, args: Vec<Value>) -> VmResult {
        if let Some(arity) = native.arity {
            if args.len() != arity {
                return Err(VmError::new(&format!(
                    "{} expects {} argument(s), got {}",
                    native.name,
                    arity,
                    args.len()
                )));
            }
        }

        match native.name.as_str() {
            "cons" => {
                let heap = self.heap_ref("cons")?;
                let car = heap.borrow_mut().alloc_with_gc(args[0].clone());
                let cdr = heap.borrow_mut().alloc_with_gc(args[1].clone());
                Ok(Value::Pair(car.index(), cdr.index()))
            }
            "car" => match &args[0] {
                Value::Pair(car_idx, _) => self.heap_value(*car_idx, "car"),
                Value::Nil => Ok(Value::Nil),
                _ => Err(VmError::new("car expects a pair")),
            },
            "cdr" => match &args[0] {
                Value::Pair(_, cdr_idx) => self.heap_value(*cdr_idx, "cdr"),
                Value::Nil => Ok(Value::Nil),
                _ => Err(VmError::new("cdr expects a pair")),
            },
            "list" => self.build_list_from_values(&args),
            "length" => {
                if args.len() != 1 {
                    return Err(VmError::new("length expects 1 argument"));
                }
                Ok(Value::Number(
                    self.list_to_vec(&args[0], "length")?.len() as f64
                ))
            }
            "reverse" => {
                if args.len() != 1 {
                    return Err(VmError::new("reverse expects 1 argument"));
                }
                let mut values = self.list_to_vec(&args[0], "reverse")?;
                values.reverse();
                self.build_list_from_values(&values)
            }
            "append" => self.primitive_append(args),
            "apply" => self.primitive_apply(args),
            "map" => {
                if args.len() < 2 {
                    return Err(VmError::new(
                        "map expects a procedure and at least one list",
                    ));
                }
                self.primitive_map(args[0].clone(), args[1..].to_vec(), true)
            }
            "for-each" => {
                if args.len() < 2 {
                    return Err(VmError::new(
                        "for-each expects a procedure and at least one list",
                    ));
                }
                self.primitive_map(args[0].clone(), args[1..].to_vec(), false)
            }
            "assoc" => {
                if args.len() != 2 {
                    return Err(VmError::new("assoc expects 2 arguments"));
                }
                self.primitive_assoc(&args[0], &args[1])
            }
            "memq" => {
                if args.len() != 2 {
                    return Err(VmError::new("memq expects 2 arguments"));
                }
                self.primitive_member(&args[0], &args[1], false)
            }
            "member" => {
                if args.len() != 2 {
                    return Err(VmError::new("member expects 2 arguments"));
                }
                self.primitive_member(&args[0], &args[1], true)
            }
            "string-append" => {
                let mut out = String::new();
                for arg in args {
                    match arg {
                        Value::String(s) => out.push_str(&s),
                        _ => return Err(VmError::new("string-append expects strings")),
                    }
                }
                Ok(Value::String(out))
            }
            "substring" => {
                if args.len() != 3 {
                    return Err(VmError::new("substring expects 3 arguments"));
                }
                let s = args[0]
                    .as_string()
                    .ok_or_else(|| VmError::new("substring expects a string"))?;
                let start = args[1]
                    .as_number()
                    .ok_or_else(|| VmError::new("substring expects numeric start"))?
                    as usize;
                let end = args[2]
                    .as_number()
                    .ok_or_else(|| VmError::new("substring expects numeric end"))?
                    as usize;
                let chars: Vec<char> = s.chars().collect();
                if start > end || end > chars.len() {
                    return Err(VmError::new("substring indices out of bounds"));
                }
                Ok(Value::String(chars[start..end].iter().collect()))
            }
            "string-copy" => {
                if args.len() != 1 {
                    return Err(VmError::new("string-copy expects 1 argument"));
                }
                match &args[0] {
                    Value::String(s) => Ok(Value::String(s.clone())),
                    _ => Err(VmError::new("string-copy expects a string")),
                }
            }
            "values" => match args.len() {
                0 => Ok(Value::Nil),
                1 => Ok(args[0].clone()),
                _ => self.build_list_from_values(&args),
            },
            "equal?" => {
                if args.len() != 2 {
                    return Err(VmError::new("equal? expects 2 arguments"));
                }
                Ok(Value::Bool(self.scheme_equal(&args[0], &args[1])))
            }
            "display" => {
                if args.len() != 1 {
                    return Err(VmError::new("display expects 1 argument"));
                }
                let display_str = if let Some(heap_ref) = self.heap() {
                    let heap = heap_ref.borrow();
                    args[0].to_display_form_with_heap(Some(&heap))
                } else {
                    args[0].to_display_form()
                };
                self.output_buffer.push_str(&display_str);
                Ok(args[0].clone())
            }
            "write" => {
                if args.len() != 1 {
                    return Err(VmError::new("write expects 1 argument"));
                }
                let write_str = if let Some(heap_ref) = self.heap() {
                    let heap = heap_ref.borrow();
                    args[0].to_write_with_heap(Some(&heap))
                } else {
                    args[0].to_write()
                };
                self.output_buffer.push_str(&write_str);
                Ok(args[0].clone())
            }
            "newline" => {
                if !args.is_empty() {
                    return Err(VmError::new("newline expects no arguments"));
                }
                self.output_buffer.push('\n');
                Ok(Value::Nil)
            }
            _ => (native.func)(&args).map_err(|s| VmError::new(&s)),
        }
    }

    fn invoke_callable(&mut self, func: Value, args: Vec<Value>) -> VmResult {
        match func {
            Value::Closure(closure) => {
                let mut closure_fn = closure.fn_.clone();
                let arity = closure_fn.arity;
                if args.len() != arity {
                    return Err(VmError::new(&format!(
                        "closure expects {} argument(s), got {}",
                        arity,
                        args.len()
                    )));
                }
                let num_locals = closure_fn.num_locals.max(arity).max(args.len());
                closure_fn.setNumLocals(num_locals);
                let mut frame = Frame::new(closure_fn);
                frame.captured_env = closure.env.clone();

                let base_frame_count = self.frames.len();
                self.frames.push(frame);
                self.locals.push(LocalEnv::new(num_locals));
                self.capt_env_stack.push(closure.env.clone());

                if let Some(local_env) = self.locals.last_mut() {
                    for (slot, arg) in args.into_iter().enumerate() {
                        local_env.set(slot, arg)?;
                    }
                }

                let previous_barrier = self.return_barrier;
                self.return_barrier = Some(base_frame_count);
                let result = self.execute_inner();
                self.return_barrier = previous_barrier;
                result
            }
            Value::Native(native) => self.invoke_native(native, args),
            _ => Err(VmError::new(&format!("not a callable value: {:?}", func))),
        }
    }

    /// Call a function with the given number of arguments on the stack.
    /// The stack convention is [arg1, arg2, ..., argN, function].
    fn call(&mut self, num_args: usize) -> VmUnitResult {
        let func = self.stack.pop()?;
        let mut args = Vec::with_capacity(num_args);
        for _ in 0..num_args {
            args.push(self.stack.pop()?);
        }
        args.reverse();
        let result = self.invoke_callable(func, args)?;
        self.stack.push(result);
        Ok(())
    }

    /// Tail call - replace current frame for closures and use normal native dispatch.
    fn tail_call(&mut self, num_args: usize) -> VmUnitResult {
        let func = self.stack.pop()?;
        let mut args = Vec::with_capacity(num_args);
        for _ in 0..num_args {
            args.push(self.stack.pop()?);
        }
        args.reverse();

        match func {
            Value::Closure(closure) => {
                let mut closure_fn = closure.fn_.clone();
                let arity = closure_fn.arity;
                if args.len() != arity {
                    return Err(VmError::new(&format!(
                        "closure expects {} argument(s), got {}",
                        arity,
                        args.len()
                    )));
                }
                let num_locals = closure_fn.num_locals.max(arity).max(args.len());
                closure_fn.setNumLocals(num_locals);
                if let Some(frame) = self.frames.last_mut() {
                    let mut new_frame = Frame::new(closure_fn);
                    new_frame.captured_env = closure.env.clone();
                    *frame = new_frame;
                }
                if let Some(local_env) = self.locals.last_mut() {
                    *local_env = LocalEnv::new(num_locals);
                    for (slot, arg) in args.into_iter().enumerate() {
                        local_env.set(slot, arg)?;
                    }
                }
                if !self.capt_env_stack.is_empty() {
                    self.capt_env_stack.pop();
                }
                self.capt_env_stack.push(closure.env);
                Ok(())
            }
            Value::Native(native) => {
                let result = self.invoke_native(native, args)?;
                self.stack.push(result);
                Ok(())
            }
            _ => Err(VmError::new(&format!(
                "not a callable value in tail_call: {:?}",
                func
            ))),
        }
    }

    /// Check if a value is a proper list (nil-terminated chain of pairs)
    fn is_proper_list(&self, value: &Value) -> bool {
        let mut current = value.clone();
        loop {
            match current {
                Value::Nil => return true,
                Value::Pair(_, cdr_idx) => match self.heap_value(cdr_idx, "list?") {
                    Ok(next) => current = next,
                    Err(_) => return false,
                },
                _ => return false,
            }
        }
    }
}

impl Default for Vm {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stack_push_pop() {
        let mut stack = Stack::new();
        stack.push(Value::Number(42.0));
        assert_eq!(stack.len(), 1);
        let val = stack.pop().unwrap();
        assert_eq!(val, Value::Number(42.0));
        assert!(stack.is_empty());
    }

    #[test]
    fn test_stack_underflow() {
        let mut stack = Stack::new();
        assert!(stack.pop().is_err());
    }

    #[test]
    fn test_global_env() {
        let mut env = GlobalEnv::new();
        env.define("x".to_string(), Value::Number(42.0));
        assert_eq!(env.lookup("x"), Some(&Value::Number(42.0)));
        assert_eq!(env.lookup("y"), None);
    }

    #[test]
    fn test_local_env() {
        let mut env = LocalEnv::new(3);
        env.set(0, Value::Number(1.0)).unwrap();
        env.set(1, Value::Number(2.0)).unwrap();
        assert_eq!(env.get(0).unwrap(), Value::Number(1.0));
        assert_eq!(env.get(1).unwrap(), Value::Number(2.0));
        assert!(env.get(5).is_err());
    }

    #[test]
    fn test_vm_define_global() {
        let mut vm = Vm::new();
        vm.define_global("x".to_string(), Value::Number(100.0));
        assert_eq!(vm.load_global("x").unwrap(), Value::Number(100.0));
    }

    #[test]
    fn test_vm_simple_bytecode() {
        let mut vm = Vm::new();
        vm.add_constant(Value::Number(42.0));

        let mut fn_ = BytecodeFn::new(0);
        fn_.addInstr(Instr::Const(0));
        fn_.addInstr(Instr::Halt);

        let result = vm.run(fn_);
        assert!(result.is_ok());
    }

    #[test]
    fn test_vm_add_bytecode() {
        let mut vm = Vm::new();
        vm.add_constant(Value::Number(1.0));
        vm.add_constant(Value::Number(2.0));

        let mut fn_ = BytecodeFn::new(0);
        fn_.addInstr(Instr::Const(0));
        fn_.addInstr(Instr::Const(1));
        fn_.addInstr(Instr::Add);
        fn_.addInstr(Instr::Halt);

        let result = vm.run(fn_).unwrap();
        assert_eq!(result, Value::Number(3.0));
    }

    #[test]
    fn test_vm_error() {
        let err = VmError::new("test error");
        assert!(err.to_string().contains("test error"));
    }

    #[test]
    fn test_closure_creation() {
        let fn_ = BytecodeFn::new(0);
        let closure = VmClosure::new(fn_, vec![]);
        assert_eq!(closure.env.len(), 0);
    }
}
