# Direct Wasm Backend

The `schemewasm-direct-wasm` crate has three generation modes.

## Standalone-snapshot mode

This is the default mode. It accepts closed programs in the full supported Scheme subset by evaluating the program with the shared engine at compile time, then emitting a standalone Wasm module that embeds the final result string and captured output.

Default exports:

```text
export "scheme_entry"      func() -> i64
export "scheme_result_ptr" func() -> i32
export "scheme_result_len" func() -> i32
export "scheme_output_ptr" func() -> i32
export "scheme_output_len" func() -> i32
export "memory"            memory
```

`scheme_entry` returns a tagged `i64`. Nil, booleans, finite integer numbers, and characters are returned as immediates. Strings, non-integer numbers, lists, vectors, symbols, errors, and other compound results are represented as tagged snapshot references; hosts can read the Scheme `write` result from `scheme_result_ptr`/`scheme_result_len`. Output captured from `display`, `write`, and `newline` is available from `scheme_output_ptr`/`scheme_output_len`.

This mode is appropriate for closed programs. Interactive programs that need persistent definitions or mutation across host calls should use `schemewasm-engine`, `schemewasm-wasm-api`, or `schemewasm-rawabi`.

## Runtime-imported mode

`DirectWasmBackend::runtime_imported()` emits a smaller module that embeds UTF-8 Scheme source in imported memory and calls a host-provided runtime evaluator from `scheme_entry`.

Required imports by default:

```text
import "schemewasm_runtime" "memory"      memory(min_pages)
import "schemewasm_runtime" "eval_source" func(ptr:i32, len:i32, max_steps:i32, max_output_bytes:i32) -> i64
```

Exports:

```text
export "scheme_entry"      func() -> i64
export "scheme_source_ptr" func() -> i32
export "scheme_source_len" func() -> i32
export "memory"            memory
```

A host runtime reads the embedded source bytes and evaluates them with the normal Scheme engine.

## Standalone-immediate mode

`DirectWasmBackend::standalone_immediate()` emits a no-import Wasm module for simple immediate-result expressions: nil, booleans, finite integer numbers, characters, `begin`, `if`, `not`, and numeric/comparison primitive calls. It deliberately rejects variables, definitions, mutation, lambdas, strings, symbols, pairs/lists, vectors, closures, and output. Use standalone-snapshot or runtime-imported mode for the full subset.
