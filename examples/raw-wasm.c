/*
 * Raw Wasm Host Example (Task 161)
 *
 * This example demonstrates using schemewasm's raw Wasm ABI from a C/C++ host
 * without any JavaScript or wasm-bindgen JS glue.
 *
 * Build:
 *   # Compile schemewasm.wasm from the schemewasm root:
 *   wasm-pack build schemewasm --target no-modules --out-dir pkg-raw
 *
 *   # Compile this example (requires wabt or similar):
 *   # Note: This is pseudocode - actual implementation depends on your toolchain
 *
 * Usage:
 *   1. Load the Wasm module
 *   2. Instantiate with import object (if needed)
 *   3. Call exported functions directly
 *
 * Required Exports (from rawabi.rs):
 *   - scheme_new() -> u32           // Returns instance handle
 *   - scheme_free(handle: u32) -> i32    // Returns 0 on success
 *   - scheme_reset(handle: u32) -> i32    // Returns 0 on success
 *   - scheme_eval(ptr, len, handle, *result_ptr, *result_len, *error_ptr, *error_len) -> i32
 *   - rawabi_malloc(size: u32) -> u32     // Returns pointer or 0 on failure
 *   - rawabi_free(ptr: u32, size: u32) -> i32
 *   - rawabi_set_memory_region(base: u32, size: u32) -> i32
 *   - rawabi_reset_memory() -> i32
 *   - scheme_get_memory_base() -> u32
 *   - scheme_value_size() -> u32
 *   - memory                      // Exported linear memory
 */

#include <stdint.h>
#include <stdlib.h>
#include <string.h>

/* Wasm function signatures (matching rawabi.rs exports) */
typedef uint32_t (*scheme_new_t)(void);
typedef int32_t (*scheme_free_t)(uint32_t handle);
typedef int32_t (*scheme_reset_t)(uint32_t handle);

/* Memory allocation helpers */
typedef uint32_t (*rawabi_malloc_t)(uint32_t size);
typedef int32_t (*rawabi_free_t)(uint32_t ptr, uint32_t size);
typedef int32_t (*rawabi_set_memory_region_t)(uint32_t base, uint32_t size);
typedef int32_t (*rawabi_reset_memory_t)(void);

/* Memory info */
typedef uint32_t (*scheme_get_memory_base_t)(void);
typedef uint32_t (*scheme_value_size_t)(void);

/*
 * eval returns i32 (0 on success, -1 on invalid params)
 * Results are written to output pointers:
 *   - On success: result_ptr/len set, error_ptr/len = 0
 *   - On error: result_ptr/len = 0, error_ptr/len set
 */
typedef int32_t (*scheme_eval_t)(uint32_t input_ptr,
                                  uint32_t input_len,
                                  uint32_t scheme,
                                  uint32_t* result_ptr,
                                  uint32_t* result_len,
                                  uint32_t* error_ptr,
                                  uint32_t* error_len);

/*
 * Helper: Write string to Wasm memory
 * Returns pointer to allocated region, or 0 on failure
 */
static uint32_t write_string_to_wasm(rawabi_malloc_t malloc_fn,
                                     const char* str,
                                     size_t len,
                                     uint8_t* wasm_memory) {
    uint32_t ptr = malloc_fn((uint32_t)len);
    if (ptr == 0) return 0;

    /* Copy string to Wasm memory */
    memcpy(&wasm_memory[ptr], str, len);
    return ptr;
}

/*
 * Helper: Read string from Wasm memory
 * Caller must free the returned string
 */
static char* read_string_from_wasm(uint32_t ptr, uint32_t len, uint8_t* wasm_memory) {
    if (ptr == 0 || len == 0) return NULL;
    if ((size_t)ptr + (size_t)len > SIZE_MAX) return NULL;

    char* result = (char*)malloc((size_t)len + 1);
    if (!result) return NULL;

    memcpy(result, &wasm_memory[ptr], (size_t)len);
    result[len] = '\0';
    return result;
}

/*
 * Example: Evaluate Scheme code and print result
 */
static int evaluate_scheme(scheme_eval_t eval_fn,
                          rawabi_malloc_t malloc_fn,
                          rawabi_free_t free_fn,
                          uint32_t scheme,
                          const char* source,
                          uint8_t* wasm_memory) {
    size_t source_len = strlen(source);
    uint32_t result_ptr = 0, result_len = 0;
    uint32_t error_ptr = 0, error_len = 0;

    /* Write input string to Wasm memory */
    uint32_t input_ptr = write_string_to_wasm(malloc_fn, source, source_len, wasm_memory);
    if (input_ptr == 0) {
        fprintf(stderr, "Failed to allocate input string\n");
        return -1;
    }

    /* Evaluate */
    int32_t eval_result = eval_fn((uint32_t)input_ptr,
                                   (uint32_t)source_len,
                                   scheme,
                                   &result_ptr,
                                   &result_len,
                                   &error_ptr,
                                   &error_len);

    if (eval_result != 0) {
        fprintf(stderr, "scheme_eval returned error: %d\n", eval_result);
        free_fn(input_ptr, (uint32_t)source_len);
        return -1;
    }

    /* Check for evaluation error */
    if (error_ptr != 0) {
        char* error_msg = read_string_from_wasm(error_ptr, error_len, wasm_memory);
        fprintf(stderr, "Scheme error: %s\n", error_msg ? error_msg : "(unknown)");
        if (error_msg) free(error_msg);
        free_fn(error_ptr, error_len);
        free_fn(input_ptr, (uint32_t)source_len);
        return -1;
    }

    /* Print result */
    if (result_ptr != 0) {
        char* result = read_string_from_wasm(result_ptr, result_len, wasm_memory);
        printf("Result: %s\n", result ? result : "(unknown)");
        if (result) free(result);
        free_fn(result_ptr, result_len);
    } else {
        printf("Result: (none)\n");
    }

    /* Cleanup */
    free_fn(input_ptr, (uint32_t)source_len);
    return 0;
}

/*
 * Example usage:
 *
 * int main() {
 *     // Load and instantiate schemewasm.wasm
 *     // (using wasm3, wasmer, wasmtime, or similar)
 *     wasm_instance_t instance = wasm_instantiate("schemewasm.wasm");
 *
 *     // Get exported memory
 *     wasm_memory_t memory = wasm_get_export(instance, "memory");
 *     uint8_t* wasm_memory = wasm_memory_data(memory);
 *     size_t wasm_memory_size = wasm_memory_size(memory);
 *
 *     // Configure memory region for rawabi allocator
 *     rawabi_set_memory_region_t set_region =
 *         wasm_get_export(instance, "rawabi_set_memory_region");
 *     set_region(0, (uint32_t)wasm_memory_size);  // Use entire memory
 *
 *     // Get function pointers
 *     scheme_new_t scheme_new = wasm_get_export(instance, "scheme_new");
 *     scheme_free_t scheme_free = wasm_get_export(instance, "scheme_free");
 *     scheme_reset_t scheme_reset = wasm_get_export(instance, "scheme_reset");
 *     rawabi_malloc_t malloc_fn = wasm_get_export(instance, "rawabi_malloc");
 *     rawabi_free_t free_fn = wasm_get_export(instance, "rawabi_free");
 *     scheme_eval_t eval_fn = wasm_get_export(instance, "scheme_eval");
 *
 *     // Create Scheme instance
 *     uint32_t scheme = scheme_new();
 *
 *     // Evaluate
 *     evaluate_scheme(eval_fn, malloc_fn, free_fn, scheme,
 *                      "(+ 2 3)", wasm_memory);
 *
 *     // Or evaluate more complex expressions:
 *     evaluate_scheme(eval_fn, malloc_fn, free_fn, scheme,
 *                      "(define (fact n) (if (<= n 1) 1 (* n (fact (- n 1))))) (fact 10)",
 *                      wasm_memory);
 *
 *     // Reset for next evaluation
 *     scheme_reset(scheme);
 *
 *     // Cleanup
 *     scheme_free(scheme);
 *
 *     return 0;
 * }
 */

/*
 * Note: The raw ABI is useful for:
 * - Embedding in C/C++ applications
 * - Using with other Wasm runtimes (not just JavaScript)
 * - Custom memory management strategies
 *
 * The rawabi allocator uses a bump allocator model:
 * - rawabi_set_memory_region() configures the memory region
 * - rawabi_malloc() allocates from that region
 * - rawabi_reset_memory() frees all allocations at once
 *
 * For most use cases, the wasm-bindgen JS bindings are easier to use.
 */