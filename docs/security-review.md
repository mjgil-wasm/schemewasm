# Security Review Policy

## Overview

This document outlines the security review requirements for the schemewasm project, covering Wasm boundary safety, raw ABI security, memory safety, and denial-of-service prevention.

## 1. Wasm Boundary Security

### Requirements

- **No memory unsafe operations**: All Rust code that compiles to Wasm must use safe Rust patterns
- **Stack boundary enforcement**: Wasm linear memory limits prevent stack overflow
- **Sandboxed execution**: All Scheme execution happens within the Wasm sandbox

### Verification

1. Run `cargo build --target wasm32-unknown-unknown --release` - must succeed without memory safety warnings
2. Run `cargo miri` on Rust code if available
3. Review all `unsafe` blocks in the codebase

### Current Status

- Wasm build succeeds without errors
- All heap operations use safe Rust abstractions
- The VM executes within a controlled environment with step limits

## 2. Raw ABI Security

### Requirements

- **No arbitrary memory access**: Raw pointers are not exposed through the ABI
- **Type-safe FFI**: All foreign function calls go through typed bindings
- **Wasm memory isolation**: Scheme values cannot directly access host memory

### Verification

1. No `extern "C"` functions that expose `*mut` or `*const` raw pointers
2. All exports use `u32` offsets into Wasm linear memory
3. No `wasm-bindgen` with `#[wasm_bindgen(raw)]`

### Current Status

- ABI is exposed through `wasm-bindgen` with typed interfaces
- Raw ABI (`rawabi.rs`) uses only `u32` parameters and returns; the caller
  receives an address to a well-defined `#[repr(C)]` struct
- No raw pointer exposure in `extern "C"` function signatures

## 3. Memory Safety

### Requirements

- **No use-after-free**: Heap allocation handles prevent dangling references
- **No double-free**: Free list-based allocation prevents double reclamation
- **Bounds checking**: All array/vector accesses are bounds-checked

### Verification

1. Code review of `heap.rs` for allocation safety
2. Check that `Handle` values are validated before use
3. GC never collects objects that are still reachable

### Current Status

- Heap uses `Vec<RefCell<Value>>` with individual cell borrowing
- Handle validation in `get()` and `get_mut()` methods
- GC uses mark-and-sweep with proper root tracking

## 4. Denial-of-Service (DoS) Prevention

### Requirements

- **Execution step limits**: Host can limit VM execution steps (see Task 192)
- **Allocation limits**: GC triggers prevent unbounded memory growth
- **Output limits**: Output buffer prevents unbounded string growth

### Verification

1. Step limit tests pass (see `vm_step_limit_tests.rs`)
2. GC threshold tests verify memory boundedness
3. Output operations append to bounded buffer

### Current Status

- Step limits implemented via `max_steps` and `set_max_steps()`
- GC threshold starts at 1000 and grows by 1.5x
- Output buffer uses `String::new()` and appends safely

## 5. Security Test Suite

```rust
// Security tests should verify:
// 1. Step limit enforcement
#[test]
fn test_security_step_limit_enforced() {
    let mut vm = Vm::new();
    vm.set_max_steps(100);

    // Create infinite loop bytecode
    let mut bc = BytecodeFn::new(10);
    bc.addInstr(Instr::Jump(0)); // Infinite loop
    bc.addInstr(Instr::Halt);

    let result = vm.run(bc);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().message, "execution step limit exceeded");
}

// 2. GC doesn't collect reachable objects
#[test]
fn test_security_gc_preserves_roots() {
    let mut heap = Heap::new();
    let pair = heap.alloc(Value::Pair(0, 0));

    let mut roots = GCRoots::default();
    roots.stack.push(Value::Pair(pair.0, pair.0));

    heap.collect(&roots);
    let stats = heap.gc_stats();

    // Pair should be marked as reachable
    assert_eq!(stats.marked, 1);
}

// 3. Handle validation
#[test]
fn test_security_invalid_handle_rejected() {
    let heap = Heap::new();
    let invalid = Handle(9999); // Invalid index

    let result = std::panic::catch_unwind(|| {
        heap.get(&invalid)
    });

    assert!(result.is_err()); // Should panic on invalid handle
}
```

## 6. Security Policy Updates

### Required Updates

1. Document step limit behavior for host integration
2. Document GC behavior and memory bounds

## Related Documents

- [Getting Started](./getting-started.md) - Build and usage guide
- [Contributor Guide](./contributor-guide.md) - Development workflow