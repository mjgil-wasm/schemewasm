# Contributor Guide

Thank you for contributing to schemewasm! This guide covers the development workflow, testing, and style guidelines.

## Development Setup

### Prerequisites

- Rust (latest stable)
- `wasm-pack` for Wasm builds
- Git

### Clone and Build

```bash
git clone https://github.com/mjgil/schemewasm.git
cd schemewasm
cargo build --release
```

### Running Tests

```bash
# All tests
cargo test --lib

# With verbose output
cargo test --lib -- --nocapture

# Specific test module
cargo test --lib gc::tests

# Integration tests
cargo test --test '*'
```

### Building Wasm

```bash
# Browser target
wasm-pack build --target web --release

# Node.js target
wasm-pack build --target nodejs --release
```

## Code Style

### Rust Formatting

We use `rustfmt` for code formatting:

```bash
cargo fmt --check  # Check formatting
cargo fmt          # Apply formatting
```

### Linting

Clippy is used for linting:

```bash
cargo clippy --all-targets -- -D warnings
```

### Documentation

Public APIs should have doc comments:

```rust
/// Evaluates Scheme source and returns the result as a string.
///
/// # Errors
/// Returns an error if the source cannot be parsed or evaluated.
///
/// # Example
/// ```
/// let result = scheme.eval("(+ 2 3)")?;
/// assert_eq!(result, "5");
/// ```
pub fn eval(&mut self, source: &str) -> Result<String, JsValue>
```

Run `cargo doc` to build documentation locally:

```bash
cargo doc --no-deps --open
```

## Project Structure

```
schemewasm/
├── Cargo.toml           # Workspace manifest
├── docs/                # Documentation
│   ├── getting-started.md
│   ├── scheme-subset.md
│   ├── bytecode.md
│   ├── wasm-js-api.md
│   ├── raw-wasm-abi.md
│   ├── gc.md
│   └── architecture.md
├── schemewasm/           # Main crate
│   └── src/
│       ├── lib.rs       # Wasm public API
│       ├── scheme.rs    # Scheme struct
│       ├── vm.rs        # Virtual machine
│       ├── compiler.rs  # Bytecode compiler
│       ├── bytecode.rs  # Instruction set
│       ├── value.rs     # Value enum
│       ├── heap.rs      # Heap and GC
│       ├── gc.rs        # GC module
│       ├── prim.rs      # Primitives
│       ├── reader.rs    # Tokenizer/parser
│       ├── expand.rs    # Macro expansion
│       ├── analyze.rs   # Analysis passes
│       ├── ast.rs       # AST types
│       └── error.rs     # Error types
└── tests/               # Integration tests
```

## Module Responsibilities

| Module | Purpose |
|--------|---------|
| `reader` | Tokenization and S-expression parsing |
| `ast` | AST node definitions |
| `expand` | Macro expansion and desugaring |
| `analyze` | Lexical address resolution |
| `bytecode` | Instruction set and disassembly |
| `compiler` | Source to bytecode compilation |
| `vm` | Stack-based VM execution |
| `value` | Scheme value types and handles |
| `heap` | Heap allocation and GC |
| `gc` | Mark-and-sweep garbage collection |
| `prim` | Primitive procedure registry |
| `error` | Error types and reporting |

## Testing Guidelines

### Unit Tests

Unit tests live in `mod tests` blocks within each source file:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_heap_alloc() {
        let mut heap = Heap::new();
        let handle = heap.alloc(Value::Number(42.0));
        assert!(heap.is_valid(&handle));
    }
}
```

### Integration Tests

Integration tests live in `tests/` directory:

```rust
use schemewasm::scheme::Scheme;

#[test]
fn test_eval_simple_arithmetic() {
    let scheme = Scheme::new();
    let result = scheme.eval("(+ 2 3)").unwrap();
    assert_eq!(result, "5");
}
```

### Test Naming

- Unit tests: `test_<module>_<concept>`
- Integration tests: `test_<feature>_<scenario>`

### Benchmarks

Performance tests are available in `performance_tests.rs`:

```bash
# Run benchmarks (release mode)
cargo test --release --test performance_tests -- --nocapture

# Run with ignored long-running tests
cargo test --release --test performance_tests -- --ignored --nocapture
```

Benchmarks cover:
- Tail recursion (factorial, mutual recursion)
- Large list allocation
- Nested lambda closure depth
- Tree-structured recursion
- Large literal programs

See `performance_tests.rs` for the full benchmark suite.

## Commit Guidelines

### Commit Message Format

```
<type>: <short description>

<body (optional)>
```

Types: `feat`, `fix`, `docs`, `test`, `refactor`, `chore`

### Before Committing

1. Run `cargo fmt`
2. Run `cargo clippy --all-targets -- -D warnings`
3. Run `cargo test --lib`
4. Verify documentation builds with `cargo doc --no-deps`

## Feature Development

When implementing a new feature:

1. **Write tests first** - define expected behavior
2. **Implement** - write the code to pass tests
3. **Document** - add doc comments for public APIs
4. **Update docs** - update relevant documentation files
5. **Commit** - with clear message referencing any task numbers

### Feature Completion Checklist

Before marking a feature as complete:
- [ ] Implementation passes all tests
- [ ] `cargo test --lib` passes
- [ ] `cargo doc --no-deps` builds without warnings
- [ ] Documentation updated
- [ ] Task list updated if applicable

## Bug Reports

When fixing a bug:
1. Add a regression test that fails before the fix
2. Fix the bug
3. Verify the test passes
4. Commit with description of the bug

## Wasm-Specific Notes

### wasm-bindgen Exports

Use `#[wasm_bindgen]` for JavaScript-facing APIs:

```rust
#[wasm_bindgen]
impl Scheme {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Scheme { vm: Vm::new() }
    }

    pub fn eval(&mut self, source: String) -> Result<String, JsValue> {
        self.vm.eval_to_string(&source)
            .map_err(|e| JsValue::from_str(&e.to_string()))
    }
}
```

### Error Handling Across Wasm Boundary

Return `Result<T, JsValue>` for fallible operations. The `?` operator converts errors automatically.

### No Std in wasm32-unknown-unknown

If targeting raw Wasm, avoid:
- `println!` / `eprintln!`
- `File`, `std::io`
- Threading constructs

## Getting Help

- Open an issue for bugs or feature requests
- Check existing issues before duplicating
- For questions, use GitHub Discussions