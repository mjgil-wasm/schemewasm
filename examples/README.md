# Scheme Wasm Examples

This directory contains examples for using the schemewasm package.

## Browser Example

1. First, build the web package:
   ```sh
   wasm-pack build schemewasm --target web --out-dir pkg
   ```

2. Serve the `examples/` directory (or the repository root) using any HTTP server:
   ```sh
   # Using Python 3
   python3 -m http.server 8080

   # Using Node.js (npx)
   npx serve .
   ```

3. Open `browser.html` in your browser at the served URL.

## Node.js Example

1. Build the Node.js package:
   ```sh
   wasm-pack build schemewasm --target nodejs --out-dir pkg-node
   ```

2. Install the package:
   ```sh
   npm install ./pkg-node
   ```

3. Use in your Node.js code:
   ```javascript
   const { Scheme } = require('schemewasm');
   const scheme = new Scheme();
   const result = scheme.eval('(+ 2 3)');
   console.log(result); // "5"
   ```

## API

### `Scheme.eval(source: string): string`
Evaluates Scheme source code and returns the result as a string.
Throws `JsValue` on error.

### `Scheme.eval_structured(source: string): string`
Evaluates Scheme source code and returns a structured JSON result with:
- `tag`: Type tag (nil, number, boolean, string, etc.)
- `value`: String representation
- `details`: Optional typed details (Number, Boolean, String, List, Error)

### `Scheme.reset()`
Resets the Scheme interpreter to its initial state.

### `Scheme.new()`
Creates a new Scheme instance with a fresh VM and heap.

## Browser Smoke Tests

Open `browser-smoke-tests.html` in a browser to run the smoke test suite. The tests verify:
- Arithmetic operations
- Boolean values
- Quote and symbols
- Lambda and closures
- Define and variable access
- If conditionals
- List operations (cons, car)
- Nested expressions
- Recursive functions
- String literals
- Error handling
- Reset functionality
- Structured evaluation