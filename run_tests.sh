#!/bin/bash

# RPHP Test Runner
# Runs all test cases and compares output with expected results

set -e

# Colors for output
GREEN='\033[0;32m'
RED='\033[0;31m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

# Build the project first
echo "Building RPHP..."
cargo build --quiet 2>/dev/null || cargo build

RPHP_BIN="./target/debug/rphp"
TEST_DIR="tests/fixtures"
CONFIG_FILE="tests/test_config.txt"

# Check if binary exists
if [ ! -f "$RPHP_BIN" ]; then
    echo -e "${RED}Error: RPHP binary not found. Please build the project first.${NC}"
    exit 1
fi

# Statistics
TOTAL=0
PASSED=0
FAILED=0
SKIPPED=0

echo ""
echo "=================================================="
echo "           RPHP Test Suite"
echo "=================================================="
echo ""

# Read test config and run tests
while IFS= read -r line || [ -n "$line" ]; do
    # Remove carriage return (Windows CRLF handling)
    line="${line//$'\r'/}"
    # Skip comments and empty lines
    [[ "$line" =~ ^#.*$ ]] && continue
    [[ -z "$line" ]] && continue

    # Parse filename and expected output
    filename="${line%%:*}"
    expected_output="${line#*:}"

    TOTAL=$((TOTAL + 1))

    TEST_FILE="$TEST_DIR/$filename"

    if [ ! -f "$TEST_FILE" ]; then
        echo -e "${YELLOW}[SKIP]${NC} $filename (file not found)"
        SKIPPED=$((SKIPPED + 1))
        continue
    fi

    # Run the test and capture output
    actual_output=$("$RPHP_BIN" "$TEST_FILE" 2>&1 | grep -v "warning:" | tail -1)

    # Compare output
    if [ "$actual_output" = "$expected_output" ]; then
        echo -e "${GREEN}[PASS]${NC} $filename"
        PASSED=$((PASSED + 1))
    else
        echo -e "${RED}[FAIL]${NC} $filename"
        echo "       Expected: '$expected_output'"
        echo "       Got:      '$actual_output'"
        FAILED=$((FAILED + 1))
    fi

done < "$CONFIG_FILE"

# Print summary
echo ""
echo "=================================================="
echo "                  Summary"
echo "=================================================="
echo -e "Total:   $TOTAL"
echo -e "${GREEN}Passed:  $PASSED${NC}"
echo -e "${RED}Failed:  $FAILED${NC}"
echo -e "${YELLOW}Skipped: $SKIPPED${NC}"
echo ""

# Exit with appropriate code
if [ $FAILED -gt 0 ]; then
    exit 1
else
    exit 0
fi
