# Documentation Matrix

## Overview

This document maps every language feature, API endpoint, and backend component to its corresponding documentation. Every feature must have accurate documentation.

## Documentation File Legend

| Document | Description |
|----------|-------------|
| README.md | Project overview and quick start |
| getting-started.md | Installation and basic usage |
| scheme-subset.md | Language feature reference |
| feature-registry.md | Feature implementation status |
| bytecode.md | VM instruction reference |
| gc.md | Garbage collection documentation |
| wasm-js-api.md | JavaScript API documentation |
| raw-wasm-abi.md | Raw Wasm ABI documentation |
| architecture.md | System architecture |
| contributor-guide.md | Development workflow |
| release-guide.md | Release process |
| acceptance-matrix.md | Test coverage matrix |

## Language Feature Documentation Matrix

### Core Forms

| Feature | Documentation | Status |
|--------|--------------|--------|
| quote | scheme-subset.md, bytecode.md | DONE |
| if | scheme-subset.md | DONE |
| begin | scheme-subset.md | DONE |
| define | scheme-subset.md | DONE |
| lambda | scheme-subset.md | DONE |
| let | scheme-subset.md | DONE |
| let* | scheme-subset.md | DONE |
| letrec | scheme-subset.md | DONE |
| set! | scheme-subset.md | DONE |
| and | scheme-subset.md | DONE |
| or | scheme-subset.md | DONE |
| cond | scheme-subset.md | DONE |
| quasiquote | scheme-subset.md | DONE |
| unquote | scheme-subset.md | DONE |
| unquote-splicing | scheme-subset.md | DONE |

### Data Types

| Feature | Documentation | Status |
|--------|--------------|--------|
| numbers | scheme-subset.md | DONE |
| booleans | scheme-subset.md | DONE |
| characters | scheme-subset.md | DONE |
| strings | scheme-subset.md | DONE |
| symbols | scheme-subset.md | DONE |
| pairs/cons | scheme-subset.md | DONE |
| vectors | scheme-subset.md | DONE |
| closures | scheme-subset.md, bytecode.md | DONE |
| nil | scheme-subset.md | DONE |

### Operations

| Feature | Documentation | Status |
|--------|--------------|--------|
| arithmetic | scheme-subset.md | DONE |
| comparisons | scheme-subset.md | DONE |
| list operations | scheme-subset.md | DONE |
| type predicates | scheme-subset.md | DONE |

## API Documentation Matrix

### Scheme Struct

| Method | Documentation | Status |
|-------|--------------|--------|
| eval | README.md, wasm-js-api.md, getting-started.md | DONE |
| eval_structured | wasm-js-api.md | DONE |
| reset | wasm-js-api.md | DONE |
| set_max_steps | bytecode.md, feature-registry.md | DONE |
| get_step_count | bytecode.md | DONE |

### Error Handling

| Topic | Documentation | Status |
|-------|--------------|--------|
| error format | scheme-subset.md | DONE |
| runtime errors | error handling docs | DONE |
| unsupported features | feature-registry.md | DONE |

## Backend Documentation Matrix

### Build System

| Topic | Documentation | Status |
|-------|--------------|--------|
| native build | getting-started.md | DONE |
| wasm build | getting-started.md | DONE |
| wasm-pack web | getting-started.md | DONE |
| wasm-pack nodejs | getting-started.md | DONE |
| testing | getting-started.md | DONE |

### VM

| Topic | Documentation | Status |
|-------|--------------|--------|
| bytecode | bytecode.md | DONE |
| execution | bytecode.md | DONE |
| step limits | bytecode.md, feature-registry.md | DONE |
| GC | gc.md | DONE |
| heap | gc.md | DONE |

### Wasm Backend

| Topic | Documentation | Status |
|-------|--------------|--------|
| raw ABI | raw-wasm-abi.md | DONE |
| JS API | wasm-js-api.md | DONE |
| browser usage | README.md, getting-started.md | DONE |
| Node usage | README.md, getting-started.md | DONE |

## Policy Documentation Matrix

| Policy | Documentation | Status |
|--------|--------------|--------|
| regression | regression-policy.md | DONE |
| security | security-review.md | DONE |
| release | release-guide.md, release-artifacts.md | DONE |
| changelog | changelog-gate.md | DONE |
| feature status | feature-registry.md | DONE |

## Missing Documentation Checklist

- [x] Language features documented
- [x] API methods documented
- [x] Error handling documented
- [x] Build instructions documented
- [x] VM documentation complete
- [x] Wasm backend documented
- [x] Policy documents complete

## Documentation Quality Checklist

For each document:

1. **Accurate**: Examples match actual behavior
2. **Complete**: All parameters and return values documented
3. **Honest**: Unsupported features clearly marked
4. **Consistent**: Same terminology throughout

## Related Documents

- [Feature Registry](./feature-registry.md) - Feature implementation status
- [Acceptance Matrix](./acceptance-matrix.md) - Test coverage matrix
- [Contributing Guide](./contributor-guide.md) - Development workflow