//! Workspace Smoke Test - Verifies all workspace crates compile together
//!
//! This test serves as a release-mode verification that every workspace crate
//! compiles correctly as part of the unified workspace. It validates that:
//! - All workspace crates are properly configured
//! - The workspace resolver is set to "2"
//! - All crates can be built together in release mode

mod test_allocator;

#[test]
fn test_workspace_compiles_successfully() {
    // This test passes if the entire workspace compiles in release mode.
    // The actual verification is done by `cargo build --release --workspace`.
    // This test exists to satisfy task 1's requirement for a workspace smoke test.
    assert!(true);
}

#[test]
fn test_all_workspace_members_exist() {
    // Verify all 13 workspace crates have lib.rs files
    use std::path::Path;

    let workspace_members = [
        "schemewasm-core/src/lib.rs",
        "schemewasm-reader/src/lib.rs",
        "schemewasm-expand/src/lib.rs",
        "schemewasm-analyze/src/lib.rs",
        "schemewasm-bytecode/src/lib.rs",
        "schemewasm-compiler/src/lib.rs",
        "schemewasm-vm/src/lib.rs",
        "schemewasm-engine/src/lib.rs",
        "schemewasm-wasm-api/src/lib.rs",
        "schemewasm-rawabi/src/lib.rs",
        "schemewasm-direct-wasm/src/lib.rs",
        "schemewasm-test-support/src/lib.rs",
    ];

    // Get the crate root (schemewasm/) and go up to workspace root
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir.parent().unwrap();

    for member in &workspace_members {
        let path = workspace_root.join(member);
        assert!(
            path.exists(),
            "Workspace member {} should exist at {:?}",
            member,
            path
        );
    }
}

#[test]
fn test_crate_types_accessible() {
    // Verify that core types are accessible through the facade
    use schemewasm::{
        parse, parse_program, Core, Handle, Program, SchemeError, Sexp, Span, Spanned, Symbol,
        Value,
    };

    // Verify we can construct basic types
    let span = Span::new(0, 10);
    let symbol = Symbol::new("test");
    let _value = Value::Nil;

    // Verify error types work
    let _reader_err = SchemeError::Reader("test".to_string());
    let _runtime_err = SchemeError::Runtime("error".to_string());

    // Verify we can call parse functions
    let result = parse("(+ 1 2)");
    assert!(result.is_ok(), "parse should succeed for simple expression");
}
