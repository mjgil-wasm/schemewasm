mod test_allocator;

/// Tests for tasks 17-22: Strings, Pairs, Lists, Vectors, Closures
///
/// Tests string escaping, pair operations, list handling, vectors, and closures.
use schemewasm::bytecode::BytecodeFn;
use schemewasm::heap::Heap;
use schemewasm::value::{Closure, NativeProc, Symbol, Value};

#[test]
fn test_string_basic() {
    let s = Value::String("hello".to_string());
    assert_eq!(s.to_display(), "\"hello\"");
    assert!(s.is_string());
    assert!(s.is_truthy());
}

#[test]
fn test_string_escape_double_quote() {
    let s = Value::String("say \"hello\"".to_string());
    assert_eq!(s.to_display(), "\"say \\\"hello\\\"\"");
}

#[test]
fn test_string_escape_backslash() {
    let s = Value::String("path\\to".to_string());
    assert_eq!(s.to_display(), "\"path\\\\to\"");
}

#[test]
fn test_string_escape_newline() {
    let s = Value::String("line1\nline2".to_string());
    assert_eq!(s.to_display(), "\"line1\\nline2\"");
}

#[test]
fn test_string_escape_tab() {
    let s = Value::String("col1\tcol2".to_string());
    assert_eq!(s.to_display(), "\"col1\\tcol2\"");
}

#[test]
fn test_string_escape_carriage_return() {
    let s = Value::String("line1\rline2".to_string());
    assert_eq!(s.to_display(), "\"line1\\rline2\"");
}

#[test]
fn test_string_empty() {
    let s = Value::String("".to_string());
    assert_eq!(s.to_display(), "\"\"");
}

#[test]
fn test_string_equality() {
    let s1 = Value::String("test".to_string());
    let s2 = Value::String("test".to_string());
    let s3 = Value::String("other".to_string());
    assert_eq!(s1, s2);
    assert_ne!(s1, s3);
}

#[test]
fn test_pair_creation() {
    let p = Value::Pair(0, 1);
    assert!(p.is_pair());
    assert!(p.is_truthy());
}

#[test]
fn test_pair_equality() {
    let p1 = Value::Pair(0, 1);
    let p2 = Value::Pair(0, 1);
    let p3 = Value::Pair(1, 0);
    assert_eq!(p1, p2);
    assert_ne!(p1, p3);
}

#[test]
fn test_pair_not_equal_to_non_pair() {
    let p = Value::Pair(0, 1);
    assert_ne!(p, Value::Nil);
    assert_ne!(p, Value::Number(0.0));
    assert_ne!(p, Value::String("pair".to_string()));
}

#[test]
fn test_nil_is_not_pair() {
    let n = Value::Nil;
    assert!(!n.is_pair());
    assert!(n.is_nil());
}

#[test]
fn test_proper_list_nil() {
    let n = Value::Nil;
    assert!(n.is_proper_list());
}

#[test]
fn test_vector_creation() {
    let v = Value::Vector(vec![0, 1, 2]);
    assert!(v.is_vector());
    assert!(v.is_truthy());
}

#[test]
fn test_vector_equality() {
    let v1 = Value::Vector(vec![0, 1, 2]);
    let v2 = Value::Vector(vec![0, 1, 2]);
    let v3 = Value::Vector(vec![1, 2, 3]);
    assert_eq!(v1, v2);
    assert_ne!(v1, v3);
}

#[test]
fn test_vector_empty() {
    let v = Value::Vector(vec![]);
    assert!(v.is_vector());
    assert!(v.is_truthy());
}

#[test]
fn test_vector_not_equal_to_list() {
    let v = Value::Vector(vec![1, 2, 3]);
    let p = Value::Pair(1, 2);
    assert_ne!(v, p);
}

#[test]
fn test_closure_creation() {
    let closure = Closure::new(2, BytecodeFn::new(2), vec![]);
    let v = Value::Closure(closure);
    assert!(v.is_closure());
    assert!(v.is_truthy());
}

#[test]
fn test_closure_fields() {
    let closure = Closure::new(
        3,
        BytecodeFn::new(3),
        vec![Value::Number(5.0), Value::Number(6.0), Value::Number(7.0)],
    );
    assert_eq!(closure.arity, 3);
    assert_eq!(closure.fn_.arity, 3);
    assert_eq!(closure.env.len(), 3);
}

#[test]
fn test_closure_equality() {
    let c1 = Closure::new(1, BytecodeFn::new(1), vec![]);
    let c2 = Closure::new(1, BytecodeFn::new(1), vec![]);
    let c3 = Closure::new(2, BytecodeFn::new(2), vec![]);
    assert_eq!(c1, c2);
    assert_ne!(c1, c3);
}

#[test]
fn test_native_proc_creation() {
    let native = NativeProc::new("add", Some(2), |_| Ok(Value::Nil));
    let v = Value::Native(native);
    assert!(v.is_native());
    assert!(v.is_truthy());
}

#[test]
fn test_native_proc_fields() {
    let native = NativeProc::new("multiply", Some(3), |_| Ok(Value::Nil));
    assert_eq!(native.name, "multiply");
    assert_eq!(native.arity, Some(3));
}

#[test]
fn test_native_proc_no_arity() {
    let native = NativeProc::new("vararg-fn", None, |_| Ok(Value::Nil));
    assert_eq!(native.name, "vararg-fn");
    assert_eq!(native.arity, None);
}

#[test]
fn test_type_checks_comprehensive() {
    assert!(Value::Nil.is_nil() && !Value::Nil.is_pair() && !Value::Nil.is_vector());
    assert!(Value::Bool(true).is_bool() && !Value::Bool(true).is_number());
    assert!(Value::Number(1.0).is_number() && !Value::Number(1.0).is_string());
    assert!(Value::Char('a').is_char() && !Value::Char('a').is_symbol());
    assert!(
        Value::Symbol(Symbol::new("x")).is_symbol() && !Value::Symbol(Symbol::new("x")).is_string()
    );
    assert!(
        Value::String("s".to_string()).is_string() && !Value::String("s".to_string()).is_pair()
    );
    assert!(Value::Pair(0, 0).is_pair() && !Value::Pair(0, 0).is_vector());
    assert!(Value::Vector(vec![]).is_vector() && !Value::Vector(vec![]).is_pair());
    assert!(Value::Closure(Closure::new(0, BytecodeFn::new(0), vec![])).is_closure());
    assert!(Value::Native(NativeProc::new("x", None, |_| Ok(Value::Nil))).is_native());
}

#[test]
fn test_as_helpers() {
    assert_eq!(Value::Number(5.0).as_number(), Some(5.0));
    assert_eq!(Value::Number(5.0).as_number(), Some(5.0));
    assert_eq!(Value::Nil.as_number(), None);

    let sym = Value::Symbol(Symbol::new("foo"));
    assert_eq!(sym.as_symbol().map(|s| s.as_str()), Some("foo"));

    let s = Value::String("bar".to_string());
    assert_eq!(s.as_string(), Some(&"bar".to_string()));

    assert_eq!(Value::Bool(true).as_bool(), Some(true));
    assert_eq!(Value::Bool(false).as_bool(), Some(false));
    assert_eq!(Value::Nil.as_bool(), None);
}

#[test]
fn test_truthiness_rules() {
    // #f and nil are falsy, everything else is truthy
    assert!(!Value::Bool(false).is_truthy());
    assert!(!Value::Nil.is_truthy());

    assert!(Value::Bool(true).is_truthy());
    assert!(Value::Number(0.0).is_truthy()); // 0 is truthy!
    assert!(Value::Number(-1.0).is_truthy());
    assert!(Value::String("".to_string()).is_truthy()); // empty string is truthy!
    assert!(Value::Symbol(Symbol::new("")).is_truthy());
    assert!(Value::Pair(0, 0).is_truthy());
    assert!(Value::Vector(vec![]).is_truthy());
}

#[test]
fn test_heap_with_pairs() {
    let mut heap = Heap::new();
    let h1 = heap.alloc(Value::Pair(0, 0));
    let h2 = heap.alloc(Value::Vector(vec![0, 1, 2]));

    assert!(heap.is_valid(&h1));
    assert!(heap.is_valid(&h2));
    assert_eq!(h1.index(), 0);
    assert_eq!(h2.index(), 1);
}

#[test]
fn test_display_representations() {
    assert_eq!(Value::Nil.to_display(), "()");
    assert_eq!(Value::Bool(true).to_display(), "#t");
    assert_eq!(Value::Bool(false).to_display(), "#f");
    assert_eq!(Value::Number(42.0).to_display(), "42");
    assert_eq!(Value::Number(2.5).to_display(), "2.5");
    assert_eq!(Value::Char('a').to_display(), "#\\a");
    assert_eq!(Value::Char(' ').to_display(), "#\\space");
    assert_eq!(Value::Symbol(Symbol::new("foo")).to_display(), "foo");
}
