use schemewasm_bytecode::{disassemble, verify, BytecodeFn, Instr, VerifyError};

#[test]
fn test_lcov_all_instruction_display_and_stack_effects() {
    let cases = vec![
        (Instr::Const(0), 0, 1, "Const 0"),
        (Instr::Nil, 0, 1, "Nil"),
        (Instr::True, 0, 1, "True"),
        (Instr::False, 0, 1, "False"),
        (Instr::LoadGlobal(3), 0, 1, "LoadGlobal 3"),
        (Instr::StoreGlobal(3), 1, 0, "StoreGlobal 3"),
        (Instr::DefineGlobal(3), 1, 0, "DefineGlobal 3"),
        (Instr::LoadLocal(1, 2), 0, 1, "LoadLocal 1 2"),
        (Instr::StoreLocal(1, 2), 1, 0, "StoreLocal 1 2"),
        (Instr::Call(2), 2, 1, "Call 2"),
        (Instr::TailCall(2), 2, 1, "TailCall 2"),
        (Instr::Return, 1, 1, "Return"),
        (Instr::Jump(4), 0, 0, "Jump 4"),
        (Instr::JumpIfFalse(4), 1, 0, "JumpIfFalse 4"),
        (Instr::Pop, 1, 0, "Pop"),
        (Instr::MakeClosure(1, 2), 2, 1, "MakeClosure 1 2"),
        (Instr::CaptureLocal(0), 0, 1, "CaptureLocal 0"),
        (Instr::LoadCapturedVar(0), 0, 1, "LoadCapturedVar 0"),
        (Instr::Add, 2, 1, "Add"),
        (Instr::Sub, 2, 1, "Sub"),
        (Instr::Mul, 2, 1, "Mul"),
        (Instr::Div, 2, 1, "Div"),
        (Instr::NumEq, 2, 1, "NumEq"),
        (Instr::NumLt, 2, 1, "NumLt"),
        (Instr::NumGt, 2, 1, "NumGt"),
        (Instr::NumLe, 2, 1, "NumLe"),
        (Instr::NumGe, 2, 1, "NumGe"),
        (Instr::AllocPair, 2, 1, "AllocPair"),
        (Instr::LoadCar, 1, 1, "LoadCar"),
        (Instr::LoadCdr, 1, 1, "LoadCdr"),
        (Instr::StoreCar, 2, 1, "StoreCar"),
        (Instr::StoreCdr, 2, 1, "StoreCdr"),
        (Instr::CheckList, 1, 1, "CheckList"),
        (Instr::AllocVector(3), 3, 1, "AllocVector 3"),
        (Instr::AllocVectorDynamic, 1, 1, "AllocVectorDynamic"),
        (
            Instr::AllocVectorFillDynamic,
            2,
            1,
            "AllocVectorFillDynamic",
        ),
        (Instr::LoadVectorElement(1), 1, 1, "LoadVectorElement 1"),
        (Instr::StoreVectorElement(1), 2, 1, "StoreVectorElement 1"),
        (Instr::LoadVectorDynamic, 2, 1, "LoadVectorDynamic"),
        (Instr::StoreVectorDynamic, 3, 1, "StoreVectorDynamic"),
        (Instr::VecLength, 1, 1, "VecLength"),
        (Instr::StringSet, 3, 1, "StringSet"),
        (Instr::Output, 1, 1, "Output"),
        (Instr::OutputDisplay, 1, 1, "OutputDisplay"),
        (Instr::OutputWrite, 1, 1, "OutputWrite"),
        (Instr::Halt, 0, 0, "Halt"),
    ];

    for (instr, slots, produced, display) in cases {
        assert_eq!(instr.stack_slots(), slots, "{instr:?} slots");
        assert_eq!(instr.stack_produced(), produced, "{instr:?} produced");
        assert_eq!(instr.to_string(), display);
    }
}

#[test]
fn test_lcov_bytecode_fn_disassembly_and_valid_verify() {
    let mut function = BytecodeFn::new(2);
    function.set_num_locals(4);
    let c0 = function.add_const(99);
    assert_eq!(c0, 0);
    assert_eq!(function.add_instr(Instr::Const(0)), 0);
    function.add_instr(Instr::Return);
    assert!(verify(&function).is_ok());

    let listing = disassemble(&function);
    assert!(listing.contains("arity=2"));
    assert!(listing.contains("locals=4"));
    assert!(listing.contains("Const 0"));
}

#[test]
fn test_lcov_verify_error_variants_and_messages() {
    let mut invalid_jump = BytecodeFn::new(0);
    invalid_jump.add_instr(Instr::Jump(100));
    assert!(matches!(
        verify(&invalid_jump),
        Err(VerifyError::InvalidJump { .. })
    ));

    let mut stack_underflow = BytecodeFn::new(0);
    stack_underflow.add_instr(Instr::Add);
    assert!(matches!(
        verify(&stack_underflow),
        Err(VerifyError::StackUnderflow { at: 0, .. })
    ));

    let mut unreachable = BytecodeFn::new(0);
    unreachable.add_instr(Instr::Halt);
    unreachable.add_instr(Instr::Nil);
    assert!(matches!(
        verify(&unreachable),
        Err(VerifyError::UnreachableAfterHalt { at: 1 })
    ));

    let mut invalid_const = BytecodeFn::new(0);
    invalid_const.add_instr(Instr::Const(0));
    invalid_const.add_instr(Instr::Return);
    assert!(matches!(
        verify(&invalid_const),
        Err(VerifyError::InvalidConstantIndex { .. })
    ));

    let mut missing_return = BytecodeFn::new(0);
    missing_return.add_instr(Instr::Nil);
    assert!(matches!(
        verify(&missing_return),
        Err(VerifyError::MissingReturn { .. })
    ));

    for err in [
        VerifyError::StackOverflow {
            at: 1,
            needed: 0,
            had: 2048,
        },
        VerifyError::JumpNotAligned { at: 2, target: 3 },
        VerifyError::CallArityTooHigh {
            at: 4,
            arity: 255,
            max_locals: 8,
        },
    ] {
        assert!(!err.to_string().is_empty());
    }
}
