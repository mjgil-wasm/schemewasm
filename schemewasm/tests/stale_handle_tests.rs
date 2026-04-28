mod test_allocator;

use schemewasm::heap::GCRoots;
/// Generation/Tombstone Safety Tests (Task 59)
///
/// These tests document the expected behavior for stale handle detection.
/// A stale handle is one that refers to an object that has been collected
/// and its slot reused for a new object.
use schemewasm::heap::Heap;
use schemewasm::value::Handle;
use schemewasm::value::Value;

#[test]
fn test_stale_handle_detection_after_reuse() {
    let mut heap = Heap::new();

    // Allocate first value
    let h1 = heap.alloc(Value::Number(1.0));

    // Make h1 reachable so it won't be collected
    let mut roots = GCRoots::default();
    roots.stack.push(Value::Pair(h1.index(), h1.index()));
    heap.collect(&roots);

    // h1 should be valid
    assert!(heap.is_valid(&h1));

    // After Task 59 implementation, stale handle detection should work.
    // When an object is collected and its slot is reused, handles to
    // the old object should be detected as stale.

    // This test documents the DESIRED behavior:
    // After slot reuse, old handles should be detected as stale.
}

#[test]
fn test_generation_increments_on_allocation() {
    // Document that generation tracking is needed
    // Each Handle should carry a generation that is checked against
    // the heap's generation for that slot

    // For now, this test passes but documents what should happen:
    let mut heap = Heap::new();
    let _handle = heap.alloc(Value::Number(1.0));

    // A proper implementation would have:
    // assert!(heap.check_generation(&handle));
}

#[test]
fn test_reused_slot_has_new_generation() {
    // When a slot is reused after GC, the generation should increment
    // so that old handles are detected as stale.

    let mut heap = Heap::new();

    // Allocate and make unreachable
    let _h1 = heap.alloc(Value::Number(1.0));
    let h2 = heap.alloc(Value::Number(2.0));

    // Make only h2 reachable
    let mut roots = GCRoots::default();
    roots.stack.push(Value::Pair(h2.index(), h2.index()));
    heap.collect(&roots);

    // h1 is now unreachable, its slot can be reused

    // After Task 59: allocate something new that reuses h1's slot
    // Old handle h1 should now be detected as stale

    // Currently this test documents the gap
}

#[test]
fn test_stale_handle_returns_old_value() {
    // This test documents a key issue: after slot reuse,
    // a stale handle may silently return the wrong value.

    let mut heap = Heap::new();

    // Allocate value A
    let handle_a = heap.alloc(Value::Number(10.0));

    // Make it reachable
    let mut roots = GCRoots::default();
    roots
        .stack
        .push(Value::Pair(handle_a.index(), handle_a.index()));
    heap.collect(&roots);

    // Save the index
    let idx = handle_a.index();

    // Allocate value B that will reuse the same slot after GC
    let _handle_b = heap.alloc(Value::Number(20.0));

    // Make B reachable
    let mut roots = GCRoots::default();
    roots.stack.push(Value::Pair(idx, idx));
    heap.collect(&roots);

    // After Task 59: handle_a should be detected as stale
    // Before Task 59: handle_a still appears valid but returns B's value
    // This is the bug that Task 59 fixes

    let _value = (*heap.get(&handle_a)).clone();
    // Currently returns 20.0 (the reused value)
    // After Task 59, should detect stale handle
}

#[test]
fn test_double_free_prevented() {
    // Task 59 should ensure that when a slot is reused,
    // attempting to access through the old handle is caught.

    let mut heap = Heap::new();

    let h1 = heap.alloc(Value::Number(1.0));

    // Make it reachable, then unroot
    let mut roots = GCRoots::default();
    roots.stack.push(Value::Pair(h1.index(), h1.index()));
    heap.collect(&roots);

    // Remove root
    let roots = GCRoots::default();
    heap.collect(&roots);

    // Allocate new value in the same slot
    let _h2 = heap.alloc(Value::Number(2.0));

    // After Task 59: h1 should be detected as stale
    // Any access through h1 should be prevented
}

/// Test that generational handles work correctly
#[test]
fn test_generational_handle_basic() {
    let mut heap = Heap::new();

    // Allocate a value
    let handle = heap.alloc(Value::Number(42.0));

    // Check it's valid and has correct value
    assert!(heap.is_valid(&handle));
    assert_eq!(heap.get(&handle).clone(), Value::Number(42.0));

    // After a few GC cycles with the value rooted
    for _ in 0..3 {
        let mut roots = GCRoots::default();
        roots
            .stack
            .push(Value::Pair(handle.index(), handle.index()));
        heap.collect(&roots);
    }

    // Handle should still work
    assert!(heap.is_valid(&handle));
    assert_eq!(heap.get(&handle).clone(), Value::Number(42.0));
}

/// Test that different handles to same slot are consistent
#[test]
fn test_multiple_handles_consistency() {
    let mut heap = Heap::new();

    let h1 = heap.alloc(Value::Number(100.0));
    let idx = h1.index();

    // Create another handle to same index
    let h2 = Handle::new(idx);

    // Both should see the same value
    assert_eq!(heap.get(&h1).clone(), heap.get(&h2).clone());
}
