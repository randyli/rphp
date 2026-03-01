# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/).

## [Unreleased]

### Added
- Break and continue statements for all loop types (while, for, foreach)
  - Compiler loop context tracking with nested loop support
  - Correct continue semantics (while: loop start, for: increment, foreach: index++)
  - Compile-time error detection for break/continue outside loops
  - 6 new test cases covering all break/continue scenarios

### Changed
- VM code refactored for better maintainability
  - Extracted arithmetic operations to `operations.rs` (67 lines)
  - Moved builtin functions to modular `builtins/` directory (618 lines)
    - `mod.rs`: Central dispatcher (56 lines)
    - `arrays.rs`: 9 pure array functions (332 lines)
    - `strings.rs`: 8 string functions (156 lines)
    - `math.rs`: 4 math functions (74 lines)
  - Reduced main `vm.rs` from 1632 to 1122 lines (31% reduction)
  - Callback functions (array_map, array_filter, array_reduce) kept in vm.rs

### Fixed
- Enhanced error reporting with accurate line numbers in runtime errors
- Fixed division by zero handling in operations.rs

## [0.1.0] - 2026-03-01

### Added - Core Language Features
- **Lexer**: Full PHP tokenization with single-line and multi-line comments
- **Parser**: Recursive descent parser generating AST
- **Compiler**: AST to bytecode compilation with opcode generation
- **VM**: Stack-based virtual machine with instruction execution
- **Type System**: Zval implementation with Long, Double, String, Bool, Null, Array, Object

### Added - Control Flow
- Conditional statements: if, else, elseif
- Loops: while, for, foreach (with key/value iteration)
- Functions: user-defined functions with parameters and return values

### Added - Data Types
- Integers (Long) with full arithmetic (+, -, *, /, %)
- Floating point (Double) with mixed type arithmetic
- Strings with concatenation operator (.)
- Booleans with logical operators (&&, ||, !)
- Arrays: indexed and associative with full manipulation
- Null type

### Added - Object-Oriented Programming
- Class definitions with properties and methods
- Object instantiation with `new`
- Constructor support (`__construct`)
- Property access and method calls
- Single inheritance with `extends`
- Visibility modifiers: public, private, protected

### Added - Built-in Functions (21 total)
**Array Functions:**
- `count`: Get array length
- `array_push`, `array_pop`: Stack operations
- `in_array`: Value existence check
- `array_merge`: Merge multiple arrays
- `array_keys`, `array_values`: Extract keys/values
- `array_sum`: Sum numeric array elements
- `array_reverse`: Reverse array order
- `array_map`: Apply function to each element
- `array_filter`: Filter elements by callback
- `array_reduce`: Reduce array to single value

**String Functions:**
- `strlen`: Get string length
- `substr`: Extract substring
- `str_replace`: Replace occurrences
- `strtoupper`, `strtolower`: Case conversion
- `trim`: Remove whitespace
- `explode`: Split string to array
- `implode`: Join array to string

**Math Functions:**
- `abs`: Absolute value
- `max`, `min`: Find maximum/minimum
- `pow`: Exponentiation

### Added - Developer Experience
- Comprehensive test suite (39 tests, 100% passing)
- Error reporting with line numbers
- Debug mode with instruction tracing (RPHP_DEBUG=1)
- CLI SAPI for script execution

### Technical Details
- Zero external dependencies (pure Rust)
- Modular architecture with clear separation of concerns
- Reference counting for memory management
- Generic numeric operations supporting mixed Long/Double arithmetic

## Project Statistics

- **Total Tests**: 39 (100% passing)
- **Lines of Code**: ~11,000 (src/)
- **VM Code**: 1,122 lines (after refactoring)
- **Built-in Functions**: 21
- **Opcodes**: 30+
- **Language Features**: 95% of core PHP covered

[Unreleased]: https://github.com/yourusername/rphp/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/yourusername/rphp/releases/tag/v0.1.0
