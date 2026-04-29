//! Prim module - Primitive procedures
//!
//! This module provides the native procedure system and primitive dispatch.

use crate::heap::Heap;
use crate::value::Value;

/// Result of applying a primitive
pub type PrimResult = Result<Value, String>;

/// A callable primitive procedure
#[derive(Debug, Clone)]
pub struct Prim {
    pub name: &'static str,
    pub arity: Arity,
    pub func: fn(&[Value]) -> PrimResult,
}

impl Prim {
    pub fn new(name: &'static str, arity: Arity, func: fn(&[Value]) -> PrimResult) -> Self {
        Prim { name, arity, func }
    }

    pub fn call(&self, args: &[Value]) -> PrimResult {
        match self.arity {
            Arity::Exact(n) => {
                if args.len() != n {
                    return Err(format!(
                        "{} expects {} arguments, got {}",
                        self.name,
                        n,
                        args.len()
                    ));
                }
            }
            Arity::AtLeast(n) => {
                if args.len() < n {
                    return Err(format!(
                        "{} expects at least {} arguments, got {}",
                        self.name,
                        n,
                        args.len()
                    ));
                }
            }
            Arity::ZeroOrMore => {}
        }
        (self.func)(args)
    }
}

/// Arity specification for primitives
#[derive(Debug, Clone, PartialEq)]
pub enum Arity {
    /// Exactly N arguments required
    Exact(usize),
    /// At least N arguments required
    AtLeast(usize),
    /// Zero or more arguments
    ZeroOrMore,
}

/// Registry of all primitive procedures
#[derive(Debug, Clone)]
pub struct PrimRegistry {
    prims: Vec<Prim>,
}

impl PrimRegistry {
    pub fn new() -> Self {
        PrimRegistry { prims: Vec::new() }
    }

    pub fn register(&mut self, prim: Prim) {
        self.prims.push(prim);
    }

    pub fn lookup(&self, name: &str) -> Option<&Prim> {
        self.prims.iter().find(|p| p.name == name)
    }

    pub fn all(&self) -> &[Prim] {
        &self.prims
    }
}

impl Default for PrimRegistry {
    fn default() -> Self {
        Self::new()
    }
}

// Primitive helpers
// Note: cons and list require heap integration to properly allocate pairs.
// These are placeholder implementations that indicate the requirement.
pub fn make_cons(_args: &[Value]) -> PrimResult {
    Err("cons requires heap integration".to_string())
}

pub fn make_list(_args: &[Value]) -> PrimResult {
    Err("list requires heap integration".to_string())
}

pub fn eq_predicate(args: &[Value]) -> PrimResult {
    if args.len() != 2 {
        return Err("eq? expects exactly 2 arguments".to_string());
    }
    let result = args[0] == args[1];
    Ok(Value::Bool(result))
}

pub fn null_predicate(args: &[Value]) -> PrimResult {
    if args.len() != 1 {
        return Err("null? expects exactly 1 argument".to_string());
    }
    Ok(Value::Bool(matches!(args[0], Value::Nil)))
}

pub fn pair_predicate(args: &[Value]) -> PrimResult {
    if args.len() != 1 {
        return Err("pair? expects exactly 1 argument".to_string());
    }
    Ok(Value::Bool(args[0].is_pair()))
}

pub fn symbol_predicate(args: &[Value]) -> PrimResult {
    if args.len() != 1 {
        return Err("symbol? expects exactly 1 argument".to_string());
    }
    Ok(Value::Bool(args[0].is_symbol()))
}

pub fn string_predicate(args: &[Value]) -> PrimResult {
    if args.len() != 1 {
        return Err("string? expects exactly 1 argument".to_string());
    }
    Ok(Value::Bool(args[0].is_string()))
}

pub fn number_predicate(args: &[Value]) -> PrimResult {
    if args.len() != 1 {
        return Err("number? expects exactly 1 argument".to_string());
    }
    Ok(Value::Bool(args[0].is_number()))
}

pub fn boolean_predicate(args: &[Value]) -> PrimResult {
    if args.len() != 1 {
        return Err("boolean? expects exactly 1 argument".to_string());
    }
    Ok(Value::Bool(args[0].is_bool()))
}

pub fn procedure_predicate(args: &[Value]) -> PrimResult {
    if args.len() != 1 {
        return Err("procedure? expects exactly 1 argument".to_string());
    }
    Ok(Value::Bool(args[0].is_closure() || args[0].is_native()))
}

pub fn not_predicate(args: &[Value]) -> PrimResult {
    if args.len() != 1 {
        return Err("not expects exactly 1 argument".to_string());
    }
    Ok(Value::Bool(!args[0].is_truthy()))
}

pub fn display_prim(args: &[Value]) -> PrimResult {
    if args.len() != 1 {
        return Err("display expects exactly 1 argument".to_string());
    }
    // display returns the value (for chaining) but prints it
    Ok(args[0].clone())
}

pub fn newline_prim(args: &[Value]) -> PrimResult {
    if !args.is_empty() {
        return Err("newline expects 0 arguments".to_string());
    }
    Ok(Value::Nil)
}

pub fn error_prim(args: &[Value]) -> PrimResult {
    if args.is_empty() {
        return Err("error expects at least 1 argument".to_string());
    }
    let msg = args[0].to_display();
    Err(msg)
}

pub fn equal_predicate(args: &[Value]) -> PrimResult {
    if args.len() != 2 {
        return Err("equal? expects exactly 2 arguments".to_string());
    }
    Ok(Value::Bool(args[0] == args[1]))
}

pub fn eqv_predicate(args: &[Value]) -> PrimResult {
    if args.len() != 2 {
        return Err("eqv? expects exactly 2 arguments".to_string());
    }
    // In v1, eqv? behaves the same as eq?
    Ok(Value::Bool(args[0] == args[1]))
}

/// Check if a value is a proper list (nil-terminated chain of pairs)
/// Requires VM heap access to traverse - placeholder that resolves at runtime
pub fn is_proper_list_check(value: &Value, _heap: Option<&Heap>) -> bool {
    // Fallback: treat as proper list if it's nil or a pair
    // The actual proper list check (following the cdr chain) happens via CheckList bytecode
    matches!(value, Value::Nil | Value::Pair(_, _))
}

pub fn list_predicate(args: &[Value]) -> PrimResult {
    if args.len() != 1 {
        return Err("list? expects exactly 1 argument".to_string());
    }
    // For now, list? returns true for nil or pairs
    // A proper implementation would require VM heap access to follow cdr chain
    let result = matches!(args[0], Value::Nil | Value::Pair(_, _));
    Ok(Value::Bool(result))
}

pub fn arith_add(args: &[Value]) -> PrimResult {
    let mut sum = 0.0;
    for arg in args {
        match arg {
            Value::Number(n) => sum += n,
            _ => return Err("+ expects all arguments to be numbers".to_string()),
        }
    }
    Ok(Value::Number(sum))
}

pub fn arith_sub(args: &[Value]) -> PrimResult {
    if args.is_empty() {
        return Err("- expects at least 1 argument".to_string());
    }
    match args[0] {
        Value::Number(first) => {
            let mut result = first;
            for arg in &args[1..] {
                match arg {
                    Value::Number(n) => result -= n,
                    _ => return Err("- expects all arguments to be numbers".to_string()),
                }
            }
            Ok(Value::Number(result))
        }
        _ => Err("- expects all arguments to be numbers".to_string()),
    }
}

pub fn arith_mul(args: &[Value]) -> PrimResult {
    let mut product = 1.0;
    for arg in args {
        match arg {
            Value::Number(n) => product *= n,
            _ => return Err("* expects all arguments to be numbers".to_string()),
        }
    }
    Ok(Value::Number(product))
}

pub fn arith_div(args: &[Value]) -> PrimResult {
    if args.is_empty() {
        return Err("/ expects at least 1 argument".to_string());
    }
    match args[0] {
        Value::Number(first) => {
            let mut result = first;
            for arg in &args[1..] {
                match arg {
                    Value::Number(n) => {
                        if *n == 0.0 {
                            return Err("/ division by zero".to_string());
                        }
                        result /= n;
                    }
                    _ => return Err("/ expects all arguments to be numbers".to_string()),
                }
            }
            Ok(Value::Number(result))
        }
        _ => Err("/ expects all arguments to be numbers".to_string()),
    }
}

pub fn num_eq(args: &[Value]) -> PrimResult {
    if args.len() < 2 {
        return Err("= expects at least 2 arguments".to_string());
    }
    let first = match &args[0] {
        Value::Number(n) => *n,
        _ => return Err("= expects all arguments to be numbers".to_string()),
    };
    for arg in &args[1..] {
        match arg {
            Value::Number(n) if *n == first => {}
            _ => return Ok(Value::Bool(false)),
        }
    }
    Ok(Value::Bool(true))
}

pub fn num_lt(args: &[Value]) -> PrimResult {
    if args.len() < 2 {
        return Err("< expects at least 2 arguments".to_string());
    }
    for i in 0..args.len() - 1 {
        match (&args[i], &args[i + 1]) {
            (Value::Number(a), Value::Number(b)) if a < b => {}
            _ => return Ok(Value::Bool(false)),
        }
    }
    Ok(Value::Bool(true))
}

pub fn num_gt(args: &[Value]) -> PrimResult {
    if args.len() < 2 {
        return Err("> expects at least 2 arguments".to_string());
    }
    for i in 0..args.len() - 1 {
        match (&args[i], &args[i + 1]) {
            (Value::Number(a), Value::Number(b)) if a > b => {}
            _ => return Ok(Value::Bool(false)),
        }
    }
    Ok(Value::Bool(true))
}

pub fn num_le(args: &[Value]) -> PrimResult {
    if args.len() < 2 {
        return Err("<= expects at least 2 arguments".to_string());
    }
    for i in 0..args.len() - 1 {
        match (&args[i], &args[i + 1]) {
            (Value::Number(a), Value::Number(b)) if a <= b => {}
            _ => return Ok(Value::Bool(false)),
        }
    }
    Ok(Value::Bool(true))
}

pub fn num_ge(args: &[Value]) -> PrimResult {
    if args.len() < 2 {
        return Err(">= expects at least 2 arguments".to_string());
    }
    for i in 0..args.len() - 1 {
        match (&args[i], &args[i + 1]) {
            (Value::Number(a), Value::Number(b)) if a >= b => {}
            _ => return Ok(Value::Bool(false)),
        }
    }
    Ok(Value::Bool(true))
}

/// Create the standard primitive registry
pub fn standard_primitives() -> PrimRegistry {
    let mut registry = PrimRegistry::new();

    // Arithmetic
    registry.register(Prim::new("+", Arity::ZeroOrMore, arith_add));
    registry.register(Prim::new("-", Arity::AtLeast(1), arith_sub));
    registry.register(Prim::new("*", Arity::ZeroOrMore, arith_mul));
    registry.register(Prim::new("/", Arity::AtLeast(1), arith_div));

    // Comparisons
    registry.register(Prim::new("=", Arity::AtLeast(2), num_eq));
    registry.register(Prim::new("<", Arity::AtLeast(2), num_lt));
    registry.register(Prim::new(">", Arity::AtLeast(2), num_gt));
    registry.register(Prim::new("<=", Arity::AtLeast(2), num_le));
    registry.register(Prim::new(">=", Arity::AtLeast(2), num_ge));

    // Value comparison
    registry.register(Prim::new("equal?", Arity::Exact(2), equal_predicate));
    registry.register(Prim::new("eqv?", Arity::Exact(2), eqv_predicate));

    // List operations
    registry.register(Prim::new("cons", Arity::Exact(2), make_cons));
    registry.register(Prim::new("list", Arity::ZeroOrMore, make_list));
    registry.register(Prim::new("list?", Arity::Exact(1), list_predicate));

    // Predicates
    registry.register(Prim::new("eq?", Arity::Exact(2), eq_predicate));
    registry.register(Prim::new("null?", Arity::Exact(1), null_predicate));
    registry.register(Prim::new("pair?", Arity::Exact(1), pair_predicate));
    registry.register(Prim::new("symbol?", Arity::Exact(1), symbol_predicate));
    registry.register(Prim::new("string?", Arity::Exact(1), string_predicate));
    registry.register(Prim::new("number?", Arity::Exact(1), number_predicate));
    registry.register(Prim::new("boolean?", Arity::Exact(1), boolean_predicate));
    registry.register(Prim::new(
        "procedure?",
        Arity::Exact(1),
        procedure_predicate,
    ));
    registry.register(Prim::new("not", Arity::Exact(1), not_predicate));

    // Output operations
    registry.register(Prim::new("display", Arity::Exact(1), display_prim));
    registry.register(Prim::new("newline", Arity::ZeroOrMore, newline_prim));
    registry.register(Prim::new("error", Arity::AtLeast(1), error_prim));

    registry
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::Symbol;

    #[test]
    fn test_prim_arity_exact() {
        let prim = Prim::new("test", Arity::Exact(2), |_| Ok(Value::Nil));
        assert!(prim.call(&[Value::Nil, Value::Nil]).is_ok());
        assert!(prim.call(&[Value::Nil]).is_err());
        assert!(prim.call(&[Value::Nil, Value::Nil, Value::Nil]).is_err());
    }

    #[test]
    fn test_prim_arity_at_least() {
        let prim = Prim::new("test", Arity::AtLeast(2), |_| Ok(Value::Nil));
        assert!(prim.call(&[Value::Nil, Value::Nil]).is_ok());
        assert!(prim.call(&[Value::Nil, Value::Nil, Value::Nil]).is_ok());
        assert!(prim.call(&[Value::Nil]).is_err());
    }

    #[test]
    fn test_arith_add() {
        assert_eq!(
            arith_add(&[Value::Number(1.0), Value::Number(2.0)]).unwrap(),
            Value::Number(3.0)
        );
        assert_eq!(
            arith_add(&[Value::Number(1.0), Value::Number(2.0), Value::Number(3.0)]).unwrap(),
            Value::Number(6.0)
        );
        assert_eq!(arith_add(&[]).unwrap(), Value::Number(0.0));
    }

    #[test]
    fn test_arith_sub() {
        assert_eq!(
            arith_sub(&[Value::Number(5.0), Value::Number(3.0)]).unwrap(),
            Value::Number(2.0)
        );
        assert_eq!(
            arith_sub(&[Value::Number(10.0)]).unwrap(),
            Value::Number(10.0)
        );
    }

    #[test]
    fn test_arith_mul() {
        assert_eq!(
            arith_mul(&[Value::Number(2.0), Value::Number(3.0)]).unwrap(),
            Value::Number(6.0)
        );
        assert_eq!(arith_mul(&[]).unwrap(), Value::Number(1.0));
    }

    #[test]
    fn test_arith_div() {
        assert_eq!(
            arith_div(&[Value::Number(6.0), Value::Number(2.0)]).unwrap(),
            Value::Number(3.0)
        );
        assert!(arith_div(&[Value::Number(1.0), Value::Number(0.0)]).is_err());
    }

    #[test]
    fn test_eq_predicate() {
        assert_eq!(
            eq_predicate(&[Value::Bool(true), Value::Bool(true)]).unwrap(),
            Value::Bool(true)
        );
        assert_eq!(
            eq_predicate(&[Value::Number(1.0), Value::Number(1.0)]).unwrap(),
            Value::Bool(true)
        );
        assert_eq!(
            eq_predicate(&[Value::Bool(true), Value::Bool(false)]).unwrap(),
            Value::Bool(false)
        );
    }

    #[test]
    fn test_null_predicate() {
        assert_eq!(null_predicate(&[Value::Nil]).unwrap(), Value::Bool(true));
        assert_eq!(
            null_predicate(&[Value::Bool(false)]).unwrap(),
            Value::Bool(false)
        );
    }

    #[test]
    fn test_type_predicates() {
        assert_eq!(
            pair_predicate(&[Value::Pair(0, 1)]).unwrap(),
            Value::Bool(true)
        );
        assert_eq!(pair_predicate(&[Value::Nil]).unwrap(), Value::Bool(false));
        assert_eq!(
            symbol_predicate(&[Value::Symbol(crate::value::Symbol::new("x"))]).unwrap(),
            Value::Bool(true)
        );
        assert_eq!(
            string_predicate(&[Value::String("".to_string())]).unwrap(),
            Value::Bool(true)
        );
        assert_eq!(
            number_predicate(&[Value::Number(1.0)]).unwrap(),
            Value::Bool(true)
        );
        assert_eq!(
            boolean_predicate(&[Value::Bool(true)]).unwrap(),
            Value::Bool(true)
        );
    }

    #[test]
    fn test_not_predicate() {
        assert_eq!(
            not_predicate(&[Value::Bool(false)]).unwrap(),
            Value::Bool(true)
        );
        assert_eq!(
            not_predicate(&[Value::Bool(true)]).unwrap(),
            Value::Bool(false)
        );
        assert_eq!(not_predicate(&[Value::Nil]).unwrap(), Value::Bool(true));
        assert_eq!(
            not_predicate(&[Value::Number(0.0)]).unwrap(),
            Value::Bool(false)
        );
    }

    #[test]
    fn test_num_comparisons() {
        assert_eq!(
            num_lt(&[Value::Number(1.0), Value::Number(2.0)]).unwrap(),
            Value::Bool(true)
        );
        assert_eq!(
            num_lt(&[Value::Number(2.0), Value::Number(1.0)]).unwrap(),
            Value::Bool(false)
        );
        assert_eq!(
            num_gt(&[Value::Number(2.0), Value::Number(1.0)]).unwrap(),
            Value::Bool(true)
        );
        assert_eq!(
            num_le(&[Value::Number(1.0), Value::Number(1.0)]).unwrap(),
            Value::Bool(true)
        );
        assert_eq!(
            num_ge(&[Value::Number(1.0), Value::Number(1.0)]).unwrap(),
            Value::Bool(true)
        );
    }

    #[test]
    fn test_equal_predicate() {
        assert_eq!(
            equal_predicate(&[Value::Number(1.0), Value::Number(1.0)]).unwrap(),
            Value::Bool(true)
        );
        assert_eq!(
            equal_predicate(&[
                Value::Symbol(Symbol::new("x")),
                Value::Symbol(Symbol::new("x"))
            ])
            .unwrap(),
            Value::Bool(true)
        );
        assert_eq!(
            equal_predicate(&[Value::Number(1.0), Value::Number(2.0)]).unwrap(),
            Value::Bool(false)
        );
        assert_eq!(
            equal_predicate(&[Value::Nil, Value::Nil]).unwrap(),
            Value::Bool(true)
        );
        assert!(equal_predicate(&[]).is_err());
        assert!(equal_predicate(&[Value::Nil]).is_err());
    }

    #[test]
    fn test_eqv_predicate() {
        assert_eq!(
            eqv_predicate(&[Value::Number(1.0), Value::Number(1.0)]).unwrap(),
            Value::Bool(true)
        );
        assert_eq!(
            eqv_predicate(&[Value::Number(1.0), Value::Number(2.0)]).unwrap(),
            Value::Bool(false)
        );
        assert_eq!(
            eqv_predicate(&[Value::Nil, Value::Nil]).unwrap(),
            Value::Bool(true)
        );
        assert!(eqv_predicate(&[]).is_err());
    }

    #[test]
    fn test_list_predicate() {
        assert_eq!(list_predicate(&[Value::Nil]).unwrap(), Value::Bool(true));
        assert_eq!(
            list_predicate(&[Value::Pair(0, 1)]).unwrap(),
            Value::Bool(true)
        );
        assert_eq!(
            list_predicate(&[Value::Number(1.0)]).unwrap(),
            Value::Bool(false)
        );
        assert_eq!(
            list_predicate(&[Value::Bool(true)]).unwrap(),
            Value::Bool(false)
        );
        assert!(list_predicate(&[]).is_err());
        assert!(list_predicate(&[Value::Nil, Value::Nil]).is_err());
    }

    #[test]
    fn test_registry() {
        let registry = standard_primitives();
        assert!(registry.lookup("+").is_some());
        assert!(registry.lookup("-").is_some());
        assert!(registry.lookup("cons").is_some());
        assert!(registry.lookup("list").is_some());
        assert!(registry.lookup("list?").is_some());
        assert!(registry.lookup("not").is_some());
        assert!(registry.lookup("display").is_some());
        assert!(registry.lookup("newline").is_some());
        assert!(registry.lookup("error").is_some());
        assert!(registry.lookup("equal?").is_some());
        assert!(registry.lookup("eqv?").is_some());
        assert!(registry.lookup("nonexistent").is_none());
    }

    #[test]
    fn test_display_prim() {
        assert!(display_prim(&[Value::Number(42.0)]).is_ok());
        assert!(display_prim(&[]).is_err());
        assert!(display_prim(&[Value::Number(1.0), Value::Number(2.0)]).is_err());
    }

    #[test]
    fn test_newline_prim() {
        assert!(newline_prim(&[]).is_ok());
        assert!(newline_prim(&[Value::Number(1.0)]).is_err());
    }

    #[test]
    fn test_error_prim() {
        assert!(error_prim(&[Value::String("oops".to_string())]).is_err());
        assert!(error_prim(&[]).is_err());
    }
}
