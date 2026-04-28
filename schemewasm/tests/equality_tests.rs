mod test_allocator;

/// Tests for Task 25: Value Equality Helpers
///
/// Tests `eq?`, `eqv?`, and `equal?` behavior.
use schemewasm::bytecode::BytecodeFn;
use schemewasm::value::{Closure, NativeProc, Symbol, Value};

#[test]
fn test_eq_nil() {
    assert!(Value::Nil == Value::Nil);
    // nil is only eq? to itself
    assert!(Value::Nil != Value::Bool(false));
}

#[test]
fn test_eq_booleans() {
    assert!(Value::Bool(true) == Value::Bool(true));
    assert!(Value::Bool(false) == Value::Bool(false));
    assert!(Value::Bool(true) != Value::Bool(false));
    // Different types are not equal
    assert!(Value::Bool(true) != Value::Number(1.0));
}

#[test]
fn test_eq_numbers() {
    assert!(Value::Number(1.0) == Value::Number(1.0));
    assert!(Value::Number(1.0) != Value::Number(2.0));
    assert!(Value::Number(0.0) == Value::Number(0.0));
    // Floating point equality
    assert!(Value::Number(1.0) != Value::Number(1.0000001));
}

#[test]
fn test_eq_characters() {
    assert!(Value::Char('a') == Value::Char('a'));
    assert!(Value::Char('a') != Value::Char('b'));
    assert!(Value::Char('\n') == Value::Char('\n'));
}

#[test]
fn test_eq_symbols() {
    // Same string content = equal symbols
    assert!(Value::Symbol(Symbol::new("foo")) == Value::Symbol(Symbol::new("foo")));
    // Different content = not equal
    assert!(Value::Symbol(Symbol::new("foo")) != Value::Symbol(Symbol::new("bar")));
}

#[test]
fn test_eq_strings() {
    assert!(Value::String("hello".to_string()) == Value::String("hello".to_string()));
    assert!(Value::String("hello".to_string()) != Value::String("world".to_string()));
    assert!(Value::String("".to_string()) == Value::String("".to_string()));
}

#[test]
fn test_eq_pairs() {
    // Pairs with same indices are equal
    assert!(Value::Pair(0, 1) == Value::Pair(0, 1));
    assert!(Value::Pair(0, 1) != Value::Pair(1, 0));
    assert!(Value::Pair(0, 1) != Value::Pair(0, 2));
}

#[test]
fn test_eq_vectors() {
    assert!(Value::Vector(vec![1, 2, 3]) == Value::Vector(vec![1, 2, 3]));
    assert!(Value::Vector(vec![1, 2, 3]) != Value::Vector(vec![1, 2, 4]));
    assert!(Value::Vector(vec![]) == Value::Vector(vec![]));
}

#[test]
fn test_eq_closures() {
    let c1 = Closure::new(1, BytecodeFn::new(1), vec![]);
    let c2 = Closure::new(1, BytecodeFn::new(1), vec![]);
    let c3 = Closure::new(2, BytecodeFn::new(2), vec![]);
    assert!(Value::Closure(c1.clone()) == Value::Closure(c2));
    assert!(Value::Closure(c1) != Value::Closure(c3));
}

#[test]
fn test_eq_native_procs() {
    let n1 = NativeProc::new("test", Some(1), |_| Ok(Value::Nil));
    let n3 = NativeProc::new("other", Some(1), |_| Ok(Value::Nil));
    let n1_clone = n1.clone();
    // Same native proc instance
    assert!(Value::Native(n1_clone.clone()) == Value::Native(n1));
    // Different name = not equal
    assert!(Value::Native(n1_clone) != Value::Native(n3));
}

#[test]
fn test_eqv_works_like_eq() {
    // In v1, eqv? behaves the same as eq for all types
    let vals = vec![
        (Value::Nil, Value::Nil),
        (Value::Bool(true), Value::Bool(true)),
        (Value::Number(1.0), Value::Number(1.0)),
        (Value::Char('x'), Value::Char('x')),
        (
            Value::Symbol(Symbol::new("s")),
            Value::Symbol(Symbol::new("s")),
        ),
        (
            Value::String("s".to_string()),
            Value::String("s".to_string()),
        ),
    ];

    for (v1, v2) in vals {
        assert!(v1 == v2, "eqv? should be true for identical values");
    }
}

#[test]
fn test_neq_different_types() {
    // Value::PartialEq allows comparing different variants
    assert_ne!(Value::Nil, Value::Bool(false));
    assert_ne!(Value::Bool(true), Value::Number(1.0));
    assert_ne!(Value::Number(1.0), Value::Char('1'));
    assert_ne!(Value::Char('a'), Value::Symbol(Symbol::new("a")));
    assert_ne!(
        Value::Symbol(Symbol::new("a")),
        Value::String("a".to_string())
    );
    assert_ne!(Value::String("a".to_string()), Value::Pair(0, 0));
    assert_ne!(Value::Pair(0, 0), Value::Vector(vec![]));
    assert_ne!(
        Value::Vector(vec![]),
        Value::Closure(Closure::new(0, BytecodeFn::new(0), vec![]))
    );
}
