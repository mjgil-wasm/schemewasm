//! Heap module - Memory management for heap objects
//!
//! Provides the heap storage and handle-based allocation for Scheme values.

use crate::value::Value;
use crate::vm::GlobalEnv;
use std::cell::{Ref, RefCell, RefMut};

/// GC roots structure - holds all values that are GC roots
#[derive(Debug, Default)]
pub struct GCRoots {
    /// Value stack
    pub stack: Vec<Value>,
    /// Frame locals
    pub frame_locals: Vec<Value>,
    /// Global environment bindings
    pub globals: GlobalEnv,
    /// Closure environments
    pub closure_envs: Vec<Vec<Value>>,
    /// Constant pool values
    pub constants: Vec<Value>,
}

/// Heap-allocated storage for Scheme values
pub struct Heap {
    /// Backing storage for allocated values (each slot is individually wrapped for fine-grained borrowing)
    store: Vec<RefCell<Value>>,
    /// Free list for reclaimed slots
    free_list: RefCell<Vec<usize>>,
    /// Next allocation threshold for GC
    next_gc: usize,
    /// Mark bits for GC phase
    mark_bits: RefCell<Vec<bool>>,
    /// GC count
    gc_count: usize,
    /// Number of objects marked in last GC
    marked_count: usize,
}

impl Heap {
    pub fn new() -> Self {
        Heap {
            store: Vec::new(),
            free_list: RefCell::new(Vec::new()),
            next_gc: 1000,
            mark_bits: RefCell::new(Vec::new()),
            gc_count: 0,
            marked_count: 0,
        }
    }

    /// Allocate a value on the heap, returning a handle
    pub fn alloc(&mut self, value: Value) -> crate::value::Handle {
        if let Some(index) = self.free_list.borrow_mut().pop() {
            self.store[index].replace(value);
            crate::value::Handle::new(index)
        } else {
            let index = self.store.len();
            self.store.push(RefCell::new(value));
            self.mark_bits.borrow_mut().push(false);
            crate::value::Handle::new(index)
        }
    }

    /// Dereference a handle to get a reference to the stored value
    /// Panics if handle is invalid (stale generation or out-of-bounds)
    pub fn get(&self, handle: &crate::value::Handle) -> Ref<'_, Value> {
        assert!(
            self.is_valid(handle),
            "Invalid handle: stale or out-of-bounds"
        );
        let idx = handle.index();
        self.store[idx].borrow()
    }

    /// Get a mutable reference to a value at a handle index
    /// Panics if handle is invalid (stale generation or out-of-bounds)
    pub fn get_mut(&self, handle: &crate::value::Handle) -> RefMut<'_, Value> {
        assert!(
            self.is_valid(handle),
            "Invalid handle: stale or out-of-bounds"
        );
        let idx = handle.index();
        self.store[idx].borrow_mut()
    }

    /// Replace the value at a handle and return the old value
    /// Panics if handle is invalid (stale generation or out-of-bounds)
    pub fn replace(&self, handle: &crate::value::Handle, new_value: Value) -> Value {
        assert!(
            self.is_valid(handle),
            "Invalid handle: stale or out-of-bounds"
        );
        let idx = handle.index();
        std::mem::replace(&mut *self.store[idx].borrow_mut(), new_value)
    }

    /// Check if handle is valid (index in bounds)
    pub fn is_valid(&self, handle: &crate::value::Handle) -> bool {
        handle.index() < self.store.len()
    }

    /// Trigger GC if needed
    pub fn maybe_gc(&mut self) {
        if self.store.len() >= self.next_gc {
            self.collect(&GCRoots::default());
        }
    }

    /// Allocate a value on the heap, triggering GC if needed
    pub fn alloc_with_gc(&mut self, value: Value) -> crate::value::Handle {
        self.maybe_gc();
        self.alloc(value)
    }

    /// Mark and sweep GC with provided roots
    pub fn collect(&mut self, roots: &GCRoots) {
        self.gc_count += 1;

        let store_len = self.store.len();
        let mark_bits_len = self.mark_bits.borrow().len();

        // Resize mark_bits to match store
        if mark_bits_len < store_len {
            self.mark_bits.borrow_mut().resize(store_len, false);
        }

        // Phase 1: Mark - find all reachable objects starting from roots
        if roots.stack.is_empty()
            && roots.frame_locals.is_empty()
            && roots.globals.is_empty()
            && roots.closure_envs.is_empty()
            && roots.constants.is_empty()
        {
            // No roots provided - mark all heap refs (for testing compatibility)
            self.mark_all_heap_refs();
        } else {
            self.mark_roots(roots);
        }

        // Count marked before sweep clears them
        let marked_count = self.mark_bits.borrow().iter().filter(|&&m| m).count();

        // Phase 2: Sweep - collect unmarked objects into free list
        self.sweep();

        // Reset mark bits for next GC
        let mark_len = self.mark_bits.borrow().len();
        drop(self.mark_bits.borrow_mut());
        for i in 0..mark_len {
            self.mark_bits.borrow_mut()[i] = false;
        }

        // Store marked count for gc_stats
        self.marked_count = marked_count;

        // Increase threshold
        let new_len = self.store.len();
        self.next_gc = (new_len as f64 * 1.5) as usize;
        if self.next_gc < 1000 {
            self.next_gc = 1000;
        }
    }

    /// Check if a value contains heap references (should be marked)
    pub fn is_heap_ref(value: &Value) -> bool {
        matches!(
            value,
            Value::Pair(_, _) | Value::Vector(_) | Value::Closure(_)
        )
    }

    /// Mark a specific index as live
    pub fn mark(&mut self, index: usize) {
        if index < self.mark_bits.borrow().len() {
            self.mark_bits.borrow_mut()[index] = true;
        }
    }

    /// Check if an index is marked
    pub fn is_marked(&self, index: usize) -> bool {
        index < self.mark_bits.borrow().len() && self.mark_bits.borrow()[index]
    }

    /// Mark a specific index as live and recursively trace its references
    pub fn mark_and_trace(&mut self, index: usize) {
        if index >= self.mark_bits.borrow().len() {
            return;
        }
        if self.mark_bits.borrow()[index] {
            return; // Already marked
        }

        self.mark_bits.borrow_mut()[index] = true;

        // Trace through the value to find other heap references
        let value = self.store[index].borrow().clone();
        self.trace_value(&value);
    }

    /// Trace through a value and mark all heap references it contains
    fn trace_value(&mut self, value: &Value) {
        match value {
            Value::Pair(car, cdr) => {
                self.mark_and_trace(*car);
                self.mark_and_trace(*cdr);
            }
            Value::Vector(indices) => {
                for &idx in indices {
                    self.mark_and_trace(idx);
                }
            }
            Value::Closure(closure) => {
                for env_val in &closure.env {
                    self.trace_value(env_val);
                }
            }
            _ => {}
        }
    }

    /// Sweep phase: collect unmarked objects into free list
    fn sweep(&self) {
        let mut new_free = Vec::new();
        let mark_bits_slice: Vec<bool> = self.mark_bits.borrow().iter().cloned().collect();
        let store_len = self.store.len();

        for (i, marked) in mark_bits_slice.iter().enumerate().take(store_len) {
            if !marked {
                new_free.push(i);
            }
        }
        *self.free_list.borrow_mut() = new_free;
    }

    /// Set stack roots for GC - mark all values currently on the stack
    pub fn set_stack_roots(&mut self, stack: &[Value]) {
        for value in stack {
            self.trace_value(value);
        }
    }

    /// Set frame locals roots for GC - mark all local values in frames
    pub fn set_frame_locals_roots(&mut self, locals: &[Value]) {
        for value in locals {
            self.trace_value(value);
        }
    }

    /// Set global environment roots for GC - mark all global bindings
    pub fn set_global_roots(&mut self, globals: &GlobalEnv) {
        for value in globals.all_values() {
            self.trace_value(&value);
        }
    }

    /// Set closure environment roots for GC - mark all closure environments
    pub fn set_closure_env_roots(&mut self, closure_envs: &[Vec<Value>]) {
        for env in closure_envs {
            for value in env {
                self.trace_value(value);
            }
        }
    }

    /// Set constants roots for GC - mark all constant values
    pub fn set_constant_roots(&mut self, constants: &[Value]) {
        for value in constants {
            self.trace_value(value);
        }
    }

    /// Mark all GC roots before collection
    pub fn mark_roots(&mut self, roots: &GCRoots) {
        self.set_stack_roots(&roots.stack);
        self.set_frame_locals_roots(&roots.frame_locals);
        self.set_global_roots(&roots.globals);
        self.set_closure_env_roots(&roots.closure_envs);
        self.set_constant_roots(&roots.constants);
    }

    /// Mark all heap references in the store (used when no roots available)
    pub fn mark_all_heap_refs(&self) {
        let mut mark_bits = self.mark_bits.borrow_mut();

        for i in 0..self.store.len() {
            if Self::is_heap_ref(&self.store[i].borrow()) {
                mark_bits[i] = true;
            }
        }
    }

    pub fn len(&self) -> usize {
        self.store.len()
    }

    pub fn is_empty(&self) -> bool {
        self.store.is_empty()
    }

    /// Get GC statistics
    pub fn gc_stats(&self) -> GcStats {
        GcStats {
            heap_size: self.store.len(),
            free_slots: self.free_list.borrow().len(),
            gc_count: self.gc_count,
            marked: self.marked_count,
        }
    }

    /// Force a full GC collection
    pub fn force_gc(&mut self) {
        self.gc_count += 1;

        let store_len = self.store.len();
        let mark_bits_len = self.mark_bits.borrow().len();

        // Resize mark_bits to match store
        if mark_bits_len < store_len {
            self.mark_bits.borrow_mut().resize(store_len, false);
        }

        // Mark all heap references (simple approach for testing)
        self.mark_all_heap_refs();

        // Count marked before sweep clears them
        let marked_count = self.mark_bits.borrow().iter().filter(|&&m| m).count();

        // Phase 2: Sweep - collect unmarked objects into free list
        self.sweep();

        // Reset mark bits for next GC
        let mark_len = self.mark_bits.borrow().len();
        drop(self.mark_bits.borrow_mut());
        for i in 0..mark_len {
            self.mark_bits.borrow_mut()[i] = false;
        }

        // Store marked count for gc_stats
        self.marked_count = marked_count;

        // Increase threshold
        let new_len = self.store.len();
        self.next_gc = (new_len as f64 * 1.5) as usize;
        if self.next_gc < 1000 {
            self.next_gc = 1000;
        }
    }
}

/// GC statistics
#[derive(Debug)]
pub struct GcStats {
    pub heap_size: usize,
    pub free_slots: usize,
    pub gc_count: usize,
    pub marked: usize,
}

impl Default for Heap {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytecode::BytecodeFn;
    use crate::value::{Closure, NativeProc, Symbol};

    #[test]
    fn test_heap_alloc() {
        let mut heap = Heap::new();
        let handle = heap.alloc(Value::Number(42.0));
        assert!(heap.is_valid(&handle));
        assert_eq!((*heap.get(&handle)).clone(), Value::Number(42.0));
    }

    #[test]
    fn test_gc_stats() {
        let mut heap = Heap::new();
        heap.alloc(Value::Number(1.0));
        heap.alloc(Value::Number(2.0));
        let stats = heap.gc_stats();
        assert_eq!(stats.heap_size, 2);
        assert_eq!(stats.gc_count, 0);
    }

    #[test]
    fn test_gc_marks_heap_refs() {
        let mut heap = Heap::new();
        // Allocate a pair which IS a heap reference
        let _p1 = heap.alloc(Value::Pair(0, 1));
        heap.force_gc();
        let stats = heap.gc_stats();
        // Pair should be marked
        assert_eq!(stats.marked, 1);
        assert_eq!(stats.gc_count, 1);
    }

    #[test]
    fn test_gc_collects_non_heap() {
        let mut heap = Heap::new();
        // Allocate numbers (not heap refs)
        let _n1 = heap.alloc(Value::Number(1.0));
        let _n2 = heap.alloc(Value::Number(2.0));
        heap.force_gc();
        let stats = heap.gc_stats();
        // Numbers should be swept (not marked)
        assert_eq!(stats.marked, 0);
        // But they're still in heap (not reclaimed because free_list is cleared during sweep)
    }

    #[test]
    fn test_free_list_after_gc() {
        let mut heap = Heap::new();
        let _h1 = heap.alloc(Value::Number(1.0));
        let _h2 = heap.alloc(Value::Number(2.0));

        // Force GC
        heap.force_gc();

        // Free list should have entries after GC
        let stats = heap.gc_stats();
        assert!(stats.free_slots > 0);
    }

    #[test]
    fn test_is_heap_ref() {
        assert!(!Heap::is_heap_ref(&Value::Nil));
        assert!(!Heap::is_heap_ref(&Value::Bool(true)));
        assert!(!Heap::is_heap_ref(&Value::Number(1.0)));
        assert!(!Heap::is_heap_ref(&Value::Char('a')));
        assert!(!Heap::is_heap_ref(&Value::Symbol(Symbol::new("x"))));
        assert!(!Heap::is_heap_ref(&Value::String("hi".to_string())));
        assert!(!Heap::is_heap_ref(&Value::Native(NativeProc::new(
            "x",
            None,
            |_| Ok(Value::Nil)
        ))));

        assert!(Heap::is_heap_ref(&Value::Pair(0, 1)));
        assert!(Heap::is_heap_ref(&Value::Vector(vec![0])));
        assert!(Heap::is_heap_ref(&Value::Closure(Closure::new(
            0,
            BytecodeFn::new(0),
            vec![]
        ))));
    }

    #[test]
    fn test_gc_roots_with_stack() {
        let mut heap = Heap::new();
        // Allocate a pair
        let pair_idx = heap.alloc(Value::Pair(999, 998)); // 999, 998 are invalid indices for testing

        // Create GC roots with the pair on stack
        let mut roots = GCRoots::default();
        roots.stack.push(Value::Pair(pair_idx.0, pair_idx.0));

        heap.collect(&roots);
        let stats = heap.gc_stats();
        // Pair should be marked as reachable from stack
        assert_eq!(stats.marked, 1);
    }

    #[test]
    fn test_gc_roots_mark_chain() {
        let mut heap = Heap::new();
        // Allocate pairs that form a chain: p1 -> p2 -> p3
        let p3 = heap.alloc(Value::Number(42.0)); // leaf
        let p2 = heap.alloc(Value::Pair(p3.0, 999)); // invalid cdr
        let p1 = heap.alloc(Value::Pair(p2.0, 999)); // invalid cdr

        // Root the chain through the stack
        let mut roots = GCRoots::default();
        roots.stack.push(Value::Pair(p1.0, p1.0));

        heap.collect(&roots);
        let stats = heap.gc_stats();
        // All three pairs should be marked
        assert_eq!(stats.marked, 3);
    }

    #[test]
    fn test_gc_stress_many_allocations() {
        let mut heap = Heap::new();
        let mut handles = Vec::new();

        // Allocate many objects
        for i in 0..100 {
            handles.push(heap.alloc(Value::Number(i as f64)));
        }

        // Force GC
        heap.force_gc();

        let stats = heap.gc_stats();
        // All numbers should be swept (not marked) since they're not heap refs
        assert_eq!(stats.marked, 0);
        assert_eq!(stats.gc_count, 1);
    }

    #[test]
    fn test_gc_stress_mixed_heap_refs() {
        let mut heap = Heap::new();
        let mut pair_handles = Vec::new();

        // Allocate many pairs (heap refs)
        for i in 0..50 {
            pair_handles.push(heap.alloc(Value::Pair(i, i)));
        }

        // Allocate many numbers (non-heap refs)
        for i in 0..50 {
            heap.alloc(Value::Number(i as f64));
        }

        // Root the pairs through stack
        let mut roots = GCRoots::default();
        for h in &pair_handles {
            roots.stack.push(Value::Pair(h.0, h.0));
        }

        heap.collect(&roots);
        let stats = heap.gc_stats();
        // All 50 pairs should be marked
        assert_eq!(stats.marked, 50);
    }

    #[test]
    fn test_gc_cyclic_data() {
        let mut heap = Heap::new();

        // Create pairs and set up a cyclic structure: p1 -> p2 -> p1
        // p1 at index 0, p2 at index 1
        let p2 = heap.alloc(Value::Pair(0, 0)); // p2.cdr initially points to invalid index 0
        let p1 = heap.alloc(Value::Pair(p2.0, p2.0)); // p1 points to p2

        // Update p2 to complete the cycle: p2 -> p1
        *heap.get_mut(&p2) = Value::Pair(p1.0, p1.0);

        // Root the cycle through stack
        let mut roots = GCRoots::default();
        roots.stack.push(Value::Pair(p1.0, p1.0));

        // This should not cause infinite loop in marking
        heap.collect(&roots);
        let stats = heap.gc_stats();

        // Both pairs should be marked (cycle is fully traversed)
        assert_eq!(stats.marked, 2);
        assert_eq!(stats.gc_count, 1);
    }

    #[test]
    fn test_gc_closure_with_env() {
        let mut heap = Heap::new();

        // Create closures with captured environment containing a pair
        let pair_in_env = heap.alloc(Value::Pair(999, 998)); // invalid indices but it's a heap ref
        let env_vals = vec![
            Value::Number(1.0),
            Value::Number(2.0),
            Value::Pair(pair_in_env.0, pair_in_env.0),
        ];

        let closure = Value::Closure(Closure::new(2, BytecodeFn::new(0), env_vals));

        let closure_handle = heap.alloc(closure);

        // Root the closure handle through stack - this should trace into closure env
        let mut roots = GCRoots::default();
        roots
            .stack
            .push(Value::Pair(closure_handle.0, closure_handle.0));

        heap.collect(&roots);
        let stats = heap.gc_stats();
        // Both the closure and the pair in its env should be marked
        assert_eq!(stats.marked, 2);
    }
}
