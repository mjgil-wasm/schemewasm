# Garbage Collection Documentation

This document describes the garbage collection (GC) system in schemewasm.

## Overview

The schemewasm VM uses a mark-and-sweep garbage collector to automatically reclaim memory that is no longer reachable. The GC operates on a heap that stores all heap-allocated Scheme values: pairs, vectors, and closures.

## Heap Structure

```rust
pub struct Heap {
    store: Vec<Value>,        // Backing storage for allocated values
    free_list: Vec<usize>,    // Indices of reclaimed slots
    next_gc: usize,           // Allocation threshold that triggers GC
    mark_bits: Vec<bool>,     // Mark bits for mark-and-sweep phase
    gc_count: usize,          // Number of collections performed
    marked_count: usize,      // Objects marked in last GC
}
```

### Allocation

When allocating a new value:
1. If `free_list` has entries, reuse the first available slot
2. Otherwise, append a new slot to `store`
3. If `store.len() >= next_gc`, trigger automatic GC before returning

### Handle-Based Access

Values on the heap are accessed through handles (`Handle(index)`), which are indices into the store. Handles provide a level of indirection that allows GC to move objects without invalidating references.

## GC Roots

GC starts from root references — values that are reachable from the VM's root set:

```rust
pub struct GCRoots {
    pub stack: Vec<Value>,           // Value stack
    pub frame_locals: Vec<Value>,    // Local variables in call frames
    pub globals: GlobalEnv,           // Global environment bindings
    pub closure_envs: Vec<Vec<Value>>, // Closure captured environments
    pub constants: Vec<Value>,       // Constant pool values
}
```

### Setting GC Roots

Before running GC, the VM sets roots from all active references:

```rust
heap.set_stack_roots(&stack);
heap.set_frame_locals_roots(&frame_locals);
heap.set_global_roots(&globals);
heap.set_closure_env_roots(&closure_envs);
heap.set_constant_roots(&constants);
```

## Mark and Sweep Algorithm

### Phase 1: Mark

The mark phase traverses all reachable objects starting from roots:

```
mark_and_trace(index):
    if index is already marked:
        return
    mark_bits[index] = true
    value = store[index]
    trace_value(value)
```

The `trace_value` function recursively marks heap references within values:

```rust
fn trace_value(&mut self, value: &Value) {
    match value {
        Value::Pair(car, cdr) => {
            mark_and_trace(*car);
            mark_and_trace(*cdr);
        }
        Value::Vector(indices) => {
            for &idx in indices {
                mark_and_trace(idx);
            }
        }
        Value::Closure(closure) => {
            for env_val in &closure.env {
                trace_value(env_val);
            }
        }
        _ => {} // Non-heap values don't need tracing
    }
}
```

### Phase 2: Sweep

The sweep phase collects all unmarked objects:

```rust
fn sweep(&self) {
    let mut new_free = Vec::new();
    for i in 0..store.len() {
        if !mark_bits[i] {
            new_free.push(i);  // Collect unmarked slot
        }
    }
    free_list = new_free;
}
```

Reclaimed slots are added to `free_list` for reuse by future allocations.

### Reset

After sweep completes, all mark bits are reset to `false` for the next collection cycle.

## GC Trigger Policy

GC is triggered when the number of allocated objects exceeds the threshold:

```rust
// After each collection:
next_gc = (heap_size as f64 * 1.5) as usize;
if next_gc < 1000 {
    next_gc = 1000;  // Minimum threshold
}
```

The growth factor of 1.5 ensures GC runs less frequently as the heap grows, while the minimum threshold prevents excessive GC for small workloads.

### Manual Trigger

For testing and debugging, GC can be triggered manually:

```rust
heap.force_gc();
```

## GC Statistics

GC maintains statistics for monitoring:

```rust
pub struct GcStats {
    pub heap_size: usize,   // Total objects in heap
    pub free_slots: usize,   // Available slots in free_list
    pub gc_count: usize,     // Total collections performed
    pub marked: usize,       // Objects marked in last collection
}
```

Access via `heap.gc_stats()`.

## Cycle Handling

The mark phase correctly handles cyclic data structures. The `mark_bits` check prevents infinite loops:

```rust
if self.mark_bits.borrow()[index] {
    return; // Already marked, stop recursion
}
```

A cycle like `p1 -> p2 -> p1` will be fully traversed since each node is only visited once.

## Limitations

The current GC implementation has these limitations:

1. **No compaction**: Objects are not moved or compacted. The free list provides fragmentation but not defragmentation.

2. **Stop-the-world**: GC runs synchronously and blocks execution. Long GC pauses may affect real-time applications.

3. **No incremental GC**: All reachable objects are marked in a single pass before sweeping.

4. **Simple mark bits**: Each slot has a single mark bit; no generational or card marking.

5. **No write barrier**: Mutations to heap objects don't trigger incremental tracking.

6. **Stack scanning**: The VM relies on the host to provide accurate stack roots; incomplete root information may cause premature collection.

## Testing

The GC module includes comprehensive tests in `heap.rs`:

- `test_heap_alloc`: Basic allocation
- `test_gc_marks_heap_refs`: Mark phase correctness
- `test_gc_collects_non_heap`: Sweep of non-heap values
- `test_free_list_after_gc`: Free list reuse
- `test_gc_roots_with_stack`: Stack as GC root
- `test_gc_roots_mark_chain`: Chain traversal
- `test_gc_stress_many_allocations`: Many allocations
- `test_gc_stress_mixed_heap_refs`: Mixed heap/non-heap
- `test_gc_cyclic_data`: Cycle handling
- `test_gc_closure_with_env`: Closure environment roots

## Integration with VM

The VM calls GC through `heap.maybe_gc()` before each allocation, ensuring the heap stays within the threshold. For explicit control, `heap.collect(&roots)` performs a full mark-and-sweep with provided roots.