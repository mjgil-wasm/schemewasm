# Puppeteer Test for Scheme Wasm

Automated browser tests that click all buttons on the demo page and verify outputs.

## What It Tests

- ✅ Wasm module loads and initializes correctly
- ✅ "Eval" button executes manual code input
- ✅ All 21 example buttons produce correct results
- ✅ No JavaScript console errors
- ✅ Complex expressions (factorial) work
- ✅ All arithmetic operations are correct

## Prerequisites

```bash
# Node.js and npm must be installed
node --version  # should be >= 18

# Install dependencies (if not already)
cd /home/m/git/schemewasm
npm install
```

## Running the Test

### Option 1: Start server and run test automatically

```bash
npm start
```

The `run.sh` script will:
1. Build the Wasm module
2. Start a local HTTP server with the demo page
3. Run this Puppeteer test
4. Keep the server running until Ctrl+C

### Option 2: Run test against already-running server

```bash
# Terminal 1: Start server manually
cd /home/m/git/schemewasm/demo
python3 -m http.server 8080

# Terminal 2: Run test against that server
SCHEME_URL=http://localhost:8080 npm test
```

### Option 3: Run directly with Node

```bash
node puppeteer-test.mjs
```

Or with custom URL:
```bash
SCHEME_URL=http://localhost:3000 node puppeteer-test.mjs
```

## How It Works

1. Launches headless Chromium
2. Navigates to the demo page
3. Waits for Wasm to initialize and checks that `window.runCode` is available
4. Clicks each example button
5. Verifies the result div contains expected output
6. Tests manual code entry via the input field
7. Tests a factorial recursion
8. Reports any console errors
9. Closes browser and exits with code 0 (success) or 1 (failure)

## Expected Results

The test validates that arithmetic operations return correct values:

| Code | Expected |
|------|----------|
| `(+ 2 3)` | `"5"` |
| `(* 7 8)` | `"56"` |
| `(- 10 3)` | `"7"` |
| `(/ 20 4)` | `"5"` |
| `(define x 10) (+ x 5)` | `"15"` |
| `((lambda (x) (+ x 1)) 5)` | `"6"` |
| `(factorial 5)` | `"120"` |

Other expressions are checked for non-error output (no "Error:" prefix).

## Troubleshooting

### "Timeout waiting for Wasm initialization"
- Increase `WAIT_TIME` constant in the script
- Check that `demo/schemewasm.js` and `demo/schemewasm_bg.wasm` exist

### "Cannot find module 'puppeteer'"
```bash
npm install
```

### Browser launch fails
Make sure you're on Linux and have required dependencies:
```bash
# Ubuntu/Debian
sudo apt-get install -y ca-certificates fonts-liberation libappindicator3-1 libasound2 libatk-bridge2.0-0 \
  libatk1.0-0 libc6 libcairo2 libcups2 libdbus-1-3 libexpat1 libfontconfig1 libgbm1 libgcc1 \
  libglib2.0-0 libgtk-3-0 libnspr4 libnss3 libpango-1.0-0 libpangocairo-1.0-0 libstdc++6 \
  libx11-6 libx11-xcb1 libxcb1 libxcomposite1 libxcursor1 libxdamage1 libxext6 libxfixes3 \
  libxi6 libxrandr2 libxrender1 libxss1 libxtst6 lsb-release wget xdg-utils
```

### Port already in use
The test will fail if port 8080 is busy. Change it:
```bash
PORT=3000 python3 -m http.server $PORT &
SCHEME_URL=http://localhost:3000 node puppeteer-test.mjs
```

## CI Integration

Add to `.github/workflows`:

```yaml
- name: Run browser tests
  run: |
    cd /home/m/git/schemewasm
    npm ci
    npm run build
    cd demo
    python3 -m http.server 8080 &
    SERVER_PID=$!
    sleep 2
    SCHEME_URL=http://localhost:8080 npm test
    kill $SERVER_PID
```
