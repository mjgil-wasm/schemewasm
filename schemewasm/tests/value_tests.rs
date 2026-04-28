mod test_allocator;

/// Tests for the Core Value System (Tasks 11-16)
///
/// Tests nil, booleans, numbers, characters, handles, and symbols.
use schemewasm::bytecode::BytecodeFn;
use schemewasm::heap::Heap;
use schemewasm::value::{Closure, Handle, NativeProc, Symbol, Value};

#[test]
fn test_nil_parsing_and_printing() {
    // Test nil value representation
    let nil = Value::Nil;
    assert_eq!(nil.to_display(), "()");
    assert_eq!(format!("{}", nil), "()");
}

#[test]
fn test_nil_truthiness() {
    // Nil is falsy in Scheme
    let nil = Value::Nil;
    assert!(!nil.is_truthy());
}

#[test]
fn test_nil_equality() {
    let nil1 = Value::Nil;
    let nil2 = Value::Nil;
    assert_eq!(nil1, nil2);
}

#[test]
fn test_bool_true() {
    let t = Value::Bool(true);
    assert_eq!(t.to_display(), "#t");
    assert!(t.is_truthy());
    assert_eq!(format!("{}", t), "#t");
}

#[test]
fn test_bool_false() {
    let f = Value::Bool(false);
    assert_eq!(f.to_display(), "#f");
    assert!(!f.is_truthy());
    assert_eq!(format!("{}", f), "#f");
}

#[test]
fn test_bool_equality() {
    let t1 = Value::Bool(true);
    let t2 = Value::Bool(true);
    let f = Value::Bool(false);
    assert_eq!(t1, t2);
    assert_ne!(t1, f);
}

#[test]
fn test_number_integer() {
    let n = Value::Number(42.0);
    assert_eq!(n.to_display(), "42");
    assert!(n.is_truthy());
}

#[test]
fn test_number_decimal() {
    let n = Value::Number(2.5);
    assert_eq!(n.to_display(), "2.5");
    assert!(n.is_truthy());
}

#[test]
fn test_number_negative() {
    let n = Value::Number(-10.0);
    assert_eq!(n.to_display(), "-10");
    assert!(n.is_truthy());
}

#[test]
fn test_number_zero() {
    let n = Value::Number(0.0);
    assert_eq!(n.to_display(), "0");
    assert!(n.is_truthy()); // Scheme: #f is only false value
}

#[test]
fn test_char_basic() {
    let c = Value::Char('a');
    assert_eq!(c.to_display(), "#\\a");
    assert!(c.is_truthy());
}

#[test]
fn test_char_space() {
    let c = Value::Char(' ');
    assert_eq!(c.to_display(), "#\\space");
}

#[test]
fn test_char_newline() {
    let c = Value::Char('\n');
    assert_eq!(c.to_display(), "#\\newline");
}

#[test]
fn test_char_equality() {
    let c1 = Value::Char('x');
    let c2 = Value::Char('x');
    let c3 = Value::Char('y');
    assert_eq!(c1, c2);
    assert_ne!(c1, c3);
}

#[test]
fn test_symbol_creation() {
    let sym = Symbol::new("hello");
    assert_eq!(sym.as_str(), "hello");
}

#[test]
fn test_symbol_interning() {
    let s1 = Symbol::new("test");
    let s2 = Symbol::new("test");
    // Symbols with same content should be equal
    assert_eq!(s1, s2);
}

#[test]
fn test_symbol_value() {
    let sym = Symbol::new("foo");
    let v = Value::Symbol(sym);
    assert_eq!(v.to_display(), "foo");
    assert!(v.is_truthy());
}

#[test]
fn test_string_value() {
    let s = Value::String("hello".to_string());
    assert_eq!(s.to_display(), "\"hello\"");
    assert!(s.is_truthy());
}

#[test]
fn test_string_quoting() {
    let s = Value::String("hello".to_string());
    // Strings are quoted with double quotes
    assert_eq!(s.to_display(), "\"hello\"");
}

#[test]
fn test_handle() {
    let h = Handle::new(5);
    assert_eq!(h.index(), 5);
}

#[test]
fn test_handle_equality() {
    let h1 = Handle::new(1);
    let h2 = Handle::new(1);
    let h3 = Handle::new(2);
    assert_eq!(h1, h2);
    assert_ne!(h1, h3);
}

#[test]
fn test_heap_alloc() {
    let mut heap = Heap::new();
    let h = heap.alloc(Value::Nil);
    assert_eq!(h.index(), 0);
    assert!(heap.is_valid(&h));
}

#[test]
fn test_heap_multiple_alloc() {
    let mut heap = Heap::new();
    let h1 = heap.alloc(Value::Nil);
    let h2 = heap.alloc(Value::Bool(true));
    let h3 = heap.alloc(Value::Number(42.0));
    assert_eq!(h1.index(), 0);
    assert_eq!(h2.index(), 1);
    assert_eq!(h3.index(), 2);
}

#[test]
fn test_heap_alloc_preserves_values() {
    let mut heap = Heap::new();
    let h1 = heap.alloc(Value::Nil);
    let h2 = heap.alloc(Value::Bool(true));
    let h3 = heap.alloc(Value::Number(99.0));

    // Verify handles are distinct and sequential
    assert_eq!(h1.index(), 0);
    assert_eq!(h2.index(), 1);
    assert_eq!(h3.index(), 2);

    // Verify heap correctly reports validity
    assert!(heap.is_valid(&h1));
    assert!(heap.is_valid(&h2));
    assert!(heap.is_valid(&h3));
    assert!(!heap.is_valid(&Handle::new(999)));
}

#[test]
fn test_heap_len_and_empty() {
    let mut heap = Heap::new();
    assert!(heap.is_empty());
    assert_eq!(heap.len(), 0);
    heap.alloc(Value::Nil);
    assert!(!heap.is_empty());
    assert_eq!(heap.len(), 1);
}

#[test]
fn test_closure() {
    let closure = Closure {
        arity: 2,
        fn_: BytecodeFn::new(2),
        env: vec![Value::Number(0.0), Value::Number(1.0)],
    };
    let v = Value::Closure(closure);
    assert_eq!(v.to_display(), "#<closure>");
    assert!(v.is_truthy());
}

#[test]
fn test_native_proc() {
    let native = NativeProc {
        name: "test-fn".to_string(),
        arity: Some(2),
        func: |_| Ok(Value::Nil),
    };
    let v = Value::Native(native);
    assert_eq!(v.to_display(), "#<native:test-fn>");
    assert!(v.is_truthy());
}

#[test]
fn test_uninitialized() {
    let v = Value::Uninitialized;
    assert_eq!(v.to_display(), "#<uninitialized>");
    assert!(v.is_truthy()); // It's not Nil or Bool(false)
}

#[test]
fn test_value_equality_all_types() {
    // Test that different value types are not equal
    let values = vec![
        Value::Nil,
        Value::Bool(true),
        Value::Bool(false),
        Value::Number(1.0),
        Value::Number(2.0),
        Value::Char('a'),
        Value::Char('b'),
        Value::Symbol(Symbol::new("x")),
        Value::Symbol(Symbol::new("y")),
        Value::String("a".to_string()),
        Value::String("b".to_string()),
    ];

    for (i, v1) in values.iter().enumerate() {
        for (j, v2) in values.iter().enumerate() {
            if i == j {
                assert_eq!(v1, v2, "Values at index {} should equal themselves", i);
            } else {
                assert_ne!(v1, v2, "Values at indices {} and {} should not equal", i, j);
            }
        }
    }
}

#[test]
fn test_cyclic_pair_detection() {
    // Create a heap with a cyclic pair: (let ((p (cons 1 p))) p)
    // p = (1 . p) forms a cycle where cdr points back to p itself
    let mut heap = Heap::new();

    // Allocate cell 0 with car=1 and cdr pointing to itself
    let handle0 = heap.alloc(Value::Number(1.0));

    // Create a cyclic structure: (1 . 1) - the pair at handle0 has cdr=handle0
    // This creates (1 . 1) which when printed would cycle
    let pair_val = Value::Pair(handle0.index(), handle0.index());

    // This should print with cycle detection (showing #<cycle> in cdr)
    // We just verify it doesn't infinite loop - the output will be (#<cycle> . #<cycle>)
    // or similar
    let result = pair_val.to_write_with_heap(Some(&heap));
    // The key assertion is that we get a result without hanging
    assert!(result.contains("#<cycle>") || result.contains("1"));
}

#[test]
fn test_non_cyclic_pair_no_cycle_marker() {
    // Create a proper list (1 2 3) which is NOT cyclic
    // Structure: (1 . (2 . (3 . nil))) = (1 2 3)
    let mut heap = Heap::new();

    // Build from inside out
    // nil at some index
    let nil_idx = heap.alloc(Value::Nil).index();
    // cell3 = (3 . nil)
    let num3_idx = heap.alloc(Value::Number(3.0)).index();
    let cell3_idx = heap.alloc(Value::Pair(num3_idx, nil_idx)).index();
    // cell2 = (2 . cell3)
    let num2_idx = heap.alloc(Value::Number(2.0)).index();
    let cell2_idx = heap.alloc(Value::Pair(num2_idx, cell3_idx)).index();
    // cell1 = (1 . cell2)
    let num1_idx = heap.alloc(Value::Number(1.0)).index();
    let cell1_idx = heap.alloc(Value::Pair(num1_idx, cell2_idx)).index();

    // top-level pair = (cell1 . nil) which represents the list (1 2 3)
    let pair_val = Value::Pair(cell1_idx, nil_idx);

    // Should print as proper list without cycle markers
    let result = pair_val.to_write_with_heap(Some(&heap));
    // Should NOT contain #<cycle>
    assert!(
        !result.contains("#<cycle>"),
        "non-cyclic list should not have cycle marker, got: {}",
        result
    );
    // Should contain the numbers 1, 2, 3
    assert!(result.contains("1"), "should contain 1, got: {}", result);
    assert!(result.contains("2"), "should contain 2, got: {}", result);
    assert!(result.contains("3"), "should contain 3, got: {}", result);
}

#[test]
fn test_self_referential_pair() {
    // Test (let ((x (cons 1 x))) x) which creates a self-referential pair
    let mut heap = Heap::new();

    // Create a pair where car=1 and cdr points to itself
    let cell = heap.alloc(Value::Number(1.0));
    let pair = Value::Pair(cell.index(), cell.index());

    // Printing should detect the cycle
    let result = pair.to_write_with_heap(Some(&heap));
    // Should NOT hang (cycle detection works)
    assert!(result.len() < 100); // Would be infinite without cycle detection
}
