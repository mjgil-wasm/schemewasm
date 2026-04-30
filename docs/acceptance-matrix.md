# Acceptance Test Matrix

## Overview

This document maps every supported feature to its corresponding test(s). Every language feature, API endpoint, and backend component must have at least one automated test.

## Test File Legend

| Test File | Description |
|-----------|-------------|
| conformance_tests.rs | 66+ tests for core Scheme semantics |
| unsupported_features_tests.rs | 19 tests verifying unsupported features fail correctly |
| parser_api_tests.rs | Parser API tests |
| parser_error_tests.rs | Error handling tests |
| expand_snapshot_tests.rs | Expansion snapshot tests |
| value_tests.rs | Value representation tests |
| gc_property_tests.rs | GC correctness tests |
| fuzz_parser_tests.rs | Parser fuzz tests |
| fuzz_vm_tests.rs | VM fuzz tests |
| vm_step_limit_tests.rs | Step limit tests |

## Language Feature Matrix

### Core Forms

| Feature | Test(s) | Status |
|---------|---------|--------|
| quote | quote_tests.rs: test_quote_basic, test_quasiquote, test_unquote, etc. | PASS |
| if | conformance_tests.rs: test_if_true, test_if_false | PASS |
| begin | conformance_tests.rs: test_begin | PASS |
| define | conformance_tests.rs: test_define | PASS |
| lambda | conformance_tests.rs: test_lambda_basic, test_lambda_scope | PASS |
| let | conformance_tests.rs: test_let_basic, test_let_scope | PASS |
| let* | conformance_tests.rs: test_letstar | PASS |
| letrec | conformance_tests.rs: test_letrec | PASS |
| set! | conformance_tests.rs: test_set | PASS |
| and | conformance_tests.rs: test_and | PASS |
| or | conformance_tests.rs: test_or | PASS |
| cond | conformance_tests.rs: test_cond | PASS |

### Data Types

| Feature | Test(s) | Status |
|---------|---------|--------|
| numbers | conformance_tests.rs: test_numeric_literal, test_arithmetic | PASS |
| booleans | conformance_tests.rs: test_boolean | PASS |
| characters | conformance_tests.rs: test_character | PASS |
| strings | conformance_tests.rs: test_string_literal | PASS |
| symbols | conformance_tests.rs: test_symbol | PASS |
| pairs/cons | conformance_tests.rs: test_cons, test_car, test_cdr | PASS |
| vectors | conformance_tests.rs: test_vector | PASS |
| closures | conformance_tests.rs: test_lambda_basic | PASS |
| nil | conformance_tests.rs: test_nil | PASS |

### Operations

| Feature | Test(s) | Status |
|---------|---------|--------|
| + | conformance_tests.rs: test_arithmetic | PASS |
| - | conformance_tests.rs: test_arithmetic | PASS |
| * | conformance_tests.rs: test_arithmetic | PASS |
| / | conformance_tests.rs: test_arithmetic | PASS |
| = | conformance_tests.rs: test_numeric_comparison | PASS |
| < | conformance_tests.rs: test_numeric_comparison | PASS |
| > | conformance_tests.rs: test_numeric_comparison | PASS |
| <= | conformance_tests.rs: test_numeric_comparison | PASS |
| >= | conformance_tests.rs: test_numeric_comparison | PASS |
| cons | conformance_tests.rs: test_cons | PASS |
| car | conformance_tests.rs: test_car | PASS |
| cdr | conformance_tests.rs: test_cdr | PASS |
| list | conformance_tests.rs: test_list | PASS |
| null? | conformance_tests.rs: test_null_predicate | PASS |
| pair? | conformance_tests.rs: test_pair_predicate | PASS |
| number? | conformance_tests.rs: test_number_predicate | PASS |
| boolean? | conformance_tests.rs: test_boolean_predicate | PASS |
| char? | conformance_tests.rs: test_char_predicate | PASS |
| string? | conformance_tests.rs: test_string_predicate | PASS |
| symbol? | conformance_tests.rs: test_symbol_predicate | PASS |
| vector? | conformance_tests.rs: test_vector_predicate | PASS |
| procedure? | conformance_tests.rs: test_procedure_predicate | PASS |

### Vector Operations

| Feature | Test(s) | Status |
|---------|---------|--------|
| make-vector | conformance_tests.rs: test_make_vector | PASS |
| vector | conformance_tests.rs: test_vector | PASS |
| vector-ref | conformance_tests.rs: test_vector_ref | PASS |
| vector-set! | conformance_tests.rs: test_vector_set | PASS |
| vector-length | conformance_tests.rs: test_vector_length | PASS |
| vector? | conformance_tests.rs: test_vector_predicate | PASS |

### Type Predicates

| Feature | Test(s) | Status |
|---------|---------|--------|
| number? | conformance_tests.rs | PASS |
| boolean? | conformance_tests.rs | PASS |
| char? | conformance_tests.rs | PASS |
| string? | conformance_tests.rs | PASS |
| symbol? | conformance_tests.rs | PASS |
| vector? | conformance_tests.rs | PASS |
| procedure? | conformance_tests.rs | PASS |
| null? | conformance_tests.rs | PASS |
| pair? | conformance_tests.rs | PASS |

## API Test Matrix

### Scheme struct

| Method | Test(s) | Status |
|-------|---------|--------|
| eval | structured_api_tests.rs: test_eval_* | PASS |
| eval_structured | structured_api_tests.rs: test_eval_structured_* | PASS |
| reset | structured_api_tests.rs: test_reset | PASS |
| set_max_steps | vm_step_limit_tests.rs | PASS |
| get_step_count | vm_step_limit_tests.rs | PASS |

### Error Handling

| Error Type | Test(s) | Status |
|-----------|---------|--------|
| parse errors | parser_error_tests.rs | PASS |
| expand errors | expand_error_tests.rs | PASS |
| compile errors | compile_error_tests.rs | PASS |
| runtime errors | error_tests.rs | PASS |
| unsupported features | unsupported_features_tests.rs | PASS |

## Backend Test Matrix

### Wasm Backend

| Component | Test(s) | Status |
|-----------|---------|--------|
| wasm build | wasm_backend_tests.rs | PASS |
| wasm-pack web | external smoke test | PASS |
| wasm-pack nodejs | external smoke test | PASS |
| raw wasm validate | external | PASS |

### GC

| Component | Test(s) | Status |
|-----------|---------|--------|
| mark phase | gc_property_tests.rs | PASS |
| sweep phase | gc_property_tests.rs | PASS |
| root collection | gc_property_tests.rs | PASS |
| cycle handling | gc_property_tests.rs: test_gc_cyclic_data | PASS |
| heap ref marking | gc_property_tests.rs | PASS |

### VM

| Component | Test(s) | Status |
|-----------|---------|--------|
| bytecode execution | conformance_tests.rs | PASS |
| step limits | vm_step_limit_tests.rs | PASS |
| infinite loop prevention | fuzz_vm_tests.rs | PASS |
| GC integration | gc_property_tests.rs | PASS |

### Parser

| Component | Test(s) | Status |
|-----------|---------|--------|
| tokenization | parser_api_tests.rs | PASS |
| parsing | parser_api_tests.rs | PASS |
| error handling | parser_error_tests.rs | PASS |
| whitespace handling | parser_api_tests.rs | PASS |
| fuzz testing | fuzz_parser_tests.rs | PASS |

## Coverage Verification

To verify all features have tests, run:

```bash
# Generate coverage report
cargo test --release 2>&1 | grep -E "test result|running"

# Verify no feature is marked complete without tests
# (Manual audit via this document)
```

## Related Documents

- [Feature Registry](./feature-registry.md) - Lists all features with status
- [Conformance Tests](../schemewasm/tests/conformance_tests.rs) - Core conformance tests