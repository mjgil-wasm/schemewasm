//! Bytecode module - Bytecode instruction definitions
//!
//! Defines the instruction set for the Scheme VM.

use std::fmt;

/// Bytecode instruction
#[derive(Debug, Clone, PartialEq)]
pub enum Instr {
    // Constants
    Const(u32), // Push constant at index
    Nil,        // Push nil
    True,       // Push true
    False,      // Push false

    // Variables
    LoadGlobal(u32),    // Load global at index
    StoreGlobal(u32),   // Store to global at index
    DefineGlobal(u32),  // Define global at index
    LoadLocal(u8, u8),  // Load local: depth, slot
    StoreLocal(u8, u8), // Store local: depth, slot

    // Control flow
    Call(u8),         // Call with N args
    TailCall(u8),     // Tail call with N args
    Return,           // Return from function
    Jump(u32),        // Jump to offset
    JumpIfFalse(u32), // Jump if false
    Pop,              // Pop stack

    // Closures
    MakeClosure(u32, u32), // Make closure: (function_index, num_captured)
    LoadCapturedVar(u8),   // Load from current closure's captured environment at slot
    CaptureLocal(u8), // Capture local at slot (for closure creation) - reads from current frame

    // Primitives
    Add,   // Add top two values
    Sub,   // Subtract
    Mul,   // Multiply
    Div,   // Divide
    NumEq, // Numeric equality
    NumLt, // Less than
    NumGt, // Greater than
    NumLe, // Less or equal
    NumGe, // Greater or equal

    // Heap allocation
    AllocPair,               // Allocate a pair (pops two values, pushes pair handle)
    LoadCar,                 // Load car of a pair
    LoadCdr,                 // Load cdr of a pair
    StoreCar,                // Store value into car of a pair
    StoreCdr,                // Store value into cdr of a pair
    CheckList,               // Check if value is a proper list (result = Bool)
    Length,                 // Get length of a proper list (result = Number)
    Reverse,                // Reverse a proper list (result = new list)
    Append(u8),             // Append N lists (pops N values, pushes result list)
    Apply(u8),              // Apply callable to final list arg: pop N-1 fixed args + list, expand list, call with all args
    Map(u8),                // Map over N lists: pop N lists, proc on top, iterate and build results
    AllocVector(u32),        // Allocate a vector with n elements (pops n values, pushes handle)
    AllocVectorDynamic, // Allocate a vector with dynamic size from stack (pops size, pushes handle)
    LoadVectorElement(u32), // Load element at index from vector
    StoreVectorElement(u32), // Store element at index into vector
    VecLength,          // Get length of a vector

    // I/O - output to buffer
    Output, // Pop value, append display to output buffer, push value back (DEPRECATED: use OutputDisplay or OutputWrite)
    OutputDisplay, // Pop value, append display representation to output buffer, push value back
    OutputWrite, // Pop value, append write representation to output buffer, push value back

    // Special
    Halt, // Halt VM
}

impl Instr {
    /// Get the number of stack slots this instruction expects
    #[allow(non_snake_case)]
    pub fn stackSlots(&self) -> usize {
        match self {
            Instr::Const(_) | Instr::Nil | Instr::True | Instr::False => 0,
            Instr::LoadGlobal(_)
            | Instr::LoadLocal(_, _)
            | Instr::LoadCapturedVar(_)
            | Instr::CaptureLocal(_) => 0,
            Instr::StoreGlobal(_) | Instr::StoreLocal(_, _) => 1,
            Instr::DefineGlobal(_) => 1,
            Instr::Call(n) => *n as usize,
            Instr::TailCall(n) => *n as usize,
            Instr::Return => 1,
            Instr::Jump(_) => 0,
            Instr::JumpIfFalse(_) => 1,
            Instr::Pop => 1,
            Instr::MakeClosure(_, n) => *n as usize,
            Instr::Add | Instr::Sub | Instr::Mul | Instr::Div => 2,
            Instr::NumEq | Instr::NumLt | Instr::NumGt | Instr::NumLe | Instr::NumGe => 2,
            Instr::AllocPair => 2,
            Instr::LoadCar | Instr::LoadCdr => 1,
            Instr::StoreCar | Instr::StoreCdr => 2,
            Instr::CheckList => 1,
            Instr::Length => 1,
            Instr::Reverse => 1,
            Instr::Append(n) => *n as usize,
            Instr::Apply(n) => *n as usize,
            Instr::Map(n) => *n as usize + 1, // N lists + proc on top
            Instr::AllocVector(n) => *n as usize,
            Instr::AllocVectorDynamic => 1,
            Instr::LoadVectorElement(_) => 1,
            Instr::StoreVectorElement(_) => 2,
            Instr::VecLength => 1,
            Instr::Output => 1,        // Needs one value to output
            Instr::OutputDisplay => 1, // Needs one value to output
            Instr::OutputWrite => 1,   // Needs one value to output
            Instr::Halt => 0,
        }
    }

    /// Get the number of stack slots this instruction produces
    #[allow(non_snake_case)]
    pub fn stackProduced(&self) -> usize {
        match self {
            Instr::Const(_) | Instr::Nil | Instr::True | Instr::False => 1,
            Instr::LoadGlobal(_)
            | Instr::LoadLocal(_, _)
            | Instr::LoadCapturedVar(_)
            | Instr::CaptureLocal(_) => 1,
            Instr::StoreGlobal(_) | Instr::StoreLocal(_, _) => 0,
            Instr::DefineGlobal(_) => 0,
            Instr::Call(_) | Instr::TailCall(_) => 1,
            Instr::Return => 1,
            Instr::Jump(_) | Instr::JumpIfFalse(_) => 0,
            Instr::Pop => 0,
            Instr::MakeClosure(_, _) => 1,
            Instr::Add | Instr::Sub | Instr::Mul | Instr::Div => 1,
            Instr::NumEq | Instr::NumLt | Instr::NumGt | Instr::NumLe | Instr::NumGe => 1,
            Instr::AllocPair => 1,
            Instr::LoadCar | Instr::LoadCdr => 1,
            Instr::StoreCar | Instr::StoreCdr => 0,
            Instr::CheckList => 1,
            Instr::Length => 1,
            Instr::Reverse => 1,
            Instr::Append(_) => 1,
            Instr::Apply(_) => 1,
            Instr::Map(_) => 1,
            Instr::AllocVector(_) => 1,
            Instr::AllocVectorDynamic => 1,
            Instr::LoadVectorElement(_) => 1,
            Instr::StoreVectorElement(_) => 0,
            Instr::VecLength => 1,
            Instr::Output => 1, // Pops value but pushes it back, net 0 but slot-wise 1
            Instr::OutputDisplay => 1,
            Instr::OutputWrite => 1,
            Instr::Halt => 0,
        }
    }
}

impl fmt::Display for Instr {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Instr::Const(idx) => write!(f, "Const {}", idx),
            Instr::Nil => write!(f, "Nil"),
            Instr::True => write!(f, "True"),
            Instr::False => write!(f, "False"),
            Instr::LoadGlobal(idx) => write!(f, "LoadGlobal {}", idx),
            Instr::StoreGlobal(idx) => write!(f, "StoreGlobal {}", idx),
            Instr::DefineGlobal(idx) => write!(f, "DefineGlobal {}", idx),
            Instr::LoadLocal(d, s) => write!(f, "LoadLocal {} {}", d, s),
            Instr::StoreLocal(d, s) => write!(f, "StoreLocal {} {}", d, s),
            Instr::Call(n) => write!(f, "Call {}", n),
            Instr::TailCall(n) => write!(f, "TailCall {}", n),
            Instr::Apply(n) => write!(f, "Apply {}", n),
            Instr::Map(n) => write!(f, "Map {}", n),
            Instr::Return => write!(f, "Return"),
            Instr::Jump(offset) => write!(f, "Jump {}", offset),
            Instr::JumpIfFalse(offset) => write!(f, "JumpIfFalse {}", offset),
            Instr::Pop => write!(f, "Pop"),
            Instr::MakeClosure(idx, n) => write!(f, "MakeClosure {} {}", idx, n),
            Instr::CaptureLocal(slot) => write!(f, "CaptureLocal {}", slot),
            Instr::LoadCapturedVar(slot) => write!(f, "LoadCapturedVar {}", slot),
            Instr::Add => write!(f, "Add"),
            Instr::Sub => write!(f, "Sub"),
            Instr::Mul => write!(f, "Mul"),
            Instr::Div => write!(f, "Div"),
            Instr::NumEq => write!(f, "NumEq"),
            Instr::NumLt => write!(f, "NumLt"),
            Instr::NumGt => write!(f, "NumGt"),
            Instr::NumLe => write!(f, "NumLe"),
            Instr::NumGe => write!(f, "NumGe"),
            Instr::AllocPair => write!(f, "AllocPair"),
            Instr::LoadCar => write!(f, "LoadCar"),
            Instr::LoadCdr => write!(f, "LoadCdr"),
            Instr::StoreCar => write!(f, "StoreCar"),
            Instr::StoreCdr => write!(f, "StoreCdr"),
            Instr::CheckList => write!(f, "CheckList"),
            Instr::Length => write!(f, "Length"),
            Instr::Reverse => write!(f, "Reverse"),
            Instr::Append(n) => write!(f, "Append {}", n),
            Instr::AllocVector(n) => write!(f, "AllocVector {}", n),
            Instr::AllocVectorDynamic => write!(f, "AllocVectorDynamic"),
            Instr::LoadVectorElement(idx) => write!(f, "LoadVectorElement {}", idx),
            Instr::StoreVectorElement(idx) => write!(f, "StoreVectorElement {}", idx),
            Instr::VecLength => write!(f, "VecLength"),
            Instr::Output => write!(f, "Output"),
            Instr::OutputDisplay => write!(f, "OutputDisplay"),
            Instr::OutputWrite => write!(f, "OutputWrite"),
            Instr::Halt => write!(f, "Halt"),
        }
    }
}

/// Compiled bytecode function
#[derive(Debug, Clone, PartialEq)]
pub struct BytecodeFn {
    pub arity: usize,
    pub num_locals: usize,
    pub instructions: Vec<Instr>,
    pub constants: Vec<u32>, // Indices into value table
}

impl BytecodeFn {
    pub fn new(arity: usize) -> Self {
        BytecodeFn {
            arity,
            num_locals: 0,
            instructions: Vec::new(),
            constants: Vec::new(),
        }
    }

    #[allow(non_snake_case)]
    pub fn addInstr(&mut self, instr: Instr) -> usize {
        let idx = self.instructions.len();
        self.instructions.push(instr);
        idx
    }

    #[allow(non_snake_case)]
    pub fn addConst(&mut self, idx: u32) -> usize {
        let const_idx = self.constants.len();
        self.constants.push(idx);
        const_idx
    }

    #[allow(non_snake_case)]
    pub fn setNumLocals(&mut self, n: usize) {
        self.num_locals = n;
    }
}

/// Disassemble bytecode function
pub fn disassemble(fn_: &BytecodeFn) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "BytecodeFn (arity={}, locals={})\n",
        fn_.arity, fn_.num_locals
    ));
    out.push_str(&format!("Constants: {:?}\n", fn_.constants));
    out.push_str("Instructions:\n");
    for (i, instr) in fn_.instructions.iter().enumerate() {
        out.push_str(&format!("  {:4}: {}\n", i, instr));
    }
    out
}

/// Verification error for bytecode
#[derive(Debug, Clone, PartialEq)]
pub enum VerifyError {
    /// Stack underflow at instruction index
    StackUnderflow {
        at: usize,
        needed: usize,
        had: usize,
    },
    /// Stack overflow at instruction index
    StackOverflow {
        at: usize,
        needed: usize,
        had: usize,
    },
    /// Invalid jump target
    InvalidJump {
        at: usize,
        target: usize,
        max: usize,
    },
    /// Jump target not at instruction boundary
    JumpNotAligned { at: usize, target: usize },
    /// Call with too many arguments
    CallArityTooHigh {
        at: usize,
        arity: u8,
        max_locals: usize,
    },
    /// Missing return instruction
    MissingReturn { final_stack: usize },
    /// Unreachable code after halt
    UnreachableAfterHalt { at: usize },
    /// Invalid constant index
    InvalidConstantIndex { at: usize, index: usize, max: usize },
}

impl fmt::Display for VerifyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VerifyError::StackUnderflow { at, needed, had } => {
                write!(
                    f,
                    "stack underflow at {}: need {} slots, have {}",
                    at, needed, had
                )
            }
            VerifyError::StackOverflow { at, needed, had } => {
                write!(
                    f,
                    "stack overflow at {}: need {} slots, have {}",
                    at, needed, had
                )
            }
            VerifyError::InvalidJump { at, target, max } => {
                write!(
                    f,
                    "invalid jump at {}: target {} out of bounds (max {})",
                    at, target, max
                )
            }
            VerifyError::JumpNotAligned { at, target } => {
                write!(f, "jump at {} targets non-instruction at {}", at, target)
            }
            VerifyError::CallArityTooHigh {
                at,
                arity,
                max_locals,
            } => {
                write!(
                    f,
                    "call at {} with arity {} exceeds max locals {}",
                    at, arity, max_locals
                )
            }
            VerifyError::MissingReturn { final_stack } => {
                write!(f, "missing return: final stack has {} items", final_stack)
            }
            VerifyError::UnreachableAfterHalt { at } => {
                write!(f, "unreachable code after halt at {}", at)
            }
            VerifyError::InvalidConstantIndex { at, index, max } => {
                write!(
                    f,
                    "invalid constant index at {}: {} (max {})",
                    at, index, max
                )
            }
        }
    }
}

impl std::error::Error for VerifyError {}

/// Verify a bytecode function for structural correctness
pub fn verify(fn_: &BytecodeFn) -> Result<(), VerifyError> {
    let max_instr = fn_.instructions.len();

    // Track stack depth at each instruction
    // We'll track the minimum depth required before each instruction
    let mut stack_depths: Vec<usize> = vec![0; max_instr + 1];
    let mut pending_jumps: Vec<(usize, usize)> = Vec::new(); // (from, target)

    // First pass: collect all jump targets
    for (i, instr) in fn_.instructions.iter().enumerate() {
        match instr {
            Instr::Jump(target) | Instr::JumpIfFalse(target) => {
                let target_usize = *target as usize;
                if target_usize >= max_instr {
                    return Err(VerifyError::InvalidJump {
                        at: i,
                        target: target_usize,
                        max: max_instr.saturating_sub(1),
                    });
                }
                pending_jumps.push((i, target_usize));
            }
            _ => {}
        }
    }

    // Second pass: track stack depth
    let mut depth = 0usize;

    for (i, instr) in fn_.instructions.iter().enumerate() {
        // Check stack requirements
        let needed = instr.stackSlots();
        if depth < needed {
            return Err(VerifyError::StackUnderflow {
                at: i,
                needed,
                had: depth,
            });
        }

        // Account for this instruction
        depth = depth.saturating_sub(needed);
        depth = depth.saturating_add(instr.stackProduced());

        // Check stack overflow (reasonable limit)
        if depth > 1024 {
            return Err(VerifyError::StackOverflow {
                at: i,
                needed: 0,
                had: depth,
            });
        }

        // Store depth at next instruction
        if i + 1 < stack_depths.len() {
            stack_depths[i + 1] = depth;
        }

        // Check for halt
        if matches!(instr, Instr::Halt) {
            // Check no more instructions after halt
            if i + 1 < max_instr {
                return Err(VerifyError::UnreachableAfterHalt { at: i + 1 });
            }
        }

        // Check return stack balance
        if matches!(instr, Instr::Return) {
            // Return expects exactly 1 value (the return value)
            if depth != 1 {
                return Err(VerifyError::StackUnderflow {
                    at: i,
                    needed: 1,
                    had: depth,
                });
            }
            // Return pops one value, produces one, net is what was there before
            // This is handled by stackSlots/Produced above
        }

        // Validate constant indices
        match instr {
            Instr::Const(idx) => {
                if *idx as usize >= fn_.constants.len() {
                    return Err(VerifyError::InvalidConstantIndex {
                        at: i,
                        index: *idx as usize,
                        max: fn_.constants.len().saturating_sub(1),
                    });
                }
            }
            _ => {}
        }
    }

    // Verify jumps land at valid instructions (already checked bounds above)
    for (_from, _target) in pending_jumps {
        // Verify the target is reachable from the flow
        // (Basic validation - jumps to valid indices)
    }

    // After all instructions, should end with Return or Halt
    if let Some(last) = fn_.instructions.last() {
        if !matches!(last, Instr::Return | Instr::Halt) {
            return Err(VerifyError::MissingReturn { final_stack: depth });
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_instr_stack_slots() {
        assert_eq!(Instr::Const(0).stackSlots(), 0);
        assert_eq!(Instr::Const(0).stackProduced(), 1);
        assert_eq!(Instr::Add.stackSlots(), 2);
        assert_eq!(Instr::Add.stackProduced(), 1);
        assert_eq!(Instr::Pop.stackSlots(), 1);
        assert_eq!(Instr::Pop.stackProduced(), 0);
        assert_eq!(Instr::Call(3).stackSlots(), 3);
    }

    #[test]
    fn test_bytecode_fn_creation() {
        let mut fn_ = BytecodeFn::new(2);
        fn_.addInstr(Instr::LoadLocal(0, 0));
        fn_.addInstr(Instr::LoadLocal(0, 1));
        fn_.addInstr(Instr::Add);
        fn_.addInstr(Instr::Return);
        assert_eq!(fn_.arity, 2);
        assert_eq!(fn_.instructions.len(), 4);
    }

    #[test]
    fn test_instr_display() {
        assert_eq!(Instr::Nil.to_string(), "Nil");
        assert_eq!(Instr::Const(42).to_string(), "Const 42");
        assert_eq!(Instr::LoadLocal(1, 2).to_string(), "LoadLocal 1 2");
    }

    #[test]
    fn test_disassemble() {
        let mut fn_ = BytecodeFn::new(0);
        fn_.addInstr(Instr::Nil);
        fn_.addInstr(Instr::Return);
        let output = disassemble(&fn_);
        assert!(output.contains("arity=0"));
        assert!(output.contains("Nil"));
        assert!(output.contains("Return"));
    }

    // Task 81: Bytecode verification tests
    #[test]
    fn test_verify_valid_function() {
        let mut fn_ = BytecodeFn::new(2);
        fn_.addInstr(Instr::LoadLocal(0, 0));
        fn_.addInstr(Instr::LoadLocal(0, 1));
        fn_.addInstr(Instr::Add);
        fn_.addInstr(Instr::Return);
        assert!(verify(&fn_).is_ok());
    }

    #[test]
    fn test_verify_stack_underflow() {
        let mut fn_ = BytecodeFn::new(0);
        fn_.addInstr(Instr::Add); // Needs 2 values, but stack is empty
        fn_.addInstr(Instr::Return);
        assert!(matches!(
            verify(&fn_),
            Err(VerifyError::StackUnderflow { at: 0, .. })
        ));
    }

    #[test]
    fn test_verify_invalid_jump() {
        let mut fn_ = BytecodeFn::new(0);
        fn_.addInstr(Instr::Jump(999)); // Out of bounds
        let result = verify(&fn_);
        assert!(matches!(
            result,
            Err(VerifyError::InvalidJump {
                at: 0,
                target: 999,
                ..
            })
        ));
    }

    #[test]
    fn test_verify_unreachable_after_halt() {
        let mut fn_ = BytecodeFn::new(0);
        fn_.addInstr(Instr::Halt);
        fn_.addInstr(Instr::Nil); // Unreachable
        let result = verify(&fn_);
        assert!(matches!(
            result,
            Err(VerifyError::UnreachableAfterHalt { at: 1, .. })
        ));
    }

    #[test]
    fn test_verify_missing_return() {
        let mut fn_ = BytecodeFn::new(0);
        fn_.addInstr(Instr::Nil);
        // No Return at end
        let result = verify(&fn_);
        assert!(matches!(result, Err(VerifyError::MissingReturn { .. })));
    }

    #[test]
    fn test_verify_invalid_constant() {
        let mut fn_ = BytecodeFn::new(0);
        fn_.addInstr(Instr::Const(999)); // No constants defined
        fn_.addInstr(Instr::Return);
        assert!(matches!(
            verify(&fn_),
            Err(VerifyError::InvalidConstantIndex { at: 0, .. })
        ));
    }

    #[test]
    fn test_verify_proper_list() {
        // Valid: Const, Const, AllocPair (consumes 2, produces 1 pair)
        // Result is the pair containing the two values
        let mut fn_ = BytecodeFn::new(0);
        fn_.addConst(1); // Value 1
        fn_.addConst(2); // Value 2
        fn_.addInstr(Instr::Const(0)); // Push 1
        fn_.addInstr(Instr::Const(1)); // Push 2
        fn_.addInstr(Instr::AllocPair); // Creates pair (1 . 2), produces 1 value
        fn_.addInstr(Instr::Return); // Returns the pair (1 value expected)
        assert!(verify(&fn_).is_ok());
    }
}
