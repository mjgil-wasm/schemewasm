# Scheme Language Subset Reference

This document describes the Scheme features supported by schemewasm.

## Supported Syntax

### Literals

| Syntax | Type | Example |
|--------|------|---------|
| `()` | Nil | `(void)` returns nil |
| `#t`, `#T` | Boolean true | `#t` |
| `#f`, `#F` | Boolean false | `#f` |
| numbers | f64 | `42`, `3.14`, `-7` |
| characters | char | `#\a`, `#\space`, `#\newline` |
| strings | String | `"hello"`, `"a\\b"` |
| symbols | Symbol | `foo`, `+`, `<=` |
| vectors | Vector | `#()` (empty), `#(1 2 3)` |

### String Escapes

| Escape | Meaning |
|--------|---------|
| `\\` | Backslash |
| `\"` | Double quote |
| `\n` | Newline |
| `\r` | Carriage return |
| `\t` | Tab |

### Special Characters

| Syntax | Character |
|--------|-----------|
| `#\space` | Space |
| `#\newline` | Newline |
| `#\a` - `#\z` | Lowercase letters |
| `#\A` - `#\Z` | Uppercase letters |

## Special Forms

### quote
```scheme
(quote datum)        ; Returns datum unevaluated
'datum               ; Shorthand for quote
```

### if
```scheme
(if test then)              ; then if test is truthy, else returns nil
(if test then else)        ; then if truthy, else otherwise
```

### lambda
```scheme
(lambda (args...) body...)
(lambda args body)          ; dotted argument list
```

### define
```scheme
(define name value)              ; top-level definition
(define (name args...) body...)   ; function definition shorthand
```

### set!
```scheme
(set! name value)          ; assigns to top-level binding
```

### begin
```scheme
(begin expr...)            ; evaluates expressions sequentially
```

### let
```scheme
(let ((name value)...) body...)
```

## Primitive Procedures

### Arithmetic
```scheme
(+ a b)           ; addition
(- a b)           ; subtraction
(* a b)           ; multiplication
(/ a b)           ; division
(= a b)           ; numeric equality
(< a b)           ; less than
(> a b)           ; greater than
(<= a b)          ; less than or equal
(>= a b)          ; greater than or equal
```

### List Operations
```scheme
(cons a b)        ; create pair
(car p)           ; first of pair
(cdr p)           ; rest of pair
(set-car! p v)    ; set car of pair
(set-cdr! p v)    ; set cdr of pair
(list a b c...)   ; create list
(null? v)         ; true if nil
(pair? v)         ; true if pair
```

### Type Predicates
```scheme
(boolean? v)      ; true if boolean
(number? v)       ; true if number
(symbol? v)       ; true if symbol
(string? v)       ; true if string
(vector? v)       ; true if vector
(procedure? v)    ; true if closure or native
(null? v)         ; true if nil
(pair? v)         ; true if pair
```

### Vector Operations
```scheme
(make-vector n)              ; create vector of length n
(vector-ref v i)             ; get element i (0-indexed)
(vector-set! v i val)        ; set element i
(vector-length v)            ; length of vector
```

### String Operations
```scheme
(string-length s)            ; length of string
(string-ref s i)             ; get character i
(string-set! s i c)          ; set character i
(string=? s1 s2)             ; string equality
```

Strings are mutable in the split workspace runtime. `string-set!` mutates the
existing string object and returns `()`.

## Equality

```scheme
(eq? a b)        ; object identity (implementation-dependent)
(eqv? a b)      ; values equal if same type and value
(equal? a b)    ; structural equality
```

## Control Features

### Procedure Application
All procedure calls are written as:
```scheme
(operator operand...)
```

### Tail Recursion
Schemewasm properly implements tail recursion - tail calls do not consume stack.

## Unsupported Features

The following R7RS features are **not** supported:

### I/O
- Ports and file I/O (Wasm sandbox limitation)
- `display`, `write`, `read` with ports

### Continuations
- `call/cc` (continuations require complex runtime support)
- `call-with-current-continuation`

### Libraries
- R7RS library syntax (`define-library`, `import`, `export`)
- Modules and units

### Advanced Features
- `delay` and `force` (promises)
- `call-with-values`, `values`, `with-exception-handler`
- `dynamic-wind`
- Syntax-case (`syntax-rules`)
- `receive` (multi-value binding)

### Numeric Tower
- Complex numbers
- Rational numbers
- Exact arithmetic (`exact`, `inexact`)
- Bitwise operations

## Differences from R7RS

1. **No ports**: All I/O operations are omitted
2. **Single value space**: All numbers are f64
3. **No continuations**: `call/cc` is not implemented
4. **No libraries**: Flat namespace, no `import`/`define-library`
5. **Limited string escape sequences**: Only `\\`, `\"`, `\n`, `\r`, `\t`

## Error Behavior

Errors are raised as exceptions in the VM:
- Type errors (e.g., adding a symbol)
- Undefined variables
- Division by zero
- Stack overflow (if recursion depth exceeds limits)

## Examples

### Factorial
```scheme
(define factorial
  (lambda (n)
    (if (= n 0)
        1
        (* n (factorial (- n 1)))))

(factorial 10)  ; 3628800
```

### List Processing
```scheme
(define map
  (lambda (f lst)
    (if (null? lst)
        ()
        (cons (f (car lst)) (map f (cdr lst))))))

(map (lambda (x) (* x x)) (list 1 2 3 4))  ; (1 4 9 16)
```

### Higher-Order Functions
```scheme
(define compose
  (lambda (f g)
    (lambda (x)
      (f (g x)))))

((compose (lambda (x) (+ x 1)) (lambda (x) (* x 2))) 5)  ; 11
```