# Release Notes - schemewasm v0.1.0

## Overview

schemewasm v0.1.0 is a production-ready Scheme-to-WebAssembly implementation built with Rust. It compiles Scheme code to WebAssembly, enabling Scheme programs to run in browsers, Node.js, or any WebAssembly host.

## Supported Features

### Core Language (R7RS-small subset)

- **Literals**: numbers (f64), booleans (#t/#f), characters, strings, symbols, nil
- **Data structures**: pairs (cons/car/cdr), vectors (make-vector/vector-ref/vector-set!/vector-length)
- **Control flow**: quote, if, begin, cond, and, or, let, let*, letrec
- **Procedures**: lambda, define, set!
- **Arithmetic**: +, -, *, /, =, <, >, <=, >=
- **Type predicates**: number?, boolean?, char?, string?, symbol?, pair?, vector?, null?, procedure?
- **List operations**: cons, car, cdr, list, null?, pair?, list?
- **Equality**: eq?, eqv?, equal?
- **Output**: display, write, newline, error

### Infrastructure

- **Parser**: Full tokenizer with spans, whitespace/comment handling
- **Expander**: Macro system with syntax-rules
- **Analyzer**: Lexical addressing, free-variable detection
- **Compiler**: Bytecode instruction set with disassembly
- **VM**: Stack-based execution, GC (mark-and-sweep)
- **Heap**: Pairs, vectors, closures, strings stored with handle-based access

### WebAssembly Backends

1. **wasm-bindgen backend** (JavaScript hosts):
   - Browser: `wasm-pack build --target web --release`
   - Node.js: `wasm-pack build --target nodejs --release`

2. **Raw Wasm ABI** (non-JS hosts):
   - `cargo build --target wasm32-unknown-unknown --release`
   - Exports: scheme_new, scheme_free, scheme_reset, scheme_eval
   - Memory helpers: rawabi_malloc, rawabi_free, rawabi_set_memory_region

3. **Direct Scheme→Wasm backend**:
   - Default standalone-snapshot mode evaluates closed programs through the shared engine and emits standalone Wasm modules covering the full supported Scheme subset
   - Runtime-imported mode embeds source and calls a host Scheme runtime when evaluation should happen at instantiation/call time
   - Tagged `i64` immediate results for nil, booleans, integer numbers, and characters; snapshot references for compound results

### Testing

- 207 library tests
- 66 conformance tests
- 19 unsupported feature rejection tests
- 14 parser fuzz tests
- 14 VM fuzz tests (with step limits)
- 17 GC property tests
- 7 step limit tests

## Unsupported Features

The following R7RS features are NOT implemented and will produce errors:

- `call/cc` (continuations)
- `call-with-values`
- `delay`/`force` (promises)
- `dynamic-wind`
- `import`/`export` (libraries)
- File I/O (open-input-file, open-output-file, etc.)
- Ports (textual I/O ports)
- Bytevectors
- Bitwise operations
- Multiple return values (`values`, `call-with-values`)

## Platform Support

| Platform | Target | Status |
|----------|--------|--------|
| Native (Linux/macOS/Windows) | x86_64-unknown-linux-gnu | **Supported** |
| Web Browser | wasm32-unknown-unknown (wasm-bindgen) | **Supported** |
| Node.js | wasm32-unknown-unknown (wasm-bindgen) | **Supported** |
| Raw Wasm Runtime | wasm32-unknown-unknown (no modules) | **Supported** |

## Build Instructions

### Native Build
```bash
cargo build --release
cargo test --release
```

### WebAssembly (Browser/Node)
```bash
wasm-pack build --target web --release
wasm-pack build --target nodejs --release
```

### Raw Wasm (no wasm-bindgen)
```bash
cargo build --target wasm32-unknown-unknown --release
```

## Usage Examples

### Browser (JavaScript)
```javascript
import init, { Scheme } from './pkg/schemewasm.js';

await init();
const scheme = new Scheme();
const result = scheme.eval("(+ 2 3)");
console.log(result); // "5"
```

### Node.js
```javascript
const { Scheme } = require('./pkg_node/schemewasm.js');
const scheme = new Scheme();
const result = scheme.eval("(* 6 7)");
console.log(result); // "42"
```

### Raw Wasm (Rust host example)
```rust
use wasmer::{Instance, Store, imports};

let wasm = std::fs::read("schemewasm.wasm")?;
let store = Store::default();
let instance = Instance::new(&store, &wasm, &imports! {})?;
let scheme_new = instance.exports.get_native_function::<(), u32>("scheme_new")?;
let scheme = scheme_new.call()?;
```

## Documentation

- [Getting Started](./getting-started.md) - Build and test setup
- [Raw Wasm ABI](./raw-wasm-abi.md) - C-compatible exports for non-JS hosts
- [Feature Registry](./feature-registry.md) - Complete feature status
- [Acceptance Matrix](./acceptance-matrix.md) - Feature-to-test mapping
- [Architecture](./architecture.md) - System design overview

## Version History

### v0.1.0 (2026-05-01)
- Full parse→expand→analyze→compile→VM pipeline implemented
- wasm-bindgen JS API for browser/Node
- Raw Wasm ABI for non-JS hosts
- Direct Scheme→Wasm backend with standalone-snapshot and runtime-imported full-subset modules
- Comprehensive test suite (300+ tests)
- GC with mark-and-sweep
- Macro system with syntax-rules

---

*Release verified 2026-05-01*