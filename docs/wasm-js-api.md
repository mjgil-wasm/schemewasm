# Wasm JS API Documentation

This document describes the JavaScript API for schemewasm when used in browsers or Node.js.

## Installation

### Browser (ES Modules)

```javascript
import init, { Scheme } from './pkg/schemewasm.js';

await init();
const scheme = new Scheme();
```

### Node.js

```javascript
const { Scheme } = require('./pkg-node/schemewasm.js');
const scheme = new Scheme();
```

## Scheme Class

### Constructor

```javascript
new Scheme()
```

Creates a new Scheme interpreter instance with a fresh VM and heap.

**Returns**: A new `Scheme` instance.

**Example**:
```javascript
const scheme = new Scheme();
```

### eval(source)

```javascript
scheme.eval(source: string): string
```

Evaluates Scheme source code and returns the result as a string.

**Parameters**:
- `source` (string): Scheme source code to evaluate

**Returns**: The result as a string, or throws `JsValue` on error.

**Example**:
```javascript
scheme.eval('(+ 2 3)')        // "5"
scheme.eval('(if #t "yes" "no")')  // "yes"
scheme.eval('(lambda (x) x)')  // "#<closure>"
```

**Errors**: Throws a JavaScript error (JsValue) on:
- Parse errors
- Compile errors
- Runtime errors (undefined variable, type mismatch, etc.)

### evalStructured(source)

```javascript
scheme.evalStructured(source: string): string
```

Evaluates Scheme source code and returns a structured JSON result for programmatic access.

**Parameters**:
- `source` (string): Scheme source code to evaluate

**Returns**: A JSON string with the following structure:

```json
{
  "tag": "number",
  "value": "42",
  "details": { "type": "Number", "value": 42 }
}
```

**Tags and Details**:

| Tag | Details.type | Description |
|-----|--------------|-------------|
| `"nil"` | - | Nil value `()` |
| `"boolean"` | `"Boolean"` | Boolean `#t` or `#f` |
| `"number"` | `"Number"` | Numeric value |
| `"character"` | `"String"` | Character value |
| `"symbol"` | `"String"` | Symbol name |
| `"string"` | `"String"` | String content |
| `"pair"` | - | Pair (list structure) |
| `"vector"` | - | Vector |
| `"closure"` | - | Lambda closure |
| `"native"` | - | Native procedure |
| `"error"` | `"Error"` | Error with message |

**Example**:
```javascript
const result = JSON.parse(scheme.evalStructured('(+ 2 3)'));
console.log(result.tag);    // "number"
console.log(result.details.value); // 3
```

### reset()

```javascript
scheme.reset(): void
```

Resets the Scheme interpreter to its initial state.

- Clears the heap
- Resets the VM state
- Clears all global bindings

**Example**:
```javascript
scheme.eval('(define x 42)');
scheme.reset();
scheme.eval('x');  // Error: undefined variable
```

## Error Handling

Errors from `eval` are thrown as JavaScript exceptions:

```javascript
try {
  scheme.eval('(+ "not" "a number")');
} catch (e) {
  console.log(e);  // "runtime error: add expects two numbers"
}
```

## Browser Usage Example

```html
<!DOCTYPE html>
<html>
<head>
  <title>Scheme Eval</title>
</head>
<body>
  <textarea id="code">(+ 2 3)</textarea>
  <button onclick="run()">Eval</button>
  <pre id="output"></pre>

  <script type="module">
    import init, { Scheme } from './pkg/schemewasm.js';

    let scheme;

    async function init() {
      await init();
      scheme = new Scheme();
    }

    function run() {
      try {
        const result = scheme.eval(document.getElementById('code').value);
        document.getElementById('output').textContent = result;
      } catch (e) {
        document.getElementById('output').textContent = 'Error: ' + e;
      }
    }
  </script>
</body>
</html>
```

## Node.js Usage Example

```javascript
const { Scheme } = require('./pkg-node/schemewasm.js');

const scheme = new Scheme();

// Simple evaluation
console.log(scheme.eval('(+ 2 3)'));  // "5"

// Using structured results
const result = JSON.parse(scheme.evalStructured('(* 6 7)'));
console.log(result.details.value);  // 42

// Error handling
try {
  scheme.eval('(define 42)');
} catch (e) {
  console.error('Error:', e);
}

// Reset
scheme.eval('(define x 100)');
scheme.reset();
try {
  scheme.eval('x');
} catch (e) {
  console.error('After reset, x is undefined');
}
```

## TypeScript Support

TypeScript declarations are generated automatically:

```typescript
import { Scheme } from './pkg/schemewasm';

const scheme = new Scheme();
const result: string = scheme.eval('(+ 1 2)');
```

## Memory Management

The Wasm module manages its own linear memory. You don't need to manually allocate or free memory - the `__wbindgen_malloc` and `__wbindgen_free` functions are exported for internal use and for raw ABI users.

## Structured Result Format

For programmatic access to Scheme values, use `evalStructured`:

| Scheme Value | tag | details.value |
|--------------|-----|---------------|
| `()` | `"nil"` | - |
| `#t` | `"boolean"` | `true` |
| `#f` | `"boolean"` | `false` |
| `42` | `"number"` | `42` |
| `"hello"` | `"string"` | `"hello"` |
| `'sym` | `"symbol"` | `"sym"` |

## Notes

- All numbers are f64 (IEEE 754 double precision)
- Strings use UTF-8 encoding
- Symbols are interned (same symbol name = same object)
- Pairs are heap-allocated with car/cdr components