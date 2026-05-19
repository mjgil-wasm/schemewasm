//! schemewasm-vm - Virtual machine and runtime for Scheme WASM
//!
//! This crate provides the VM execution engine, heap allocator with GC,
//! primitive procedures, output handling, and resource limits.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

pub use schemewasm_bytecode::{BytecodeFn as VmBytecodeFn, Instr, VerifyError};
pub use schemewasm_core::{NativeProc, Span, Spanned, Symbol, Value};

// ============================================================================
// Heap
// ============================================================================

/// Heap slot states
#[derive(Debug, Clone, PartialEq)]
enum HeapSlot {
    Value(Value),
    Free,
}

/// Generational heap for Scheme values with free-list allocation
#[derive(Debug)]
pub struct Heap {
    slots: Vec<HeapSlot>,
    free_list: Vec<usize>,
    next_generation: usize,
    allocation_count: usize,
    gc_count: usize,
}

impl Heap {
    pub fn new() -> Self {
        Heap {
            slots: Vec::new(),
            free_list: Vec::new(),
            next_generation: 1,
            allocation_count: 0,
            gc_count: 0,
        }
    }

    /// Allocate a value on the heap, returns slot index
    pub fn alloc(&mut self, value: Value) -> usize {
        self.allocation_count += 1;
        if let Some(index) = self.free_list.pop() {
            self.slots[index] = HeapSlot::Value(value);
            index
        } else {
            let index = self.slots.len();
            self.slots.push(HeapSlot::Value(value));
            index
        }
    }

    /// Get a value from the heap by slot index
    pub fn get(&self, index: usize) -> Option<&Value> {
        self.slots.get(index).and_then(|slot| match slot {
            HeapSlot::Value(v) => Some(v),
            HeapSlot::Free => None,
        })
    }

    /// Get a mutable reference to a value
    #[allow(dead_code)]
    pub fn get_mut(&mut self, index: usize) -> Option<&mut Value> {
        self.slots.get_mut(index).and_then(|slot| match slot {
            HeapSlot::Value(v) => Some(v),
            HeapSlot::Free => None,
        })
    }

    /// Free a slot (mark as available for reuse)
    #[allow(dead_code)]
    pub fn free(&mut self, index: usize) {
        if index < self.slots.len() {
            self.slots[index] = HeapSlot::Free;
            self.free_list.push(index);
        }
    }

    /// Get number of live slots
    #[allow(dead_code)]
    pub fn live_count(&self) -> usize {
        self.slots
            .iter()
            .filter(|s| matches!(s, HeapSlot::Value(_)))
            .count()
    }

    /// Get number of free slots
    #[allow(dead_code)]
    pub fn free_count(&self) -> usize {
        self.free_list.len()
    }

    /// Get total allocation count
    #[allow(dead_code)]
    pub fn allocation_count(&self) -> usize {
        self.allocation_count
    }

    /// Get GC run count
    #[allow(dead_code)]
    pub fn gc_count(&self) -> usize {
        self.gc_count
    }

    /// Clear all slots (for reset)
    pub fn clear(&mut self) {
        self.slots.clear();
        self.free_list.clear();
        self.next_generation = 1;
        self.allocation_count = 0;
    }

    /// Trace all live values in the heap, calling f on each Value's slot indices
    pub fn trace<F>(&self, mut f: F)
    where
        F: FnMut(usize),
    {
        for (i, slot) in self.slots.iter().enumerate() {
            if let HeapSlot::Value(v) = slot {
                Self::trace_value(v, &mut f);
                f(i); // mark the slot itself
            }
        }
    }

    fn trace_value(v: &Value, f: &mut dyn FnMut(usize)) {
        match v {
            Value::Pair(car_idx, cdr_idx) => {
                f(*car_idx);
                f(*cdr_idx);
            }
            Value::Vector(elems) => {
                for &elem_idx in elems {
                    f(elem_idx);
                }
            }
            Value::Closure(clo) => {
                for &env_idx in &clo.env {
                    f(env_idx);
                }
            }
            Value::Symbol(_)
            | Value::Number(_)
            | Value::Bool(_)
            | Value::Char(_)
            | Value::String(_)
            | Value::Nil
            | Value::Native(_)
            | Value::Uninitialized
            | Value::Error(_) => {
                // immediates or non-heap types - nothing to trace
            }
        }
    }
}

impl Default for Heap {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Frame
// ============================================================================

/// A stack frame for function calls
#[derive(Debug)]
struct Frame {
    /// Bytecode function being executed
    func: VmBytecodeFn,
    /// Program counter
    pc: usize,
    /// Local slots (variables in this frame) - indices into heap
    locals: Vec<usize>,
    /// Saved stack height at frame entry
    #[allow(dead_code)]
    saved_stack_height: usize,
}

impl Frame {
    fn new(func: VmBytecodeFn, saved_stack_height: usize) -> Self {
        let num_locals = func.num_locals;
        Frame {
            func,
            pc: 0,
            locals: vec![0; num_locals],
            saved_stack_height,
        }
    }

    /// Get bytecode constant index from frame's constants
    #[allow(dead_code)]
    fn get_bytecode_constant_index(&self, idx: usize) -> Option<u32> {
        self.func.constants.get(idx).copied()
    }
}

// ============================================================================
// VM
// ============================================================================

/// Virtual machine for executing Scheme bytecode
pub struct Vm {
    /// Heap for value storage
    heap: Rc<RefCell<Heap>>,
    /// Operand stack (slot indices referring to heap values)
    stack: Vec<usize>,
    /// Call frames
    frames: Vec<Frame>,
    /// Global slots (top-level bindings) - indices into heap
    globals: Vec<usize>,
    /// Nested functions (for closures)
    nested_funcs: Vec<VmBytecodeFn>,
    /// Constant values
    constants: Vec<Value>,
    /// Output buffer
    output: String,
    /// Step counter
    step_count: usize,
    /// Maximum steps (0 = unlimited)
    max_steps: usize,
    /// Maximum stack depth
    max_stack_depth: usize,
    /// Maximum output bytes
    max_output_bytes: usize,
    /// Maximum heap objects (0 = unlimited)
    max_heap_objects: usize,
    /// Whether to run GC
    gc_enabled: bool,
}

/// Primitive names to their global indices (must match compiler's find_global)
const PRIMITIVE_INDICES: &[(&str, usize)] = &[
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

impl Vm {
    pub fn new() -> Self {
        let heap = Rc::new(RefCell::new(Heap::new()));
        let mut vm = Vm {
            heap,
            stack: Vec::new(),
            frames: Vec::new(),
            globals: Vec::new(),
            nested_funcs: Vec::new(),
            constants: Vec::new(),
            output: String::new(),
            step_count: 0,
            max_steps: 0,
            max_stack_depth: 1024,
            max_output_bytes: 1024 * 1024,
            max_heap_objects: 0,
            gc_enabled: true,
        };
        vm.register_primitives();
        vm
    }

    /// Create a new VM with a shared heap
    pub fn with_heap(heap: Rc<RefCell<Heap>>) -> Self {
        let mut vm = Vm {
            heap,
            stack: Vec::new(),
            frames: Vec::new(),
            globals: Vec::new(),
            nested_funcs: Vec::new(),
            constants: Vec::new(),
            output: String::new(),
            step_count: 0,
            max_steps: 0,
            max_stack_depth: 1024,
            max_output_bytes: 1024 * 1024,
            max_heap_objects: 0,
            gc_enabled: true,
        };
        vm.register_primitives();
        vm
    }

    /// Register all primitive procedures at fixed global indices
    fn register_primitives(&mut self) {
        for (name, idx) in PRIMITIVE_INDICES {
            while self.globals.len() <= *idx {
                self.globals.push(0);
            }
            let prim = self.make_primitive(name);
            let heap_idx = self.heap.borrow_mut().alloc(prim);
            self.globals[*idx] = heap_idx;
        }
    }

    /// Create a primitive procedure value
    fn make_primitive(&self, name: &str) -> Value {
        match name {
            "+" => Value::Native(NativeProc::new("+", Some(2), |args| {
                if args.len() != 2 {
                    return Err("+ expects 2 arguments".to_string());
                }
                let a = args[0].as_number().ok_or("+ expects numbers")?;
                let b = args[1].as_number().ok_or("+ expects numbers")?;
                Ok(Value::Number(a + b))
            })),
            "-" => Value::Native(NativeProc::new("-", Some(2), |args| {
                if args.len() != 2 {
                    return Err("- expects 2 arguments".to_string());
                }
                let a = args[0].as_number().ok_or("- expects numbers")?;
                let b = args[1].as_number().ok_or("- expects numbers")?;
                Ok(Value::Number(a - b))
            })),
            "*" => Value::Native(NativeProc::new("*", Some(2), |args| {
                if args.len() != 2 {
                    return Err("* expects 2 arguments".to_string());
                }
                let a = args[0].as_number().ok_or("* expects numbers")?;
                let b = args[1].as_number().ok_or("* expects numbers")?;
                Ok(Value::Number(a * b))
            })),
            "/" => Value::Native(NativeProc::new("/", Some(2), |args| {
                if args.len() != 2 {
                    return Err("/ expects 2 arguments".to_string());
                }
                let a = args[0].as_number().ok_or("/ expects numbers")?;
                let b = args[1].as_number().ok_or("/ expects numbers")?;
                if b == 0.0 {
                    return Err("division by zero".to_string());
                }
                Ok(Value::Number(a / b))
            })),
            "=" => Value::Native(NativeProc::new("=", Some(2), |args| {
                if args.len() != 2 {
                    return Err("= expects 2 arguments".to_string());
                }
                let a = args[0].as_number().ok_or("= expects numbers")?;
                let b = args[1].as_number().ok_or("= expects numbers")?;
                Ok(Value::Bool((a - b).abs() < 1e-10))
            })),
            "<" => Value::Native(NativeProc::new("<", Some(2), |args| {
                if args.len() != 2 {
                    return Err("< expects 2 arguments".to_string());
                }
                let a = args[0].as_number().ok_or("< expects numbers")?;
                let b = args[1].as_number().ok_or("< expects numbers")?;
                Ok(Value::Bool(a < b))
            })),
            ">" => Value::Native(NativeProc::new(">", Some(2), |args| {
                if args.len() != 2 {
                    return Err("> expects 2 arguments".to_string());
                }
                let a = args[0].as_number().ok_or("> expects numbers")?;
                let b = args[1].as_number().ok_or("> expects numbers")?;
                Ok(Value::Bool(a > b))
            })),
            "<=" => Value::Native(NativeProc::new("<=", Some(2), |args| {
                if args.len() != 2 {
                    return Err("<= expects 2 arguments".to_string());
                }
                let a = args[0].as_number().ok_or("<= expects numbers")?;
                let b = args[1].as_number().ok_or("<= expects numbers")?;
                Ok(Value::Bool(a <= b))
            })),
            ">=" => Value::Native(NativeProc::new(">=", Some(2), |args| {
                if args.len() != 2 {
                    return Err(">= expects 2 arguments".to_string());
                }
                let a = args[0].as_number().ok_or(">= expects numbers")?;
                let b = args[1].as_number().ok_or(">= expects numbers")?;
                Ok(Value::Bool(a >= b))
            })),
            "cons" => Value::Native(NativeProc::new("cons", Some(2), |args| {
                if args.len() != 2 {
                    return Err("cons expects 2 arguments".to_string());
                }
                Ok(Value::Pair(0, 0)) // placeholder - VM handles this at runtime
            })),
            "car" => Value::Native(NativeProc::new("car", Some(1), |args| {
                if args.len() != 1 {
                    return Err("car expects 1 argument".to_string());
                }
                if let Value::Pair(car, _) = &args[0] {
                    Ok(Value::Number(*car as f64))
                } else {
                    Err("car expects a pair".to_string())
                }
            })),
            "cdr" => Value::Native(NativeProc::new("cdr", Some(1), |args| {
                if args.len() != 1 {
                    return Err("cdr expects 1 argument".to_string());
                }
                if let Value::Pair(_, cdr) = &args[0] {
                    Ok(Value::Number(*cdr as f64))
                } else {
                    Err("cdr expects a pair".to_string())
                }
            })),
            "list" => Value::Native(NativeProc::new("list", None, |_args| {
                Ok(Value::Nil) // placeholder
            })),
            "pair?" => Value::Native(NativeProc::new("pair?", Some(1), |args| {
                if args.len() != 1 {
                    return Err("pair? expects 1 argument".to_string());
                }
                Ok(Value::Bool(matches!(&args[0], Value::Pair(_, _))))
            })),
            "null?" => Value::Native(NativeProc::new("null?", Some(1), |args| {
                if args.len() != 1 {
                    return Err("null? expects 1 argument".to_string());
                }
                Ok(Value::Bool(matches!(&args[0], Value::Nil)))
            })),
            "boolean?" => Value::Native(NativeProc::new("boolean?", Some(1), |args| {
                if args.len() != 1 {
                    return Err("boolean? expects 1 argument".to_string());
                }
                Ok(Value::Bool(matches!(&args[0], Value::Bool(_))))
            })),
            "number?" => Value::Native(NativeProc::new("number?", Some(1), |args| {
                if args.len() != 1 {
                    return Err("number? expects 1 argument".to_string());
                }
                Ok(Value::Bool(matches!(&args[0], Value::Number(_))))
            })),
            "symbol?" => Value::Native(NativeProc::new("symbol?", Some(1), |args| {
                if args.len() != 1 {
                    return Err("symbol? expects 1 argument".to_string());
                }
                Ok(Value::Bool(matches!(&args[0], Value::Symbol(_))))
            })),
            "string?" => Value::Native(NativeProc::new("string?", Some(1), |args| {
                if args.len() != 1 {
                    return Err("string? expects 1 argument".to_string());
                }
                Ok(Value::Bool(matches!(&args[0], Value::String(_))))
            })),
            "procedure?" => Value::Native(NativeProc::new("procedure?", Some(1), |args| {
                if args.len() != 1 {
                    return Err("procedure? expects 1 argument".to_string());
                }
                Ok(Value::Bool(
                    matches!(&args[0], Value::Native(_)) || matches!(&args[0], Value::Closure(_)),
                ))
            })),
            "not" => Value::Native(NativeProc::new("not", Some(1), |args| {
                if args.len() != 1 {
                    return Err("not expects 1 argument".to_string());
                }
                Ok(Value::Bool(!args[0].is_truthy()))
            })),
            "eq?" => Value::Native(NativeProc::new("eq?", Some(2), |args| {
                if args.len() != 2 {
                    return Err("eq? expects 2 arguments".to_string());
                }
                Ok(Value::Bool(
                    std::mem::discriminant(&args[0]) == std::mem::discriminant(&args[1]),
                ))
            })),
            "equal?" => Value::Native(NativeProc::new("equal?", Some(2), |args| {
                if args.len() != 2 {
                    return Err("equal? expects 2 arguments".to_string());
                }
                Ok(Value::Bool(args[0] == args[1]))
            })),
            "display" => Value::Native(NativeProc::new("display", Some(1), |_args| Ok(Value::Nil))),
            "write" => Value::Native(NativeProc::new("write", Some(1), |_args| Ok(Value::Nil))),
            "newline" => Value::Native(NativeProc::new("newline", Some(0), |_args| Ok(Value::Nil))),
            "error" => Value::Native(NativeProc::new("error", None, |args| {
                let msg = if args.is_empty() {
                    "error".to_string()
                } else {
                    format!("error: {}", args[0])
                };
                Err(msg)
            })),
            "list?" => Value::Native(NativeProc::new("list?", Some(1), |_args| {
                Err("list? requires VM heap access".to_string())
            })),
            "vector" => Value::Native(NativeProc::new("vector", None, |_args| {
                Err("vector requires VM heap access".to_string())
            })),
            "make-vector" => Value::Native(NativeProc::new("make-vector", None, |_args| {
                Err("make-vector requires VM heap access".to_string())
            })),
            "vector-ref" => Value::Native(NativeProc::new("vector-ref", Some(2), |_args| {
                Err("vector-ref requires VM heap access".to_string())
            })),
            "vector-set!" => Value::Native(NativeProc::new("vector-set!", Some(3), |_args| {
                Err("vector-set! requires VM heap access".to_string())
            })),
            "set-car!" => Value::Native(NativeProc::new("set-car!", Some(2), |_args| {
                Err("set-car! requires VM heap access".to_string())
            })),
            "set-cdr!" => Value::Native(NativeProc::new("set-cdr!", Some(2), |_args| {
                Err("set-cdr! requires VM heap access".to_string())
            })),
            "string=?" => Value::Native(NativeProc::new("string=?", Some(2), |args| {
                match (&args[0], &args[1]) {
                    (Value::String(a), Value::String(b)) => Ok(Value::Bool(a == b)),
                    _ => Err("string=? expects two strings".to_string()),
                }
            })),
            "string-set!" => Value::Native(NativeProc::new("string-set!", Some(3), |_args| {
                Err("string-set! requires VM heap access".to_string())
            })),
            _ => Value::Native(NativeProc::new("unknown", None, |_args| {
                Err("unknown primitive".to_string())
            })),
        }
    }

    /// Set the maximum step count (0 = unlimited)
    pub fn set_max_steps(&mut self, max: usize) {
        self.max_steps = max;
    }

    /// Set the maximum stack depth
    #[allow(dead_code)]
    pub fn set_max_stack_depth(&mut self, max: usize) {
        self.max_stack_depth = max;
    }

    /// Set the maximum output bytes
    #[allow(dead_code)]
    pub fn set_max_output_bytes(&mut self, max: usize) {
        self.max_output_bytes = max;
    }

    /// Set the maximum heap objects (0 = unlimited)
    #[allow(dead_code)]
    pub fn set_max_heap_objects(&mut self, max: usize) {
        self.max_heap_objects = max;
    }

    /// Enable or disable GC
    #[allow(dead_code)]
    pub fn set_gc_enabled(&mut self, enabled: bool) {
        self.gc_enabled = enabled;
    }

    /// Register a native procedure as a global binding
    pub fn register_global(
        &mut self,
        name: &str,
        arity: Option<usize>,
        func: fn(&[Value]) -> Result<Value, String>,
    ) {
        let native = Value::Native(NativeProc::new(name, arity, func));
        let idx = self.heap.borrow_mut().alloc(native);
        self.globals.push(idx);
    }

    /// Clear the stack (for eval reset)
    pub fn clear_stack(&mut self) {
        self.stack.clear();
    }

    /// Clear the frames (for eval reset)
    pub fn clear_frames(&mut self) {
        self.frames.clear();
    }

    /// Clear globals (for eval reset)
    #[allow(dead_code)]
    pub fn clear_globals(&mut self) {
        self.globals.clear();
    }

    /// Clear nested functions
    #[allow(dead_code)]
    pub fn clear_nested_funcs(&mut self) {
        self.nested_funcs.clear();
    }

    /// Clear constants
    pub fn clear_constants(&mut self) {
        self.constants.clear();
    }

    /// Clear the output buffer
    pub fn clear_output(&mut self) {
        self.output.clear();
    }

    /// Take accumulated output
    pub fn take_output(&mut self) -> String {
        std::mem::take(&mut self.output)
    }

    /// Get current step count
    #[allow(dead_code)]
    pub fn step_count(&self) -> usize {
        self.step_count
    }

    /// Get heap reference
    pub fn heap(&self) -> Rc<RefCell<Heap>> {
        self.heap.clone()
    }

    /// Reset all VM state for a new eval (preserves globals for primitives)
    pub fn reset(&mut self) {
        self.clear_stack();
        self.clear_frames();
        self.clear_constants();
        self.clear_output();
        self.step_count = 0;
        // NOTE: globals are NOT cleared here because primitives are
        // registered at fixed indices and must persist across evals.
    }

    /// Add a constant value
    pub fn add_constant(&mut self, value: Value) -> usize {
        let idx = self.constants.len();
        self.constants.push(value);
        idx
    }

    /// Get a constant by index from self.constants (BY VALUE, not indices)
    #[allow(dead_code)]
    fn get_constant(&self, idx: usize) -> Option<&Value> {
        self.constants.get(idx)
    }

    /// Get bytecode constant by index from frame's constants BY VALUE
    #[allow(dead_code)]
    fn get_bytecode_constant(&self, idx: usize) -> Option<Value> {
        self.frames.last().and_then(|f| {
            f.get_bytecode_constant_index(idx)
                .and_then(|const_idx| self.get_vm_constant(const_idx as usize))
        })
    }

    /// Get VM constant by index from self.constants
    #[allow(dead_code)]
    fn get_vm_constant(&self, idx: usize) -> Option<Value> {
        self.constants.get(idx).cloned()
    }

    /// Set nested functions for closures
    pub fn set_nested_funcs(&mut self, funcs: Vec<VmBytecodeFn>) {
        self.nested_funcs = funcs;
    }

    /// Push a value onto the operand stack (allocates on heap)
    fn push(&mut self, value: Value) -> Result<(), String> {
        if self.stack.len() >= self.max_stack_depth {
            return Err("stack overflow".to_string());
        }
        let heap_idx = self.heap.borrow_mut().alloc(value);
        self.stack.push(heap_idx);
        Ok(())
    }

    /// Pop a value from the operand stack
    fn pop(&mut self) -> Result<usize, String> {
        self.stack.pop().ok_or("stack underflow".to_string())
    }

    /// Peek at the top of the stack without popping
    #[allow(dead_code)]
    fn peek(&self) -> Result<usize, String> {
        self.stack
            .last()
            .copied()
            .ok_or("stack underflow".to_string())
    }

    /// Get a value by heap index
    fn get_value(&self, idx: usize) -> Result<Value, String> {
        self.heap
            .borrow()
            .get(idx)
            .cloned()
            .ok_or_else(|| format!("invalid heap index: {}", idx))
    }

    /// Push a heap index directly (for load instructions)
    fn push_heap_idx(&mut self, idx: usize) -> Result<(), String> {
        if self.stack.len() >= self.max_stack_depth {
            return Err("stack overflow".to_string());
        }
        self.stack.push(idx);
        Ok(())
    }

    /// Run a bytecode function with its constants
    pub fn run_with_constants(
        &mut self,
        func: VmBytecodeFn,
        constants: Vec<Value>,
        nested_funcs: Vec<VmBytecodeFn>,
    ) -> Result<Value, String> {
        self.nested_funcs = nested_funcs;
        // Store constants in VM so Frame can access them during execution
        self.constants = constants;

        // Create initial frame
        let frame = Frame::new(func, 0);
        self.frames.push(frame);

        // Execute main loop
        self.execute()
    }

    /// Run a bytecode function (using previously added constants)
    pub fn run(&mut self, func: VmBytecodeFn) -> Result<Value, String> {
        let constants = std::mem::take(&mut self.constants);
        let nested_funcs = std::mem::take(&mut self.nested_funcs);
        self.run_with_constants(func, constants, nested_funcs)
    }

    /// Main execution loop
    fn execute(&mut self) -> Result<Value, String> {
        loop {
            // Check step limit
            self.step_count += 1;
            if self.max_steps > 0 && self.step_count > self.max_steps {
                return Err("step limit exceeded".to_string());
            }

            // Get current frame and PC
            let pc = {
                let frame = self.frames.last().ok_or("no active frame")?;
                frame.pc
            };

            // Get the function to check bounds
            let instrs_len = {
                let frame = self.frames.last().ok_or("no active frame")?;
                frame.func.instructions.len()
            };

            if pc >= instrs_len {
                return Err("program counter out of bounds".to_string());
            }

            // Clone instruction and increment PC
            let instr = {
                let frame = self.frames.last().ok_or("no active frame")?;
                frame.func.instructions[pc].clone()
            };
            self.frames.last_mut().unwrap().pc += 1;

            // Execute instruction
            let result = self.execute_instr(instr);

            if let Some(new_pc) = result? {
                self.frames.last_mut().unwrap().pc = new_pc;
            }

            // Check for termination
            let frame = self.frames.last().ok_or("no active frame")?;
            if frame.pc >= frame.func.instructions.len() {
                // Try to get return value from stack
                if let Ok(result_idx) = self.pop() {
                    return self.get_value(result_idx);
                }
                return Err("program ended without result".to_string());
            }
        }
    }

    /// Execute a single instruction, returning optional PC override
    fn execute_instr(&mut self, instr: Instr) -> Result<Option<usize>, String> {
        match instr {
            // Constants - BY VALUE from bytecode constants array
            Instr::Const(idx) => {
                let idx_usize = idx as usize;
                if idx_usize >= self.constants.len() {
                    return Err(format!(
                        "constant index {} out of bounds (have {} constants)",
                        idx_usize,
                        self.constants.len()
                    ));
                }
                let value = self.constants[idx_usize].clone();
                let heap_idx = self.heap.borrow_mut().alloc(value);
                self.stack.push(heap_idx);
            }
            Instr::Nil => {
                self.push(Value::Nil)?;
            }
            Instr::True => {
                self.push(Value::Bool(true))?;
            }
            Instr::False => {
                self.push(Value::Bool(false))?;
            }

            // Global variables
            Instr::LoadGlobal(idx) => {
                let idx = idx as usize;
                if idx < self.globals.len() {
                    let val_idx = self.globals[idx];
                    eprintln!(
                        "DEBUG LoadGlobal: idx={}, val_idx={}, globals[idx]={:?}",
                        idx,
                        val_idx,
                        self.globals.get(idx)
                    );
                    self.push_heap_idx(val_idx)?;
                } else {
                    return Err(format!("undefined global: {}", idx));
                }
            }
            Instr::StoreGlobal(idx) => {
                let idx = idx as usize;
                let val_idx = self.pop()?;
                while self.globals.len() <= idx {
                    self.globals.push(0);
                }
                self.globals[idx] = val_idx;
            }
            Instr::DefineGlobal(idx) => {
                let idx = idx as usize;
                let val_idx = self.pop()?;
                while self.globals.len() <= idx {
                    self.globals.push(0);
                }
                self.globals[idx] = val_idx;
                self.push(Value::Nil)?;
            }

            // Local variables
            Instr::LoadLocal(depth, slot) => {
                let frame_idx = self.frames.len() - 1 - depth as usize;
                let frame = self.frames.get(frame_idx).ok_or("invalid lexical depth")?;
                if (slot as usize) < frame.locals.len() {
                    let val_idx = frame.locals[slot as usize];
                    self.push_heap_idx(val_idx)?;
                } else {
                    return Err(format!("invalid local slot: {}", slot));
                }
            }
            Instr::StoreLocal(depth, slot) => {
                let frame_idx = self.frames.len() - 1 - depth as usize;
                let val_idx = self.pop()?;
                let frame = self
                    .frames
                    .get_mut(frame_idx)
                    .ok_or("invalid lexical depth")?;
                if (slot as usize) < frame.locals.len() {
                    frame.locals[slot as usize] = val_idx;
                } else {
                    return Err(format!("invalid local slot: {}", slot));
                }
                self.push(Value::Nil)?;
            }

            // Control flow
            Instr::Call(arg_count) => {
                eprintln!("DEBUG Call instr: stack before call: {:?}", self.stack);
                self.execute_call(arg_count as usize, false)?;
            }
            Instr::TailCall(arg_count) => {
                self.execute_call(arg_count as usize, true)?;
            }
            Instr::Return => {
                if self.frames.len() <= 1 {
                    return Ok(None);
                }
                let result_idx = self.pop()?;
                self.frames.pop();
                self.push_heap_idx(result_idx)?;
            }
            Instr::Jump(target) => {
                return Ok(Some(target as usize));
            }
            Instr::JumpIfFalse(target) => {
                let cond_idx = self.pop()?;
                let cond_val = self.get_value(cond_idx)?;
                if !cond_val.is_truthy() {
                    return Ok(Some(target as usize));
                }
            }
            Instr::Pop => {
                self.pop()?;
            }

            // Closures
            Instr::MakeClosure(func_idx, _capture_count) => {
                let func_idx = func_idx as usize;
                if func_idx >= self.nested_funcs.len() {
                    return Err(format!("invalid nested function index: {}", func_idx));
                }
                let arity = self.nested_funcs[func_idx].arity;
                // Store closure with function index and arity for runtime dispatch
                let closure = Value::Closure(schemewasm_core::Closure {
                    arity,
                    fn_: func_idx, // Store index into nested_funcs, not the function itself
                    env: Vec::new(),
                });
                self.push(closure)?;
            }
            Instr::LoadCapturedVar(slot) => {
                let closure_idx = self.pop()?;
                let closure_val = self.get_value(closure_idx)?;
                if let Value::Closure(clo) = closure_val {
                    if (slot as usize) < clo.env.len() {
                        let val_idx = clo.env[slot as usize];
                        self.push_heap_idx(val_idx)?;
                    } else {
                        return Err(format!("invalid captured variable: {}", slot));
                    }
                } else {
                    return Err("LoadCapturedVar on non-closure".to_string());
                }
            }
            Instr::CaptureLocal(slot) => {
                let frame = self.frames.last().ok_or("no frame")?;
                if (slot as usize) < frame.locals.len() {
                    let val_idx = frame.locals[slot as usize];
                    self.push_heap_idx(val_idx)?;
                } else {
                    return Err(format!("invalid capture slot: {}", slot));
                }
            }

            // Arithmetic primitives
            Instr::Add => {
                self.execute_binary_op(|a, b| Ok(a + b))?;
            }
            Instr::Sub => {
                self.execute_binary_op(|a, b| Ok(a - b))?;
            }
            Instr::Mul => {
                self.execute_binary_op(|a, b| Ok(a * b))?;
            }
            Instr::Div => {
                self.execute_binary_op(|a, b| {
                    if b == 0.0 {
                        Err("division by zero".to_string())
                    } else {
                        Ok(a / b)
                    }
                })?;
            }
            Instr::NumEq => {
                self.execute_comparison(|a, b| a == b)?;
            }
            Instr::NumLt => {
                self.execute_comparison(|a, b| a < b)?;
            }
            Instr::NumGt => {
                self.execute_comparison(|a, b| a > b)?;
            }
            Instr::NumLe => {
                self.execute_comparison(|a, b| a <= b)?;
            }
            Instr::NumGe => {
                self.execute_comparison(|a, b| a >= b)?;
            }

            // Heap allocation
            Instr::AllocPair => {
                let cdr_idx = self.pop()?;
                let car_idx = self.pop()?;
                let pair = Value::Pair(car_idx, cdr_idx);
                self.push(pair)?;
            }
            Instr::LoadCar => {
                let pair_idx = self.pop()?;
                let val = self.get_value(pair_idx)?;
                if let Value::Pair(car_idx, _) = val {
                    self.push_heap_idx(car_idx)?;
                } else {
                    return Err("car of non-pair".to_string());
                }
            }
            Instr::LoadCdr => {
                let pair_idx = self.pop()?;
                let val = self.get_value(pair_idx)?;
                if let Value::Pair(_, cdr_idx) = val {
                    self.push_heap_idx(cdr_idx)?;
                } else {
                    return Err("cdr of non-pair".to_string());
                }
            }
            Instr::StoreCar => {
                let val_idx = self.pop()?;
                let pair_idx = self.pop()?;
                let pair_val = self.get_value(pair_idx)?;
                if let Value::Pair(_, cdr_idx) = pair_val {
                    let new_pair = Value::Pair(val_idx, cdr_idx);
                    {
                        let mut heap = self.heap.borrow_mut();
                        if let Some(HeapSlot::Value(_)) = heap.slots.get_mut(pair_idx) {
                            heap.slots[pair_idx] = HeapSlot::Value(new_pair);
                        } else {
                            return Err("invalid pair handle".to_string());
                        }
                    }
                    self.push(Value::Nil)?;
                } else {
                    return Err("set-car! on non-pair".to_string());
                }
            }
            Instr::StoreCdr => {
                let val_idx = self.pop()?;
                let pair_idx = self.pop()?;
                let pair_val = self.get_value(pair_idx)?;
                if let Value::Pair(car_idx, _) = pair_val {
                    let new_pair = Value::Pair(car_idx, val_idx);
                    {
                        let mut heap = self.heap.borrow_mut();
                        if let Some(HeapSlot::Value(_)) = heap.slots.get_mut(pair_idx) {
                            heap.slots[pair_idx] = HeapSlot::Value(new_pair);
                        } else {
                            return Err("invalid pair handle".to_string());
                        }
                    }
                    self.push(Value::Nil)?;
                } else {
                    return Err("set-cdr! on non-pair".to_string());
                }
            }
            Instr::CheckList => {
                let idx = self.pop()?;
                let val = self.get_value(idx)?;
                let is_list = Self::is_proper_list(&val, &self.heap.borrow());
                self.push(Value::Bool(is_list))?;
            }
            Instr::AllocVector(count) => {
                let count = count as usize;
                let mut elem_indices: Vec<usize> = Vec::with_capacity(count);
                for _ in 0..count {
                    elem_indices.push(self.pop()?);
                }
                elem_indices.reverse();
                let vec = Value::Vector(elem_indices);
                self.push(vec)?;
            }
            Instr::AllocVectorDynamic => {
                let count_idx = self.pop()?;
                let count_val = self.get_value(count_idx)?;
                let count = Self::checked_vector_size(count_val.as_number(), "make-vector")?;
                let mut elem_indices: Vec<usize> = Vec::with_capacity(count);
                for _ in 0..count {
                    elem_indices.push(self.heap.borrow_mut().alloc(Value::Nil));
                }
                self.push(Value::Vector(elem_indices))?;
            }
            Instr::AllocVectorFillDynamic => {
                let fill_idx = self.pop()?;
                let count_idx = self.pop()?;
                let count_val = self.get_value(count_idx)?;
                let count = Self::checked_vector_size(count_val.as_number(), "make-vector")?;
                self.push(Value::Vector(vec![fill_idx; count]))?;
            }
            Instr::LoadVectorElement(idx) => {
                let elem_idx = idx as usize;
                let vec_idx = self.pop()?;
                let val = self.get_value(vec_idx)?;
                if let Value::Vector(elems) = val {
                    if elem_idx < elems.len() {
                        self.push_heap_idx(elems[elem_idx])?;
                    } else {
                        return Err("vector-ref out of bounds".to_string());
                    }
                } else {
                    return Err("vector-ref on non-vector".to_string());
                }
            }
            Instr::StoreVectorElement(idx) => {
                let elem_idx = idx as usize;
                let val_idx = self.pop()?;
                let vec_idx = self.pop()?;
                self.store_vector_element(vec_idx, elem_idx, val_idx)?;
                self.push(Value::Nil)?;
            }
            Instr::LoadVectorDynamic => {
                let idx_idx = self.pop()?;
                let vec_idx = self.pop()?;
                let idx_val = self.get_value(idx_idx)?;
                let elem_idx = Self::checked_vector_index(idx_val.as_number(), "vector-ref")?;
                self.load_vector_element(vec_idx, elem_idx)?;
            }
            Instr::StoreVectorDynamic => {
                let val_idx = self.pop()?;
                let idx_idx = self.pop()?;
                let vec_idx = self.pop()?;
                let idx_val = self.get_value(idx_idx)?;
                let elem_idx = Self::checked_vector_index(idx_val.as_number(), "vector-set!")?;
                self.store_vector_element(vec_idx, elem_idx, val_idx)?;
                self.push(Value::Nil)?;
            }
            Instr::VecLength => {
                let vec_idx = self.pop()?;
                let val = self.get_value(vec_idx)?;
                match val {
                    Value::Vector(elems) => {
                        self.push(Value::Number(elems.len() as f64))?;
                    }
                    _ => return Err("vector-length of non-vector".to_string()),
                }
            }
            Instr::StringSet => {
                let char_idx = self.pop()?;
                let index_idx = self.pop()?;
                let string_idx = self.pop()?;
                let index_val = self.get_value(index_idx)?;
                let string_index =
                    Self::checked_vector_index(index_val.as_number(), "string-set!")?;
                let char_val = self.get_value(char_idx)?;
                let replacement = match char_val {
                    Value::Char(c) => c,
                    _ => return Err("string-set! expects a character".to_string()),
                };
                self.store_string_char(string_idx, string_index, replacement)?;
                self.push(Value::Nil)?;
            }

            // Output
            Instr::Output => {
                self.execute_output(false)?;
            }
            Instr::OutputDisplay => {
                self.execute_output(true)?;
            }
            Instr::OutputWrite => {
                self.execute_write()?;
            }

            // Special
            Instr::Halt => {
                return Ok(None);
            }
        }
        Ok(None)
    }

    fn checked_vector_size(n: Option<f64>, context: &str) -> Result<usize, String> {
        let n = n.ok_or_else(|| format!("{} expects a numeric size", context))?;
        if !n.is_finite() || n < 0.0 || n.fract() != 0.0 {
            return Err(format!("{} size must be a non-negative integer", context));
        }
        Ok(n as usize)
    }

    fn checked_vector_index(n: Option<f64>, context: &str) -> Result<usize, String> {
        let n = n.ok_or_else(|| format!("{} expects a numeric index", context))?;
        if !n.is_finite() || n < 0.0 || n.fract() != 0.0 {
            return Err(format!("{} index must be a non-negative integer", context));
        }
        Ok(n as usize)
    }

    fn load_vector_element(&mut self, vec_idx: usize, elem_idx: usize) -> Result<(), String> {
        let val = self.get_value(vec_idx)?;
        if let Value::Vector(elems) = val {
            if elem_idx < elems.len() {
                self.push_heap_idx(elems[elem_idx])
            } else {
                Err("vector-ref out of bounds".to_string())
            }
        } else {
            Err("vector-ref on non-vector".to_string())
        }
    }

    fn store_vector_element(
        &mut self,
        vec_idx: usize,
        elem_idx: usize,
        val_idx: usize,
    ) -> Result<(), String> {
        let val = self.get_value(vec_idx)?.clone();
        if let Value::Vector(mut elems) = val {
            if elem_idx < elems.len() {
                elems[elem_idx] = val_idx;
                let mut heap = self.heap.borrow_mut();
                if let Some(HeapSlot::Value(_)) = heap.slots.get_mut(vec_idx) {
                    heap.slots[vec_idx] = HeapSlot::Value(Value::Vector(elems));
                }
                Ok(())
            } else {
                Err("vector-set! out of bounds".to_string())
            }
        } else {
            Err("vector-set! on non-vector".to_string())
        }
    }

    fn store_string_char(
        &mut self,
        string_idx: usize,
        char_index: usize,
        replacement: char,
    ) -> Result<(), String> {
        let val = self.get_value(string_idx)?;
        let mut chars: Vec<char> = match val {
            Value::String(s) => s.chars().collect(),
            _ => return Err("string-set! expects a string".to_string()),
        };
        if char_index >= chars.len() {
            return Err("string-set! index out of bounds".to_string());
        }
        chars[char_index] = replacement;
        let updated: String = chars.into_iter().collect();
        let mut heap = self.heap.borrow_mut();
        if let Some(HeapSlot::Value(_)) = heap.slots.get_mut(string_idx) {
            heap.slots[string_idx] = HeapSlot::Value(Value::String(updated));
            Ok(())
        } else {
            Err("invalid string handle".to_string())
        }
    }

    /// Check if a value is a proper nil-terminated list
    fn is_proper_list(val: &Value, heap: &Heap) -> bool {
        let mut current = Some(val.clone());
        let mut visited = std::collections::HashSet::new();
        loop {
            match current {
                None => return true,
                Some(Value::Nil) => return true,
                Some(Value::Pair(car, cdr)) => {
                    if visited.contains(&(car, cdr)) {
                        return false; // cycle
                    }
                    visited.insert((car, cdr));
                    current = heap.get(cdr).cloned();
                }
                _ => return false,
            }
        }
    }

    /// Execute a binary numeric operation
    fn execute_binary_op(
        &mut self,
        op: impl Fn(f64, f64) -> Result<f64, String>,
    ) -> Result<(), String> {
        let rhs_idx = self.pop()?;
        let lhs_idx = self.pop()?;
        let rhs = self.get_value(rhs_idx)?;
        let lhs = self.get_value(lhs_idx)?;
        let lhs_num = lhs.as_number().ok_or("not a number")?;
        let rhs_num = rhs.as_number().ok_or("not a number")?;
        let result = op(lhs_num, rhs_num)?;
        self.push(Value::Number(result))
    }

    /// Execute a comparison operation
    fn execute_comparison(&mut self, op: impl Fn(f64, f64) -> bool) -> Result<(), String> {
        let rhs_idx = self.pop()?;
        let lhs_idx = self.pop()?;
        let rhs = self.get_value(rhs_idx)?;
        let lhs = self.get_value(lhs_idx)?;
        let lhs_num = lhs.as_number().ok_or("not a number")?;
        let rhs_num = rhs.as_number().ok_or("not a number")?;
        let result = op(lhs_num, rhs_num);
        self.push(Value::Bool(result))
    }

    /// Execute a procedure call
    fn execute_call(&mut self, arg_count: usize, is_tail: bool) -> Result<(), String> {
        let mut arg_indices: Vec<usize> = Vec::with_capacity(arg_count);
        for _ in 0..arg_count {
            arg_indices.push(self.pop()?);
        }
        arg_indices.reverse();

        let proc_idx = self.pop()?;
        let proc_val = self.get_value(proc_idx)?;

        // Print detailed state
        eprintln!(
            "DEBUG Call: arg_indices={:?}, proc_idx={}, proc_val={:?}, stack_len={}, frames={}",
            arg_indices,
            proc_idx,
            proc_val,
            self.stack.len(),
            self.frames.len()
        );
        eprintln!(
            "  globals: {:?}",
            self.globals
                .iter()
                .enumerate()
                .map(|(i, v)| format!("{}:{}", i, v))
                .collect::<Vec<_>>()
        );
        eprintln!(
            "  heap[27]={:?}, heap[28]={:?}",
            self.heap.borrow().get(27),
            self.heap.borrow().get(28)
        );

        match proc_val {
            Value::Closure(clo) => {
                if clo.arity != arg_count {
                    return Err(format!(
                        "wrong number of arguments: expected {}, got {}",
                        clo.arity, arg_count
                    ));
                }

                let mut locals: Vec<usize> = arg_indices;
                for &env_idx in &clo.env {
                    locals.push(env_idx);
                }

                let nested_fn = self
                    .nested_funcs
                    .get(clo.fn_)
                    .ok_or("invalid function index")?;
                let frame = Frame::new(nested_fn.clone(), self.stack.len());

                if is_tail && !self.frames.is_empty() {
                    self.frames.pop();
                }
                self.frames.push(frame);
            }
            Value::Native(nat) => {
                if let Some(arity) = nat.arity {
                    if arity != arg_count {
                        return Err(format!(
                            "wrong number of arguments to {}: expected {}, got {}",
                            nat.name, arity, arg_count
                        ));
                    }
                }

                let args: Result<Vec<Value>, String> =
                    arg_indices.iter().map(|&idx| self.get_value(idx)).collect();
                let args = args?;

                let result = (nat.func)(&args)?;
                self.push(result)?;
            }
            _ => return Err("not a procedure".to_string()),
        }
        Ok(())
    }

    /// Execute display or write output
    fn execute_output(&mut self, is_display: bool) -> Result<(), String> {
        let idx = self.pop()?;
        let val = self.get_value(idx)?;
        let s = if is_display {
            val.to_display()
        } else {
            self.write_value(&val)
        };
        if self.output.len() + s.len() > self.max_output_bytes {
            return Err("output limit exceeded".to_string());
        }
        self.output.push_str(&s);
        self.push(Value::Nil)?;
        Ok(())
    }

    /// Execute write output with escaping
    fn execute_write(&mut self) -> Result<(), String> {
        let idx = self.pop()?;
        let val = self.get_value(idx)?;
        let s = self.write_value(&val);
        if self.output.len() + s.len() > self.max_output_bytes {
            return Err("output limit exceeded".to_string());
        }
        self.output.push_str(&s);
        self.push(Value::Nil)?;
        Ok(())
    }

    /// Write a value in write style (with escaping strings)
    fn write_value(&self, val: &Value) -> String {
        match val {
            Value::Nil => "()".to_string(),
            Value::Bool(true) => "#t".to_string(),
            Value::Bool(false) => "#f".to_string(),
            Value::Number(n) => n.to_string(),
            Value::Char(c) => {
                if *c == ' ' {
                    "#\\space".to_string()
                } else if *c == '\n' {
                    "#\\newline".to_string()
                } else {
                    format!("#\\{}", c)
                }
            }
            Value::String(s) => format!("\"{}\"", Self::escape_string(s)),
            Value::Symbol(sym) => sym.as_str().to_string(),
            Value::Pair(_, _) => self.write_pair(val),
            Value::Vector(elems) => {
                let elems_str: Vec<String> = elems
                    .iter()
                    .map(|&idx| {
                        self.heap
                            .borrow()
                            .get(idx)
                            .map(|v| self.write_value(v))
                            .unwrap_or_else(|| "<invalid>".to_string())
                    })
                    .collect();
                format!("#({})", elems_str.join(" "))
            }
            Value::Closure(clo) => format!("<closure arity={}>", clo.arity),
            Value::Native(nat) => format!("<native:{}>", nat.name),
            Value::Uninitialized => "<uninitialized>".to_string(),
            Value::Error(msg) => format!("#<error {}>", msg),
        }
    }

    fn write_pair(&self, val: &Value) -> String {
        let mut visited = std::collections::HashSet::new();
        let mut parts: Vec<String> = Vec::new();
        let mut current = Some(val.clone());
        loop {
            match current {
                None => break,
                Some(Value::Nil) => break,
                Some(Value::Pair(car, cdr)) => {
                    if visited.contains(&(car, cdr)) {
                        parts.push("<cycle>".to_string());
                        break;
                    }
                    visited.insert((car, cdr));
                    let car_str = self
                        .heap
                        .borrow()
                        .get(car)
                        .map(|v| self.write_value(v))
                        .unwrap_or_else(|| "<invalid>".to_string());
                    parts.push(car_str);
                    current = self.heap.borrow().get(cdr).cloned();
                }
                _ => {
                    let cdr = if let Value::Pair(_, c) = val { *c } else { 0 };
                    let cdr_str = self
                        .heap
                        .borrow()
                        .get(cdr)
                        .map(|v| self.write_value(v))
                        .unwrap_or_else(|| "<invalid>".to_string());
                    return format!("({} . {})", parts.join(" "), cdr_str);
                }
            }
        }
        format!("({})", parts.join(" "))
    }

    fn escape_string(s: &str) -> String {
        let mut result = String::new();
        for c in s.chars() {
            match c {
                '"' => result.push_str("\\\""),
                '\\' => result.push_str("\\\\"),
                '\n' => result.push_str("\\n"),
                '\r' => result.push_str("\\r"),
                '\t' => result.push_str("\\t"),
                c if c.is_control() => result.push_str(&format!("\\x{:02x}", c as u8)),
                c => result.push(c),
            }
        }
        result
    }
}

impl Default for Vm {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for Vm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Vm")
            .field("stack_depth", &self.stack.len())
            .field("frame_count", &self.frames.len())
            .field("globals_count", &self.globals.len())
            .field("step_count", &self.step_count)
            .finish()
    }
}

impl Vm {
    /// Get number of globals (for debugging)
    #[allow(dead_code)]
    pub fn num_globals(&self) -> usize {
        self.globals.len()
    }

    /// Get the Value at a global index (for debugging)
    #[allow(dead_code)]
    pub fn get_global_value(&self, idx: usize) -> Option<String> {
        self.globals
            .get(idx)
            .and_then(|&heap_idx| self.heap.borrow().get(heap_idx).map(|v| format!("{:?}", v)))
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use schemewasm_bytecode::BytecodeFn;

    #[test]
    fn test_heap_alloc() {
        let mut heap = Heap::new();
        let idx = heap.alloc(Value::Number(42.0));
        assert_eq!(idx, 0);
        assert_eq!(heap.get(idx), Some(&Value::Number(42.0)));
    }

    #[test]
    fn test_heap_free_and_reuse() {
        let mut heap = Heap::new();
        let idx1 = heap.alloc(Value::Nil);
        heap.free(idx1);
        let idx2 = heap.alloc(Value::Bool(true));
        assert_eq!(idx2, idx1);
    }

    #[test]
    fn test_heap_stats() {
        let mut heap = Heap::new();
        heap.alloc(Value::Number(1.0));
        heap.alloc(Value::Number(2.0));
        heap.alloc(Value::Number(3.0));
        assert_eq!(heap.live_count(), 3);
        assert_eq!(heap.allocation_count(), 3);
    }

    #[test]
    fn test_vm_push_pop() {
        let mut vm = Vm::new();
        vm.push(Value::Number(42.0)).unwrap();
        assert_eq!(vm.stack.len(), 1);
        let idx = vm.pop().unwrap();
        let val = vm.get_value(idx).unwrap();
        assert_eq!(val, Value::Number(42.0));
    }

    #[test]
    fn test_vm_simple_bytecode() {
        let mut vm = Vm::new();
        vm.add_constant(Value::Number(42.0));

        let mut func = BytecodeFn::new(0);
        func.add_instr(Instr::Const(0));
        func.add_instr(Instr::Return);

        let result = vm.run(func);
        assert!(result.is_ok());
    }

    #[test]
    fn test_vm_stack_overflow() {
        let mut vm = Vm::new();
        vm.set_max_stack_depth(3);
        vm.push(Value::Nil).unwrap();
        vm.push(Value::Nil).unwrap();
        vm.push(Value::Nil).unwrap();
        let result = vm.push(Value::Nil);
        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "stack overflow");
    }

    #[test]
    fn test_vm_output() {
        let mut vm = Vm::new();
        vm.push(Value::Number(42.0)).unwrap();
        vm.execute_output(false).unwrap();
        assert_eq!(vm.output, "42");
    }

    #[test]
    fn test_vm_write_output() {
        let mut vm = Vm::new();
        vm.push(Value::String("hello\nworld".to_string())).unwrap();
        vm.execute_write().unwrap();
        assert_eq!(vm.output, "\"hello\\nworld\"");
    }

    #[test]
    fn test_vm_car_cdr() {
        let heap = Rc::new(RefCell::new(Heap::new()));
        let mut vm = Vm::with_heap(heap.clone());

        let car_idx = heap.borrow_mut().alloc(Value::Number(1.0));
        let cdr_idx = heap.borrow_mut().alloc(Value::Number(2.0));
        let pair_idx = heap.borrow_mut().alloc(Value::Pair(car_idx, cdr_idx));
        vm.stack.push(pair_idx);

        vm.execute_instr(Instr::LoadCar).unwrap();
        let result_idx = vm.pop().unwrap();
        let result = vm.get_value(result_idx).unwrap();
        assert_eq!(result, Value::Number(1.0));
    }

    #[test]
    fn test_vm_is_proper_list() {
        let heap = Rc::new(RefCell::new(Heap::new()));
        let _vm = Vm::with_heap(heap.clone());

        let nil_idx = heap.borrow_mut().alloc(Value::Nil);
        let three_idx = heap.borrow_mut().alloc(Value::Number(3.0));
        let pair3 = heap.borrow_mut().alloc(Value::Pair(three_idx, nil_idx));
        let two_idx = heap.borrow_mut().alloc(Value::Number(2.0));
        let pair2 = heap.borrow_mut().alloc(Value::Pair(two_idx, pair3));
        let one_idx = heap.borrow_mut().alloc(Value::Number(1.0));
        heap.borrow_mut().alloc(Value::Pair(one_idx, pair2));

        let val = heap.borrow().get(pair2).unwrap().clone();
        let is_list = Vm::is_proper_list(&val, &heap.borrow());
        assert!(is_list);
    }

    #[test]
    fn test_vm_arithmetic() {
        let mut vm = Vm::new();

        vm.add_constant(Value::Number(3.0));
        vm.add_constant(Value::Number(4.0));

        let mut func = BytecodeFn::new(0);
        func.add_instr(Instr::Const(0));
        func.add_instr(Instr::Const(1));
        func.add_instr(Instr::Add);
        func.add_instr(Instr::Return);

        let result = vm.run(func);
        assert!(result.is_ok());
    }

    #[test]
    fn test_vm_global_defines_and_loads() {
        let mut vm = Vm::new();
        vm.add_constant(Value::Number(42.0));

        let mut func = BytecodeFn::new(0);
        func.add_instr(Instr::Const(0));
        func.add_instr(Instr::DefineGlobal(0));
        func.add_instr(Instr::LoadGlobal(0));
        func.add_instr(Instr::Return);

        let result = vm.run(func);
        assert!(result.is_ok());
    }

    #[test]
    fn test_vm_alloc_vector() {
        let mut vm = Vm::new();
        vm.add_constant(Value::Number(1.0));
        vm.add_constant(Value::Number(2.0));
        vm.add_constant(Value::Number(3.0));

        let mut func = BytecodeFn::new(0);
        func.add_instr(Instr::Const(0));
        func.add_instr(Instr::Const(1));
        func.add_instr(Instr::Const(2));
        func.add_instr(Instr::AllocVector(3));
        func.add_instr(Instr::Return);

        let result = vm.run(func);
        assert!(result.is_ok());
    }

    #[test]
    fn test_vm_step_limit() {
        let mut vm = Vm::new();
        vm.set_max_steps(10);

        let mut func = BytecodeFn::new(0);
        func.add_instr(Instr::Nil);
        func.add_instr(Instr::Return);

        let result = vm.run(func.clone());
        assert!(result.is_ok());

        // Create a new function for the second run
        let mut func2 = BytecodeFn::new(0);
        func2.add_instr(Instr::Nil);
        func2.add_instr(Instr::Return);

        vm.set_max_steps(2);
        let result = vm.run(func2);
        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "step limit exceeded");
    }

    #[test]
    fn test_vm_output_limit() {
        let mut vm = Vm::new();
        vm.set_max_output_bytes(5);
        vm.push(Value::String("hello world".to_string())).unwrap();
        let result = vm.execute_output(false);
        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "output limit exceeded");
    }

    #[test]
    fn test_vm_reset() {
        let mut vm = Vm::new();
        vm.push(Value::Number(1.0)).unwrap();
        vm.push(Value::Number(2.0)).unwrap();
        vm.add_constant(Value::Number(42.0));

        vm.reset();

        assert_eq!(vm.stack.len(), 0);
        assert_eq!(vm.frames.len(), 0);
        assert_eq!(vm.constants.len(), 0);
        assert_eq!(vm.output.len(), 0);
    }

    #[test]
    fn test_vm_heap_trace() {
        let heap = Rc::new(RefCell::new(Heap::new()));
        let _vm = Vm::with_heap(heap.clone());

        let nil_idx = heap.borrow_mut().alloc(Value::Nil);
        let two_idx = heap.borrow_mut().alloc(Value::Number(2.0));
        let pair_idx = heap.borrow_mut().alloc(Value::Pair(two_idx, nil_idx));

        let mut traced_indices: Vec<usize> = Vec::new();
        heap.borrow().trace(|idx| traced_indices.push(idx));

        assert!(traced_indices.contains(&nil_idx));
        assert!(traced_indices.contains(&two_idx));
        assert!(traced_indices.contains(&pair_idx));
    }

    #[test]
    fn test_vm_display_output() {
        let mut vm = Vm::new();
        vm.push(Value::String("hello".to_string())).unwrap();
        vm.execute_output(true).unwrap();
        assert_eq!(vm.output, "\"hello\"");
    }

    #[test]
    fn test_vm_closure_make() {
        let mut vm = Vm::new();

        // Create a nested function
        let mut nested = BytecodeFn::new(0);
        nested.add_instr(Instr::Nil);
        nested.add_instr(Instr::Return);
        let nested_idx = 0;

        let mut func = BytecodeFn::new(0);
        func.add_instr(Instr::MakeClosure(nested_idx, 0));
        func.add_instr(Instr::Return);

        let constants: Vec<Value> = Vec::new();
        let nested_funcs = vec![nested];
        let result = vm.run_with_constants(func, constants, nested_funcs);
        assert!(result.is_ok());
        let val = result.unwrap();
        assert!(matches!(val, Value::Closure(_)));
    }

    #[test]
    fn test_vm_comparison() {
        let mut vm = Vm::new();
        vm.add_constant(Value::Number(3.0));
        vm.add_constant(Value::Number(4.0));

        let mut func = BytecodeFn::new(0);
        func.add_instr(Instr::Const(0));
        func.add_instr(Instr::Const(1));
        func.add_instr(Instr::NumLt);
        func.add_instr(Instr::Return);

        let result = vm.run(func);
        assert!(result.is_ok());
    }
}
