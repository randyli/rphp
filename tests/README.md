# RPHP Test Suite

Comprehensive integration test suite for the RPHP PHP interpreter.

## Test Status: 39/39 Passing ✅ (100%)

## Directory Structure

```
tests/
├── fixtures/          # PHP test files (39 files)
├── integration/       # Future: Rust integration tests
├── test_config.txt    # Test configuration with expected outputs
├── run_tests.sh       # Test runner script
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

### With Debug Output

```bash
RPHP_DEBUG=1 cargo run tests/fixtures/01_basic_arithmetic.php
```

## Test Categories

### Basic Operations (Tests 01-10)

| Test | Feature | Output |
|------|---------|--------|
| 01_basic_arithmetic.php | Addition operations | `30` |
| 02_multiplication.php | Multiplication | `15` |
| 03_division.php | Division | `5` |
| 04_if_true.php | If statement (true branch) | `100` |
| 05_if_false.php | If statement (false branch) | `200` |
| 06_comparisons.php | Comparison operators | `123` |
| 07_logical_ops.php | Logical operators (&&, \|\|) | `12` |
| 08_string_concat.php | String concatenation | `HelloWorld` |
| 09_nested_if.php | Nested if statements | `1` |
| 10_multiple_echo.php | Multiple echo statements | `123` |

### Arrays (Tests 11-16)

| Test | Feature | Output |
|------|---------|--------|
| 11_array_basic.php | Array indexing | `1` |
| 12_array_assoc.php | Associative arrays | `Alice` |
| 13_array_modify.php | Array element modification | `10` |
| 14_foreach_simple.php | Basic foreach loop | `12345` |
| 15_foreach_keyvalue.php | Foreach with key/value | `010120230` |
| 16_foreach_accumulate.php | Accumulation in foreach | `60` |

### Built-in Functions (Tests 17-24)

| Test | Feature | Output |
|------|---------|--------|
| 17_builtin_count.php | count() function | `5` |
| 18_builtin_string.php | String functions | `11HelloWorld` |
| 19_builtin_in_array.php | in_array() function | `1` |
| 20_builtin_case.php | Case conversion functions | `HELLOhello` |
| 21_explode_implode.php | String split/join | `3a-b-c` |
| 22_array_merge.php | Array merging | `41234` |
| 23_math_functions.php | Math functions | `101038` |
| 24_trim.php | String trimming | `hello` |

### Object-Oriented Programming (Tests 25-28)

| Test | Feature | Output |
|------|---------|--------|
| 25_class_basic.php | Class definition and instantiation | `99` |
| 26_property_access.php | Property access | `Bob 30` |
| 27_constructor.php | Constructor (__construct) | `50` |
| 28_inheritance.php | Class inheritance | `Buddy Woof` |

### Advanced Array Functions (Tests 29-33)

| Test | Feature | Output |
|------|---------|--------|
| 29_array_sum.php | array_sum() with mixed types | `15 6.5` |
| 30_array_reverse.php | array_reverse() | `5 1` |
| 31_array_map.php | array_map() with callback | `2 10` |
| 32_array_filter.php | array_filter() with callback | `3` |
| 33_array_reduce.php | array_reduce() with callback | `15` |

### Loop Control (Tests 34-39)

| Test | Feature | Output |
|------|---------|--------|
| 34_break_while.php | break in while loop | `01234` |
| 35_continue_while.php | continue in while loop | `1245` |
| 36_break_for.php | break in for loop | `01234` |
| 37_continue_for.php | continue in for loop | `0134` |
| 38_break_foreach.php | break in foreach loop | `123` |
| 39_continue_foreach.php | continue in foreach loop | `1245` |

## Adding New Tests

### Step 1: Create Test File

Create a new PHP file in `tests/fixtures/`:

```php
<?php
// 40_new_feature.php
$result = some_new_feature();
echo $result;
```

### Step 2: Add to Configuration

Add the test to `tests/test_config.txt`:

```
40_new_feature.php:expected_output
```

### Step 3: Verify

Run the test suite:

```bash
./run_tests.sh
```

## Test Configuration Format

The `test_config.txt` file uses a simple format:

```
# Comments start with #
filename.php:expected_output

# Example:
01_basic_arithmetic.php:30
```

- **filename.php**: Test file in fixtures/
- **expected_output**: Exact string expected from the program

## Test Naming Convention

Tests follow a numbered naming scheme:

```
<number>_<feature>_<variant>.php
```

Examples:
- `01_basic_arithmetic.php` - Basic feature test
- `34_break_while.php` - Specific loop control variant

## Debugging Failed Tests

### View Actual Output

```bash
cargo run tests/fixtures/01_basic_arithmetic.php
```

### Enable Debug Mode

```bash
RPHP_DEBUG=1 cargo run tests/fixtures/01_basic_arithmetic.php
```

This shows:
- Opcode execution trace
- Temporary variable states
- Function call details

### Compare Expected vs Actual

The test runner automatically shows differences:

```
[FAIL] 01_basic_arithmetic.php
       Expected: '30'
       Got:      '25'
```

## Test Coverage

### Current Coverage (Phase 1 Complete)

- ✅ Basic arithmetic: +, -, *, /, %
- ✅ Comparison operators: <, >, <=, >=, ==, !=, ===, !==
- ✅ Logical operators: &&, ||, !
- ✅ Control flow: if, else, elseif
- ✅ Loops: while, for, foreach
- ✅ Loop control: break, continue
- ✅ Arrays: indexed, associative, modification
- ✅ Strings: concatenation, functions
- ✅ Functions: user-defined, parameters, return
- ✅ Classes: definition, properties, methods
- ✅ Objects: instantiation, property access
- ✅ Inheritance: extends, parent methods
- ✅ Built-in functions: 21 functions

### Planned Coverage (Phase 2)

- [ ] Static properties and methods
- [ ] Abstract classes and methods
- [ ] Interfaces
- [ ] Traits
- [ ] Anonymous functions/closures
- [ ] Namespaces
- [ ] Type declarations
- [ ] Exception handling

## Continuous Integration

### Watch Mode (with cargo-watch)

```bash
cargo watch -x "build" -s "./run_tests.sh"
```

### Pre-commit Hook

Add to `.git/hooks/pre-commit`:

```bash
#!/bin/bash
./run_tests.sh
exit $?
```

## Performance Testing

### Measure Test Execution Time

```bash
time ./run_tests.sh
```

### Profile Individual Tests

```bash
time cargo run tests/fixtures/31_array_map.php
```

## Contributing Tests

When contributing new features:

1. **Write tests first** (TDD approach)
2. Create test file in `fixtures/`
3. Add to `test_config.txt`
4. Ensure test fails (red)
5. Implement feature
6. Ensure test passes (green)
7. Refactor if needed
8. All tests must pass before PR

## Test Quality Guidelines

### Good Tests
- ✅ Test one feature at a time
- ✅ Have clear expected output
- ✅ Are deterministic (same output every time)
- ✅ Are independent (don't rely on other tests)
- ✅ Have descriptive names

### Bad Tests
- ❌ Test multiple unrelated features
- ❌ Have non-deterministic output
- ❌ Depend on external state
- ❌ Have unclear names

## Example Tests

### Simple Arithmetic Test

```php
<?php
// tests/fixtures/01_basic_arithmetic.php
$x = 10;
$y = 20;
$z = $x + $y;
echo $z;
```

Expected output: `30`

### Loop Control Test

```php
<?php
// tests/fixtures/34_break_while.php
$i = 0;
while ($i < 10) {
    if ($i == 5) {
        break;
    }
    echo $i;
    $i = $i + 1;
}
```

Expected output: `01234`

### Object-Oriented Test

```php
<?php
// tests/fixtures/28_inheritance.php
class Animal {
    public $name;
    public function __construct($name) {
        $this->name = $name;
    }
}

class Dog extends Animal {
    public function bark() {
        echo $this->name;
        echo " Woof";
    }
}

$dog = new Dog("Buddy");
$dog->bark();
```

Expected output: `Buddy Woof`

## Troubleshooting

### Test Runner Not Found

```bash
chmod +x run_tests.sh
```

### Binary Not Built

```bash
cargo build
./run_tests.sh
```

### All Tests Failing

Check if the binary location is correct:

```bash
ls -la target/debug/rphp
```

### Unexpected Output Differences

Check for:
- Extra newlines
- Trailing spaces
- Debug output mixed with results

Use `RPHP_DEBUG=0` to suppress debug output.

---

**Last Updated**: 2026-03-01
**Test Count**: 39
**Pass Rate**: 100%
