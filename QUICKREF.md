# RPHP Quick Reference

## Common Commands

```bash
# Build
make build
cargo build

# Run tests
make test
./run_tests.sh

# Run a PHP file
make run FILE=script.php
cargo run script.php

# Clean
make clean

# Watch mode (requires cargo-watch)
make watch
```

## Project Layout

```
rphp/
├── src/                 # Source code
│   ├── main.rs         # CLI entry point
│   ├── lib.rs          # Library root
│   ├── zend/           # Core engine
│   ├── error/          # Error types
│   ├── ext/            # Extensions
│   └── sapi/           # SAPI layer
├── tests/              # Test suite
│   ├── fixtures/       # PHP test files
│   └── README.md       # Test docs
├── docs/               # Documentation
└── run_tests.sh       # Test runner
```

## Supported PHP Syntax

### ✅ Working
```php
// Variables
$x = 10;

// Arithmetic
$y = 5 + 3;

// Comparisons
if ($x > 5) { }
if ($x == 10) { }

// Logical operators
if ($x > 0 && $y < 10) { }

// Echo
echo $x;
echo 42;

// If/else
if ($x > 10) {
    echo 1;
} else {
    echo 2;
}

// Nested if
if ($x > 0) {
    if ($y > 0) {
        echo 1;
    }
}
```

### ⚠️ Partially Working
```php
// Complex assignments (buggy)
$z = $x + $y;  // May not work

// String concat (buggy)
$s = "Hello" . "World";  // Not working

// Functions (buggy)
function add($a, $b) {
    return $a + $b;
}

// Loops (buggy)
while ($i < 10) {
    $i = $i + 1;  // May not terminate
}
```

### ❌ Not Implemented
```php
// Arrays
$arr = [1, 2, 3];

// Classes
class Foo { }

// Exceptions
try { } catch { }

// Namespaces
namespace Foo;

// And many more...
```

## Test Suite

Run all tests:
```bash
./run_tests.sh
```

Current status: **6/10 passing (60%)**

See `tests/README.md` for details.

## Known Issues

1. **Variable assignment with expressions** - `$z = $x + $y` broken
2. **String concatenation** - `.` operator not working
3. **Function calls** - Temporary variable issues
4. **Loops** - May not terminate correctly

See `STATUS.md` for full issue list.

## Adding Tests

1. Create `tests/fixtures/XX_testname.php`
2. Add to `tests/test_config.txt`:
   ```
   XX_testname.php:expected_output
   ```
3. Run: `./run_tests.sh`

## Development Workflow

```bash
# 1. Make changes to src/
# 2. Build
make build

# 3. Test
make test

# 4. Try specific file
make run FILE=tests/fixtures/04_if_true.php

# 5. Check results
echo $?  # 0 = success
```

## Debugging

```bash
# Verbose output
cargo run --verbose script.php

# Check compilation
cargo check

# Run clippy
cargo clippy

# Format code
cargo fmt
```

## Documentation

- **Main README**: `README.md`
- **Design**: `docs/plans/2026-02-27-rphp-design.md`
- **Tests**: `tests/README.md`
- **Status**: `STATUS.md`
- **This file**: `QUICKREF.md`

## Getting Help

1. Check `README.md` for basics
2. See `STATUS.md` for known issues
3. Read `tests/README.md` for test info
4. Check design doc for architecture details

## Resources

- PHP Spec: https://github.com/php/php-langspec
- PHP Source: https://github.com/php/php-src
- Rust Book: https://doc.rust-lang.org/book/
