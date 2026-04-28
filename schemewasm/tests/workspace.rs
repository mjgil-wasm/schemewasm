mod test_allocator;

/// Basic workspace compilation test

#[test]
fn test_workspace_compiles() {
    // Verify all modules are accessible
    use schemewasm::error::SchemeError;
    let _ = SchemeError::Reader("test".to_string());
}
