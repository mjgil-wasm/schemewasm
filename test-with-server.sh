#!/bin/bash
# Start server and run test
set -e

cd "$(dirname "$0")"

# Find available port
PORT=8085
while lsof -i:$PORT >/dev/null 2>&1; do
    PORT=$((PORT + 1))
done

echo "Starting server on port $PORT..."
cd demo
python3 -m http.server $PORT > /dev/null 2>&1 &
SERVER_PID=$!
cd ..

# Wait for server to be ready
sleep 2

# Run test
echo "Running Puppeteer test..."
SCHEME_URL=http://localhost:$PORT node puppeteer-test.mjs
TEST_RESULT=$?

# Cleanup
kill $SERVER_PID 2>/dev/null || true

exit $TEST_RESULT
