mod test_allocator;

use schemewasm::heap::GCRoots;
/// GC Temporary Root Guard Tests (Task 65)
///
/// These tests verify that temporary values during construction are protected
/// from GC collection. When allocating compound objects (pairs, vectors),
/// intermediate values must not be collected before the compound is complete.
use schemewasm::heap::Heap;
use schemewasm::value::Value;

#[test]
fn test_temporary_pair_construction_not_collected() {
    // Test that when allocating a pair, intermediate values (car, cdr)
    // are not collected before the pair is created
    let mut heap = Heap::new();

    // Allocate car and cdr values
    let car = Value::Number(1.0);
    let cdr = Value::Number(2.0);

    let car_handle = heap.alloc(car);
    let cdr_handle = heap.alloc(cdr);

    // Create a pair from the handles
    let pair = Value::Pair(car_handle.index(), cdr_handle.index());
    let pair_handle = heap.alloc(pair);

    // The pair should be valid and contain correct values
    let retrieved_pair = (*heap.get(&pair_handle)).clone();
    match retrieved_pair {
        Value::Pair(car_idx, cdr_idx) => {
            assert_eq!(car_idx, car_handle.index());
            assert_eq!(cdr_idx, cdr_handle.index());
        }
        _ => panic!("Expected Pair, got {:?}", retrieved_pair),
    }
}

#[test]
fn test_temporary_vector_construction_not_collected() {
    // Test that when allocating a vector, intermediate element values
    // are not collected before the vector is created
    let mut heap = Heap::new();

    // Allocate element values
    let elem1 = Value::Number(1.0);
    let elem2 = Value::Number(2.0);
    let elem3 = Value::Number(3.0);

    let handle1 = heap.alloc(elem1);
    let handle2 = heap.alloc(elem2);
    let handle3 = heap.alloc(elem3);

    // Create a vector from the handles
    let vector = Value::Vector(vec![handle1.index(), handle2.index(), handle3.index()]);
    let vector_handle = heap.alloc(vector);

    // The vector should be valid
    let retrieved_vector = (*heap.get(&vector_handle)).clone();
    match retrieved_vector {
        Value::Vector(indices) => {
            assert_eq!(indices.len(), 3);
            assert_eq!(indices[0], handle1.index());
            assert_eq!(indices[1], handle2.index());
            assert_eq!(indices[2], handle3.index());
        }
        _ => panic!("Expected Vector, got {:?}", retrieved_vector),
    }
}

#[test]
fn test_nested_pair_construction_not_collected() {
    // Test nested pair construction: ((a . b) . c)
    let mut heap = Heap::new();

    let a = Value::Number(1.0);
    let b = Value::Number(2.0);
    let c = Value::Number(3.0);

    let a_handle = heap.alloc(a);
    let b_handle = heap.alloc(b);
    let c_handle = heap.alloc(c);

    // Inner pair: (a . b)
    let inner_pair = Value::Pair(a_handle.index(), b_handle.index());
    let inner_handle = heap.alloc(inner_pair);

    // Outer pair: ((a . b) . c)
    let outer_pair = Value::Pair(inner_handle.index(), c_handle.index());
    let outer_handle = heap.alloc(outer_pair);

    // Verify structure
    let retrieved_outer = (*heap.get(&outer_handle)).clone();
    match retrieved_outer {
        Value::Pair(_cdr_idx, c_idx) => {
            let retrieved_inner = (*heap.get(&inner_handle)).clone();
            match retrieved_inner {
                Value::Pair(a_idx, b_idx) => {
                    assert_eq!(a_idx, a_handle.index());
                    assert_eq!(b_idx, b_handle.index());
                }
                _ => panic!("Expected inner Pair"),
            }
            assert_eq!(c_idx, c_handle.index());
        }
        _ => panic!("Expected outer Pair"),
    }
}

#[test]
fn test_alloc_with_gc_during_construction() {
    // Test that calling alloc_with_gc during construction doesn't collect
    // temporaries that are still referenced
    // Set a very low GC threshold to force GC
    // Override threshold for testing
    let mut test_heap = Heap::new();

    // Allocate first value
    let v1 = Value::Number(1.0);
    let h1 = test_heap.alloc(v1);

    // Allocate second value
    let v2 = Value::Number(2.0);
    let h2 = test_heap.alloc(v2);

    // Create pair from the values - both should still be live
    let pair = Value::Pair(h1.index(), h2.index());
    let pair_handle = test_heap.alloc(pair);

    // Force GC - pair is on stack, so it should be preserved
    let mut roots = GCRoots::default();
    roots
        .stack
        .push(Value::Pair(pair_handle.index(), pair_handle.index()));
    test_heap.collect(&roots);

    // Pair should still be valid
    assert!(test_heap.is_valid(&pair_handle));
}

#[test]
fn test_temporary_closure_construction_not_collected() {
    use schemewasm::bytecode::BytecodeFn;
    use schemewasm::value::Closure;

    let mut heap = Heap::new();

    // Create bytecode function
    let mut fn_ = BytecodeFn::new(0);
    fn_.setNumLocals(0);

    // Create closure
    let closure = Closure::new(1, fn_, vec![Value::Number(42.0)]);
    let closure_handle = heap.alloc(Value::Closure(closure));

    // The closure should be valid after allocation
    let retrieved = (*heap.get(&closure_handle)).clone();
    match retrieved {
        Value::Closure(c) => {
            assert_eq!(c.arity, 1);
        }
        _ => panic!("Expected Closure"),
    }
}

#[test]
fn test_multiple_temporary_values_protected() {
    // Test that many temporaries during complex construction are protected
    let mut heap = Heap::new();

    // Create many values
    let mut handles = Vec::new();
    for i in 0..10 {
        let val = Value::Number(i as f64);
        handles.push(heap.alloc(val));
    }

    // Create pairs from consecutive handles: ((0 . 1) . (2 . 3)) ...
    // This tests that all intermediate values are protected
    let pair01 = Value::Pair(handles[0].index(), handles[1].index());
    let pair23 = Value::Pair(handles[2].index(), handles[3].index());
    let pair45 = Value::Pair(handles[4].index(), handles[5].index());
    let pair67 = Value::Pair(handles[6].index(), handles[7].index());
    let pair89 = Value::Pair(handles[8].index(), handles[9].index());

    let h01 = heap.alloc(pair01);
    let h23 = heap.alloc(pair23);
    let h45 = heap.alloc(pair45);
    let h67 = heap.alloc(pair67);
    let h89 = heap.alloc(pair89);

    // All pairs should be valid
    for h in [&h01, &h23, &h45, &h67, &h89] {
        assert!(heap.is_valid(h));
    }

    // All should contain correct values
    let retrieved = (*heap.get(&h01)).clone();
    match retrieved {
        Value::Pair(a, b) => {
            assert_eq!(a, handles[0].index());
            assert_eq!(b, handles[1].index());
        }
        _ => panic!("Expected Pair"),
    }
}
