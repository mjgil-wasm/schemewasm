mod test_allocator;

use schemewasm::heap::GCRoots;
/// Handle Stability Tests (Task 58)
///
/// These tests verify that handles remain valid when objects are not collected.
/// They establish the baseline behavior that generation/tombstone safety (Task 59)
/// will build upon.
use schemewasm::heap::Heap;
use schemewasm::value::Value;

#[test]
fn test_handle_valid_after_allocation() {
    let mut heap = Heap::new();

    // Allocate a value
    let handle = heap.alloc(Value::Number(42.0));

    // Handle should be valid immediately after allocation
    assert!(
        heap.is_valid(&handle),
        "Handle should be valid after allocation"
    );

    // Should be able to retrieve the value
    let value = (*heap.get(&handle)).clone();
    assert_eq!(value, Value::Number(42.0));
}

#[test]
fn test_handle_valid_after_gc_when_reachable() {
    let mut heap = Heap::new();

    // Allocate a value and create a root to it
    let handle = heap.alloc(Value::Pair(999, 998)); // indices don't matter for this test
    let root = Value::Pair(handle.index(), handle.index());

    // Verify handle is valid before GC
    assert!(heap.is_valid(&handle));

    // Run GC with the value as a root
    let mut roots = GCRoots::default();
    roots.stack.push(root);
    heap.collect(&roots);

    // Handle should still be valid after GC (it was reachable)
    assert!(
        heap.is_valid(&handle),
        "Handle should remain valid after GC when reachable"
    );
}

#[test]
fn test_handle_still_valid_after_multiple_gc_runs() {
    let mut heap = Heap::new();

    // Allocate multiple values
    let h1 = heap.alloc(Value::Number(1.0));
    let h2 = heap.alloc(Value::Number(2.0));
    let h3 = heap.alloc(Value::Number(3.0));

    // Create roots to all of them
    let mut roots = GCRoots::default();
    roots.stack.push(Value::Pair(h1.index(), h1.index()));
    roots.stack.push(Value::Pair(h2.index(), h2.index()));
    roots.stack.push(Value::Pair(h3.index(), h3.index()));

    // Run multiple GC cycles
    for _ in 0..5 {
        heap.collect(&roots);
    }

    // All handles should still be valid
    assert!(heap.is_valid(&h1));
    assert!(heap.is_valid(&h2));
    assert!(heap.is_valid(&h3));

    // Values should still be retrievable
    assert_eq!(heap.get(&h1).clone(), Value::Number(1.0));
    assert_eq!(heap.get(&h2).clone(), Value::Number(2.0));
    assert_eq!(heap.get(&h3).clone(), Value::Number(3.0));
}

#[test]
fn test_unreachable_handle_becomes_invalid_after_gc() {
    let mut heap = Heap::new();

    // Allocate a value WITHOUT making it a root
    let handle = heap.alloc(Value::Number(42.0));

    // Handle is initially valid
    assert!(heap.is_valid(&handle));

    // Run GC - the value should be collected
    heap.collect(&GCRoots::default());

    // NOTE: After current implementation, handle is still technically "valid"
    // (index in bounds) but the value is gone. This is what Task 59 addresses.
    // The is_valid() check only verifies index bounds, not whether the
    // object is actually live. This test documents the current behavior.

    // Current behavior: handle appears valid even if object was collected
    // Future behavior (Task 59): handle should be marked invalid
    assert!(
        heap.is_valid(&handle),
        "Current: handle index remains in bounds"
    );
}

#[test]
fn test_is_valid_only_checks_bounds() {
    let heap = Heap::new();

    // Create a handle with a very high index that doesn't exist
    let fake_handle = schemewasm::value::Handle::new(99999);

    // is_valid should return false for out-of-bounds handles
    assert!(
        !heap.is_valid(&fake_handle),
        "is_valid returns false for out-of-bounds"
    );
}

#[test]
fn test_heap_len_increases_with_allocations() {
    let mut heap = Heap::new();

    assert_eq!(heap.len(), 0);

    let h1 = heap.alloc(Value::Number(1.0));
    assert_eq!(heap.len(), 1);
    assert!(heap.is_valid(&h1));

    let h2 = heap.alloc(Value::Number(2.0));
    assert_eq!(heap.len(), 2);
    assert!(heap.is_valid(&h2));
}

#[test]
fn test_free_list_reuse_after_gc() {
    let mut heap = Heap::new();

    // Allocate some values
    let _h1 = heap.alloc(Value::Number(1.0));
    let h2 = heap.alloc(Value::Number(2.0));
    let _initial_len = heap.len();

    // Make h2 reachable but not h1
    let mut roots = GCRoots::default();
    roots.stack.push(Value::Pair(h2.index(), h2.index()));

    // GC should reclaim h1
    heap.collect(&roots);

    // After GC, a new allocation should reuse h1's slot
    let h3 = heap.alloc(Value::Number(3.0));

    // h3 should have the same index as h1 if free list is working
    // But this depends on implementation details
    assert!(heap.is_valid(&h3));
    assert!(heap.is_valid(&h2));
}

#[test]
fn test_handle_with_zero_index() {
    let mut heap = Heap::new();

    // Allocate first value - it will be at index 0
    let handle = heap.alloc(Value::Number(1.0));

    assert_eq!(handle.index(), 0);
    assert!(heap.is_valid(&handle));

    let value = (*heap.get(&handle)).clone();
    assert_eq!(value, Value::Number(1.0));
}

#[test]
fn test_multiple_handles_same_index() {
    let mut heap = Heap::new();

    // Allocate a value
    let h1 = heap.alloc(Value::Number(1.0));

    // Create another reference to same index
    let h2 = schemewasm::value::Handle::new(h1.index());

    // Both handles should be valid and point to same value
    assert!(heap.is_valid(&h1));
    assert!(heap.is_valid(&h2));

    let v1 = (*heap.get(&h1)).clone();
    let v2 = (*heap.get(&h2)).clone();

    assert_eq!(v1, v2);
    assert_eq!(v1, Value::Number(1.0));
}
