# Changelog

All notable changes to schemewasm will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/).

## [Unreleased]

### Added
- Full-subset standalone-snapshot direct Wasm backend mode with `scheme_entry`, result/output memory exports, and embedded closed-program results.
- Runtime-imported direct Wasm mode for host-provided evaluation, plus standalone-immediate direct Wasm mode for no-import smoke tests.

### Fixed
- Expanded primitive slot allocation so user globals start after all built-in primitive slots.
- Corrected split compiler and VM handling for `list?`, vectors, mutable pairs, and string/vector mutation primitives.

### Added
- Documentation: README, getting-started guide, scheme-subset reference
- Documentation: wasm-js-api.md (JavaScript API documentation)
- Documentation: bytecode.md (bytecode instruction reference)
- Documentation: gc.md (garbage collection documentation)
- Documentation: contributor-guide.md (development workflow)
- Documentation: release-guide.md (publishing process)
- ISC License file

### Changed
- Updated task-list.md with completion status

## [0.1.0] - 2024

### Added
- Scheme interpreter with bytecode VM
- Wasm bindings for browser and Node.js
- Rust API (`Scheme` struct with `eval`, `evalStructured`, `reset`)
- Garbage collection with mark-and-sweep
- Core primitives: arithmetic, list operations, predicates
- Macro expansion (quote, if, begin, define, lambda, let, cond, and, or, set!)
- Lexical analysis and closure support
- Error handling with source locations

### Supported Features
- Numbers (f64), booleans, characters, strings, symbols
- Pairs, vectors, closures, native procedures
- Proper tail recursion
- Quasiquote, unquote, unquote-splicing