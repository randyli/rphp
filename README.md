# RPHP - Rust PHP Interpreter

A PHP interpreter written in Rust, implementing a subset of PHP 8.x features.

## Project Status

This is an early-stage implementation that demonstrates the core architecture of a PHP interpreter. The project successfully implements:

- ✅ Lexical analysis (tokenization)
- ✅ Syntax analysis (parsing to AST)
- ✅ Compilation (AST to bytecode/opcodes)
- ✅ Virtual machine execution engine
- ✅ Basic type system (Zval)
- ✅ Extension system architecture
- ✅ CLI SAPI

## Currently Supported Features

### Working Features
- **Variables**: Declaration and assignment (`$x = 10;`)
- **Arithmetic operations**: `+`, `-`, `*`, `/`, `%`
- **Comparison operations**: `<`, `>`, `<=`, `>=`, `==`, `!=`, `===`, `!==`
- **Logical operations**: `&&`, `||`, `!`
- **Control flow**: `if`/`else` statements
- **Output**: `echo` statement
- **Comments**: Single-line (`//`, `#`) and multi-line (`/* */`)

### Partially Working
- **Functions**: Definition and calling (some issues with complex cases)
- **Loops**: `while`, `for` (needs debugging)

### Not Yet Implemented
- Arrays and array operations
- String functions
- Classes and objects
- Exceptions
- Namespaces
- Traits
- Generators
- And many more PHP features...

## Architecture

The interpreter follows the classic compilation pipeline:

```
PHP Source → Lexer → Tokens → Parser → AST → Compiler → Opcodes → VM → Execution
```

### Key Components

- **`src/zend/lexer/`**: Tokenizes PHP source code
- **`src/zend/parser/`**: Parses tokens into Abstract Syntax Tree
- **`src/zend/ast/`**: AST node definitions
- **`src/zend/compiler/`**: Compiles AST to bytecode (opcodes)
- **`src/zend/vm/`**: Virtual machine that executes opcodes
- **`src/zend/types/`**: Zval and PHP type system
- **`src/error/`**: Error handling types
- **`src/ext/`**: Extension system
- **`src/sapi/`**: Server API layer

## Building

Requires Rust 1.70 or later.

```bash
# Build the project
cargo build

# Or use make
make build
```

## Running

```bash
# Run a PHP script
cargo run <script.php>

# Or use make
make run FILE=<script.php>
```

## Testing

RPHP includes a comprehensive test suite:

```bash
# Run all tests
./run_tests.sh

# Or use make
make test

# Run a single test
cargo run tests/fixtures/04_if_true.php
```

### Test Results

Current test status: **6/10 passing** (60%)

✅ Passing tests:
- Conditional statements (if/else)
- Comparison operators
- Logical operators
- Nested if statements
- Multiple echo statements

❌ Known issues:
- Variable assignment with expressions
- String concatenation
- Some arithmetic operations

See `tests/README.md` for detailed test documentation.

## Examples

### Basic Arithmetic

```php
<?php
$x = 10;
$y = 20;
$z = $x + $y;
echo $z;  // Output: 30
```

```bash
$ cargo run test.php
30
```

### Conditional Statements

```php
<?php
$x = 15;
if ($x > 10) {
    echo 100;
} else {
    echo 200;
}
// Output: 100
```

## Design Documentation

See `docs/plans/2026-02-27-rphp-design.md` for detailed design documentation.

## Development Roadmap

### Phase 1: Core Foundation ✅ (Current)
- Basic lexer, parser, compiler, VM
- Simple variables and arithmetic
- Basic control flow

### Phase 2: Arrays and Strings
- Full array implementation
- String manipulation functions
- foreach loops

### Phase 3: Object-Oriented Programming
- Classes and objects
- Inheritance, interfaces, traits
- Magic methods

### Phase 4: Advanced Features
- Namespaces
- Exception handling
- Generators and closures
- Type declarations

### Phase 5: PHP 8.x Modern Features
- Named arguments
- Union types
- Match expressions
- Enums
- Readonly properties

### Phase 6: Standard Library
- File system operations
- Network operations
- JSON support
- Regular expressions
- Date/time handling

### Phase 7: Performance Optimization
- Opcode caching
- JIT compilation
- Memory optimization

### Phase 8: Production Ready
- CGI/FastCGI SAPI
- Web server integration
- Configuration system
- Debugging support

## Known Issues

1. **Function calls**: Complex function calls may fail due to temporary variable management issues
2. **Loops**: While loops may not terminate correctly in some cases
3. **Error messages**: Need more descriptive error reporting with line numbers
4. **Memory management**: Reference counting is implemented but cycle detection GC is not yet added

## Contributing

This is an educational/experimental project. Contributions are welcome!

## License

MIT OR Apache-2.0

## References

- [PHP Language Specification](https://github.com/php/php-langspec)
- [PHP Source Code](https://github.com/php/php-src)
- [Zend Engine Documentation](https://github.com/php/php-src/tree/master/Zend)

## Acknowledgments

This project is inspired by the official PHP implementation (php-src) and aims to demonstrate how a programming language interpreter works using Rust's safety and performance features.
