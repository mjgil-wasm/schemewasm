# Raw Wasm ABI

This document describes the raw WebAssembly ABI for schemewasm, suitable for use without JavaScript.

## Memory Model

The schemewasm Wasm module uses linear memory for all string operations:

- **Memory**: Exported as `memory` - a WebAssembly.Memory object
- **String Encoding**: UTF-8

## Exported Functions

### Scheme Instance Management

#### `scheme_new() -> number`
Creates a new Scheme instance. Returns a handle ID (pointer).

#### `scheme_reset(scheme_ptr: number) -> void`
Resets a Scheme instance to its initial state.

#### `__wbg_scheme_free(scheme_ptr: number) -> void`
Frees a Scheme instance.

### String Allocation (Host Helpers)

#### `__wbindgen_malloc(size: number) -> number`
Allocates `size` bytes in Wasm linear memory. Returns a pointer.

#### `__wbindgen_free(ptr: number, size: number) -> void`
Frees memory allocated by `__wbindgen_malloc` or returned by eval functions.

### Evaluation

#### `scheme_eval(ptr: number, len: number, scheme_ptr: number) -> number`

Evaluates Scheme source code.

**Parameters:**
- `ptr`: Pointer to UTF-8 string in Wasm memory
- `len`: Length of input string in bytes
- `scheme_ptr`: Scheme instance handle

**Returns:** Address of an `EvalResult` struct in Wasm linear memory, or 0 on failure.

The `EvalResult` struct is 16 bytes (4 × 32-bit unsigned integers):
- `result_ptr`: Pointer to result string, or 0 if error
- `result_len`: Length of result string in bytes
- `error_ptr`: Pointer to error string, or 0 if success
- `error_len`: Length of error string in bytes

**Result interpretation:**
- If successful: `error_ptr` and `error_len` are 0, `result_ptr`/`result_len` contain result string
- If error: `result_ptr` and `result_len` are 0, `error_ptr`/`error_len` contain error message
- If return value is 0: Could not allocate memory for the result struct

#### `scheme_eval_structured(ptr: number, len: number, scheme_ptr: number) -> number`

Same as `scheme_eval` but returns structured JSON result.

## Memory Ownership

### Input Strings (Host → Wasm)
1. Host allocates memory in Wasm using `__wbindgen_malloc`
2. Host writes string data to the allocated region
3. Host passes (ptr, len) to evaluation function
4. **Host is responsible for freeing** the input memory with `__wbindgen_free`

### Output Strings (Wasm → Host)
1. Wasm allocates memory for return values using `__wbindgen_malloc`
2. Wasm writes result/error strings to allocated memory
3. Wasm returns (ptr, len) to host
4. **Host must free** the output memory with `__wbindgen_free` after reading

### Example Usage (JavaScript)

```javascript
const wasm = await WebAssembly.instantiateStreaming(fetch('schemewasm.wasm'));
const memory = wasm.instance.exports.memory;
const { scheme_new, scheme_eval, __wbindgen_malloc, __wbindgen_free } = wasm.instance.exports;

// Create instance
const scheme = scheme_new();

// Helper to write string to Wasm memory
function writeString(str) {
    const encoder = new TextEncoder();
    const bytes = encoder.encode(str);
    const ptr = __wbindgen_malloc(bytes.length);
    const view = new Uint8Array(memory.buffer, ptr, bytes.length);
    view.set(bytes);
    return { ptr, len: bytes.length };
}

// Helper to read string from Wasm memory
function readString(ptr, len) {
    if (ptr === 0) return null;
    const view = new Uint8Array(memory.buffer, ptr, len);
    return new TextDecoder().decode(view);
}

// Evaluate
const input = writeString('(+ 2 3)');
const resultAddr = scheme_eval(input.ptr, input.len, scheme);
__wbindgen_free(input.ptr, input.len);

if (resultAddr === 0) {
    console.error('Failed to allocate result struct');
} else {
    // Read EvalResult struct (4 × u32 = 16 bytes, little-endian)
    const resultView = new Uint32Array(memory.buffer, resultAddr, 4);
    const resPtr = resultView[0];
    const resLen = resultView[1];
    const errPtr = resultView[2];
    const errLen = resultView[3];

    if (errPtr !== 0) {
        console.error('Error:', readString(errPtr, errLen));
        __wbindgen_free(errPtr, errLen);
    } else {
        console.log('Result:', readString(resPtr, resLen));
        __wbindgen_free(resPtr, resLen);
    }
}
```

## Error Encoding

Errors are returned as a tuple alongside the result. This allows the host to distinguish between:
- Success (error_ptr = 0)
- Error with message (error_ptr != 0)

## Notes

- All pointers are relative to the start of Wasm linear memory
- Memory is not garbage collected between allocations; the host must manage lifetime
- For maximum compatibility, always free both input and output memory