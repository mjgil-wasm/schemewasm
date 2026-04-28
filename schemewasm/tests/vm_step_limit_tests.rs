mod test_allocator;

use schemewasm::bytecode::{BytecodeFn, Instr};
/// VM Step Limit Tests (Task 192)
///
/// These tests verify the VM step counter and execution limit functionality.
use schemewasm::vm::Vm;

/// Create a bytecode function with many Nil instructions followed by Halt
fn make_bytecode(num_nil: usize) -> BytecodeFn {
    let mut bc = BytecodeFn::new(num_nil + 1);
    for _ in 0..num_nil {
        bc.addInstr(Instr::Nil); // Push nil - just a safe instruction
    }
    bc.addInstr(Instr::Halt); // Ensure the function halts
    bc
}

#[test]
fn test_vm_max_steps_unlimited() {
    let mut vm = Vm::new();

    // No step limit (max_steps = 0 by default)
    // 20 Nil + Halt = 21 steps should complete
    let bc = make_bytecode(20);
    let result = vm.run(bc);

    assert!(
        result.is_ok(),
        "execution should succeed with unlimited steps"
    );
}

#[test]
fn test_vm_max_steps_stops_execution() {
    let mut vm = Vm::new();

    // Set a low step limit
    vm.set_max_steps(5);

    // 20 Nil + Halt = 21 steps - far exceeds limit of 5
    let bc = make_bytecode(20);
    let result = vm.run(bc);

    assert!(result.is_err());
    assert_eq!(result.unwrap_err().message, "execution step limit exceeded");
}

#[test]
fn test_vm_max_steps_exactly_at_limit() {
    let mut vm = Vm::new();

    // Set limit to 21 (exactly what 20 Nil + Halt will execute)
    vm.set_max_steps(21);

    let bc = make_bytecode(20);
    let result = vm.run(bc);

    // Should succeed - exactly at limit
    assert!(
        result.is_ok(),
        "execution should succeed when steps equal limit"
    );
}

#[test]
fn test_vm_max_steps_one_over_fails() {
    let mut vm = Vm::new();

    // Set limit to 20 (but 20 Nil + Halt = 21 steps)
    vm.set_max_steps(20);

    let bc = make_bytecode(20);
    let result = vm.run(bc);

    // Should fail - one step over limit
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().message, "execution step limit exceeded");
}

#[test]
fn test_vm_reset_step_count() {
    let mut vm = Vm::new();

    vm.set_max_steps(100);

    // Run function that takes 11 steps (10 Nil + Halt)
    let bc = make_bytecode(10);
    let _ = vm.run(bc);

    // Manually reset step count
    vm.reset_step_count();

    // After reset, should be 0
    assert_eq!(vm.get_step_count(), 0, "step_count should be 0 after reset");
}

#[test]
fn test_vm_step_limit_with_nils() {
    let mut vm = Vm::new();

    // Set limit to 10
    vm.set_max_steps(10);

    // 5 Nil + Halt = 6 steps - well under limit
    let bc = make_bytecode(5);
    let result = vm.run(bc);

    // Should succeed since 6 < 10
    assert!(
        result.is_ok(),
        "execution with 6 steps should succeed under limit of 10"
    );
}

#[test]
fn test_vm_step_limit_zero_max() {
    let mut vm = Vm::new();

    // Set limit to 0 (unlimited)
    vm.set_max_steps(0);

    // Large number of Nil instructions
    let bc = make_bytecode(1000);
    let result = vm.run(bc);

    // Should complete without hitting any step limit
    assert!(result.is_ok(), "unlimited mode should complete");
}
