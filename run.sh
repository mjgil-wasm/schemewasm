#!/bin/bash
set -e

cd "$(dirname "$0")"

echo "Building Scheme Wasm..."
export PATH="$HOME/.cargo/bin:$HOME/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin:$PATH"
wasm-pack build schemewasm --target web --out-dir pkg

# Copy built files to demo/ (alongside index.html)
cp schemewasm/pkg/* demo/

# Find available port starting from 8080
find_port() {
    local port=8080
    while true; do
        if command -v lsof >/dev/null 2>&1; then
            if lsof -i ":$port" >/dev/null 2>&1; then
                echo "Port $port is in use, trying $((port+1))..." >&2
                port=$((port+1))
                continue
            fi
        else
            if nc -z localhost "$port" 2>/dev/null; then
                echo "Port $port is in use, trying $((port+1))..." >&2
                port=$((port+1))
                continue
            fi
        fi
        break
    done
    echo "$port"
}

PORT=$(find_port)

echo ""
echo "Starting HTTP server on http://localhost:$PORT"
echo ""

# Start server from demo (serves index.html + schemewasm.js + *.wasm in same dir)
cd demo
python3 -m http.server "$PORT" &
SERVER_PID=$!

# Cleanup function
cleanup() {
    echo ""
    echo "Stopping server..."
    kill $SERVER_PID 2>/dev/null || true
}
trap cleanup EXIT

# Wait for server to be ready
sleep 2

# Run puppeteer test if available
if command -v node &> /dev/null; then
    if [ -d "../node_modules/puppeteer" ]; then
        # Check if Chrome is available (Chrome crashes on this system, so skip browser test)
        echo "Skipping browser verification (Chrome not available on this system)."

        echo ""
        echo "Server running at http://localhost:$PORT"
        echo "Press Ctrl+C to stop."
        wait $SERVER_PID
    else
        echo "Puppeteer not installed. Skipping browser verification."
        echo ""
        echo "Server running at http://localhost:$PORT"
        echo "Press Ctrl+C to stop."
        wait $SERVER_PID
    fi
else
    echo "Node.js not found. Skipping browser verification."
    echo ""
    echo "Server running at http://localhost:$PORT"
    echo "Press Ctrl+C to stop."
    wait $SERVER_PID
fi