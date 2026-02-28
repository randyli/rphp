# RPHP Test Suite

This directory contains the test suite for RPHP.

## Directory Structure

```
tests/
├── fixtures/          # PHP test files
├── integration/       # Rust integration tests (future)
├── test_config.txt    # Test configuration with expected outputs
└── README.md          # This file
```

## Running Tests

### Quick Test Run

```bash
./run_tests.sh
```

### Run a Single Test

```bash
cargo run tests/fixtures/01_basic_arithmetic.php
```

### Build and Test

```bash
cargo build && ./run_tests.sh
```

## Test Cases

### Currently Passing ✅

1. **04_if_true.php** - If statement (true branch)
2. **05_if_false.php** - If statement (false branch)
3. **06_comparisons.php** - Comparison operators
4. **07_logical_ops.php** - Logical operators (&&, ||)
5. **09_nested_if.php** - Nested if statements
6. **10_multiple_echo.php** - Multiple echo statements

### Currently Failing ❌

1. **01_basic_arithmetic.php** - Variable assignment with arithmetic
   - Issue: Variable assignment in expressions may not work correctly
2. **02_multiplication.php** - Multiplication operation
   - Issue: Same as above
3. **03_division.php** - Division operation
   - Issue: Same as above
4. **08_string_concat.php** - String concatenation
   - Issue: Concatenation operator may have parsing/execution issues

## Known Issues

### Variable Assignment in Expressions

Currently, code like this may not work as expected:
```php
$z = $x + $y;
echo $z;
```

The assignment seems to only store one operand instead of the result.

**Workaround**: Direct arithmetic in echo works:
```php
echo $x + $y;  // This might work
```

### String Concatenation

String concatenation with `.` operator is not working correctly yet.

## Adding New Tests

1. Create a new PHP file in `tests/fixtures/`
2. Add the test case to `tests/test_config.txt` with expected output
3. Run `./run_tests.sh` to verify

Format in test_config.txt:
```
filename.php:expected_output
```

Example:
```
11_new_test.php:42
```

## Test Categories

Tests are organized by functionality:

- **01-03**: Basic arithmetic operations
- **04-05**: Conditional statements (if/else)
- **06-07**: Comparison and logical operators
- **08**: String operations
- **09**: Nested structures
- **10**: Multiple statements

## Future Test Coverage

Planned test categories:

- [ ] Arrays and array operations
- [ ] Functions (definition and calling)
- [ ] Loops (while, for, foreach)
- [ ] Classes and objects
- [ ] Type conversions
- [ ] Error handling
- [ ] Built-in functions
- [ ] Complex expressions

## Continuous Testing

The test suite is designed to be run continuously during development:

```bash
# Watch and auto-test on changes (requires cargo-watch)
cargo watch -x "build" -s "./run_tests.sh"
```

## Contributing

When adding new features:
1. Write test cases first (TDD approach)
2. Add tests to appropriate fixtures file
3. Update test_config.txt
4. Ensure all tests pass before committing
