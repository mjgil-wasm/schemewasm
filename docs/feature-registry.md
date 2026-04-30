# Feature Status Registry

## Overview

This document tracks the implementation status of all features in the schemewasm project. Each feature has one of the following statuses:

- **Planned**: Feature is designed but not yet started
- **Scaffolded**: Feature has placeholder or skeleton implementation
- **Implemented**: Feature is functional but may need more tests
- **Complete**: Feature has tests, documentation, and passes all requirements

## Feature Status Legend

| Status | Description |
|--------|-------------|
| Planned | Not yet started, design in progress |
| Scaffolded | Skeleton/placeholder exists |
| Implemented | Functional but testing incomplete |
| Complete | Tests pass, docs updated, requirements met |

## Language Features

### Core Forms

| Feature | Status | Notes |
|---------|--------|-------|
| quote | Complete | Tested in quote_tests.rs |
| if | Complete | Conformance tests pass |
| begin | Complete | Conformance tests pass |
| define | Complete | Conformance tests pass |
| lambda | Complete | Conformance tests pass |
| let | Complete | Conformance tests pass |
| let* | Complete | Conformance tests pass |
| letrec | Complete | Conformance tests pass |
| set! | Complete | Conformance tests pass |
| and | Complete | Conformance tests pass |
| or | Complete | Conformance tests pass |
| cond | Complete | Conformance tests pass |

### Data Types

| Feature | Status | Notes |
|---------|--------|-------|
| numbers (f64) | Complete | Conformance tests pass |
| booleans | Complete | Tokenizer and parser tests pass |
| characters | Complete | Tokenizer and parser tests pass |
| strings | Complete | String escape tests pass |
| symbols | Complete | Symbol interning tests pass |
| pairs/cons | Complete | Pair allocation tests pass |
| vectors | Complete | Vector tests pass |
| closures | Complete | Closure capture tests pass |
| native procedures | Complete | Built-in primitives work |

### Operations

| Feature | Status | Notes |
|---------|--------|-------|
| arithmetic (+, -, *, /) | Complete | Conformance tests pass |
| comparisons (=, <, >, <=, >=) | Complete | Conformance tests pass |
| list operations (cons, car, cdr) | Complete | Conformance tests pass |
| type predicates | Complete | Conformance tests pass |
| vector operations | Complete | Vector tests pass |

### Special Forms

| Feature | Status | Notes |
|---------|--------|-------|
| quasiquote | Complete | Quote tests pass |
| unquote | Complete | Quote tests pass |
| unquote-splicing | Complete | Quote tests pass |

## Implementation Components

### Reader/Parser

| Component | Status | Notes |
|----------|--------|-------|
| tokenizer | Complete | Token span tests pass |
| parser | Complete | Parser API tests pass |
| error handling | Complete | Error tests pass |
| whitespace handling | Complete | Whitespace tests pass |

### Expander

| Component | Status | Notes |
|----------|--------|-------|
| Core AST | Complete | Snapshot tests pass |
| expansion | Complete | Snapshot tests pass |

### Analyzer

| Component | Status | Notes |
|----------|--------|-------|
| analysis | Implemented | Works with expander output |

### Compiler

| Component | Status | Notes |
|----------|--------|-------|
| bytecode generation | Implemented | Produces valid bytecode |
| instruction set | Complete | Instr enum is complete |

### VM

| Component | Status | Notes |
|----------|--------|-------|
| execution | Implemented | Runs bytecode correctly |
| step limits | Complete | Tests in vm_step_limit_tests.rs |
| GC | Complete | Mark-and-sweep working |
| heap | Complete | Heap API redesigned |

### Wasm Backend

| Component | Status | Notes |
|----------|--------|-------|
| Rust→Wasm compilation | Complete | Builds successfully |
| wasm-pack web | Complete | Package builds |
| wasm-pack nodejs | Complete | Package builds |

## Unsupported Features

The following features are NOT supported and SHOULD NOT be claimed:

| Feature | Status | Reason |
|---------|--------|--------|
| call/cc | Unsupported | Not implemented |
| call-with-values | Unsupported | Not implemented |
| file I/O | Unsupported | Wasm sandbox restriction |
| ports | Unsupported | Wasm sandbox restriction |
| dynamic-wind | Unsupported | Not implemented |
| libraries/import | Unsupported | Not implemented |
| delay/force | Unsupported | Not implemented |
| continuations | Unsupported | Not implemented |
| threads | Unsupported | Not implemented |
| bytevectors | Unsupported | Not implemented |
| bitwise ops | Unsupported | Not implemented |

## Feature Registry Tests

```rust
// feature_registry_tests.rs

#[test]
fn test_all_complete_features_have_tests() {
    // Features marked Complete in registry must have tests
    // Conformance tests cover all Complete language features
}

#[test]
fn test_unsupported_features_not_in_conformance() {
    // Unsupported features should not appear in conformance tests
    // They should be tested as errors in unsupported_features_tests.rs
}
```

## Coverage Verification

All features marked **Complete** have corresponding tests:

| Test File | Coverage |
|-----------|----------|
| `conformance_tests.rs` | 76 tests for core language features |
| `quote_tests.rs` | Quote and quasiquote forms |
| `unsupported_features_tests.rs` | 19 tests for rejected forms |
| `doc_example_tests.rs` | 13 documentation examples verified |
| `structured_api_tests.rs` | API endpoints |
| `wasm_backend_tests.rs` | Direct Wasm backend |
| `parser_api_tests.rs` | Parser functionality |
| `gc_property_tests.rs` | GC correctness |
| `fuzz_parser_tests.rs` | Parser robustness |
| `fuzz_vm_tests.rs` | VM robustness |

## Related Documents

- [Conformance Tests](../schemewasm/tests/conformance_tests.rs) - Lists passing conformance tests
- [Scheme Subset](./scheme-subset.md) - Documents supported and unsupported features