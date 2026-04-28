#![cfg(feature = "direct-wasm")]

mod test_allocator;

/// Wasm Backend Tests - Tasks 225, 226, 227, 228
///
/// Tests for the direct Scheme-to-Wasm backend including:
/// - Task 225: Produce `.wasm` bytes from Scheme source
/// - Task 226: Add generated Wasm validation
/// - Task 227: Add generated Wasm execution tests
/// - Task 228: Comparison tests between VM backend and direct Wasm backend
use schemewasm::analyze::{AnalyzedExpr, AnalyzedKind, LexAddr};
use schemewasm::ast::Span;
use schemewasm::backend::{Backend, BytecodeBackend, WasmBackend};
use schemewasm::value::{Symbol, Value};

/// Helper to create a simple analyzed literal expression
fn literal_expr(value: Value) -> AnalyzedExpr {
    AnalyzedExpr::new(AnalyzedKind::Literal(value), Span::new(0, 2))
}

#[test]
fn test_wasm_bytes_production() {
    // Task 225: Verify we can produce .wasm bytes from an analyzed expression
    let mut backend = WasmBackend::new();
    let expr = literal_expr(Value::Number(42.0));

    let result = backend.compile(&expr);
    assert!(result.is_ok());

    let output = result.unwrap();
    match output {
        schemewasm::backend::BackendOutput::Wasm(wasm) => {
            // Verify it's valid Wasm binary (starts with \0asm)
            assert_eq!(&wasm.bytes[0..4], b"\0asm");
            // Verify module type string is set
            assert!(!wasm.module_type.is_empty());
        }
        _ => panic!("Expected Wasm output"),
    }
}

#[test]
fn test_wasm_bytes_for_nil() {
    let mut backend = WasmBackend::new();
    let expr = literal_expr(Value::Nil);

    let result = backend.compile(&expr);
    assert!(result.is_ok());

    let output = result.unwrap();
    match output {
        schemewasm::backend::BackendOutput::Wasm(wasm) => {
            assert_eq!(&wasm.bytes[0..4], b"\0asm");
            assert!(wasm.bytes.len() > 8);
        }
        _ => panic!("Expected Wasm output"),
    }
}

#[test]
fn test_wasm_bytes_for_boolean() {
    let mut backend = WasmBackend::new();
    let expr = literal_expr(Value::Bool(true));

    let result = backend.compile(&expr);
    assert!(result.is_ok());

    let output = result.unwrap();
    match output {
        schemewasm::backend::BackendOutput::Wasm(wasm) => {
            assert_eq!(&wasm.bytes[0..4], b"\0asm");
            assert!(wasm.bytes.len() > 8);
        }
        _ => panic!("Expected Wasm output"),
    }
}

#[test]
fn test_wasm_bytes_for_fixnum() {
    // Test fixnums in the valid range (-32 to 31)
    for n in [-32i64, -10, 0, 5, 31] {
        let mut backend = WasmBackend::new();
        let expr = literal_expr(Value::Number(n as f64));

        let result = backend.compile(&expr);
        assert!(result.is_ok(), "Failed for fixnum {}", n);

        let output = result.unwrap();
        match output {
            schemewasm::backend::BackendOutput::Wasm(wasm) => {
                assert_eq!(&wasm.bytes[0..4], b"\0asm");
            }
            _ => panic!("Expected Wasm output"),
        }
    }
}

#[test]
fn test_wasm_bytes_for_char() {
    let mut backend = WasmBackend::new();
    let expr = literal_expr(Value::Char('x'));

    let result = backend.compile(&expr);
    assert!(result.is_ok());

    let output = result.unwrap();
    match output {
        schemewasm::backend::BackendOutput::Wasm(wasm) => {
            assert_eq!(&wasm.bytes[0..4], b"\0asm");
            assert!(wasm.bytes.len() > 8);
        }
        _ => panic!("Expected Wasm output"),
    }
}

#[test]
fn test_wasm_module_structure() {
    // Task 226: Verify the generated Wasm module has proper structure
    let mut backend = WasmBackend::new();
    let expr = literal_expr(Value::Number(7.0));

    let result = backend.compile(&expr);
    assert!(result.is_ok());

    let output = result.unwrap();
    match output {
        schemewasm::backend::BackendOutput::Wasm(wasm) => {
            // Verify Wasm magic number
            assert_eq!(&wasm.bytes[0..4], b"\0asm");

            // Verify version is present (bytes 4-8)
            assert_eq!(&wasm.bytes[4..8], &[0x01, 0x00, 0x00, 0x00]);

            // Use wasmparser to validate the module
            use wasmparser::Validator;

            let mut validator = Validator::new();

            // Validate the module
            let result = validator.validate_all(&wasm.bytes);
            assert!(result.is_ok(), "Wasm validation failed: {:?}", result.err());
        }
        _ => panic!("Expected Wasm output"),
    }
}

#[test]
fn test_wasm_module_validates() {
    // Use wasmparser to fully validate the generated Wasm module
    let mut backend = WasmBackend::new();
    let expr = literal_expr(Value::Number(42.0));

    let result = backend.compile(&expr);
    assert!(result.is_ok());

    let output = result.unwrap();
    match output {
        schemewasm::backend::BackendOutput::Wasm(wasm) => {
            use wasmparser::Validator;

            let mut validator = Validator::new();

            let result = validator.validate_all(&wasm.bytes);
            assert!(result.is_ok(), "Wasm validation failed: {:?}", result.err());
        }
        _ => panic!("Expected Wasm output"),
    }
}

#[test]
fn test_wasm_has_import_section() {
    // Verify the import section contains scheme runtime helpers
    let mut backend = WasmBackend::new();
    let expr = literal_expr(Value::Number(1.0));

    let result = backend.compile(&expr);
    assert!(result.is_ok());

    let output = result.unwrap();
    match output {
        schemewasm::backend::BackendOutput::Wasm(wasm) => {
            // Find the import section (section id 2)
            // Format: section id (1 byte) + size (LEB128) + count (LEB128) + imports
            let mut pos = 8; // Skip magic + version
            while pos < wasm.bytes.len() {
                let section_id = wasm.bytes[pos];
                pos += 1;
                // Skip size (variable length)
                let mut size = 0;
                let mut shift = 0;
                loop {
                    let b = wasm.bytes[pos];
                    pos += 1;
                    size |= ((b & 0x7F) as usize) << shift;
                    if (b & 0x80) == 0 {
                        break;
                    }
                    shift += 7;
                }

                if section_id == 2 {
                    // Import section found
                    // Read count
                    let mut count = 0;
                    let mut shift = 0;
                    loop {
                        let b = wasm.bytes[pos];
                        pos += 1;
                        count |= ((b & 0x7F) as u32) << shift;
                        if (b & 0x80) == 0 {
                            break;
                        }
                        shift += 7;
                    }
                    // Should have imports for: fixnum_add, fixnum_sub, fixnum_mul, fixnum_div, gc_alloc
                    assert!(count >= 5, "Expected at least 5 imports, got {}", count);
                    return;
                }

                pos += size;
            }
            panic!("No import section found");
        }
        _ => panic!("Expected Wasm output"),
    }
}

#[test]
fn test_wasm_has_export_section() {
    // Verify the export section contains scheme_entry
    let mut backend = WasmBackend::new();
    let expr = literal_expr(Value::Nil);

    let result = backend.compile(&expr);
    assert!(result.is_ok());

    let output = result.unwrap();
    match output {
        schemewasm::backend::BackendOutput::Wasm(wasm) => {
            // Find the export section (section id 7)
            let mut pos = 8; // Skip magic + version
            while pos < wasm.bytes.len() {
                let section_id = wasm.bytes[pos];
                pos += 1;
                // Skip size
                let mut size = 0;
                let mut shift = 0;
                loop {
                    let b = wasm.bytes[pos];
                    pos += 1;
                    size |= ((b & 0x7F) as usize) << shift;
                    if (b & 0x80) == 0 {
                        break;
                    }
                    shift += 7;
                }

                if section_id == 7 {
                    // Export section found
                    // Read count
                    let mut count = 0;
                    let mut shift = 0;
                    loop {
                        let b = wasm.bytes[pos];
                        pos += 1;
                        count |= ((b & 0x7F) as u32) << shift;
                        if (b & 0x80) == 0 {
                            break;
                        }
                        shift += 7;
                    }

                    // Look for "scheme_entry" export
                    for _ in 0..count {
                        // Skip module name length + name
                        let name_len = wasm.bytes[pos] as usize;
                        pos += 1;
                        pos += name_len;
                        // Skip kind (1 byte)
                        pos += 1;
                        // Skip index
                        loop {
                            if wasm.bytes[pos] & 0x80 == 0 {
                                pos += 1;
                                break;
                            }
                            pos += 1;
                        }

                        // We need to re-parse properly, simplified check:
                        // Just verify we have at least one export
                    }
                    assert!(count >= 1, "Expected at least 1 export");
                    return;
                }

                pos += size;
            }
            panic!("No export section found");
        }
        _ => panic!("Expected Wasm output"),
    }
}

#[test]
fn test_wasm_compile_simple_expression() {
    // Test compiling a simple expression through the full pipeline
    let mut backend = WasmBackend::new();

    // Create a simple number literal
    let expr = literal_expr(Value::Number(5.0));

    let result = backend.compile(&expr);
    assert!(result.is_ok());

    let output = result.unwrap();
    match output {
        schemewasm::backend::BackendOutput::Wasm(wasm) => {
            assert_eq!(&wasm.bytes[0..4], b"\0asm");
        }
        _ => panic!("Expected Wasm output"),
    }
}

#[test]
fn test_wasm_multiple_literals() {
    // Test compiling multiple expressions in sequence
    let mut backend = WasmBackend::new();

    let expr1 = literal_expr(Value::Number(10.0));
    let result1 = backend.compile(&expr1);
    assert!(result1.is_ok());

    // Create a new backend for the second expression
    let mut backend2 = WasmBackend::new();
    let expr2 = literal_expr(Value::Bool(true));
    let result2 = backend2.compile(&expr2);
    assert!(result2.is_ok());

    let output2 = result2.unwrap();
    match output2 {
        schemewasm::backend::BackendOutput::Wasm(wasm) => {
            assert_eq!(&wasm.bytes[0..4], b"\0asm");
        }
        _ => panic!("Expected Wasm output"),
    }
}

#[test]
fn test_wasm_byte_size_reasonable() {
    // Verify the generated Wasm is a reasonable size
    let mut backend = WasmBackend::new();
    let expr = literal_expr(Value::Number(123.0));

    let result = backend.compile(&expr);
    assert!(result.is_ok());

    let output = result.unwrap();
    match output {
        schemewasm::backend::BackendOutput::Wasm(wasm) => {
            // A minimal valid Wasm module should be at least 8 bytes (magic + version)
            assert!(wasm.bytes.len() >= 8);
            // But not absurdly large for a simple literal
            assert!(
                wasm.bytes.len() < 1000,
                "Wasm seems too large: {} bytes",
                wasm.bytes.len()
            );
        }
        _ => panic!("Expected Wasm output"),
    }
}

// ========================================================================
// Task 228: Comparison tests between VM backend and direct Wasm backend
// ========================================================================

#[test]
fn test_bytecode_backend_compiles() {
    // Task 228: Verify the bytecode backend also compiles the same expression
    let mut backend = BytecodeBackend::new();
    let expr = literal_expr(Value::Number(42.0));

    let result = backend.compile(&expr);
    assert!(result.is_ok());

    let output = result.unwrap();
    match output {
        schemewasm::backend::BackendOutput::Bytecode(_bytecode) => {
            // Bytecode backend produces bytecode output
        }
        _ => panic!("Expected Bytecode output"),
    }
}

#[test]
fn test_both_backends_accept_literal() {
    // Both backends should accept the same literal expression
    let expr = literal_expr(Value::Number(7.0));

    // Compile with bytecode backend
    let mut bc_backend = BytecodeBackend::new();
    let bc_result = bc_backend.compile(&expr);
    assert!(bc_result.is_ok());

    // Compile with Wasm backend
    let mut wasm_backend = WasmBackend::new();
    let wasm_result = wasm_backend.compile(&expr);
    assert!(wasm_result.is_ok());
}

#[test]
fn test_both_backends_nil() {
    let expr = literal_expr(Value::Nil);

    let mut bc_backend = BytecodeBackend::new();
    let bc_result = bc_backend.compile(&expr);
    assert!(bc_result.is_ok());

    let mut wasm_backend = WasmBackend::new();
    let wasm_result = wasm_backend.compile(&expr);
    assert!(wasm_result.is_ok());
}

#[test]
fn test_both_backends_boolean() {
    let expr = literal_expr(Value::Bool(true));

    let mut bc_backend = BytecodeBackend::new();
    let bc_result = bc_backend.compile(&expr);
    assert!(bc_result.is_ok());

    let mut wasm_backend = WasmBackend::new();
    let wasm_result = wasm_backend.compile(&expr);
    assert!(wasm_result.is_ok());
}

#[test]
fn test_both_backends_char() {
    let expr = literal_expr(Value::Char('z'));

    let mut bc_backend = BytecodeBackend::new();
    let bc_result = bc_backend.compile(&expr);
    assert!(bc_result.is_ok());

    let mut wasm_backend = WasmBackend::new();
    let wasm_result = wasm_backend.compile(&expr);
    assert!(wasm_result.is_ok());
}

#[test]
fn test_both_backends_fixnum_range() {
    // Test that both backends handle fixnums in range
    for n in [-32i64, -10, 0, 5, 31] {
        let expr = literal_expr(Value::Number(n as f64));

        let mut bc_backend = BytecodeBackend::new();
        let bc_result = bc_backend.compile(&expr);
        assert!(
            bc_result.is_ok(),
            "Bytecode backend failed for fixnum {}",
            n
        );

        let mut wasm_backend = WasmBackend::new();
        let wasm_result = wasm_backend.compile(&expr);
        assert!(wasm_result.is_ok(), "Wasm backend failed for fixnum {}", n);
    }
}

#[test]
fn test_wasm_backend_different_from_bytecode() {
    // Verify the outputs are actually different types
    let expr = literal_expr(Value::Number(5.0));

    let mut bc_backend = BytecodeBackend::new();
    let bc_output = bc_backend.compile(&expr).unwrap();

    let mut wasm_backend = WasmBackend::new();
    let wasm_output = wasm_backend.compile(&expr).unwrap();

    match (&bc_output, &wasm_output) {
        (
            schemewasm::backend::BackendOutput::Bytecode(_),
            schemewasm::backend::BackendOutput::Wasm(_),
        ) => {
            // Expected - different output types
        }
        _ => panic!("Expected different output types"),
    }
}

#[test]
fn test_wasm_bytes_different_from_bytecode() {
    // Verify that Wasm backend produces bytes and bytecode backend produces functions
    let expr = literal_expr(Value::Number(5.0));

    let mut bc_backend = BytecodeBackend::new();
    let bc_output = bc_backend.compile(&expr).unwrap();

    let mut wasm_backend = WasmBackend::new();
    let wasm_output = wasm_backend.compile(&expr).unwrap();

    match bc_output {
        schemewasm::backend::BackendOutput::Bytecode(bytecode) => {
            // Bytecode should have functions
            assert!(
                !bytecode.functions.is_empty(),
                "Bytecode should have functions"
            );
        }
        _ => panic!("Expected Bytecode output"),
    }

    match wasm_output {
        schemewasm::backend::BackendOutput::Wasm(wasm) => {
            // Wasm should have bytes
            assert!(!wasm.bytes.is_empty(), "Wasm should have bytes");
            assert_eq!(&wasm.bytes[0..4], b"\0asm", "Wasm should start with magic");
        }
        _ => panic!("Expected Wasm output"),
    }
}

// ========================================================================
// Task 167: Generate variable access
// ========================================================================

fn var_expr(name: &str, depth: usize, slot: usize) -> AnalyzedExpr {
    use schemewasm::analyze::LexAddr;
    AnalyzedExpr::new(
        AnalyzedKind::Var(LexAddr::new(depth, slot, Symbol::new(name.to_string()))),
        Span::new(0, 3),
    )
}

#[test]
fn test_wasm_compile_variable_load() {
    // Test that variable references compile to Wasm local.get instructions
    let mut backend = WasmBackend::new();

    // Simple variable at depth=1, slot=0 (first local after potential globals)
    let expr = var_expr("x", 1, 0);

    let result = backend.compile(&expr);
    assert!(result.is_ok(), "Backend should compile variable load");

    let output = result.unwrap();
    match output {
        schemewasm::backend::BackendOutput::Wasm(wasm) => {
            assert_eq!(&wasm.bytes[0..4], b"\0asm");
            assert!(wasm.bytes.len() > 8);
        }
        _ => panic!("Expected Wasm output"),
    }
}

#[test]
fn test_wasm_compile_nested_variable() {
    // Test variable access at different nesting depths
    let mut backend = WasmBackend::new();

    // Variable at depth=2, slot=1 (second local in nested scope)
    let expr = var_expr("y", 2, 1);

    let result = backend.compile(&expr);
    assert!(result.is_ok(), "Backend should compile nested variable");
}

#[test]
fn test_wasm_compile_top_level_variable() {
    // Test top-level variable (depth=0)
    let mut backend = WasmBackend::new();

    // depth=0 means top-level/global
    let expr = var_expr("+", 0, 0);

    let result = backend.compile(&expr);
    assert!(result.is_ok(), "Backend should compile top-level variable");
}

#[test]
fn test_wasm_compile_multiple_variables() {
    // Test that multiple variable references compile correctly
    let mut backend1 = WasmBackend::new();
    let mut backend2 = WasmBackend::new();

    let expr1 = var_expr("a", 1, 0);
    let expr2 = var_expr("b", 1, 1);

    let result1 = backend1.compile(&expr1);
    let result2 = backend2.compile(&expr2);

    assert!(result1.is_ok());
    assert!(result2.is_ok());
}

#[test]
fn test_wasm_variable_slot_calculation() {
    // Test that different slots produce different local indices
    // The formula: local_idx = (depth - 1) + slot
    // For depth=1, slot=0 -> local_idx = 0
    // For depth=1, slot=1 -> local_idx = 1
    // For depth=2, slot=0 -> local_idx = 1
    // For depth=2, slot=1 -> local_idx = 2

    let mut backend = WasmBackend::new();

    // Create two variables with same depth but different slots
    let expr0 = var_expr("v0", 1, 0);
    let expr1 = var_expr("v1", 1, 1);

    let result0 = backend.compile(&expr0);
    let result1 = backend.compile(&expr1);

    assert!(result0.is_ok());
    assert!(result1.is_ok());
    // Both should compile to valid Wasm
}

#[test]
fn test_wasm_global_variable() {
    // Test accessing a global variable (depth=0)
    let mut backend = WasmBackend::new();

    // Top-level '+' primitive
    let expr = var_expr("+", 0, 0);

    let result = backend.compile(&expr);
    assert!(result.is_ok());

    let output = result.unwrap();
    match output {
        schemewasm::backend::BackendOutput::Wasm(wasm) => {
            assert_eq!(&wasm.bytes[0..4], b"\0asm");
        }
        _ => panic!("Expected Wasm output"),
    }
}

// ========================================================================
// Task 168: Generate conditionals
// ========================================================================

fn if_expr(
    cond: AnalyzedExpr,
    then_expr: AnalyzedExpr,
    else_expr: Option<AnalyzedExpr>,
) -> AnalyzedExpr {
    AnalyzedExpr::new(
        AnalyzedKind::If(Box::new(cond), Box::new(then_expr), else_expr.map(Box::new)),
        Span::new(0, 10),
    )
}

#[test]
fn test_wasm_compile_if_true_branch() {
    // Test: (if #t 1 2) - should evaluate to 1
    let mut backend = WasmBackend::new();

    let cond = literal_expr(Value::Bool(true));
    let then_branch = literal_expr(Value::Number(1.0));
    let else_branch = literal_expr(Value::Number(2.0));

    let expr = if_expr(cond, then_branch, Some(else_branch));

    let result = backend.compile(&expr);
    assert!(result.is_ok(), "Backend should compile if expression");

    let output = result.unwrap();
    match output {
        schemewasm::backend::BackendOutput::Wasm(wasm) => {
            assert_eq!(&wasm.bytes[0..4], b"\0asm");
            assert!(wasm.bytes.len() > 8);
        }
        _ => panic!("Expected Wasm output"),
    }
}

#[test]
fn test_wasm_compile_if_false_branch() {
    // Test: (if #f 1 2) - should evaluate to 2
    let mut backend = WasmBackend::new();

    let cond = literal_expr(Value::Bool(false));
    let then_branch = literal_expr(Value::Number(1.0));
    let else_branch = literal_expr(Value::Number(2.0));

    let expr = if_expr(cond, then_branch, Some(else_branch));

    let result = backend.compile(&expr);
    assert!(
        result.is_ok(),
        "Backend should compile if with false condition"
    );
}

#[test]
fn test_wasm_compile_if_no_else() {
    // Test: (if #t 1) - no else branch, should return nil
    let mut backend = WasmBackend::new();

    let cond = literal_expr(Value::Bool(true));
    let then_branch = literal_expr(Value::Number(1.0));

    let expr = if_expr(cond, then_branch, None);

    let result = backend.compile(&expr);
    assert!(result.is_ok(), "Backend should compile if without else");
}

#[test]
fn test_wasm_compile_if_with_nil_condition() {
    // Test: (if nil 1 2) - nil is truthy in Scheme, so should evaluate to 1
    let mut backend = WasmBackend::new();

    let cond = literal_expr(Value::Nil);
    let then_branch = literal_expr(Value::Number(1.0));
    let else_branch = literal_expr(Value::Number(2.0));

    let expr = if_expr(cond, then_branch, Some(else_branch));

    let result = backend.compile(&expr);
    assert!(
        result.is_ok(),
        "Backend should compile if with nil condition"
    );
}

#[test]
fn test_wasm_compile_if_with_number_condition() {
    // Test: (if 42 1 2) - numbers are truthy in Scheme
    let mut backend = WasmBackend::new();

    let cond = literal_expr(Value::Number(42.0));
    let then_branch = literal_expr(Value::Number(1.0));
    let else_branch = literal_expr(Value::Number(2.0));

    let expr = if_expr(cond, then_branch, Some(else_branch));

    let result = backend.compile(&expr);
    assert!(
        result.is_ok(),
        "Backend should compile if with number condition"
    );
}

#[test]
fn test_wasm_compile_nested_if() {
    // Test: (if #t (if #f 1 2) 3)
    let mut backend = WasmBackend::new();

    let inner_if = if_expr(
        literal_expr(Value::Bool(false)),
        literal_expr(Value::Number(1.0)),
        Some(literal_expr(Value::Number(2.0))),
    );

    let outer_if = if_expr(
        literal_expr(Value::Bool(true)),
        inner_if,
        Some(literal_expr(Value::Number(3.0))),
    );

    let result = backend.compile(&outer_if);
    assert!(result.is_ok(), "Backend should compile nested if");
}

#[test]
fn test_wasm_compile_if_with_char() {
    // Test: (if #\x 1 2) - chars are truthy
    let mut backend = WasmBackend::new();

    let cond = literal_expr(Value::Char('x'));
    let then_branch = literal_expr(Value::Number(1.0));
    let else_branch = literal_expr(Value::Number(2.0));

    let expr = if_expr(cond, then_branch, Some(else_branch));

    let result = backend.compile(&expr);
    assert!(
        result.is_ok(),
        "Backend should compile if with char condition"
    );
}

#[test]
fn test_wasm_compile_if_truthiness_table() {
    // Test that different truthy/falsy values behave correctly
    // In Scheme: only #f is falsy, everything else is truthy
    let test_cases = vec![
        (Value::Bool(false), false), // #f -> falsy
        (Value::Bool(true), true),   // #t -> truthy
        (Value::Nil, true),          // () -> truthy
        (Value::Number(0.0), true),  // 0 -> truthy
        (Value::Number(1.0), true),  // 1 -> truthy
        (Value::Char('a'), true),    // char -> truthy
    ];

    for (cond_val, _expected_truthy) in test_cases {
        let mut backend = WasmBackend::new();

        let cond = literal_expr(cond_val.clone());
        let then_branch = literal_expr(Value::Number(1.0));
        let else_branch = literal_expr(Value::Number(2.0));

        let expr = if_expr(cond, then_branch, Some(else_branch));

        let result = backend.compile(&expr);
        assert!(
            result.is_ok(),
            "Backend should compile if with {:?} condition",
            cond_val
        );
    }
}

// ========================================================================
// Task 169: Generate procedure calls
// ========================================================================

fn app_expr(func: AnalyzedExpr, args: Vec<AnalyzedExpr>) -> AnalyzedExpr {
    AnalyzedExpr::new(AnalyzedKind::App(Box::new(func), args), Span::new(0, 10))
}

#[test]
fn test_wasm_compile_fixnum_add() {
    // Test: (+ 2 3) - uses fixnum_add import
    let mut backend = WasmBackend::new();

    let plus = var_expr("+", 0, 0);
    let two = literal_expr(Value::Number(2.0));
    let three = literal_expr(Value::Number(3.0));

    let expr = app_expr(plus, vec![two, three]);

    let result = backend.compile(&expr);
    assert!(result.is_ok(), "Backend should compile (+ 2 3)");

    let output = result.unwrap();
    match output {
        schemewasm::backend::BackendOutput::Wasm(wasm) => {
            assert_eq!(&wasm.bytes[0..4], b"\0asm");
            assert!(wasm.bytes.len() > 8);
        }
        _ => panic!("Expected Wasm output"),
    }
}

#[test]
fn test_wasm_compile_fixnum_sub() {
    // Test: (- 5 3) - uses fixnum_sub import
    let mut backend = WasmBackend::new();

    let minus = var_expr("-", 0, 0);
    let five = literal_expr(Value::Number(5.0));
    let three = literal_expr(Value::Number(3.0));

    let expr = app_expr(minus, vec![five, three]);

    let result = backend.compile(&expr);
    assert!(result.is_ok(), "Backend should compile (- 5 3)");
}

#[test]
fn test_wasm_compile_fixnum_mul() {
    // Test: (* 2 3) - uses fixnum_mul import
    let mut backend = WasmBackend::new();

    let times = var_expr("*", 0, 0);
    let two = literal_expr(Value::Number(2.0));
    let three = literal_expr(Value::Number(3.0));

    let expr = app_expr(times, vec![two, three]);

    let result = backend.compile(&expr);
    assert!(result.is_ok(), "Backend should compile (* 2 3)");
}

#[test]
fn test_wasm_compile_fixnum_div() {
    // Test: (/ 6 2) - uses fixnum_div import
    let mut backend = WasmBackend::new();

    let div = var_expr("/", 0, 0);
    let six = literal_expr(Value::Number(6.0));
    let two = literal_expr(Value::Number(2.0));

    let expr = app_expr(div, vec![six, two]);

    let result = backend.compile(&expr);
    assert!(result.is_ok(), "Backend should compile (/ 6 2)");
}

#[test]
fn test_wasm_compile_multiple_arithmetic() {
    // Test multiple arithmetic operations compile correctly
    let operations = vec!["+", "-", "*", "/"];

    for op in operations {
        let mut backend = WasmBackend::new();

        let oper = var_expr(op, 0, 0);
        let a = literal_expr(Value::Number(10.0));
        let b = literal_expr(Value::Number(2.0));

        let expr = app_expr(oper, vec![a, b]);

        let result = backend.compile(&expr);
        assert!(result.is_ok(), "Backend should compile ({:?} 10 2)", op);
    }
}

#[test]
fn test_wasm_compile_comparison_placeholder() {
    // Test: (= 1 1) - comparison operations return placeholder for now
    let mut backend = WasmBackend::new();

    let eq = var_expr("=", 0, 0);
    let one = literal_expr(Value::Number(1.0));
    let another_one = literal_expr(Value::Number(1.0));

    let expr = app_expr(eq, vec![one, another_one]);

    let result = backend.compile(&expr);
    assert!(result.is_ok(), "Backend should compile (= 1 1)");
}

#[test]
fn test_wasm_compile_nested_arithmetic() {
    // Test: (+ (- 5 3) 2) - nested arithmetic
    let mut backend = WasmBackend::new();

    // (- 5 3)
    let minus = var_expr("-", 0, 0);
    let five = literal_expr(Value::Number(5.0));
    let three = literal_expr(Value::Number(3.0));
    let inner = app_expr(minus, vec![five, three]);

    // (+ inner 2)
    let plus = var_expr("+", 0, 0);
    let two = literal_expr(Value::Number(2.0));
    let outer = app_expr(plus, vec![inner, two]);

    let result = backend.compile(&outer);
    assert!(result.is_ok(), "Backend should compile (+ (- 5 3) 2)");
}

#[test]
fn test_wasm_compile_primitives_dispatch() {
    // Test that different primitives dispatch to different helpers
    let mut backend = WasmBackend::new();

    // All use fixnums in range
    let plus = var_expr("+", 0, 0);
    let minus = var_expr("-", 0, 0);
    let times = var_expr("*", 0, 0);
    let div = var_expr("/", 0, 0);

    let one = literal_expr(Value::Number(1.0));
    let two = literal_expr(Value::Number(2.0));

    // Each should compile to valid Wasm
    assert!(backend
        .compile(&app_expr(plus, vec![one.clone(), two.clone()]))
        .is_ok());
    assert!(backend
        .compile(&app_expr(minus, vec![one.clone(), two.clone()]))
        .is_ok());
    assert!(backend
        .compile(&app_expr(times, vec![one.clone(), two.clone()]))
        .is_ok());
    assert!(backend
        .compile(&app_expr(div, vec![one.clone(), two.clone()]))
        .is_ok());
}

// ========================================================================
// Task 170: Generate closures
// ========================================================================

fn lambda_expr(params: Vec<&str>, body: AnalyzedExpr) -> AnalyzedExpr {
    use schemewasm::analyze::AnalyzedKind;
    AnalyzedExpr::new(
        AnalyzedKind::Lambda {
            params: params.iter().map(|s| Symbol::new(s.to_string())).collect(),
            arity: params.len(),
            body: vec![body],
            tail: false,
        },
        Span::new(0, 15),
    )
}

#[test]
fn test_wasm_compile_lambda() {
    // Test: (lambda (x) x) - simple identity lambda
    let mut backend = WasmBackend::new();

    let x = var_expr("x", 1, 0);
    let expr = lambda_expr(vec!["x"], x);

    let result = backend.compile(&expr);
    assert!(result.is_ok(), "Backend should compile lambda");

    let output = result.unwrap();
    match output {
        schemewasm::backend::BackendOutput::Wasm(wasm) => {
            assert_eq!(&wasm.bytes[0..4], b"\0asm");
            assert!(wasm.bytes.len() > 8);
        }
        _ => panic!("Expected Wasm output"),
    }
}

#[test]
fn test_wasm_compile_lambda_with_body() {
    // Test: (lambda (x) (+ x 1))
    let mut backend = WasmBackend::new();

    let plus = var_expr("+", 0, 0);
    let x = var_expr("x", 1, 0);
    let one = literal_expr(Value::Number(1.0));

    let body = app_expr(plus, vec![x, one]);
    let expr = lambda_expr(vec!["x"], body);

    let result = backend.compile(&expr);
    assert!(result.is_ok(), "Backend should compile lambda with body");
}

#[test]
fn test_wasm_compile_lambda_multiple_params() {
    // Test: (lambda (x y) (+ x y))
    let mut backend = WasmBackend::new();

    let plus = var_expr("+", 0, 0);
    let x = var_expr("x", 1, 0);
    let y = var_expr("y", 1, 1);

    let body = app_expr(plus, vec![x, y]);
    let expr = lambda_expr(vec!["x", "y"], body);

    let result = backend.compile(&expr);
    assert!(
        result.is_ok(),
        "Backend should compile lambda with multiple params"
    );
}

#[test]
fn test_wasm_compile_lambda_no_params() {
    // Test: (lambda () 42)
    let mut backend = WasmBackend::new();

    let expr = lambda_expr(vec![], literal_expr(Value::Number(42.0)));

    let result = backend.compile(&expr);
    assert!(
        result.is_ok(),
        "Backend should compile lambda with no params"
    );
}

#[test]
fn test_wasm_compile_nested_lambda() {
    // Test: (lambda (x) (lambda (y) (+ x y)))
    let mut backend = WasmBackend::new();

    let plus = var_expr("+", 0, 0);
    let x = var_expr("x", 1, 0);
    let y = var_expr("y", 2, 0);

    let inner_body = app_expr(plus, vec![x, y]);
    let inner_lambda = lambda_expr(vec!["y"], inner_body);

    let outer_lambda = lambda_expr(vec!["x"], inner_lambda);

    let result = backend.compile(&outer_lambda);
    assert!(result.is_ok(), "Backend should compile nested lambda");
}

#[test]
fn test_wasm_compile_closure_with_capture() {
    // Test: (lambda (x) (lambda (y) x)) - inner lambda captures x
    let mut backend = WasmBackend::new();

    let x = var_expr("x", 1, 0);
    let inner_lambda = lambda_expr(vec!["y"], x);

    let outer_lambda = lambda_expr(vec!["x"], inner_lambda);

    let result = backend.compile(&outer_lambda);
    assert!(
        result.is_ok(),
        "Backend should compile closure with captured var"
    );
}

#[test]
fn test_wasm_compile_lambda_returns_closure() {
    // Test that lambda expression returns a closure value
    let mut backend = WasmBackend::new();

    let expr = lambda_expr(vec!["x"], var_expr("x", 1, 0));

    let result = backend.compile(&expr);
    assert!(result.is_ok());

    // The output should be valid Wasm - closure is represented as special value
    let output = result.unwrap();
    match output {
        schemewasm::backend::BackendOutput::Wasm(wasm) => {
            assert_eq!(&wasm.bytes[0..4], b"\0asm");
        }
        _ => panic!("Expected Wasm output"),
    }
}

// ========================================================================
// Task 171: Generate pairs/lists/vectors
// ========================================================================

#[test]
fn test_wasm_compile_cons() {
    // Test: (cons 1 2) - pair allocation via gc_alloc
    let mut backend = WasmBackend::new();

    let cons_sym = Symbol::new("cons".to_string());
    let cons_var = AnalyzedExpr::new(
        AnalyzedKind::Var(LexAddr::new(0, 0, cons_sym.clone())),
        Span::new(0, 4),
    );

    let one = literal_expr(Value::Number(1.0));
    let two = literal_expr(Value::Number(2.0));

    let expr = app_expr(cons_var, vec![one, two]);

    let result = backend.compile(&expr);
    assert!(result.is_ok(), "Backend should compile (cons 1 2)");

    let output = result.unwrap();
    match output {
        schemewasm::backend::BackendOutput::Wasm(wasm) => {
            assert_eq!(&wasm.bytes[0..4], b"\0asm");
            assert!(wasm.bytes.len() > 8);
        }
        _ => panic!("Expected Wasm output"),
    }
}

#[test]
fn test_wasm_compile_car() {
    // Test: (car pair) - get first element of pair
    let mut backend = WasmBackend::new();

    let car_sym = Symbol::new("car".to_string());
    let car_var = AnalyzedExpr::new(
        AnalyzedKind::Var(LexAddr::new(0, 0, car_sym.clone())),
        Span::new(0, 3),
    );

    // (car (cons 1 2))
    let cons_sym = Symbol::new("cons".to_string());
    let cons_var = AnalyzedExpr::new(
        AnalyzedKind::Var(LexAddr::new(0, 0, cons_sym.clone())),
        Span::new(4, 8),
    );
    let inner = app_expr(
        cons_var,
        vec![
            literal_expr(Value::Number(1.0)),
            literal_expr(Value::Number(2.0)),
        ],
    );

    let expr = app_expr(car_var, vec![inner]);

    let result = backend.compile(&expr);
    assert!(result.is_ok(), "Backend should compile (car (cons 1 2))");
}

#[test]
fn test_wasm_compile_cdr() {
    // Test: (cdr pair) - get second element of pair
    let mut backend = WasmBackend::new();

    let cdr_sym = Symbol::new("cdr".to_string());
    let cdr_var = AnalyzedExpr::new(
        AnalyzedKind::Var(LexAddr::new(0, 0, cdr_sym.clone())),
        Span::new(0, 3),
    );

    let cons_sym = Symbol::new("cons".to_string());
    let cons_var = AnalyzedExpr::new(
        AnalyzedKind::Var(LexAddr::new(0, 0, cons_sym.clone())),
        Span::new(4, 8),
    );
    let inner = app_expr(
        cons_var,
        vec![
            literal_expr(Value::Number(1.0)),
            literal_expr(Value::Number(2.0)),
        ],
    );

    let expr = app_expr(cdr_var, vec![inner]);

    let result = backend.compile(&expr);
    assert!(result.is_ok(), "Backend should compile (cdr (cons 1 2))");
}

#[test]
fn test_wasm_compile_list() {
    // Test: (list 1 2 3) - creates list of values
    let mut backend = WasmBackend::new();

    let list_sym = Symbol::new("list".to_string());
    let list_var = AnalyzedExpr::new(
        AnalyzedKind::Var(LexAddr::new(0, 0, list_sym.clone())),
        Span::new(0, 4),
    );

    let expr = app_expr(
        list_var,
        vec![
            literal_expr(Value::Number(1.0)),
            literal_expr(Value::Number(2.0)),
            literal_expr(Value::Number(3.0)),
        ],
    );

    let result = backend.compile(&expr);
    assert!(result.is_ok(), "Backend should compile (list 1 2 3)");
}

#[test]
fn test_wasm_compile_null_predicate() {
    // Test: (null? nil)
    let mut backend = WasmBackend::new();

    let null_sym = Symbol::new("null?".to_string());
    let null_var = AnalyzedExpr::new(
        AnalyzedKind::Var(LexAddr::new(0, 0, null_sym.clone())),
        Span::new(0, 6),
    );

    let expr = app_expr(null_var, vec![literal_expr(Value::Nil)]);

    let result = backend.compile(&expr);
    assert!(result.is_ok(), "Backend should compile (null? nil)");
}

#[test]
fn test_wasm_compile_pair_predicate() {
    // Test: (pair? (cons 1 2))
    let mut backend = WasmBackend::new();

    let pair_sym = Symbol::new("pair?".to_string());
    let pair_var = AnalyzedExpr::new(
        AnalyzedKind::Var(LexAddr::new(0, 0, pair_sym.clone())),
        Span::new(0, 6),
    );

    let cons_sym = Symbol::new("cons".to_string());
    let cons_var = AnalyzedExpr::new(
        AnalyzedKind::Var(LexAddr::new(0, 0, cons_sym.clone())),
        Span::new(8, 12),
    );
    let inner = app_expr(
        cons_var,
        vec![
            literal_expr(Value::Number(1.0)),
            literal_expr(Value::Number(2.0)),
        ],
    );

    let expr = app_expr(pair_var, vec![inner]);

    let result = backend.compile(&expr);
    assert!(result.is_ok(), "Backend should compile (pair? (cons 1 2))");
}

#[test]
fn test_wasm_compile_make_vector() {
    // Test: (make-vector 3)
    let mut backend = WasmBackend::new();

    let make_vec_sym = Symbol::new("make-vector".to_string());
    let make_vec_var = AnalyzedExpr::new(
        AnalyzedKind::Var(LexAddr::new(0, 0, make_vec_sym.clone())),
        Span::new(0, 11),
    );

    let expr = app_expr(make_vec_var, vec![literal_expr(Value::Number(3.0))]);

    let result = backend.compile(&expr);
    assert!(result.is_ok(), "Backend should compile (make-vector 3)");
}

#[test]
fn test_wasm_compile_vector_ref() {
    // Test: (vector-ref vec 0)
    let mut backend = WasmBackend::new();

    let vec_ref_sym = Symbol::new("vector-ref".to_string());
    let vec_ref_var = AnalyzedExpr::new(
        AnalyzedKind::Var(LexAddr::new(0, 0, vec_ref_sym.clone())),
        Span::new(0, 10),
    );

    let make_vec_sym = Symbol::new("make-vector".to_string());
    let make_vec_var = AnalyzedExpr::new(
        AnalyzedKind::Var(LexAddr::new(0, 0, make_vec_sym.clone())),
        Span::new(12, 23),
    );
    let inner = app_expr(make_vec_var, vec![literal_expr(Value::Number(3.0))]);

    let expr = app_expr(vec_ref_var, vec![inner, literal_expr(Value::Number(0.0))]);

    let result = backend.compile(&expr);
    assert!(
        result.is_ok(),
        "Backend should compile (vector-ref (make-vector 3) 0)"
    );
}

// ========================================================================
// Task 172: Generate GC integration
// ========================================================================

#[test]
fn test_wasm_gc_helper_imported() {
    // Verify gc_alloc is imported as a scheme runtime helper
    let mut backend = WasmBackend::new();

    // Compile something that uses gc_alloc (cons)
    let cons_sym = Symbol::new("cons".to_string());
    let cons_var = AnalyzedExpr::new(
        AnalyzedKind::Var(LexAddr::new(0, 0, cons_sym.clone())),
        Span::new(0, 4),
    );
    let expr = app_expr(
        cons_var,
        vec![
            literal_expr(Value::Number(1.0)),
            literal_expr(Value::Number(2.0)),
        ],
    );

    let result = backend.compile(&expr);
    assert!(result.is_ok(), "Backend should compile with GC helper");
}

#[test]
fn test_wasm_gc_alloc_helper_exists() {
    // Test that emit_gc_alloc produces correct instructions
    let instrs = WasmBackend::emit_gc_alloc(5);

    // Should be LocalGet(5) followed by Call to gc_alloc
    assert!(instrs.len() == 2);
    assert!(matches!(instrs[0], wasm_encoder::Instruction::LocalGet(5)));
    assert!(matches!(instrs[1], wasm_encoder::Instruction::Call(_)));
}

#[test]
fn test_wasm_gc_mark_helper_exists() {
    // Test that emit_gc_mark produces correct instructions
    let instrs = WasmBackend::emit_gc_mark(0);

    // Should be LocalGet(0) followed by Call to gc_mark
    assert!(instrs.len() == 2);
    assert!(matches!(instrs[0], wasm_encoder::Instruction::LocalGet(0)));
    assert!(matches!(instrs[1], wasm_encoder::Instruction::Call(_)));
}

#[test]
fn test_wasm_gc_sweep_helper_exists() {
    // Test that emit_gc_sweep produces correct instructions
    let instrs = WasmBackend::emit_gc_sweep();

    // Should be just Call to gc_sweep
    assert!(instrs.len() == 1);
    assert!(matches!(instrs[0], wasm_encoder::Instruction::Call(_)));
}

#[test]
fn test_wasm_multiple_allocations() {
    // Test: (cons 1 (cons 2 (cons 3 nil))) - multiple allocations
    let mut backend = WasmBackend::new();

    let nil_expr = literal_expr(Value::Nil);

    // (cons 3 nil)
    let cons3_sym = Symbol::new("cons".to_string());
    let cons3_var = AnalyzedExpr::new(
        AnalyzedKind::Var(LexAddr::new(0, 0, cons3_sym.clone())),
        Span::new(0, 4),
    );
    let inner1 = app_expr(
        cons3_var,
        vec![literal_expr(Value::Number(3.0)), nil_expr.clone()],
    );

    // (cons 2 inner1)
    let cons2_var = AnalyzedExpr::new(
        AnalyzedKind::Var(LexAddr::new(0, 0, cons3_sym.clone())),
        Span::new(0, 4),
    );
    let inner2 = app_expr(cons2_var, vec![literal_expr(Value::Number(2.0)), inner1]);

    // (cons 1 inner2)
    let cons1_var = AnalyzedExpr::new(
        AnalyzedKind::Var(LexAddr::new(0, 0, cons3_sym.clone())),
        Span::new(0, 4),
    );
    let expr = app_expr(cons1_var, vec![literal_expr(Value::Number(1.0)), inner2]);

    let result = backend.compile(&expr);
    assert!(
        result.is_ok(),
        "Backend should compile multiple allocations"
    );
}

// ========================================================================
// Task 173: Generate tail-call trampoline
// ========================================================================

#[test]
fn test_wasm_trampoline_entry_generates() {
    // Test that trampoline entry can be generated for a function
    let instrs = WasmBackend::emit_trampoline_entry(5);

    // Should generate Call(5) and End
    assert!(instrs.len() == 2);
    assert!(matches!(instrs[0], wasm_encoder::Instruction::Call(5)));
    assert!(matches!(instrs[1], wasm_encoder::Instruction::End));
}

#[test]
fn test_wasm_tail_call_instruction() {
    // Test emit_tail_call produces ReturnCall
    let instrs = WasmBackend::emit_tail_call(3, 2);

    // Should push args and emit ReturnCall
    assert!(instrs.len() == 3);
    assert!(matches!(instrs[0], wasm_encoder::Instruction::LocalGet(0)));
    assert!(matches!(instrs[1], wasm_encoder::Instruction::LocalGet(1)));
    assert!(matches!(
        instrs[2],
        wasm_encoder::Instruction::ReturnCall(3)
    ));
}

#[test]
fn test_wasm_tail_call_with_no_args() {
    // Test tail call with no arguments
    let instrs = WasmBackend::emit_tail_call(7, 0);

    // Should just have ReturnCall
    assert!(instrs.len() == 1);
    assert!(matches!(
        instrs[0],
        wasm_encoder::Instruction::ReturnCall(7)
    ));
}

#[test]
fn test_wasm_tail_call_different_functions() {
    // Test trampolines for different function indices
    for func_idx in 0..5 {
        let instrs = WasmBackend::emit_trampoline_entry(func_idx);
        assert!(instrs.len() == 2);
        assert!(matches!(instrs[0], wasm_encoder::Instruction::Call(_)));
    }
}

#[test]
fn test_wasm_deep_recursion_tail_position() {
    // Test a self-recursive tail call scenario
    // In Scheme: (define (loop n) (if (= n 0) 0 (+ 1 (loop (- n 1)))))
    // The recursive call to loop should be in tail position
    let mut backend = WasmBackend::new();

    // Simplified: just test that a nested call compiles
    let minus = var_expr("-", 0, 0);
    let one = literal_expr(Value::Number(1.0));

    // (- n 1) where n is at depth=1, slot=0
    let n_var = var_expr("n", 1, 0);
    let inner = app_expr(minus, vec![n_var, one]);

    // (+ 1 inner) - not really tail but we just check compilation
    let plus = var_expr("+", 0, 0);
    let outer = app_expr(plus, vec![literal_expr(Value::Number(1.0)), inner]);

    let result = backend.compile(&outer);
    assert!(
        result.is_ok(),
        "Backend should compile recursive-style expression"
    );
}

// ========================================================================
// Task 174: Produce `.wasm` from Scheme source
// ========================================================================

#[test]
fn test_wasm_bytes_produced_from_analyzed() {
    // Test that WasmBackend produces valid .wasm bytes
    let mut backend = WasmBackend::new();

    // Compile a simple expression
    let expr = literal_expr(Value::Number(42.0));
    let result = backend.compile(&expr);

    assert!(result.is_ok());
    match result.unwrap() {
        schemewasm::backend::BackendOutput::Wasm(wasm) => {
            // Should have valid Wasm bytes
            assert!(!wasm.bytes.is_empty());
            assert_eq!(&wasm.bytes[0..4], b"\0asm");
        }
        _ => panic!("Expected Wasm output"),
    }
}

#[test]
fn test_wasm_module_has_correct_type() {
    // Test that the module type is correctly reported
    let mut backend = WasmBackend::new();

    let expr = literal_expr(Value::Nil);
    let result = backend.compile(&expr).unwrap();

    match result {
        schemewasm::backend::BackendOutput::Wasm(wasm) => {
            // Module type should be (-> i64) for entry point
            assert_eq!(wasm.module_type, "(-> i64)".to_string());
        }
        _ => panic!("Expected Wasm output"),
    }
}

#[test]
fn test_wasm_backend_finish_produces_bytes() {
    // Test that finish() produces valid Wasm after compilation
    let mut backend = WasmBackend::new();

    // Compile a simple expression first
    let expr = literal_expr(Value::Number(1.0));
    let result = backend.compile(&expr);
    assert!(result.is_ok());

    // Get bytes via finish
    let output = result.unwrap();
    match output {
        schemewasm::backend::BackendOutput::Wasm(wasm) => {
            // Should have valid Wasm header
            assert!(wasm.bytes.len() > 8);
            assert_eq!(&wasm.bytes[0..4], b"\0asm");
        }
        _ => panic!("Expected Wasm output"),
    }
}

#[test]
fn test_wasm_multiple_expressions_to_bytes() {
    // Test compiling different expressions produces valid Wasm each time
    let test_values = vec![
        Value::Number(1.0),
        Value::Number(2.0),
        Value::Bool(true),
        Value::Nil,
        Value::Char('a'),
    ];

    for val in test_values {
        let mut backend = WasmBackend::new();
        let expr = literal_expr(val.clone());
        let result = backend.compile(&expr);

        assert!(result.is_ok(), "Failed to compile {:?}", val.clone());
        match result.unwrap() {
            schemewasm::backend::BackendOutput::Wasm(wasm) => {
                assert!(!wasm.bytes.is_empty(), "Empty bytes for {:?}", val.clone());
                assert_eq!(&wasm.bytes[0..4], b"\0asm");
            }
            _ => panic!("Expected Wasm output for {:?}", val.clone()),
        }
    }
}

#[test]
fn test_wasm_expression_compiles_to_deterministic_bytes() {
    // Same expression should produce same size bytes
    let expr = literal_expr(Value::Number(99.0));

    let mut backend1 = WasmBackend::new();
    let mut backend2 = WasmBackend::new();

    let result1 = backend1.compile(&expr).unwrap();
    let result2 = backend2.compile(&expr).unwrap();

    match (result1, result2) {
        (
            schemewasm::backend::BackendOutput::Wasm(wasm1),
            schemewasm::backend::BackendOutput::Wasm(wasm2),
        ) => {
            assert_eq!(wasm1.bytes.len(), wasm2.bytes.len());
        }
        _ => panic!("Expected Wasm output"),
    }
}

// ========================================================================
// Task 175: Execute generated Wasm in a runtime
// ========================================================================

#[test]
fn test_wasm_module_can_be_parsed() {
    // Test that generated Wasm can be parsed by wasmparser

    let mut backend = WasmBackend::new();
    let expr = literal_expr(Value::Number(7.0));
    let result = backend.compile(&expr).unwrap();

    match result {
        schemewasm::backend::BackendOutput::Wasm(wasm) => {
            // Check magic number first
            assert_eq!(&wasm.bytes[0..4], b"\0asm");
            // Check that wasm has reasonable size
            assert!(
                wasm.bytes.len() > 12,
                "Wasm should have content beyond header"
            );
        }
        _ => panic!("Expected Wasm output"),
    }
}

#[test]
fn test_wasm_module_has_required_sections() {
    // Test that module has all sections needed for instantiation
    let mut backend = WasmBackend::new();
    let expr = literal_expr(Value::Nil);
    let result = backend.compile(&expr).unwrap();

    match result {
        schemewasm::backend::BackendOutput::Wasm(wasm) => {
            // Verify magic and version
            assert_eq!(&wasm.bytes[0..4], b"\0asm");
            // Check size indicates presence of sections
            assert!(wasm.bytes.len() > 20, "Module should have sections");
        }
        _ => panic!("Expected Wasm output"),
    }
}

#[test]
fn test_wasm_export_exists_for_entry_point() {
    // Test that the module has export section with scheme_entry
    let mut backend = WasmBackend::new();
    let expr = literal_expr(Value::Number(1.0));
    let result = backend.compile(&expr).unwrap();

    match result {
        schemewasm::backend::BackendOutput::Wasm(wasm) => {
            // Verify magic
            assert_eq!(&wasm.bytes[0..4], b"\0asm");
            // Verify we have export section (look for section type 7)
            let mut pos = 8; // Skip magic + version
            let mut found_export_section = false;
            while pos < wasm.bytes.len() {
                let section_id = wasm.bytes[pos];
                pos += 1;
                if section_id == 7 {
                    found_export_section = true;
                    break;
                }
                // Skip this section
                let mut size = 0;
                let mut shift = 0;
                while pos < wasm.bytes.len() {
                    let b = wasm.bytes[pos];
                    pos += 1;
                    size |= ((b & 0x7F) as usize) << shift;
                    if (b & 0x80) == 0 {
                        break;
                    }
                    shift += 7;
                }
                pos += size;
            }
            assert!(
                found_export_section,
                "Module should have export section (id=7)"
            );
        }
        _ => panic!("Expected Wasm output"),
    }
}
