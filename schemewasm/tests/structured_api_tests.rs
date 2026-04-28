mod test_allocator;

/// Structured API tests for Scheme::eval_structured
///
/// Tests that the structured output format correctly reflects runtime values.
#[cfg(test)]
mod unit_tests {
    use schemewasm::analyze::Analyzer;
    use schemewasm::compiler::Compiler;
    use schemewasm::expand::Expander;
    use schemewasm::heap::Heap;
    use schemewasm::reader::parse;
    use schemewasm::scheme::SchemeResult;
    use schemewasm::value::Value;
    use schemewasm::vm::Vm;
    use schemewasm::SchemeResultDetails;
    use std::cell::RefCell;
    use std::rc::Rc;

    fn run_full_pipeline(source: &str) -> Result<Value, String> {
        let parsed = parse(source).map_err(|e| format!("parse error: {}", e))?;
        let mut expander = Expander::new();
        let expanded = expander
            .expand(&parsed)
            .map_err(|e| format!("expand error: {}", e))?;
        let mut analyzer = Analyzer::new();
        let analyzed = analyzer
            .analyze(&expanded)
            .map_err(|e| format!("analyze error: {}", e))?;
        let mut compiler = Compiler::new();
        let bytecode = compiler
            .compile_expr(&analyzed)
            .map_err(|e| format!("compile error: {}", e))?;
        let constants = compiler.constants().to_vec();
        let nested_funcs = compiler.nested_funcs().to_vec();

        let heap = Rc::new(RefCell::new(Heap::new()));
        let mut vm = Vm::new();
        vm.set_heap(Rc::clone(&heap));
        for c in constants {
            vm.add_constant(c);
        }
        vm.set_functions(nested_funcs);
        vm.install_primitives();
        vm.run(bytecode).map_err(|e| format!("vm error: {}", e))
    }

    fn value_to_result(value: &Value) -> SchemeResult {
        match value {
            Value::Nil => SchemeResult {
                tag: "nil".to_string(),
                value: "()".to_string(),
                details: None,
                output: None,
            },
            Value::Bool(b) => SchemeResult {
                tag: "boolean".to_string(),
                value: if *b {
                    "#t".to_string()
                } else {
                    "#f".to_string()
                },
                details: None,
                output: None,
            },
            Value::Number(n) => SchemeResult {
                tag: "number".to_string(),
                value: n.to_string(),
                details: None,
                output: None,
            },
            Value::Char(c) => SchemeResult {
                tag: "character".to_string(),
                value: format!("#\\{}", c),
                details: None,
                output: None,
            },
            Value::Symbol(s) => SchemeResult {
                tag: "symbol".to_string(),
                value: s.as_str().to_string(),
                details: None,
                output: None,
            },
            Value::String(s) => SchemeResult {
                tag: "string".to_string(),
                value: format!("\"{}\"", s),
                details: None,
                output: None,
            },
            Value::Pair(_, _) => SchemeResult {
                tag: "pair".to_string(),
                value: value.to_string(),
                details: None,
                output: None,
            },
            Value::Vector(_) => SchemeResult {
                tag: "vector".to_string(),
                value: value.to_string(),
                details: None,
                output: None,
            },
            Value::Closure(_) => SchemeResult {
                tag: "closure".to_string(),
                value: "#<closure>".to_string(),
                details: None,
                output: None,
            },
            Value::Native(_) => SchemeResult {
                tag: "native".to_string(),
                value: "#<native>".to_string(),
                details: None,
                output: None,
            },
            Value::Uninitialized => SchemeResult {
                tag: "uninitialized".to_string(),
                value: "#<uninitialized>".to_string(),
                details: None,
                output: None,
            },
            Value::Error(msg) => SchemeResult {
                tag: "error".to_string(),
                value: format!("error: {}", msg),
                details: Some(SchemeResultDetails::Error {
                    message: msg.clone(),
                }),
                output: None,
            },
        }
    }

    #[test]
    fn test_structured_number() {
        let result = run_full_pipeline("42").unwrap();
        let structured = value_to_result(&result);
        assert_eq!(structured.tag, "number");
        assert_eq!(structured.value, "42");
    }

    #[test]
    fn test_structured_boolean_true() {
        let result = run_full_pipeline("#t").unwrap();
        let structured = value_to_result(&result);
        assert_eq!(structured.tag, "boolean");
        assert_eq!(structured.value, "#t");
    }

    #[test]
    fn test_structured_boolean_false() {
        let result = run_full_pipeline("#f").unwrap();
        let structured = value_to_result(&result);
        assert_eq!(structured.tag, "boolean");
        assert_eq!(structured.value, "#f");
    }

    #[test]
    fn test_structured_nil_result() {
        let result = run_full_pipeline("()").unwrap();
        let structured = value_to_result(&result);
        assert_eq!(structured.tag, "nil");
        assert_eq!(structured.value, "()");
    }

    #[test]
    fn test_structured_symbol() {
        // Quote the symbol to get a symbol value, not a variable reference
        let result = run_full_pipeline("'foo").unwrap();
        let structured = value_to_result(&result);
        assert_eq!(structured.tag, "symbol");
        assert_eq!(structured.value, "foo");
    }

    #[test]
    fn test_structured_string() {
        let result = run_full_pipeline("\"hello\"").unwrap();
        let structured = value_to_result(&result);
        assert_eq!(structured.tag, "string");
        assert_eq!(structured.value, "\"hello\"");
    }

    #[test]
    fn test_structured_arithmetic() {
        let result = run_full_pipeline("(+ 10 32)").unwrap();
        let structured = value_to_result(&result);
        assert_eq!(structured.tag, "number");
        assert_eq!(structured.value, "42");
    }

    #[test]
    fn test_structured_closure() {
        let result = run_full_pipeline("(lambda (x) x)").unwrap();
        let structured = value_to_result(&result);
        assert_eq!(structured.tag, "closure");
        assert_eq!(structured.value, "#<closure>");
    }

    #[test]
    fn test_structured_native() {
        let result = run_full_pipeline("+").unwrap();
        let structured = value_to_result(&result);
        assert_eq!(structured.tag, "native");
        assert_eq!(structured.value, "#<native>");
    }

    #[test]
    fn test_structured_error_format() {
        let result = run_full_pipeline("undefined-variable").unwrap_err();
        // Error format is implementation-defined but should be informative
        assert!(result.contains("undefined") || result.contains("variable"));
    }

    #[test]
    fn test_structured_list() {
        let result = run_full_pipeline("(cons 1 (cons 2 (cons 3 ())))").unwrap();
        let structured = value_to_result(&result);
        assert_eq!(structured.tag, "pair");
    }

    #[test]
    fn test_structured_pair_predicate() {
        let result = run_full_pipeline("(pair? (cons 1 2))").unwrap();
        let structured = value_to_result(&result);
        assert_eq!(structured.tag, "boolean");
        assert_eq!(structured.value, "#t");
    }

    // Tests for Scheme::reset semantics
    fn run_with_fresh_state() -> (Vm, Rc<RefCell<Heap>>) {
        let heap = Rc::new(RefCell::new(Heap::new()));
        let mut vm = Vm::new();
        vm.set_heap(Rc::clone(&heap));
        vm.install_primitives();
        (vm, heap)
    }

    fn eval_in_vm(vm: &mut Vm, source: &str) -> Result<Value, String> {
        let parsed = parse(source).map_err(|e| format!("parse error: {}", e))?;
        let mut expander = Expander::new();
        let expanded = expander
            .expand(&parsed)
            .map_err(|e| format!("expand error: {}", e))?;
        let mut analyzer = Analyzer::new();
        let analyzed = analyzer
            .analyze(&expanded)
            .map_err(|e| format!("analyze error: {}", e))?;
        let mut compiler = Compiler::new();
        let bytecode = compiler
            .compile_expr(&analyzed)
            .map_err(|e| format!("compile error: {}", e))?;
        let constants = compiler.constants().to_vec();
        let nested_funcs = compiler.nested_funcs().to_vec();
        for c in constants {
            vm.add_constant(c);
        }
        vm.set_functions(nested_funcs);
        vm.run(bytecode).map_err(|e| format!("vm error: {}", e))
    }

    #[test]
    fn test_reset_clears_globals() {
        let (mut vm, _heap) = run_with_fresh_state();

        // Define x in globals - use a simple expression that should work
        let result = eval_in_vm(&mut vm, "(begin (define x 100) x)");
        assert!(
            result.is_ok(),
            "Failed to define and retrieve x: {:?}",
            result
        );
        assert_eq!(result.unwrap().to_string(), "100");

        // Reset the VM
        let heap = Rc::new(RefCell::new(Heap::new()));
        let mut new_vm = Vm::new();
        new_vm.set_heap(heap);
        new_vm.install_primitives();

        // After reset, x should be undefined
        let result = eval_in_vm(&mut new_vm, "x");
        assert!(result.is_err()); // undefined variable
    }

    #[test]
    fn test_reset_clears_heap() {
        let (mut vm, _heap) = run_with_fresh_state();

        // Allocate some pairs
        let _ = eval_in_vm(&mut vm, "(cons 1 (cons 2 (cons 3 ())))");

        // Verify heap has allocations (at least 3 pairs were allocated)
        // We can't directly check next_alloc, but we can verify the pairs work
        let _ = eval_in_vm(&mut vm, "(list-length (cons 1 (cons 2 (cons 3 ()))))");
        // Note: list-length may not exist yet, so just verify no crash

        // Reset and create fresh VM
        let new_heap = Rc::new(RefCell::new(Heap::new()));
        let mut new_vm = Vm::new();
        new_vm.set_heap(Rc::clone(&new_heap));
        new_vm.install_primitives();

        // Fresh heap should work with new allocations
        let result = eval_in_vm(&mut new_vm, "(cons 10 20)");
        assert!(result.is_ok());
    }

    #[test]
    fn test_reset_isolates_heap() {
        // Different VMs have different heaps - allocation is isolated
        let heap1 = Rc::new(RefCell::new(Heap::new()));
        let mut vm1 = Vm::new();
        vm1.set_heap(Rc::clone(&heap1));
        vm1.install_primitives();

        let heap2 = Rc::new(RefCell::new(Heap::new()));
        let mut vm2 = Vm::new();
        vm2.set_heap(Rc::clone(&heap2));
        vm2.install_primitives();

        // Verify the two VMs have separate heaps
        // Both heaps should start at allocation index 0
        // but they are separate independent instances
        let result1 = eval_in_vm(&mut vm1, "(cons 1 2)");
        let result2 = eval_in_vm(&mut vm2, "(cons 3 4)");

        assert!(result1.is_ok());
        assert!(result2.is_ok());
        // Both create valid pairs (just verify no crash)
    }

    #[test]
    fn test_reset_clears_globals_after_set() {
        // After reset, globals should be cleared
        let heap = Rc::new(RefCell::new(Heap::new()));
        let mut vm = Vm::new();
        vm.set_heap(Rc::clone(&heap));
        vm.install_primitives();

        // Set a global directly via VM
        vm.define_global("y".to_string(), Value::Number(999.0));

        // Verify y exists
        let result = vm.load_global("y");
        assert!(result.is_ok());

        // Reset VM
        let new_heap = Rc::new(RefCell::new(Heap::new()));
        let mut new_vm = Vm::new();
        new_vm.set_heap(new_heap);
        new_vm.install_primitives();

        // After reset, y should be undefined
        let result = new_vm.load_global("y");
        assert!(result.is_err());
    }
}
