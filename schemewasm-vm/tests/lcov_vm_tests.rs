use schemewasm_vm::{Heap, Instr, Value, Vm, VmBytecodeFn};

fn const_function(instructions: Vec<Instr>) -> VmBytecodeFn {
    let mut function = VmBytecodeFn::new(0);
    for instr in instructions {
        function.add_instr(instr);
    }
    function
}

#[test]
fn test_lcov_heap_reuse_clear_and_trace_paths() {
    let mut heap = Heap::new();
    let nil = heap.alloc(Value::Nil);
    let number = heap.alloc(Value::Number(2.0));
    let pair = heap.alloc(Value::Pair(nil, number));
    let vector = heap.alloc(Value::Vector(vec![nil, pair]));

    assert_eq!(heap.live_count(), 4);
    assert_eq!(heap.allocation_count(), 4);
    assert_eq!(heap.get(number), Some(&Value::Number(2.0)));

    let mut traced = Vec::new();
    heap.trace(|idx| traced.push(idx));
    assert!(traced.contains(&nil));
    assert!(traced.contains(&number));
    assert!(traced.contains(&pair));
    assert!(traced.contains(&vector));

    heap.free(number);
    assert_eq!(heap.free_count(), 1);
    let reused = heap.alloc(Value::Bool(true));
    assert_eq!(reused, number);

    if let Some(value) = heap.get_mut(reused) {
        *value = Value::Bool(false);
    }
    assert_eq!(heap.get(reused), Some(&Value::Bool(false)));

    heap.clear();
    assert_eq!(heap.live_count(), 0);
    assert_eq!(heap.allocation_count(), 0);
}

#[test]
fn test_lcov_vm_arithmetic_vector_output_and_reset() {
    let mut vm = Vm::new();
    let function = const_function(vec![
        Instr::Const(0),
        Instr::Const(1),
        Instr::Add,
        Instr::OutputDisplay,
        Instr::Return,
    ]);
    let result = vm
        .run_with_constants(
            function,
            vec![Value::Number(2.0), Value::Number(3.0)],
            vec![],
        )
        .unwrap();
    assert_eq!(result, Value::Nil);
    assert_eq!(vm.take_output(), "5");

    let mut vm = Vm::new();
    let vector_len = const_function(vec![
        Instr::Const(0),
        Instr::Const(1),
        Instr::AllocVector(2),
        Instr::VecLength,
        Instr::Return,
    ]);
    let result = vm
        .run_with_constants(
            vector_len,
            vec![Value::Number(1.0), Value::Number(2.0)],
            vec![],
        )
        .unwrap();
    assert_eq!(result, Value::Number(2.0));

    vm.add_constant(Value::Number(99.0));
    vm.reset();
    assert_eq!(vm.take_output(), "");
}

#[test]
fn test_lcov_vm_limits_globals_and_debug_helpers() {
    let mut vm = Vm::new();
    assert!(vm.num_globals() > 0);
    assert!(vm.get_global_value(0).is_some());

    vm.set_max_steps(1);
    let result = vm.run_with_constants(
        const_function(vec![Instr::Nil, Instr::Return]),
        vec![],
        vec![],
    );
    assert!(result.unwrap_err().contains("step limit exceeded"));

    vm.set_max_stack_depth(1);
    vm.set_max_output_bytes(1);
    vm.set_max_heap_objects(10);
    vm.set_gc_enabled(false);
    vm.clear_stack();
    vm.clear_frames();
    vm.clear_constants();
    vm.clear_nested_funcs();
    vm.clear_output();
}
