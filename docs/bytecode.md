# Bytecode Instruction Reference

This document describes the bytecode instruction set used by the schemewasm VM.

## Overview

The VM is a stack-based machine with:
- **Value stack**: Holds operands and results
- **Call frames**: Each function call creates a frame
- **Local environments**: Stores function arguments and locals
- **Global environment**: Top-level bindings
- **Heap**: Allocates pairs, vectors, and closures

## Instructions

### Constants

#### `Const(n)`
Push constant at index `n` from the constant pool.

**Stack**: Produces 1 value

**Example**:
```
Const 0    ; Push constant at index 0
```

#### `Nil`
Push the nil value `()`.

**Stack**: Produces 1 value

#### `True`
Push boolean true `#t`.

**Stack**: Produces 1 value

#### `False`
Push boolean false `#f`.

**Stack**: Produces 1 value

### Variables

#### `LoadGlobal(n)`
Load global at index `n`.

**Stack**: Produces 1 value, expects 0 operands

#### `StoreGlobal(n)`
Store to global at index `n`.

**Stack**: Expects 1 value (the value to store)

#### `DefineGlobal(n)`
Define global at index `n`.

**Stack**: Expects 1 value (the value to define)

#### `LoadLocal(depth, slot)`
Load local variable.

- `depth`: Frame depth (0 = current frame)
- `slot`: Local slot index

**Stack**: Produces 1 value

#### `StoreLocal(depth, slot)`
Store to local variable.

**Stack**: Expects 1 value

### Control Flow

#### `Call(n)`
Call function with `n` arguments.

**Stack**: Expects `n + 1` values (function + args), produces 1 value (result)

**Example**:
```
Const 0    ; arg1
Const 1    ; arg2
LoadGlobal 0  ; function
Call 2    ; call with 2 args
```

#### `TailCall(n)`
Tail call - replaces current frame instead of pushing new one.

**Stack**: Expects `n + 1` values

#### `Return`
Return from current function.

**Stack**: Expects 1 value (return value)

#### `Jump(offset)`
Unconditional jump to offset.

**Stack**: Produces 0 values

#### `JumpIfFalse(offset)`
Conditional jump - jumps if top of stack is false.

**Stack**: Expects 1 value, produces 0 values

#### `Pop`
Pop top value from stack.

**Stack**: Expects 1 value, produces 0 values

### Closures

#### `MakeClosure(const_idx)`
Create a closure with captured variables.

- `const_idx`: Index of nested function in constants

The closure captures values from the stack (free variables).

**Stack**: Produces 1 value (the closure)

### Arithmetic

#### `Add`
Add top two values.

**Stack**: Expects 2 values, produces 1 value (sum)

#### `Sub`
Subtract.

**Stack**: Expects 2 values (a, b), produces 1 value (a - b)

#### `Mul`
Multiply.

**Stack**: Expects 2 values, produces 1 value (product)

#### `Div`
Divide.

**Stack**: Expects 2 values (a, b), produces 1 value (a / b)

#### `NumEq`
Numeric equality.

**Stack**: Expects 2 values, produces 1 boolean

#### `NumLt`, `NumGt`, `NumLe`, `NumGe`
Numeric comparisons.

**Stack**: Expects 2 values, produces 1 boolean

### Heap Operations

#### `AllocPair`
Allocate a pair on the heap.

**Stack**: Expects 2 values (cdr, car), produces 1 value (pair handle)

#### `LoadCar`
Load car of a pair.

**Stack**: Expects 1 value (pair), produces 1 value (car)

#### `LoadCdr`
Load cdr of a pair.

**Stack**: Expects 1 value (pair), produces 1 value (cdr)

#### `StoreCar`
Store value into car of a pair.

**Stack**: Expects 2 values (new-car, pair), produces 1 value (pair)

#### `StoreCdr`
Store value into cdr of a pair.

**Stack**: Expects 2 values (new-cdr, pair), produces 1 value (pair)

#### `CheckList`
Check if value is a proper list.

**Stack**: Expects 1 value, produces 1 boolean

#### `AllocVector(n)`
Allocate a vector with `n` elements.

**Stack**: Expects `n` values (elements, in reverse order), produces 1 value (vector)

#### `LoadVectorElement(idx)`
Load element at fixed index `idx` from vector.

**Stack**: Expects 1 value (vector), produces 1 value (element)

#### `StoreVectorElement(idx)`
Store element at fixed index `idx` into vector.

**Stack**: Expects 2 values (new-value, vector), produces 1 value (vector)

### Special

#### `Halt`
Halt execution and return top of stack as result.

**Stack**: Expects 1 value

## BytecodeFn Structure

```rust
pub struct BytecodeFn {
    pub arity: usize,           // Number of parameters
    pub num_locals: usize,      // Number of local slots
    pub instructions: Vec<Instr>,  // Instruction sequence
    pub constants: Vec<u32>,   // Indices into value table
}
```

## Disassembly

Use `bytecode::disassemble()` to print a bytecode function:

```
BytecodeFn (arity=1, locals=2)
Constants: [0, 1, 2]
Instructions:
  0000: LoadLocal 0 0
  0003: LoadLocal 0 1
  0006: Add
  0007: Return
  0008: Halt
```

## Execution Model

1. **Constants** are pushed with `Const`
2. **Functions** are called with `Call`
3. **Closure creation** captures stack values via `MakeClosure`
4. **Tail calls** use `TailCall` to avoid stack growth
5. **Heap allocation** (pairs, vectors) happens via `Alloc*` instructions

## Example Compilation

Scheme source:
```scheme
(lambda (x y) (+ x y))
```

Compiled bytecode:
```
BytecodeFn (arity=2, locals=2)
Instructions:
  0000: LoadLocal 0 0    ; x
  0003: LoadLocal 0 1    ; y
  0006: Add              ; (+ x y)
  0007: Return           ; return result
  0008: Halt             ; end
```

More complex:
```scheme
(define (factorial n)
  (if (= n 0)
      1
      (* n (factorial (- n 1))))
```

Compiles to bytecode with recursion through `LoadGlobal` and `Call`.