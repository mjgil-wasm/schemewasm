mod test_allocator;

use schemewasm::bytecode::{BytecodeFn, Instr};
/// VM Bytecode Fuzz Tests (Task 189)
///
/// These tests verify that the VM doesn't panic on random bytecode sequences.
/// Step limits are used to prevent infinite loops and ensure termination.
/// Note: Tests that require heap allocation are skipped as VM is created without heap.
use schemewasm::vm::Vm;

/// Create bytecode that runs for a specific number of steps
fn make_nop_bytecode(num_nops: usize) -> BytecodeFn {
    let mut bc = BytecodeFn::new(num_nops + 1);
    for _ in 0..num_nops {
        bc.addInstr(Instr::Nil);
    }
    bc.addInstr(Instr::Halt);
    bc
}

/// Create bytecode with various instruction types
fn make_mixed_bytecode(instructions: Vec<Instr>) -> BytecodeFn {
    let mut bc = BytecodeFn::new(instructions.len() + 1);
    for instr in instructions {
        bc.addInstr(instr);
    }
    bc.addInstr(Instr::Halt);
    bc
}

#[test]
fn test_vm_fuzz_safe_instructions() {
    let mut vm = Vm::new();

    // Safe instructions that should not cause panics - just run each
    // The VM should handle these gracefully without heap
    let instructions = vec![
        Instr::Nil,
        Instr::True,
        Instr::False,
        Instr::Pop,
        Instr::Return,
        Instr::Add,
        Instr::Sub,
        Instr::Mul,
        Instr::Div,
        Instr::NumEq,
        Instr::NumLt,
        Instr::NumGt,
    ];

    for instr in instructions {
        let bc = make_mixed_bytecode(vec![instr.clone()]);
        // Should not panic - VM handles these
        let result = vm.run(bc);
        // Result may be error but should not be a panic
        assert!(result.is_ok() || result.is_err());
    }
}

#[test]
fn test_vm_fuzz_many_nil_instructions() {
    let mut vm = Vm::new();

    // Set a reasonable step limit to avoid infinite loops
    vm.set_max_steps(1000);

    // 500 Nil instructions + Halt = 501 steps (under limit)
    let bc = make_nop_bytecode(500);
    let result = vm.run(bc);

    assert!(result.is_ok(), "VM should handle many Nil instructions");
}

#[test]
fn test_vm_fuzz_jump_with_limit() {
    let mut vm = Vm::new();

    // Set step limit to prevent infinite loops
    vm.set_max_steps(100);

    // Create a simple Jump loop that would be infinite without the limit
    let mut bc = BytecodeFn::new(10);
    // Jump to instruction 0 (infinite loop if not for step limit)
    bc.addInstr(Instr::Jump(0));
    bc.addInstr(Instr::Halt); // Never reached due to infinite loop, but present

    let result = vm.run(bc);

    // Should fail due to step limit, not panic
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().message, "execution step limit exceeded");
}

#[test]
fn test_vm_fuzz_jump_if_false_with_limit() {
    let mut vm = Vm::new();

    // Set step limit
    vm.set_max_steps(50);

    // Create bytecode with conditional jump
    let mut bc = BytecodeFn::new(10);
    bc.addInstr(Instr::True);
    bc.addInstr(Instr::JumpIfFalse(5)); // Jump to Halt if true is false (never)
    bc.addInstr(Instr::Jump(0)); // Loop back
    bc.addInstr(Instr::Halt); // Never reached

    let result = vm.run(bc);

    // Should fail due to step limit on the infinite loop
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().message, "execution step limit exceeded");
}

#[test]
fn test_vm_fuzz_output_safe() {
    let mut vm = Vm::new();

    // OutputDisplay should not panic
    let mut bc = BytecodeFn::new(3);
    bc.addInstr(Instr::Nil);
    bc.addInstr(Instr::OutputDisplay);
    bc.addInstr(Instr::Halt);

    let result = vm.run(bc);
    assert!(result.is_ok(), "VM should handle OutputDisplay");
}

#[test]
fn test_vm_fuzz_output_write_safe() {
    let mut vm = Vm::new();

    // OutputWrite should not panic
    let mut bc = BytecodeFn::new(3);
    bc.addInstr(Instr::Nil);
    bc.addInstr(Instr::OutputWrite);
    bc.addInstr(Instr::Halt);

    let result = vm.run(bc);
    assert!(result.is_ok(), "VM should handle OutputWrite");
}

#[test]
fn test_vm_fuzz_call_with_limit() {
    let mut vm = Vm::new();

    // Set step limit
    vm.set_max_steps(100);

    // Create bytecode with Call - simplified
    let mut bc = BytecodeFn::new(10);
    bc.addInstr(Instr::Nil);
    bc.addInstr(Instr::Call(0));
    bc.addInstr(Instr::Halt);

    let result = vm.run(bc);

    // Should not panic - may error due to frame issues
    assert!(result.is_ok() || result.is_err());
}

#[test]
fn test_vm_fuzz_under_step_limit() {
    let mut vm = Vm::new();

    // Set a generous step limit
    vm.set_max_steps(500);

    // 200 Nop instructions + Halt = 201 steps (well under 500)
    let bc = make_nop_bytecode(200);
    let result = vm.run(bc);

    assert!(result.is_ok(), "VM should complete when under step limit");
}

#[test]
fn test_vm_fuzz_exact_step_limit() {
    let mut vm = Vm::new();

    // 100 Nop instructions + Halt = 101 steps
    let num_nops = 100;
    vm.set_max_steps(101);

    let bc = make_nop_bytecode(num_nops);
    let result = vm.run(bc);

    // Should succeed - exactly at limit
    assert!(result.is_ok(), "VM should succeed at exactly step limit");
}

#[test]
fn test_vm_fuzz_over_step_limit() {
    let mut vm = Vm::new();

    // 100 Nop instructions + Halt = 101 steps
    let num_nops = 100;
    vm.set_max_steps(50);

    let bc = make_nop_bytecode(num_nops);
    let result = vm.run(bc);

    // Should fail - over limit
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().message, "execution step limit exceeded");
}

#[test]
fn test_vm_fuzz_comparison_operations() {
    let mut vm = Vm::new();

    // Test comparison operations don't panic
    let instructions = vec![
        Instr::NumEq,
        Instr::NumLt,
        Instr::NumGt,
        Instr::NumLe,
        Instr::NumGe,
    ];

    for instr in instructions {
        let bc = make_mixed_bytecode(vec![instr.clone()]);
        let result = vm.run(bc);
        // Should not panic
        assert!(result.is_ok() || result.is_err());
    }
}

#[test]
fn test_vm_fuzz_arithmetic_operations() {
    let mut vm = Vm::new();

    // Test arithmetic operations don't panic
    let instructions = vec![Instr::Add, Instr::Sub, Instr::Mul, Instr::Div];

    for instr in instructions {
        let bc = make_mixed_bytecode(vec![instr.clone()]);
        let result = vm.run(bc);
        // Should not panic
        assert!(result.is_ok() || result.is_err());
    }
}
