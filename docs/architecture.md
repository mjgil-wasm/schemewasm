# Architecture

## Overview

schemewasm is a Rust implementation of a Scheme interpreter that compiles to WebAssembly. The project uses a split-crate workspace architecture where each major subsystem has its own crate.

## Crate Ownership Model

The workspace follows a **layered dependency model** where lower-level crates do not depend on higher-level ones:

```
┌─────────────────────────────────────────────────────────────┐
│                      schemewasm                            │
│              (Public facade crate, rlib + cdylib)           │
│         Re-exports stable APIs from workspace crates        │
└─────────────────────────────────────────────────────────────┘
        │               │               │               │
        ▼               ▼               ▼               ▼
┌───────────────┐ ┌─────────────┐ ┌───────────┐ ┌─────────────┐
│ schemewasm-   │ │ schemewasm-│ │ schemewasm│ │ schemewasm- │
│ wasm-api      │ │ rawabi     │ │ -engine   │ │ direct-wasm │
│ (JS bindings) │ │ (C-style) │ │ (orchestr)│ │ (exp backend)│
└───────────────┘ └─────────────┘ └───────────┘ └─────────────┘
        │               │               │
        ▼               ▼               ▼
┌───────────────┐ ┌─────────────┐ ┌───────────┐
│ schemewasm-  │ │ schemewasm- │ │ schemewasm│
│ vm           │ │ compiler    │ │ -expand   │
│ (runtime)    │ │ (bytecode)  │ │ (macros)  │
└───────────────┘ └─────────────┘ └───────────┘
        │
        ▼
┌───────────────┐ ┌─────────────┐ ┌───────────┐ ┌─────────────┐
│ schemewasm-  │ │ schemewasm- │ │ schemewasm│ │ schemewasm- │
│ bytecode     │ │ analyze     │ │ -reader   │ │ -core       │
│ (Instr)     │ │ (lex addr)  │ │ (parser)  │ │ (Value etc) │
└───────────────┘ └─────────────┘ └───────────┘ └─────────────┘
                                              ▲
                                              │
                                    (no dependencies above)
```

### Layer Responsibilities

| Crate | Responsibility | Dependencies |
|-------|--------------|--------------|
| `schemewasm-core` | Core data types (Value, Symbol, Span, Sexp, Core) | None |
| `schemewasm-reader` | Tokenizer, parser, source spans | schemewasm-core |
| `schemewasm-expand` | Macro expansion, desugaring | schemewasm-core, schemewasm-reader |
| `schemewasm-analyze` | Lexical address resolution, semantic analysis | schemewasm-core, schemewasm-reader, schemewasm-expand |
| `schemewasm-bytecode` | Instruction set, bytecode verification | schemewasm-core |
| `schemewasm-compiler` | AST → bytecode compilation | schemewasm-core, schemewasm-reader, schemewasm-expand, schemewasm-analyze, schemewasm-bytecode |
| `schemewasm-vm` | VM execution, heap, GC, primitives | schemewasm-core, schemewasm-bytecode |
| `schemewasm-engine` | Orchestration (eval pipeline) | All above |
| `schemewasm-wasm-api` | wasm-bindgen JS bindings | schemewasm-engine |
| `schemewasm-rawabi` | Raw Wasm ABI exports | schemewasm-engine |
| `schemewasm-direct-wasm` | Direct Scheme→Wasm packaging for closed programs. Default mode emits standalone snapshot modules evaluated through the shared engine; runtime-imported mode embeds Scheme source and calls a host evaluator; standalone-immediate mode remains for no-import smoke tests. | schemewasm-core, schemewasm-reader, schemewasm-expand, schemewasm-engine |
| `schemewasm-test-support` | Test utilities, capped allocator | All (dev-dependency) |
| `schemewasm` | Public facade, re-exports | All (via features) |

## Pipeline

Scheme source code flows through the following stages:

```
Scheme Source
     │
     ▼
┌──────────────┐
│   Reader     │  Tokenizer + Parser
│ schemewasm-  │  Produces: Sexp (parsed S-expressions)
│ reader       │
└──────────────┘
     │
     ▼
┌──────────────┐
│   Expander   │  Macro expansion, desugaring
│ schemewasm-  │  Produces: Core (expanded AST)
│ expand       │
└──────────────┘
     │
     ▼
┌──────────────┐
│  Analyzer    │  Lexical addresses, semantic checks
│ schemewasm-  │  Produces: AnalyzedExpr with type info
│ analyze      │
└──────────────┘
     │
     ▼
┌──────────────┐
│  Compiler   │  Bytecode generation
│ schemewasm- │  Produces: BytecodeFn
│ compiler     │
└──────────────┘
     │
     ▼
┌──────────────┐
│     VM      │  Bytecode execution
│ schemewasm- │  Produces: Value (runtime results)
│ vm          │
└──────────────┘
```

## Value Representation

### Immediate Values (stored directly in Value enum)
- `Nil` - empty list
- `Bool(bool)` - booleans
- `Number(f64)` - numeric values
- `Char(char)` - character values
- `Symbol` - interned string (reference to Symbol table)
- `String` - owned string

### Heap-allocated Values (via Handle)
- `Pair(car, cdr)` - cons cells
- `Vector` - heterogeneous vectors
- `Closure` - lambda with captured environment
- `NativeProc` - built-in primitive procedures

### Handle Format

Handles are `(slot_index, generation)` pairs that provide:
- **Slot index**: position in the heap slot array
- **Generation**: monotonic counter to detect stale references

Heap slots go through lifecycle states:
1. **Live** - contains valid Value
2. **Tombstone** - was allocated, now collected (generation incremented)
3. **Free** - available for reallocation

## Bytecode VM

The VM is a stack-based virtual machine with:
- **Call frames**: operands, locals, captured environment
- **Tail call optimization**: `TailCall` instruction reuses current frame
- **Step counting**: configurable execution limit
- **GC**: mark-and-sweep with generational handles

## Feature Flags

| Feature | Enables | Description |
|---------|---------|-------------|
| `default` | engine | Include schemewasm-engine |
| `engine` | schemewasm-engine | Orchestration crate |
| `wasm-js` | schemewasm-wasm-api | wasm-bindgen JS exports |
| `raw-abi` | schemewasm-rawabi | Raw Wasm C-style exports |
| `direct-wasm` | schemewasm-direct-wasm | Direct Scheme→Wasm backend: full-subset standalone-snapshot/runtime-imported modules plus standalone-immediate smoke-test modules |

## Directory Structure

```
schemewasm/
├── Cargo.toml           # Workspace manifest
├── schemewasm/         # Main facade crate (src/lib.rs + implementation)
├── schemewasm-core/    # Core data types
├── schemewasm-reader/  # Tokenizer and parser
├── schemewasm-expand/  # Macro expansion
├── schemewasm-analyze/ # Semantic analysis
├── schemewasm-bytecode/# Bytecode instruction set
├── schemewasm-compiler/# Compilation to bytecode
├── schemewasm-vm/     # Virtual machine
├── schemewasm-engine/ # Evaluation orchestration
├── schemewasm-wasm-api/  # wasm-bindgen exports
├── schemewasm-rawabi/ # Raw Wasm ABI
├── schemewasm-direct-wasm/ # Direct Wasm backend
├── schemewasm-test-support/ # Test utilities
├── demo/              # Browser demo
├── docs/               # Documentation
└── examples/          # Usage examples
```
