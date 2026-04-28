use schemewasm_engine::{Engine, EngineOptions, EvalResultDetails};

#[test]
fn test_lcov_engine_numeric_comparisons_cover_chain_paths() {
    let mut engine = Engine::new();
    assert_eq!(engine.eval_str("(= 1 1 1)").unwrap(), "#t");
    assert_eq!(engine.eval_str("(= 1 2)").unwrap(), "#f");
    assert_eq!(engine.eval_str("(< 1 2 3)").unwrap(), "#t");
    assert_eq!(engine.eval_str("(< 1 3 2)").unwrap(), "#f");
    assert_eq!(engine.eval_str("(> 3 2 1)").unwrap(), "#t");
    assert_eq!(engine.eval_str("(<= 1 1 2)").unwrap(), "#t");
    assert_eq!(engine.eval_str("(>= 3 3 2)").unwrap(), "#t");
}

#[test]
fn test_lcov_engine_structured_output_and_reset() {
    let mut engine = Engine::new();
    let result = engine
        .eval_structured("(begin (display \"hi\") 42)")
        .unwrap();
    assert_eq!(result.tag, "number");
    assert_eq!(result.value, "42");
    assert!(matches!(
        result.details,
        Some(EvalResultDetails::Number(42.0))
    ));
    assert_eq!(result.output.as_deref(), Some("hi"));
    assert_eq!(engine.take_output(), "hi");

    engine.eval_str("(define x 7)").unwrap();
    assert_eq!(engine.eval_str("x").unwrap(), "7");
    engine.reset();
    assert!(engine
        .eval_str("x")
        .unwrap_err()
        .contains("undefined variable"));
}

#[test]
fn test_lcov_engine_limits_options_and_error_result() {
    let mut engine = Engine::with_options(EngineOptions {
        max_steps: 1,
        max_output_bytes: 0,
        enable_macros: true,
    });
    assert_eq!(engine.options().max_steps, 1);
    assert!(engine
        .eval_str("(+ 1 2)")
        .unwrap_err()
        .contains("step limit exceeded"));
    assert!(engine.get_step_count().unwrap() > 0);

    engine.set_max_steps(0);
    engine.set_max_output_bytes(2);
    assert!(engine
        .eval_str("(display \"abc\")")
        .unwrap_err()
        .contains("output limit"));

    let structured = engine.eval_structured("undefined-name").unwrap();
    assert_eq!(structured.tag, "error");
    assert!(matches!(
        structured.details,
        Some(EvalResultDetails::Error { .. })
    ));
}
