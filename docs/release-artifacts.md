# Release Artifact Verification

## Overview

This document defines the release artifact verification process for the schemewasm project. All release artifacts must be built and smoke-tested before release.

## Release Artifacts

### 1. Native Crate (`schemewasm`)

**Build Command:**
```bash
cargo build --release
```

**Smoke Test:**
```bash
cargo test --release
```

**Verification:**
- Build must succeed without errors
- All tests must pass
- Library is available for dependent crates

### 2. Web Package (`schemewasm/pkg`)

**Build Command:**
```bash
wasm-pack build --target web --release
```

**Verification:**
- `pkg/` directory is created
- Contains `schemewasm_bg.wasm`, `schemewasm.js`, `schemewasm.d.ts`
- Package can be loaded in browser via ES modules

**Smoke Test:**
```javascript
import init from './pkg/schemewasm.js';
await init();
```

### 3. Node Package (`schemewasm/pkg-node`)

**Build Command:**
```bash
wasm-pack build --target nodejs --release
```

**Verification:**
- `pkg-node/` directory is created
- Contains `schemewasm_bg.wasm`, `schemewasm.js`, `schemewasm.d.ts`
- Package can be loaded in Node.js

**Smoke Test:**
```javascript
const wasm = require('./pkg-node/schemewasm.js');
wasm.default().then(m => { /* loaded */ });
```

### 4. Raw Wasm (`schemewasm.wasm`)

**Build Command:**
```bash
cargo build --target wasm32-unknown-unknown --release
```

**Verification:**
- `target/wasm32-unknown-unknown/release/schemewasm.wasm` exists
- File size is reasonable (< 10MB uncompressed)
- wasm-objdump or wasm-validate passes

**Smoke Test:**
```bash
wasm-validate target/wasm32-unknown-unknown/release/schemewasm.wasm
```

### 5. Documentation

**Build Command:**
```bash
cargo doc --release
```

**Verification:**
- `target/doc/` directory is created
- Documentation builds without errors
- `schemewasm/index.html` is accessible

## Release Verification Tests

```rust
// release_verification_tests.rs

#[test]
fn test_release_native_build() {
    // Verify native build succeeds
    let output = std::process::Command::new("cargo")
        .args(&["build", "--release"])
        .output()
        .expect("failed to execute cargo build");
    assert!(output.status.success(), "Native build should succeed");
}

#[test]
fn test_release_native_tests() {
    // Verify native tests pass
    let output = std::process::Command::new("cargo")
        .args(&["test", "--release"])
        .output()
        .expect("failed to execute cargo test");
    assert!(output.status.success(), "Native tests should pass");
}

#[test]
fn test_release_wasm_build() {
    // Verify Wasm build succeeds
    let output = std::process::Command::new("cargo")
        .args(&["build", "--target", "wasm32-unknown-unknown", "--release"])
        .output()
        .expect("failed to execute wasm build");
    assert!(output.status.success(), "Wasm build should succeed");
}

#[test]
fn test_release_docs_build() {
    // Verify docs build succeeds
    let output = std::process::Command::new("cargo")
        .args(&["doc", "--release"])
        .output()
        .expect("failed to execute cargo doc");
    assert!(output.status.success(), "Docs build should succeed");
}
```

## CI Integration

Release verification should be integrated into CI:

```yaml
# .github/workflows/release.yml
name: Release Verification
on:
  push:
    tags:
      - 'v*'
jobs:
  verify:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v3
      - uses: actions/setup-rust@v1
      - name: Build native
        run: cargo build --release
      - name: Test native
        run: cargo test --release
      - name: Build WASM
        run: cargo build --target wasm32-unknown-unknown --release
      - name: Build docs
        run: cargo doc --release
      - name: Build wasm-pack web
        run: wasm-pack build --target web --release
      - name: Build wasm-pack node
        run: wasm-pack build --target nodejs --release
```

## Related Documents

- [Release Guide](./release-guide.md) - Documents release process