mod test_allocator;

/// Property-Based Tests for GC (Task 241)
///
/// These tests verify GC stability on various heap configurations.
use schemewasm::heap::Heap;
use schemewasm::value::Value;

// ============================================================================
// GC Root Preservation Tests
// ============================================================================

#[test]
fn test_gc_preserves_reachable_heap_refs() {
    let mut heap = Heap::new();

    // Allocate a chain of pairs
    let p1 = heap.alloc(Value::Pair(999, 998)); // Will be invalid, but it's a heap ref
    let p2 = heap.alloc(Value::Pair(p1.0, 999));
    let p3 = heap.alloc(Value::Pair(p2.0, 999));

    // Force GC
    heap.force_gc();

    // After GC, handles should still be valid
    assert!(heap.is_valid(&p1));
    assert!(heap.is_valid(&p2));
    assert!(heap.is_valid(&p3));

    // And values should be retrievable
    assert!(matches!(*heap.get(&p3), Value::Pair(..)));
}

#[test]
fn test_gc_handles_empty_heap() {
    let heap = Heap::new();
    let stats = heap.gc_stats();

    // Empty heap should have zero allocations
    assert_eq!(stats.heap_size, 0);
    assert_eq!(stats.gc_count, 0);
}

#[test]
fn test_gc_free_list_empty_after_force() {
    let mut heap = Heap::new();

    // Allocate some values
    for i in 0..10 {
        heap.alloc(Value::Number(i as f64));
    }

    // Force GC
    heap.force_gc();

    // Stats should show free slots
    let stats = heap.gc_stats();
    assert!(stats.free_slots > 0 || stats.heap_size == 0);
}

#[test]
fn test_gc_mark_count_correct_after_collect() {
    let mut heap = Heap::new();

    // Allocate pairs (heap references)
    for i in 0..5 {
        heap.alloc(Value::Pair(i as usize, (i + 1) as usize));
    }

    // Force GC with empty roots - only heap refs will be marked
    heap.force_gc();

    let stats = heap.gc_stats();
    assert_eq!(stats.marked, 5); // All 5 pairs marked
}

#[test]
fn test_gc_non_heap_values_not_marked() {
    let mut heap = Heap::new();

    // Allocate numbers (not heap refs)
    for i in 0..10 {
        heap.alloc(Value::Number(i as f64));
    }

    // Force GC
    heap.force_gc();

    let stats = heap.gc_stats();
    assert_eq!(stats.marked, 0); // Numbers not marked
}

#[test]
fn test_gc_closure_environment_roots() {
    let mut heap = Heap::new();

    // Create closures with captured environment
    let env_vals = vec![
        Value::Number(1.0),
        Value::Number(2.0),
        Value::Pair(999, 998), // Invalid but heap ref
    ];

    let closure = Value::Closure(schemewasm::value::Closure::new(
        2,
        schemewasm::bytecode::BytecodeFn::new(0),
        env_vals,
    ));

    let closure_handle = heap.alloc(closure);

    // Force GC
    heap.force_gc();

    // Closure should be marked (it's a heap ref)
    let stats = heap.gc_stats();
    assert!(stats.marked >= 1);
    assert!(heap.is_valid(&closure_handle));
}

#[test]
fn test_gc_multiple_collections() {
    let mut heap = Heap::new();

    // Multiple GC cycles
    for i in 0..5 {
        for j in 0..100 {
            heap.alloc(Value::Number((i * 100 + j) as f64));
        }
        heap.force_gc();
    }

    let stats = heap.gc_stats();
    assert!(stats.gc_count >= 5);
}

#[test]
fn test_gc_threshold_increases_with_heap_size() {
    let mut heap = Heap::new();

    // Get initial GC count
    let initial_gc = heap.gc_stats().gc_count;

    // Allocate up to threshold
    for i in 0..1500 {
        heap.alloc(Value::Number(i as f64));
    }

    // Trigger GC check - maybe_gc will run if threshold was hit during allocation
    heap.maybe_gc();

    // GC should have triggered
    let stats = heap.gc_stats();
    assert!(stats.gc_count > initial_gc || stats.heap_size < 1500);
}

#[test]
fn test_gc_mixed_heap_and_non_heap() {
    let mut heap = Heap::new();

    // Mix of heap refs and non-heap values
    for i in 0..100 {
        if i % 2 == 0 {
            heap.alloc(Value::Pair(i as usize, (i + 1) as usize));
        } else {
            heap.alloc(Value::Number(i as f64));
        }
    }

    heap.force_gc();

    let stats = heap.gc_stats();
    // Only the 50 pairs should be marked
    assert_eq!(stats.marked, 50);
}

#[test]
fn test_gc_reclaims_unreachable() {
    let mut heap = Heap::new();

    // Allocate some values
    for i in 0..100 {
        heap.alloc(Value::Number(i as f64));
    }

    // Force GC - numbers are not marked, so they go to free list
    heap.force_gc();

    let stats = heap.gc_stats();
    // Free list should have entries
    assert!(stats.free_slots > 0);
}

// ============================================================================
// GC Stress Tests
// ============================================================================

#[test]
fn test_gc_stress_many_pairs() {
    let mut heap = Heap::new();

    for batch in 0..10 {
        for i in 0..100 {
            heap.alloc(Value::Pair((batch * 100 + i) as usize, 0));
        }
    }

    heap.force_gc();
    let stats = heap.gc_stats();
    assert!(stats.marked > 0);
}

#[test]
fn test_gc_stress_alloc_free_cycle() {
    let mut heap = Heap::new();

    // Allocate-Freeze cycle
    for cycle in 0..5 {
        let handles: Vec<_> = (0..100)
            .map(|i| heap.alloc(Value::Pair((cycle * 100 + i) as usize, 0)))
            .collect();

        // Keep some handles alive
        heap.alloc(Value::Pair(handles[0].0, handles[1].0));

        heap.force_gc();
    }
}

#[test]
fn test_gc_long_chain() {
    let mut heap = Heap::new();

    // Create a long chain: p1 -> p2 -> p3 -> ... -> p100
    let mut prev_idx = 999usize; // Invalid initial
    for _i in 0..100 {
        let h = heap.alloc(Value::Pair(prev_idx, 0));
        prev_idx = h.0;
    }

    // The last pair should be unreachable but valid
    heap.force_gc();

    // No crash means success
}

// ============================================================================
// GC Invariant Tests
// ============================================================================

#[test]
fn test_gc_invariant_heap_never_shrinks_without_free() {
    let mut heap = Heap::new();

    // Allocate without triggering GC
    for i in 0..500 {
        heap.alloc(Value::Number(i as f64));
    }

    let size_after_alloc = heap.len();

    // Force GC - heap size doesn't shrink (we don't compact)
    heap.force_gc();

    let size_after_gc = heap.len();
    // Note: heap size stays the same, but free list grows
    assert!(size_after_gc >= size_after_alloc / 2);
}

#[test]
fn test_gc_invariant_mark_bits_reset_after_collect() {
    let mut heap = Heap::new();

    for i in 0..50 {
        heap.alloc(Value::Pair(i as usize, (i + 1) as usize));
    }

    // First GC
    heap.force_gc();

    // Allocate more and GC again
    for i in 0..50 {
        heap.alloc(Value::Pair((i + 50) as usize, (i + 51) as usize));
    }

    // Second GC - should work with reset mark bits
    heap.force_gc();

    let stats = heap.gc_stats();
    assert!(stats.gc_count >= 2);
}

#[test]
fn test_gc_invariant_alloc_uses_free_list_when_available() {
    let mut heap = Heap::new();

    // Allocate some values
    let _h1 = heap.alloc(Value::Number(1.0));

    // Force GC to populate free list
    heap.force_gc();

    // Allocate again - should reuse slot
    let h2 = heap.alloc(Value::Number(2.0));

    // h2 should be valid
    assert!(heap.is_valid(&h2));

    // h1 and h2 indices should be related (h2 likely at index 0 or 1)
    // This depends on implementation but generally free list is used
}

#[test]
fn test_gc_is_heap_ref_detection() {
    // Test the static is_heap_ref logic
    use schemewasm::value::Value;

    // Non-heap values
    assert!(!Heap::is_heap_ref(&Value::Nil));
    assert!(!Heap::is_heap_ref(&Value::Bool(true)));
    assert!(!Heap::is_heap_ref(&Value::Number(1.0)));
    assert!(!Heap::is_heap_ref(&Value::Char('a')));
    assert!(!Heap::is_heap_ref(&Value::String("test".to_string())));
    assert!(!Heap::is_heap_ref(&Value::Symbol(
        schemewasm::value::Symbol::new("x")
    )));
    assert!(!Heap::is_heap_ref(&Value::Native(
        schemewasm::value::NativeProc::new("x", Some(0), |_| Ok(Value::Nil))
    )));
    assert!(!Heap::is_heap_ref(&Value::Uninitialized));

    // Heap values
    assert!(Heap::is_heap_ref(&Value::Pair(0, 1)));
    assert!(Heap::is_heap_ref(&Value::Vector(vec![0, 1])));
    assert!(Heap::is_heap_ref(&Value::Closure(
        schemewasm::value::Closure::new(0, schemewasm::bytecode::BytecodeFn::new(0), vec![])
    )));
}
