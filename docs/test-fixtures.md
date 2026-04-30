# Deterministic Test Fixtures

## Overview

This document describes the deterministic test fixtures used in schemewasm for regression testing and ensuring consistent behavior across changes.

## Existing Fixtures

### 1. Expansion Snapshots (`expand_snapshot_tests.rs`)

The expander produces deterministic output for given inputs. These snapshots are used to verify that macro expansion doesn't change unexpectedly.

**Location:** `schemewasm/tests/expand_snapshot_tests.rs`

**Snapshot Format:**
- Each test provides Scheme source code and the expected expanded Core AST
- The `expand_snapshot!` macro checks that expansion produces the expected output

**Example:**
```rust
#[test]
fn test_expand_quote_simple() {
    let source = "'x";
    let expected = "(quote x)";
    expand_snapshot!(source, expected);
}
```

**Updating Fixtures:**
When expansion intentionally changes, run:
```bash
UPDATE_EXPAND_SNAPSHOTS=1 cargo test --release --test expand_snapshot_tests
```

### 2. Parser Round-trip Fixtures (`roundtrip_tests.rs`)

Parser output can be printed back to source and reparsed. These tests verify round-trip stability.

**Location:** `schemewasm/tests/roundtrip_tests.rs`

**Test Cases:**
- `test_roundtrip_nil` - `()`
- `test_roundtrip_booleans` - `#t`, `#f`
- `test_roundtrip_numbers` - `42`, `3.14`, `-7`
- `test_roundtrip_characters` - `#\a`, `#\space`
- `test_roundtrip_strings` - `"hello"`, `"a\\b"`
- `test_roundtrip_symbols` - `foo`, `+`
- `test_roundtrip_lists` - `(a b c)`, `((a) (b) (c))`
- `test_roundtrip_vectors` - `#()`, `#(1 2 3)`
- etc.

### 3. Value Printer Fixtures

Value printing must be deterministic and parseable.

**Location:** `schemewasm/tests/value_tests.rs`

**Test Cases:**
- `test_cyclic_pair_detection` - Cycles print as `#<cycle>`
- `test_self_referential_pair` - Self-referential pairs handled
- `test_non_cyclic_pair_no_cycle_marker` - Normal pairs don't show cycle marker

### 4. Bytecode Output Fixtures

The compiler produces deterministic bytecode for given inputs.

**Location:** `schemewasm/tests/bytecode_tests.rs` (if exists)

## Fixture Consistency Tests

### Running Fixture Tests

```bash
# Run all fixture tests
cargo test --release --test expand_snapshot_tests
cargo test --release --test roundtrip_tests
cargo test --release --test value_tests
```

### Updating Fixtures

When behavior intentionally changes:

```bash
# For expand snapshots
UPDATE_EXPAND_SNAPSHOTS=1 cargo test --release --test expand_snapshot_tests

# For value snapshots (if available)
UPDATE_VALUE_SNAPSHOTS=1 cargo test --release
```

## Fixture Types

### Parser Fixtures

| Fixture | Purpose | Location |
|---------|---------|----------|
| Token spans | Verify spans are accurate | parser span tests |
| Literal parsing | Numbers, strings, chars parse correctly | parser_api_tests.rs |
| Error spans | Error positions are reported correctly | parser_error_tests.rs |

### Expander Fixtures

| Fixture | Purpose | Location |
|---------|---------|----------|
| Core AST | Macro expansion produces correct Core | expand_snapshot_tests.rs |
| Special forms | quote, quasiquote, if expand correctly | expand_snapshot_tests.rs |

### Compiler Fixtures

| Fixture | Purpose | Location |
|---------|---------|----------|
| Bytecode | Instructions generated correctly | bytecode.rs tests |
| Constants | Literals compiled correctly | compiler tests |

### VM Fixtures

| Fixture | Purpose | Location |
|---------|---------|----------|
| Execution | Bytecode executes correctly | conformance_tests.rs |
| GC | Objects collected correctly | gc_property_tests.rs |
| Step limits | Execution limits enforced | vm_step_limit_tests.rs |

## Adding New Fixtures

### Step 1: Identify the Fixture Type

Decide if you need:
- **Snapshot tests** - For complex output that may change
- **Round-trip tests** - For parse→print→parse stability
- **Golden tests** - For comparing against expected output files

### Step 2: Create the Test

```rust
// Example: Adding a new snapshot test
#[test]
fn test_my_feature_snapshot() {
    let source = "(my-feature)";
    let expected = "(my-expanded-feature)";
    my_feature_snapshot!(source, expected);
}
```

### Step 3: Verify the Test Fails (if new)

```bash
cargo test --release --test my_feature_tests
# Should fail if this is a new feature
```

### Step 4: Implement the Feature

Implement the feature until the test passes.

### Step 5: Update Fixtures (if intentional change)

```bash
UPDATE_FIXTURES=1 cargo test --release --test my_feature_tests
```

## Fixture Update Policy

1. **Never update fixtures for bug fixes** - Fixtures document expected behavior
2. **Update fixtures for intentional changes** - When design changes, update documentation
3. **Review fixture diffs** - Before updating, understand what changed and why
4. **Keep fixtures deterministic** - Random values in fixtures make tests flaky

## CI Integration

Fixtures are verified in CI:

```yaml
# .github/workflows/ci.yml
- name: Run fixture tests
  run: |
    cargo test --release --test expand_snapshot_tests
    cargo test --release --test roundtrip_tests
    cargo test --release --test value_tests
```

## Related Documents

- [Contributing Guide](./contributor-guide.md) - Development workflow