mod test_allocator;

/// Node.js Runtime Smoke Tests (Task 252)
///
/// Verifies that the schemewasm Wasm package loads and evaluates code in Node.js.
use std::process::{Command, Output, Stdio};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

const NODE_TIMEOUT: Duration = Duration::from_secs(15);

fn node_test_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

fn node_supports_disable_wasm_trap_handler() -> bool {
    static SUPPORTS_FLAG: OnceLock<bool> = OnceLock::new();
    *SUPPORTS_FLAG.get_or_init(|| {
        let mut command = Command::new("node");
        command.args([
            "--disable-wasm-trap-handler",
            "-e",
            "const mem = new WebAssembly.Memory({initial:1}); console.log(mem.buffer.byteLength);",
        ]);

        match run_with_timeout(command) {
            Ok(output) => output.status.success(),
            Err(_) => false,
        }
    })
}

fn run_with_timeout(mut command: Command) -> Result<Output, String> {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let start = Instant::now();

    loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(_) => return child.wait_with_output().map_err(|e| e.to_string()),
            None if start.elapsed() >= NODE_TIMEOUT => {
                child.kill().map_err(|e| e.to_string())?;
                let output = child.wait_with_output().map_err(|e| e.to_string())?;
                return Err(format!(
                    "command timed out after {:?}\nstdout:\n{}\nstderr:\n{}",
                    NODE_TIMEOUT,
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                ));
            }
            None => thread::sleep(Duration::from_millis(50)),
        }
    }
}

fn run_node_smoke(script: &str, success_marker: &str) {
    let _guard = node_test_lock().lock().unwrap();

    let mut command = Command::new("node");
    if node_supports_disable_wasm_trap_handler() {
        command.arg("--disable-wasm-trap-handler");
    }
    command
        .args(["-e", script])
        .current_dir("/home/m/git/schemewasm");

    let output = match run_with_timeout(command) {
        Ok(output) => output,
        Err(err) => panic!("Node.js command failed: {}", err),
    };

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "Node.js command failed: {}",
        stderr
    );
    assert!(
        stdout.contains(success_marker),
        "Test did not complete successfully.\nstdout:\n{}\nstderr:\n{}",
        stdout,
        stderr
    );
}

#[test]
fn test_node_smoke_eval() {
    run_node_smoke(
        r#"
const { Scheme } = require('./pkg-node/schemewasm.js');
const scheme = new Scheme();
const result = scheme.eval('(+ 2 3)');
console.log(result);
if (result !== '5') {
    console.error('Expected 5, got:', result);
    process.exit(1);
}
console.log('Node.js smoke test passed');
"#,
        "Node.js smoke test passed",
    );
}

#[test]
fn test_node_smoke_eval_structured() {
    run_node_smoke(
        r#"
const { Scheme } = require('./pkg-node/schemewasm.js');
const scheme = new Scheme();
const result = scheme.eval_structured('(* 6 7)');
const parsed = JSON.parse(result);
if (parsed.tag !== 'number' || parsed.details.value !== 42) {
    console.error('Expected structured result with value 42, got:', JSON.stringify(parsed));
    process.exit(1);
}
console.log('Structured eval smoke test passed');
"#,
        "Structured eval smoke test passed",
    );
}

#[test]
fn test_node_smoke_error_handling() {
    run_node_smoke(
        r#"
const { Scheme } = require('./pkg-node/schemewasm.js');
const scheme = new Scheme();
try {
    scheme.eval('(define 42)'); // invalid - missing name
    console.error('Expected error but got none');
    process.exit(1);
} catch (e) {
    console.log('Error handling smoke test passed');
}
"#,
        "Error handling smoke test passed",
    );
}

#[test]
fn test_node_smoke_reset() {
    run_node_smoke(
        r#"
const { Scheme } = require('./pkg-node/schemewasm.js');
const scheme = new Scheme();
scheme.eval('(define x 100)');
scheme.reset();
try {
    scheme.eval('x'); // should error - x is undefined after reset
    console.error('Expected error after reset');
    process.exit(1);
} catch (e) {
    console.log('Reset smoke test passed');
}
"#,
        "Reset smoke test passed",
    );
}

#[test]
fn test_node_smoke_closure() {
    run_node_smoke(
        r#"
const { Scheme } = require('./pkg-node/schemewasm.js');
const scheme = new Scheme();
const result = scheme.eval('((lambda (x) (* x x)) 7)');
if (result !== '49') {
    console.error('Expected 49, got:', result);
    process.exit(1);
}
console.log('Closure smoke test passed');
"#,
        "Closure smoke test passed",
    );
}

#[test]
fn test_node_smoke_recursive() {
    // Note: Recursive functions must be defined and called in a single eval
    // because eval doesn't persist definitions between calls
    run_node_smoke(
        r#"
const { Scheme } = require('./pkg-node/schemewasm.js');
const scheme = new Scheme();
const result = scheme.eval('(begin (define (fact n) (if (= n 0) 1 (* n (fact (- n 1))))) (fact 5))');
if (result !== '120') {
    console.error('Expected 120, got:', result);
    process.exit(1);
}
console.log('Recursive function smoke test passed');
"#,
        "Recursive function smoke test passed",
    );
}
