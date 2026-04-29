//! Value module - Scheme value representations
//!
//! This module defines the core `Value` enum representing all Scheme values.
//! Values are heap-allocated and managed by the garbage collector.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use crate::heap::Heap;

/// Represents all Scheme values
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// The nil value (represented as `()`)
    Nil,
    /// Boolean values (`#t` and `#f`)
    Bool(bool),
    /// Numeric values (f64 for v1)
    Number(f64),
    /// Character values
    Char(char),
    /// Symbol (interned string)
    Symbol(Symbol),
    /// String values
    String(String),
    /// Pair (cons cell) - stored as raw indices for heap slot references
    Pair(usize, usize),
    /// Vector of values - stored as raw indices
    Vector(Vec<usize>),
    /// Closure with code and captured environment
    Closure(Closure),
    /// Native procedure
    Native(NativeProc),
    /// Uninitialized or forward pointer
    Uninitialized,
    /// User error with message
    Error(String),
}

/// Symbol representation - interned strings for fast comparison
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Symbol(String);

impl Symbol {
    pub fn new(s: impl Into<String>) -> Self {
        Symbol(s.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Closure representation
#[derive(Debug, Clone, PartialEq)]
pub struct Closure {
    pub arity: usize,
    pub fn_: crate::bytecode::BytecodeFn,
    pub env: Vec<Value>,
}

impl Closure {
    pub fn new(arity: usize, fn_: crate::bytecode::BytecodeFn, env: Vec<Value>) -> Self {
        Closure { arity, fn_, env }
    }
}

/// Native procedure representation
#[derive(Debug, Clone, PartialEq)]
pub struct NativeProc {
    pub name: String,
    pub arity: Option<usize>,
    pub func: fn(&[Value]) -> Result<Value, String>,
}

impl NativeProc {
    pub fn new(
        name: &str,
        arity: Option<usize>,
        func: fn(&[Value]) -> Result<Value, String>,
    ) -> Self {
        NativeProc {
            name: name.to_string(),
            arity,
            func,
        }
    }
}

/// Handle to a heap-allocated Value
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handle(pub usize);

impl Handle {
    pub fn new(index: usize) -> Self {
        Handle(index)
    }

    pub fn index(&self) -> usize {
        self.0
    }
}

impl UseDef<(usize, usize)> {
    fn new() -> Self {
        UseDef {
            inner: std::collections::HashSet::new(),
        }
    }

    fn contains(&self, item: &(usize, usize)) -> bool {
        self.inner.contains(item)
    }

    fn insert(&mut self, item: (usize, usize)) -> bool {
        self.inner.insert(item)
    }
}

/// Use-def set for cycle detection in printing
/// Tracks which pairs have been visited during to_string traversal
#[derive(Debug, Clone)]
struct UseDef<T: Clone + std::hash::Hash + Eq> {
    inner: std::collections::HashSet<T>,
}

/// Heap-backed access for pairs and vectors
pub trait HeapAccess {
    fn get_value(&self, handle: usize) -> Value;
}

impl Value {
    /// Returns true if the value is "truthy" in Scheme semantics
    pub fn is_truthy(&self) -> bool {
        !matches!(self, Value::Bool(false) | Value::Nil)
    }

    /// Check if this is a proper list (nil-terminated chain of pairs)
    /// Note: Requires heap access to properly traverse - this is a placeholder
    pub fn is_proper_list(&self) -> bool {
        matches!(self, Value::Nil)
    }

    /// Check if this is a pair
    pub fn is_pair(&self) -> bool {
        matches!(self, Value::Pair(_, _))
    }

    /// Check if this is nil
    pub fn is_nil(&self) -> bool {
        matches!(self, Value::Nil)
    }

    /// Check if this is a symbol
    pub fn is_symbol(&self) -> bool {
        matches!(self, Value::Symbol(_))
    }

    /// Check if this is a string
    pub fn is_string(&self) -> bool {
        matches!(self, Value::String(_))
    }

    /// Check if this is a number
    pub fn is_number(&self) -> bool {
        matches!(self, Value::Number(_))
    }

    /// Check if this is a boolean
    pub fn is_bool(&self) -> bool {
        matches!(self, Value::Bool(_))
    }

    /// Check if this is a character
    pub fn is_char(&self) -> bool {
        matches!(self, Value::Char(_))
    }

    /// Check if this is a vector
    pub fn is_vector(&self) -> bool {
        matches!(self, Value::Vector(_))
    }

    /// Check if this is a closure
    pub fn is_closure(&self) -> bool {
        matches!(self, Value::Closure(_))
    }

    /// Check if this is a native procedure
    pub fn is_native(&self) -> bool {
        matches!(self, Value::Native(_))
    }

    /// Get the number value if this is a number
    pub fn as_number(&self) -> Option<f64> {
        match self {
            Value::Number(n) => Some(*n),
            _ => None,
        }
    }

    /// Get the symbol if this is a symbol
    pub fn as_symbol(&self) -> Option<&Symbol> {
        match self {
            Value::Symbol(s) => Some(s),
            _ => None,
        }
    }

    /// Get the string if this is a string
    pub fn as_string(&self) -> Option<&String> {
        match self {
            Value::String(s) => Some(s),
            _ => None,
        }
    }

    /// Get the bool if this is a bool
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// Escape a string for Scheme output
    fn escape_string(s: &str) -> String {
        let mut result = String::new();
        for c in s.chars() {
            match c {
                '"' => result.push_str("\\\""),
                '\\' => result.push_str("\\\\"),
                '\n' => result.push_str("\\n"),
                '\r' => result.push_str("\\r"),
                '\t' => result.push_str("\\t"),
                c if c.is_control() => result.push_str(&format!("\\x{:02x}", c as u8)),
                c => result.push(c),
            }
        }
        result
    }

    /// Returns the Scheme external representation
    pub fn to_display(&self) -> String {
        self.to_display_with_heap(None)
    }

    /// Returns the Scheme "write" representation (quoted strings, proper char syntax)
    /// Used by the `write` procedure
    pub fn to_write(&self) -> String {
        self.to_write_with_heap(None)
    }

    /// Returns the Scheme "write" representation with optional heap access
    /// Uses visited set to handle cycles safely
    pub fn to_write_with_heap(&self, heap: Option<&Heap>) -> String {
        let mut visited: UseDef<(usize, usize)> = UseDef::new();
        self.to_write_with_heap_inner(heap, &mut visited)
    }

    /// Internal write with cycle detection via UseDef
    fn to_write_with_heap_inner(
        &self,
        heap: Option<&Heap>,
        visited: &mut UseDef<(usize, usize)>,
    ) -> String {
        match self {
            Value::Nil => "()".to_string(),
            Value::Bool(true) => "#t".to_string(),
            Value::Bool(false) => "#f".to_string(),
            Value::Number(n) => {
                if n.fract() == 0.0 && *n == n.trunc() {
                    format!("{:.0}", n)
                } else {
                    n.to_string()
                }
            }
            Value::Char(c) => {
                if *c == ' ' {
                    "#\\space".to_string()
                } else if *c == '\n' {
                    "#\\newline".to_string()
                } else {
                    format!("#\\{}", c)
                }
            }
            Value::Symbol(s) => s.as_str().to_string(),
            Value::String(s) => format!("\"{}\"", Self::escape_string(s)),
            Value::Pair(car_idx, cdr_idx) => {
                let pair_id = (*car_idx, *cdr_idx);
                if visited.contains(&pair_id) {
                    return "#<cycle>".to_string();
                }
                visited.insert(pair_id);

                // Write as proper list if possible
                if let Some(heap) = heap {
                    let mut elements = Vec::new();
                    let mut current = (*car_idx, *cdr_idx);

                    loop {
                        // Get car
                        if current.0 < heap.len() {
                            let car_handle = Handle(current.0);
                            let car = (*heap.get(&car_handle)).clone();
                            elements.push(car);
                        } else {
                            break;
                        }

                        // Get cdr and check if it's another pair or nil
                        match current.1 {
                            idx if idx < heap.len() => {
                                let cdr_handle = Handle(idx);
                                let cdr = (*heap.get(&cdr_handle)).clone();
                                match cdr {
                                    Value::Nil => break, // End of proper list
                                    Value::Pair(cadr, cddr) => {
                                        // Check for cycle before recursing
                                        let next_pair = (cadr, cddr);
                                        if visited.contains(&next_pair) {
                                            // Show last element as cycle
                                            let car_str = elements
                                                .last()
                                                .unwrap()
                                                .to_write_with_heap_inner(Some(heap), visited);
                                            return format!("({} . #<cycle>)", car_str);
                                        }
                                        visited.insert(next_pair);
                                        current = (cadr, cddr);
                                    }
                                    _ => {
                                        // Not a proper list - show as pair
                                        let car_str = elements
                                            .last()
                                            .unwrap()
                                            .to_write_with_heap_inner(Some(heap), visited);
                                        let cdr_str =
                                            cdr.to_write_with_heap_inner(Some(heap), visited);
                                        return format!("({} . {})", car_str, cdr_str);
                                    }
                                }
                            }
                            _ => break,
                        }
                    }

                    // Format as list: (a b c)
                    let mut result = String::from("(");
                    for (i, elem) in elements.iter().enumerate() {
                        if i > 0 {
                            result.push(' ');
                        }
                        result.push_str(&elem.to_write_with_heap_inner(Some(heap), visited));
                    }
                    result.push(')');
                    result
                } else {
                    "#<pair>".to_string()
                }
            }
            Value::Vector(elems) => {
                // Write vector elements
                let elem_strs: Vec<String> = elems
                    .iter()
                    .map(|&idx| {
                        if let Some(heap) = heap {
                            if idx < heap.len() {
                                let handle = Handle(idx);
                                let val = (*heap.get(&handle)).clone();
                                return val.to_write_with_heap_inner(Some(heap), visited);
                            }
                        }
                        "#<unresolved>".to_string()
                    })
                    .collect();
                format!("#({})", elem_strs.join(" "))
            }
            Value::Closure(_) => "#<closure>".to_string(),
            Value::Native(proc) => format!("#<native:{}>", proc.name),
            Value::Uninitialized => "#<uninitialized>".to_string(),
            Value::Error(msg) => format!("error: {}", msg),
        }
    }

    /// Returns the Scheme "display" representation (unquoted strings, simple char syntax)
    /// Used by the `display` procedure
    pub fn to_display_form(&self) -> String {
        self.to_display_form_with_heap(None)
    }

    /// Returns the Scheme "display" representation with optional heap access
    pub fn to_display_form_with_heap(&self, heap: Option<&Heap>) -> String {
        match self {
            Value::Nil => "()".to_string(),
            Value::Bool(true) => "#t".to_string(),
            Value::Bool(false) => "#f".to_string(),
            Value::Number(n) => {
                if n.fract() == 0.0 && *n == n.trunc() {
                    format!("{:.0}", n)
                } else {
                    n.to_string()
                }
            }
            Value::Char(c) => {
                if *c == ' ' {
                    "#\\space".to_string()
                } else if *c == '\n' {
                    "#\\newline".to_string()
                } else {
                    format!("#\\{}", c)
                }
            }
            Value::Symbol(s) => s.as_str().to_string(),
            Value::String(s) => s.clone(), // Display shows string content without quotes
            Value::Pair(car_idx, cdr_idx) => {
                // Display as proper list if possible
                if let Some(heap) = heap {
                    let mut elements = Vec::new();
                    let mut current = (*car_idx, *cdr_idx);

                    loop {
                        // Get car
                        if current.0 < heap.len() {
                            let car_handle = Handle(current.0);
                            let car = (*heap.get(&car_handle)).clone();
                            elements.push(car);
                        } else {
                            break;
                        }

                        // Get cdr and check if it's another pair or nil
                        match current.1 {
                            idx if idx < heap.len() => {
                                let cdr_handle = Handle(idx);
                                let cdr = (*heap.get(&cdr_handle)).clone();
                                match cdr {
                                    Value::Nil => break, // End of proper list
                                    Value::Pair(cadr, cddr) => {
                                        current = (cadr, cddr);
                                    }
                                    _ => {
                                        // Not a proper list - show as pair
                                        let car_str = elements
                                            .last()
                                            .unwrap()
                                            .to_display_form_with_heap(Some(heap));
                                        let cdr_str = cdr.to_display_form_with_heap(Some(heap));
                                        return format!("({} . {})", car_str, cdr_str);
                                    }
                                }
                            }
                            _ => break,
                        }
                    }

                    // Format as list: (a b c)
                    let mut result = String::from("(");
                    for (i, elem) in elements.iter().enumerate() {
                        if i > 0 {
                            result.push(' ');
                        }
                        result.push_str(&elem.to_display_form_with_heap(Some(heap)));
                    }
                    result.push(')');
                    result
                } else {
                    "#<pair>".to_string()
                }
            }
            Value::Vector(elems) => {
                // Display vector elements
                let elem_strs: Vec<String> = elems
                    .iter()
                    .map(|&idx| {
                        if let Some(heap) = heap {
                            if idx < heap.len() {
                                let handle = Handle(idx);
                                let val = (*heap.get(&handle)).clone();
                                return val.to_display_form_with_heap(Some(heap));
                            }
                        }
                        "#<unresolved>".to_string()
                    })
                    .collect();
                format!("#({})", elem_strs.join(" "))
            }
            Value::Closure(_) => "#<closure>".to_string(),
            Value::Native(proc) => format!("#<native:{}>", proc.name),
            Value::Uninitialized => "#<uninitialized>".to_string(),
            Value::Error(msg) => format!("error: {}", msg),
        }
    }

    /// Returns the Scheme external representation with optional heap access for pairs
    /// Takes Option<&Heap> directly - caller must handle RefCell unwrapping
    pub fn to_display_with_heap(&self, heap: Option<&Heap>) -> String {
        match self {
            Value::Nil => "()".to_string(),
            Value::Bool(true) => "#t".to_string(),
            Value::Bool(false) => "#f".to_string(),
            Value::Number(n) => {
                if n.fract() == 0.0 && *n == n.trunc() {
                    format!("{:.0}", n)
                } else {
                    n.to_string()
                }
            }
            Value::Char(c) => {
                if *c == ' ' {
                    "#\\space".to_string()
                } else if *c == '\n' {
                    "#\\newline".to_string()
                } else {
                    format!("#\\{}", c)
                }
            }
            Value::Symbol(s) => s.as_str().to_string(),
            Value::String(s) => format!("\"{}\"", Self::escape_string(s)),
            Value::Pair(car_idx, cdr_idx) => {
                // Display as proper list if possible
                if let Some(heap) = heap {
                    let mut elements = Vec::new();
                    let mut current = (*car_idx, *cdr_idx);

                    loop {
                        // Get car
                        if current.0 < heap.len() {
                            let car_handle = Handle(current.0);
                            let car = (*heap.get(&car_handle)).clone();
                            elements.push(car);
                        } else {
                            break;
                        }

                        // Get cdr and check if it's another pair or nil
                        match current.1 {
                            idx if idx < heap.len() => {
                                let cdr_handle = Handle(idx);
                                let cdr = (*heap.get(&cdr_handle)).clone();
                                match cdr {
                                    Value::Nil => break, // End of proper list
                                    Value::Pair(cadr, cddr) => {
                                        current = (cadr, cddr);
                                    }
                                    _ => {
                                        // Not a proper list - show as pair
                                        let car_str = elements
                                            .last()
                                            .unwrap()
                                            .to_display_with_heap(Some(heap));
                                        let cdr_str = cdr.to_display_with_heap(Some(heap));
                                        return format!("({} . {})", car_str, cdr_str);
                                    }
                                }
                            }
                            _ => break,
                        }
                    }

                    // Format as list: (a b c)
                    let mut result = String::from("(");
                    for (i, elem) in elements.iter().enumerate() {
                        if i > 0 {
                            result.push(' ');
                        }
                        result.push_str(&elem.to_display_with_heap(Some(heap)));
                    }
                    result.push(')');
                    result
                } else {
                    "#<pair>".to_string()
                }
            }
            Value::Vector(_) => "#<vector>".to_string(),
            Value::Closure(_) => "#<closure>".to_string(),
            Value::Native(proc) => format!("#<native:{}>", proc.name),
            Value::Uninitialized => "#<uninitialized>".to_string(),
            Value::Error(msg) => format!("error: {}", msg),
        }
    }

    /// Returns the Scheme external representation with heap access via RefCell
    /// Takes Option<&Rc<RefCell<Heap>>> - the Rc pointer can be dereferenced to &RefCell<Heap>
    pub fn to_display_with_heap_refcell(&self, heap: Option<&Rc<RefCell<Heap>>>) -> String {
        if let Some(heap_ref) = heap {
            let heap = heap_ref.borrow();
            self.to_display_with_heap(Some(&heap))
        } else {
            self.to_display_with_heap(None)
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_display())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytecode::BytecodeFn;

    #[test]
    fn test_string_escape_double_quote() {
        let s = Value::String("say \"hello\"".to_string());
        assert_eq!(s.to_display(), "\"say \\\"hello\\\"\"");
    }

    #[test]
    fn test_string_escape_backslash() {
        let s = Value::String("path\\to\\file".to_string());
        assert_eq!(s.to_display(), "\"path\\\\to\\\\file\"");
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
    fn test_value_type_checks() {
        assert!(Value::Nil.is_nil());
        assert!(!Value::Nil.is_pair());
        assert!(Value::Bool(true).is_bool());
        assert!(!Value::Bool(true).is_number());
        assert!(Value::Number(42.0).is_number());
        assert!(Value::Symbol(Symbol::new("x")).is_symbol());
        assert!(Value::String("hi".to_string()).is_string());
        assert!(Value::Char('a').is_char());
        assert!(Value::Vector(vec![]).is_vector());
        assert!(Value::Closure(Closure::new(0, BytecodeFn::new(0), vec![])).is_closure());
        assert!(Value::Native(NativeProc::new("test", None, |_| Ok(Value::Nil))).is_native());
    }

    #[test]
    fn test_value_as_helpers() {
        assert_eq!(Value::Number(3.5).as_number(), Some(3.5));
        assert_eq!(Value::Nil.as_number(), None);
        assert_eq!(
            Value::Symbol(Symbol::new("foo"))
                .as_symbol()
                .map(|s| s.as_str()),
            Some("foo")
        );
        assert_eq!(
            Value::String("bar".to_string()).as_string(),
            Some(&"bar".to_string())
        );
        assert_eq!(Value::Bool(true).as_bool(), Some(true));
    }
}
