# Release Guide

This guide covers the process for releasing schemewasm versions.

## Versioning Policy

Schemewasm follows Semantic Versioning (SemVer):
- **Major**: Incompatible API changes
- **Minor**: Backward-compatible feature additions
- **Patch**: Backward-compatible bug fixes

## Pre-Release Checklist

### 1. Update Version

Update `version` in `schemewasm/Cargo.toml`:

```toml
[package]
version = "0.1.0"  # Update to new version
```

### 2. Update Changelog

Create or update `CHANGELOG.md` in the project root:

```markdown
# Changelog

## [0.1.0] - YYYY-MM-DD

### Added
- Initial release
- Scheme interpreter with bytecode VM
- Wasm bindings for browser and Node.js

### Changed
- Improved GC performance

### Fixed
- Fixed bug in tail call implementation
```

### 3. Verify Documentation

- All public APIs have doc comments
- `cargo doc --no-deps` builds without warnings
- README is up to date

### 4. Run Full Test Suite

```bash
cargo test --lib
cargo test --tests
```

### 5. Build Release Artifacts

```bash
# Native library
cargo build --release

# Wasm for browser
wasm-pack build --target web --release

# Wasm for Node.js
wasm-pack build --target nodejs --release
```

## Publishing

### Native Crate to crates.io

```bash
# Login to crates.io
cargo login

# Publish
cargo publish --dry-run  # Verify first
cargo publish
```

### Wasm Package to npm

```bash
# From schemewasm/pkg or schemewasm/pkg-node
npm publish --dry-run  # Verify first
npm publish
```

## Release Process

1. Create release branch: `git checkout -b release/v0.x.0`
2. Update version and changelog
3. Commit: `git commit -m "chore: prepare release v0.x.0"`
4. Tag: `git tag -a v0.x.0 -m "Release v0.x.0"`
5. Push: `git push && git push --tags`
6. Create GitHub release with release notes

## GitHub Release Notes Template

```markdown
## What's Changed

- Feature A (@contributor)
- Bug fix B (@contributor)

## New Contributors

- New Contributor

**Full Changelog**: https://github.com/mjgil/schemewasm/compare/v0.x.0...v0.x.0
```

## Post-Release

1. Update version to next development version (e.g., `0.2.0-dev`)
2. Add changelog entry for next version
3. Push changes