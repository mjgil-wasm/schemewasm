//! schemewasm-bytecode - Bytecode instruction definitions and verification
//!
//! This crate provides the instruction set, BytecodeFn representation,
//! verifier, and disassembler for the Scheme VM.

use std::fmt;

/// Bytecode instruction
#[derive(Debug, Clone, PartialEq)]
pub enum Instr {
    // Constants
    Const(u32),
    Nil,
    True,
    False,

    // Variables
    LoadGlobal(u32),
    StoreGlobal(u32),
    DefineGlobal(u32),
    LoadLocal(u8, u8),
    StoreLocal(u8, u8),

    // Control flow
    Call(u8),
    TailCall(u8),
    Return,
    Jump(u32),
    JumpIfFalse(u32),
    Pop,

    // Closures
    MakeClosure(u32, u32),
    LoadCapturedVar(u8),
    CaptureLocal(u8),

    // Primitives
    Add,
    Sub,
    Mul,
    Div,
    NumEq,
    NumLt,
    NumGt,
    NumLe,
    NumGe,

    // Heap allocation
    AllocPair,
    LoadCar,
    LoadCdr,
    StoreCar,
    StoreCdr,
    CheckList,
    AllocVector(u32),
    AllocVectorDynamic,
    AllocVectorFillDynamic,
    LoadVectorElement(u32),
    StoreVectorElement(u32),
    LoadVectorDynamic,
    StoreVectorDynamic,
    VecLength,
    StringSet,

    // I/O
    Output,
    OutputDisplay,
    OutputWrite,

    // Special
    Halt,
}

impl Instr {
    pub fn stack_slots(&self) -> usize {
        match self {
            Instr::Const(_) | Instr::Nil | Instr::True | Instr::False => 0,
            Instr::LoadGlobal(_)
            | Instr::LoadLocal(_, _)
            | Instr::LoadCapturedVar(_)
            | Instr::CaptureLocal(_) => 0,
            Instr::StoreGlobal(_) | Instr::StoreLocal(_, _) => 1,
            Instr::DefineGlobal(_) => 1,
            Instr::Call(n) | Instr::TailCall(n) => *n as usize,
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
            Instr::AllocVector(n) => *n as usize,
            Instr::AllocVectorDynamic => 1,
            Instr::AllocVectorFillDynamic => 2,
            Instr::LoadVectorElement(_) => 1,
            Instr::StoreVectorElement(_) => 2,
            Instr::LoadVectorDynamic => 2,
            Instr::StoreVectorDynamic => 3,
            Instr::VecLength => 1,
            Instr::StringSet => 3,
            Instr::Output | Instr::OutputDisplay | Instr::OutputWrite => 1,
            Instr::Halt => 0,
        }
    }

    pub fn stack_produced(&self) -> usize {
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
            Instr::StoreCar | Instr::StoreCdr => 1,
            Instr::CheckList => 1,
            Instr::AllocVector(_) | Instr::AllocVectorDynamic | Instr::AllocVectorFillDynamic => 1,
            Instr::LoadVectorElement(_) | Instr::LoadVectorDynamic => 1,
            Instr::StoreVectorElement(_) | Instr::StoreVectorDynamic => 1,
            Instr::VecLength => 1,
            Instr::StringSet => 1,
            Instr::Output | Instr::OutputDisplay | Instr::OutputWrite => 1,
            Instr::Halt => 0,
        }
    }
}

impl fmt::Display for Instr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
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
            Instr::AllocVector(n) => write!(f, "AllocVector {}", n),
            Instr::AllocVectorDynamic => write!(f, "AllocVectorDynamic"),
            Instr::AllocVectorFillDynamic => write!(f, "AllocVectorFillDynamic"),
            Instr::LoadVectorElement(idx) => write!(f, "LoadVectorElement {}", idx),
            Instr::StoreVectorElement(idx) => write!(f, "StoreVectorElement {}", idx),
            Instr::LoadVectorDynamic => write!(f, "LoadVectorDynamic"),
            Instr::StoreVectorDynamic => write!(f, "StoreVectorDynamic"),
            Instr::VecLength => write!(f, "VecLength"),
            Instr::StringSet => write!(f, "StringSet"),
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
    /// Constants referenced by Const instructions - stores indices into the runtime constant table
    pub constants: Vec<u32>,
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

    pub fn add_instr(&mut self, instr: Instr) -> usize {
        let idx = self.instructions.len();
        self.instructions.push(instr);
        idx
    }

    pub fn add_const(&mut self, idx: u32) -> usize {
        let const_idx = self.constants.len();
        self.constants.push(idx);
        const_idx
    }

    pub fn set_num_locals(&mut self, n: usize) {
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
    StackUnderflow {
        at: usize,
        needed: usize,
        had: usize,
    },
    StackOverflow {
        at: usize,
        needed: usize,
        had: usize,
    },
    InvalidJump {
        at: usize,
        target: usize,
        max: usize,
    },
    JumpNotAligned {
        at: usize,
        target: usize,
    },
    CallArityTooHigh {
        at: usize,
        arity: u8,
        max_locals: usize,
    },
    MissingReturn {
        final_stack: usize,
    },
    UnreachableAfterHalt {
        at: usize,
    },
    InvalidConstantIndex {
        at: usize,
        index: usize,
        max: usize,
    },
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
    let mut pending_jumps: Vec<(usize, usize)> = Vec::new();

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

    let mut depth = 0usize;

    for (i, instr) in fn_.instructions.iter().enumerate() {
        let needed = instr.stack_slots();
        if depth < needed {
            return Err(VerifyError::StackUnderflow {
                at: i,
                needed,
                had: depth,
            });
        }

        depth = depth.saturating_sub(needed);
        depth = depth.saturating_add(instr.stack_produced());

        if depth > 1024 {
            return Err(VerifyError::StackOverflow {
                at: i,
                needed: 0,
                had: depth,
            });
        }

        if matches!(instr, Instr::Halt) {
            if i + 1 < max_instr {
                return Err(VerifyError::UnreachableAfterHalt { at: i + 1 });
            }
        }

        if matches!(instr, Instr::Return) {
            if depth != 1 {
                return Err(VerifyError::StackUnderflow {
                    at: i,
                    needed: 1,
                    had: depth,
                });
            }
        }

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

    let _ = pending_jumps;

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
        assert_eq!(Instr::Const(0).stack_slots(), 0);
        assert_eq!(Instr::Const(0).stack_produced(), 1);
        assert_eq!(Instr::Add.stack_slots(), 2);
        assert_eq!(Instr::Add.stack_produced(), 1);
        assert_eq!(Instr::Pop.stack_slots(), 1);
        assert_eq!(Instr::Pop.stack_produced(), 0);
        assert_eq!(Instr::Call(3).stack_slots(), 3);
    }

    #[test]
    fn test_bytecode_fn_creation() {
        let mut fn_ = BytecodeFn::new(2);
        fn_.add_instr(Instr::LoadLocal(0, 0));
        fn_.add_instr(Instr::LoadLocal(0, 1));
        fn_.add_instr(Instr::Add);
        fn_.add_instr(Instr::Return);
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
        fn_.add_instr(Instr::Nil);
        fn_.add_instr(Instr::Return);
        let output = disassemble(&fn_);
        assert!(output.contains("arity=0"));
        assert!(output.contains("Nil"));
        assert!(output.contains("Return"));
    }

    #[test]
    fn test_verify_valid_function() {
        let mut fn_ = BytecodeFn::new(2);
        fn_.add_instr(Instr::LoadLocal(0, 0));
        fn_.add_instr(Instr::LoadLocal(0, 1));
        fn_.add_instr(Instr::Add);
        fn_.add_instr(Instr::Return);
        assert!(verify(&fn_).is_ok());
    }

    #[test]
    fn test_verify_stack_underflow() {
        let mut fn_ = BytecodeFn::new(0);
        fn_.add_instr(Instr::Add);
        fn_.add_instr(Instr::Return);
        assert!(matches!(
            verify(&fn_),
            Err(VerifyError::StackUnderflow { at: 0, .. })
        ));
    }

    #[test]
    fn test_verify_invalid_jump() {
        let mut fn_ = BytecodeFn::new(0);
        fn_.add_instr(Instr::Jump(999));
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
        fn_.add_instr(Instr::Halt);
        fn_.add_instr(Instr::Nil);
        let result = verify(&fn_);
        assert!(matches!(
            result,
            Err(VerifyError::UnreachableAfterHalt { at: 1, .. })
        ));
    }

    #[test]
    fn test_verify_missing_return() {
        let mut fn_ = BytecodeFn::new(0);
        fn_.add_instr(Instr::Nil);
        let result = verify(&fn_);
        assert!(matches!(result, Err(VerifyError::MissingReturn { .. })));
    }

    #[test]
    fn test_verify_invalid_constant() {
        let mut fn_ = BytecodeFn::new(0);
        fn_.add_instr(Instr::Const(999));
        fn_.add_instr(Instr::Return);
        assert!(matches!(
            verify(&fn_),
            Err(VerifyError::InvalidConstantIndex { at: 0, .. })
        ));
    }

    #[test]
    fn test_verify_proper_list() {
        let mut fn_ = BytecodeFn::new(0);
        fn_.add_const(1);
        fn_.add_const(2);
        fn_.add_instr(Instr::Const(0));
        fn_.add_instr(Instr::Const(1));
        fn_.add_instr(Instr::AllocPair);
        fn_.add_instr(Instr::Return);
        assert!(verify(&fn_).is_ok());
    }
}
