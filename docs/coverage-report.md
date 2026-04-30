# Scheme Feature Coverage Report

Generated: 2026-05-17

## Overview

This report assesses test coverage for Scheme language features in schemewasm,
using MIT Scheme as the reference implementation for correct behavior.

**Total test count:** 636 tests across 32 test files
**Conformance tests:** 76 tests covering core language features

---

## Well-Tested Features (76 conformance tests)

### Literals
| Feature | Tested | Notes |
|---------|--------|-------|
| Integers | ✓ | 42, -7 |
| Floats | ✓ | 3.14 |
| Booleans | ✓ | #t, #f, case-insensitive |
| Nil | ✓ | () |
| Characters | ✓ | #\a, #\space, #\newline |
| Strings | ✓ | "hello" |
| Symbols | ✓ | 'foo, '+, '<= |

### Arithmetic
| Feature | Tested | Notes |
|---------|--------|-------|
| + | ✓ | n-ary, two args |
| - | ✓ | binary and n-ary |
| * | ✓ | n-ary |
| / | ✓ | returns float for non-integer |

### Comparisons
| Feature | Tested | Notes |
|---------|--------|-------|
| = | ✓ | numeric equality |
| < | ✓ | less than |
| > | ✓ | greater than |
| <= | ✓ | less or equal (via and/if) |
| >= | ✓ | greater or equal (via and/if) |

### Control Flow
| Feature | Tested | Notes |
|---------|--------|-------|
| if | ✓ | true/false branches |
| cond | ✓ | single clause, else, multi-clause |
| and | ✓ | short-circuit, 0 args returns #t |
| or | ✓ | short-circuit, 0 args returns #f |
| begin | ✓ | sequential evaluation |

### Bindings
| Feature | Tested | Notes |
|---------|--------|-------|
| define variable | ✓ | (define x 42) |
| define function | ✓ | (define (f x) ...) |
| set! | ✓ | mutation |
| let | ✓ | single and multi-binding |
| let* | ✓ | sequential binding |
| letrec | ✓ | mutually recursive |

### Lambdas & Closures
| Feature | Tested | Notes |
|---------|--------|-------|
| lambda | ✓ | basic and multi-arg |
| closure capture | ✓ | captures from outer scope |

### Quote
| Feature | Tested | Notes |
|---------|--------|-------|
| 'symbol | ✓ | (quote symbol) |
| '(1 2 3) | ✓ | (quote list) |
| ''x | ✓ | nested quote |

### List Operations
| Feature | Tested | Notes |
|---------|--------|-------|
| cons | ✓ | pair construction |
| car | ✓ | first element |
| cdr | ✓ | rest of list |
| list | ✓ | variadic list construction |
| null? | ✓ | nil detection |
| pair? | ✓ | pair detection |
| list? | ✓ | proper list detection |

### Type Predicates
| Feature | Tested | Notes |
|---------|--------|-------|
| boolean? | ✓ | |
| number? | ✓ | |
| symbol? | ✓ | |
| string? | ✓ | |
| char? | ✓ | |
| vector? | ✓ | |
| procedure? | ✓ | |

### String Operations
| Feature | Tested | Notes |
|---------|--------|-------|
| string-length | ✓ | |
| string-ref | ✓ | |

### Equality
| Feature | Tested | Notes |
|---------|--------|-------|
| eq? | ✓ | |
| eqv? | ✓ | |
| equal? | ✓ | |

### Vectors
| Feature | Tested | Notes |
|---------|--------|-------|
| make-vector | ✓ | |
| vector | ✓ | |
| vector-length | ✓ | |
| vector-ref | ⚠ | marked as incomplete |
| vector? | ✓ | |

### I/O
| Feature | Tested | Notes |
|---------|--------|-------|
| display | ✓ | strings, numbers, lists, symbols |
| write | ✓ | with quotes for strings |
| newline | ✓ | |

### Other
| Feature | Tested | Notes |
|---------|--------|-------|
| error | ✓ | error reporting |
| not | ✓ | truthiness negation |

---

## Missing or Incomplete Tests

### Quasiquote System
| Feature | Status | Notes |
|---------|--------|-------|
| quasiquote (`) | ⚠ | parsing works, runtime not tested |
| unquote (,) | ⚠ | parsing works, runtime not tested |
| unquote-splicing (,@) | ⚠ | parsing works, runtime not tested |

**Priority:** Medium - Common in Scheme code

### Named Let
| Feature | Status | Notes |
|---------|--------|-------|
| (let name ((x 1)) ...) | ❌ | Not tested |
| Named let recursion | ❌ | Not tested |

**Priority:** Medium - Important for iteration

### Do Loops
| Feature | Status | Notes |
|---------|--------|-------|
| (do ((x 1 (+ x 1))) ((x > 5) x) ...) | ❌ | Not tested |

**Priority:** Low - letrec/named let can substitute

### Rest Arguments
| Feature | Status | Notes |
|---------|--------|-------|
| (lambda args ...)) | ❌ | Not tested |
| (define (f . rest) ...) | ❌ | Not tested |

**Priority:** Medium - Common in practical code

### Higher-Order Functions
| Feature | Status | Notes |
|---------|--------|-------|
| map | ❌ | Not tested |
| for-each | ❌ | Not tested |
| apply | ❌ | Not tested |

**Priority:** High - Core to Scheme style

### List Utilities
| Feature | Status | Notes |
|---------|--------|-------|
| append | ❌ | Not tested |
| reverse | ❌ | Not tested |
| length | ❌ | Not tested |
| assoc | ❌ | Not tested |
| memq | ❌ | Not tested |
| member | ❌ | Not tested |

**Priority:** High - Basic library functions

### String Operations
| Feature | Status | Notes |
|---------|--------|-------|
| string-append | ❌ | Not tested |
| substring | ❌ | Not tested |
| string-copy | ❌ | Not tested |
| string= | ❌ | Not tested |
| string-ci=? | ❌ | Not tested |

**Priority:** Medium

### Continuations
| Feature | Status | Notes |
|---------|--------|-------|
| call/cc | ❌ | Marked as unsupported |
| call-with-current-continuation | ❌ | Not implemented |
| dynamic-wind | ❌ | Not implemented |

**Priority:** Low - Advanced feature

### Multiple Values
| Feature | Status | Notes |
|---------|--------|-------|
| values | ❌ | Not tested |
| receive | ❌ | Not tested |

**Priority:** Medium

### Eval
| Feature | Status | Notes |
|---------|--------|-------|
| eval | ❌ | Meta-circular evaluation |
| scheme-report-environment | ❌ | Not implemented |
| null-environment | ❌ | Not implemented |

**Priority:** Low - Meta-circular capability

### Exactness
| Feature | Status | Notes |
|---------|--------|-------|
| exact? | ❌ | Not tested |
| inexact? | ❌ | Not tested |
| exact | ❌ | Not tested |
| inexact | ❌ | Not tested |

**Priority:** Low - Numeric tower not fully supported

---

## Recommendations

### High Priority (Should add tests)
1. **List utilities**: append, reverse, length, assoc, memq, member
2. **Higher-order functions**: map, for-each, apply
3. **Quasiquote runtime**: `x`, ,x, ,@x full runtime tests

### Medium Priority
4. **Named let**: Iteration via named let
5. **String operations**: string-append, substring, string-copy, string=
6. **Rest arguments**: lambda and define with rest args

### Low Priority
7. **Do loops**: Traditional iteration construct
8. **Multiple values**: values/receive
9. **Exactness**: Numeric tower completion

---

## Test Infrastructure

- **32 test files** in `schemewasm/tests/`
- **636 total tests** across all files
- **76 conformance tests** directly comparing implementation to expected behavior
- Tests use MIT Scheme for reference validation

### Test File Organization
```
conformance_tests.rs      - 76 tests (core language features)
wasm_backend_tests.rs     - 75 tests (Wasm generation)
expand_snapshot_tests.rs  - 37 tests (macro expansion)
roundtrip_tests.rs        - 40 tests (parse→display roundtrip)
value_tests.rs           - 32 tests (value operations)
value_types_tests.rs     - 28 tests (type system)
ast_tests.rs             - 26 tests (AST parsing)
doc_example_tests.rs     - 13 tests (documentation examples)
structured_api_tests.rs  - 16 tests (JSON API)
+ 22 more files for specialized testing
```

---

## Line Coverage (cargo-tarpaulin)

**Overall: 59.45%** (4466/7512 lines)

| Crate | Lines | Coverage |
|-------|-------|----------|
| schemewasm (main) | ~1800 | ~52% |
| schemewasm-core | 192 | 54.7% |
| schemewasm-reader | 365 | 56.2% |
| schemewasm-expand | 302 | 48.0% |
| schemewasm-analyze | 147 | 48.3% |
| schemewasm-bytecode | 176 | 42.6% |
| schemewasm-vm | 744 | 36.3% |
| schemewasm-compiler | 231 | 0.0% |
| schemewasm-engine | 829 | 45.4% |
| schemewasm-direct-wasm | 488 | 74.8% |

### Low Coverage Areas (Priority for Improvement)

| File | Coverage | Notes |
|------|-----------|-------|
| schemewasm-compiler/src/lib.rs | 0% | All functions untested |
| schemewasm-rawabi/src/lib.rs | 0% | Stub crate |
| schemewasm-vm/src/lib.rs | 36.3% | VM execution coverage low |
| schemewasm-analyze/src/lib.rs | 48.3% | Analysis passes need more tests |
| schemewasm-expand/src/lib.rs | 48.0% | Expander macros need coverage |

### Generated Reports

- `coverage/lcov.info` - LCOV format for integration with CI tools
- `coverage/tarpaulin-report.html` - HTML report for manual review

### Improving Coverage

1. **High impact**: Add tests for compiler.rs (currently 0% coverage)
2. **Medium impact**: Expand VM instruction tests
3. **Quick wins**: Add tests for unimplemented_tests.rs functions once implemented