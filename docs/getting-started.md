# Getting Started with Scheme Wasm

This guide covers installing, building, and using Scheme Wasm.

## Prerequisites

- Rust 1.70+ (with `wasm32-unknown-unknown` target for Wasm builds)
- `wasm-pack` for building Wasm packages
- Node.js or a browser for running Wasm

## Install Rust

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup target add wasm32-unknown-unknown
```

## Install wasm-pack

```sh
cargo install wasm-pack
```

## Build

### Native (for testing)

```sh
cargo build
```

### Wasm packages

```sh
# Web target (for browsers)
wasm-pack build schemewasm --target web --out-dir pkg

# Node.js target
wasm-pack build schemewasm --target nodejs --out-dir pkg-node
```

## Test

```sh
cargo test
```

## First Evaluation

### Browser

1. Serve the repository root:
   ```sh
   python3 -m http.server 8080
   ```
2. Open `http://localhost:8080/examples/browser.html`
3. Enter Scheme code like `(+ 2 3)` and click "Eval"

### Node.js

```javascript
const { Scheme } = require('./pkg-node/schemewasm.js');

const scheme = new Scheme();
console.log(scheme.eval('(+ 2 3)')); // "5"
console.log(scheme.eval('(if #t "yes" "no")')); // "yes"
console.log(scheme.eval('(lambda (x) (* x x))')); // "#<closure>"
```

## Supported Forms

### Arithmetic
```scheme
(+ 1 2)        ; 3
(- 5 3)        ; 2
(* 4 5)        ; 20
(/ 10 2)       ; 5
(< 1 2)        ; #t
(= 3 3)        ; #t
```

### Local Bindings
```scheme
(let ((x 1) (y 2)) (+ x y))  ; 3
(let* ((x 1) (y x)) (+ x y))  ; 2
(letrec ((is-even? (lambda (n)
           (if (= n 0) #t
               (is-odd? (- n 1)))))
         (is-odd? (lambda (n)
           (if (= n 0) #f
               (is-even? (- n 1))))))
  (is-even? 4))  ; #t
```

## Not Supported Features

The following features are NOT supported due to Wasm sandbox limitations or design decisions:

| Feature | Reason |
|---------|--------|
| File I/O (`open-input-file`, etc.) | Wasm cannot access filesystem |
| Ports | Sandboxed environment |
| `call/cc` | Requires continuation support |
| `call-with-values` | Not implemented |
| `dynamic-wind` | Not implemented |
| `import`/libraries | Module system not implemented |
| `delay`/`force` | Not implemented |
| Threads | Single-threaded environment |
| Bytevectors | Not implemented |
| Bitwise ops | Not implemented |

See [feature-registry.md](feature-registry.md) for full list.

### Special Forms
```scheme
(if condition then-part else-part)
(quote datum)
(lambda (args...) body...)
(define name value)
(set! name value)
(begin expr...)
(let ((name value)...) body...)
```

### Examples
```scheme
(define factorial
  (lambda (n)
    (if (= n 0)
        1
        (* n (factorial (- n 1)))))

(factorial 5)  ; 120
```

## Limitations

- No I/O ports (Wasm sandbox restrictions)
- No `call/cc` (continuations)
- No file I/O
- Single-threaded execution

## Troubleshooting

### wasm-pack not found
Ensure `$HOME/.cargo/bin` is in your PATH:
```sh
export PATH="$HOME/.cargo/bin:$PATH"
```

### Wasm build fails
Check that `wasm32-unknown-unknown` target is installed:
```sh
rustup target add wasm32-unknown-unknown
```

### Browser shows "Scheme not initialized"
Ensure the Wasm module is fully loaded before calling methods:
```javascript
await init();
const scheme = new Scheme();
```