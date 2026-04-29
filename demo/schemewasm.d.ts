/* tslint:disable */
/* eslint-disable */

export class Scheme {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Evaluate Scheme source code and return the result as a string.
     * Errors are converted to JsValue and thrown as JS exceptions.
     */
    eval(source: string): string;
    /**
     * Run a REPL-like eval loop: parse all forms, expand/compile/eval sequentially
     * Use this instead of `eval` for programs with multiple definitions
     */
    eval_program(source: string): string;
    /**
     * Evaluate Scheme source code and return a structured result as JSON.
     * The result contains tag, value, and optional details for programmatic access.
     * Also includes any output produced during evaluation.
     */
    eval_structured(source: string): string;
    /**
     * Get the current step limit setting.
     * Returns 0 for unlimited steps.
     */
    get_max_steps(): number;
    /**
     * Get any output accumulated from display/write/newline calls.
     * Returns the output string and clears the output buffer.
     */
    get_output(): string;
    /**
     * Get the current step count since the last reset/run.
     */
    get_step_count(): number;
    /**
     * Create a new Scheme interpreter (wasm_bindgen constructor)
     */
    constructor();
    /**
     * Reset the Scheme interpreter to its initial state.
     * Clears all globals, heap, VM state, and analyzer state.
     */
    reset(): void;
    /**
     * Reset the step counter to 0.
     */
    reset_step_count(): void;
    /**
     * Set the maximum number of execution steps before forcing a halt.
     * Setting to 0 means unlimited steps (default).
     */
    set_max_steps(max: number): void;
}

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_scheme_free: (a: number, b: number) => void;
    readonly scheme_new: () => number;
    readonly scheme_eval_program: (a: number, b: number, c: number) => [number, number, number, number];
    readonly scheme_eval: (a: number, b: number, c: number) => [number, number, number, number];
    readonly scheme_eval_structured: (a: number, b: number, c: number) => [number, number, number, number];
    readonly scheme_reset: (a: number) => void;
    readonly scheme_get_output: (a: number) => [number, number];
    readonly scheme_set_max_steps: (a: number, b: number) => void;
    readonly scheme_get_max_steps: (a: number) => number;
    readonly scheme_get_step_count: (a: number) => number;
    readonly scheme_reset_step_count: (a: number) => void;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
