# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

RPHP is a PHP interpreter written in Rust, implementing a subset of PHP 8.x features. It follows the classic interpreter compilation pipeline: PHP Source → Lexer → Tokens → Parser → AST → Compiler → Opcodes → VM → Execution.

## Common Commands

### Building and Running

```bash
# Build the project
cargo build

# Build with optimizations
cargo build --release

# Run a PHP script (dev build)
cargo run <script.php>
./target/debug/rphp <script.php>

# Run with release build
./target/release/rphp <script.php>

# Quick syntax check without building
cargo check
```

### Testing

```bash
# Run all tests (automated test suite)
./run_tests.sh

# Run tests via make
make test

# Run a single test file
cargo run tests/fixtures/01_basic_arithmetic.php

# Run with debug output enabled
RPHP_DEBUG=1 cargo run tests/fixtures/<test>.php
```

The test suite uses `tests/test_config.txt` which maps test files to expected output. Each line format: `filename.php:expected_output`

### Code Quality

```bash
# Format code
cargo fmt

# Run linter
cargo clippy
```

## Architecture Overview

### Execution Pipeline

The interpreter follows a four-stage pipeline where each stage transforms data for the next:

1. **Lexer** (`src/zend/lexer/`) - Tokenizes PHP source code into token stream
2. **Parser** (`src/zend/parser/`) - Builds Abstract Syntax Tree (AST) from tokens
3. **Compiler** (`src/zend/compiler/`) - Compiles AST into bytecode (opcodes)
4. **VM** (`src/zend/vm/`) - Executes opcodes in a stack-based virtual machine

### Key Modules

#### Type System (`src/zend/types/`)
- **Zval**: Universal value container for all PHP types
- Uses Rust's `Rc<RefCell<>>` for reference-counted mutable shared data
- Supports: Null, Bool, Long (i64), Double (f64), String, Array, Object
- `ZendArray` is an ordered hash table supporting both numeric and string keys
- `ZendObject` contains class_name and properties HashMap

#### Compiler (`src/zend/compiler/`)
- **Loop context tracking**: Maintains stack of loop contexts for break/continue
- **Jump target patching**: Forward references resolved after compilation
- **Constant pools**: Each function/method has its own constant pool
- **Function compilation**: Each function/method compiled with independent Compiler instance
- **Exception table**: Each scope has an exception table mapping try block PC ranges to catch/finally handlers
- Critical: Constant pool switching happens during method/function calls

#### Virtual Machine (`src/zend/vm/`)
- **Call stack**: Manages execution frames for function/method calls
- **Symbol tables**: Separate local and global variable storage
- **Temporary variables**: Indexed storage for intermediate computation results
- **Builtin dispatcher**: `call_builtin_function()` checks built-in functions before user functions
- **Debug mode**: Set `RPHP_DEBUG=1` environment variable for execution tracing

Key VM files:
- `vm.rs` (1122 lines): Main execution engine with opcode interpreter
- `operations.rs`: Generic arithmetic operations
- `builtins/mod.rs`: Central dispatcher for built-in functions
- `builtins/arrays.rs`: Array functions (count, array_push, array_pop, etc.)
- `builtins/strings.rs`: String functions (strlen, substr, str_replace, etc.)
- `builtins/math.rs`: Math functions (abs, max, min, pow)

#### Error Handling (`src/error/`)
- All errors carry line number information from source code
- Error types: ParseError, CompileError, RuntimeError
- Line numbers tracked through instruction metadata (`inst.lineno`)

### Important Implementation Details

#### Opcodes (`src/zend/compiler/opcode.rs`)
The VM uses 40+ opcodes including:
- Literals: `ConstLong`, `ConstDouble`, `ConstString`, `ConstBool`, `ConstNull`
- Variables: `LoadVar`, `StoreVar`
- Arithmetic: `Add`, `Sub`, `Mul`, `Div`, `Mod`
- Comparison: `IsEqual`, `IsNotEqual`, `IsIdentical`, `IsNotIdentical`, `IsLess`, `IsGreater`, etc.
- Control flow: `Jmp`, `JmpZ`, `JmpNZ`, `Break`, `Continue`
- Functions: `InitFcall`, `SendVal`, `DoFcall`, `Return`
- Arrays: `InitArray`, `AddArrayElement`, `AddArrayKeyValue`, `ArrayFetch`, `ArrayStore`
- Objects: `NewObject`, `InitProperty`, `FetchProperty`, `StoreProperty`, `InitMethod`, `DoMethodCall`
- Exception handling: `Throw`, `EnterCatch`, `EnterFinally`, `LeaveFinally`

#### Foreach Implementation
- Compiles to while-loop-style iteration using internal index variable (`__foreach_idx_N`)
- Fetches array elements by index until null is encountered
- Assigns both key (index) and value to user variables
- Currently optimized for numeric-indexed arrays

#### Method Calls and Constant Pools
Each method has its own constant pool (like functions). The VM **must** switch constant pools when calling methods to ensure correct value resolution. This is critical for proper method execution (see `vm.rs:795`).

#### Break/Continue Implementation
- Compiler maintains loop context stack during compilation
- `Break`/`Continue` opcodes compiled with jump targets to loop end/start
- Jump targets patched after loop body is compiled

## Current Feature Support

### Fully Implemented
- Variables, arithmetic, comparison, logical operators
- Control flow: if/else/elseif, while, for, foreach
- Loop control: break, continue
- User-defined functions with parameters and return values
- Arrays: indexed and associative (mixed keys)
- Array manipulation: access, modification, literals
- String operations: concatenation (`.` operator)
- Classes: definition with properties and methods
- Objects: instantiation with `new`, property access, method calls
- Inheritance: single inheritance with `extends`
- Visibility: public, private, protected modifiers
- Constructors: `__construct` method
- Closures: anonymous functions, arrow functions, use() capture
- Exception handling: try/catch/finally, throw, built-in Exception class, custom exceptions, multi-catch
- Traits: compile-time method/property flattening, multiple traits, override precedence
- Include/Require: runtime file inclusion, include_once/require_once tracking, shared scope
- Namespaces: namespace declarations, use imports with aliasing, compile-time name resolution, global fallback
- 21 built-in functions (arrays, strings, math)
- Comments: `//`, `#`, `/* */`

### Known Limitations
1. No reference support (`&$var`)
2. No variadic functions (`...$args`)
3. No superglobals ($_GET, $_POST, etc.)
4. Foreach optimized for numeric arrays (associative iteration works but uses numeric indices)
5. No error-to-exception conversion (set_error_handler, etc.)

## Development Guidelines

### Adding New Features

**For new language features:**
1. Add tokens to `src/zend/lexer/token.rs` and lexer logic
2. Add AST nodes to `src/zend/ast/mod.rs`
3. Add parsing logic to `src/zend/parser/mod.rs`
4. Add opcodes to `src/zend/compiler/opcode.rs` if needed
5. Add compilation logic to `src/zend/compiler/mod.rs`
6. Add VM execution logic to `src/zend/vm/vm.rs`
7. Add test case to `tests/fixtures/` and update `tests/test_config.txt`

**For new built-in functions:**
1. Add function implementation to appropriate module in `src/zend/vm/builtins/`
2. Register in dispatcher at `src/zend/vm/builtins/mod.rs`
3. Add test case

### Testing Strategy

- Each feature should have at least one test case in `tests/fixtures/`
- Test files are simple PHP scripts that echo expected output
- Test config format: `filename.php:expected_output`
- All tests must pass before committing (100% pass rate maintained)
- Use `RPHP_DEBUG=1` for debugging failing tests

### Code Organization

- Keep VM opcode handlers focused and simple
- Use helper methods for complex operations
- Maintain separation between compilation and execution
- Error messages should include line numbers when possible
- Follow Rust conventions: `cargo fmt` and `cargo clippy`

## Debugging Tips

1. **Enable debug output**: `RPHP_DEBUG=1 cargo run <file.php>` shows:
   - Current PC (program counter)
   - Instruction being executed
   - Variable stores and their values

2. **Check compilation output**: Add debug prints in `src/zend/compiler/mod.rs` to see generated opcodes

3. **Inspect VM state**: Add debug prints in `src/zend/vm/vm.rs` to inspect:
   - Stack state
   - Symbol table contents
   - Temporary variable values

4. **Common issues**:
   - **Variable not found**: Check if variable is in local vs global symbol table
   - **Wrong values**: Check constant pool switching for function/method calls
   - **Jump errors**: Verify jump target patching in compiler
   - **Loop issues**: Check loop context stack management

## Entry Points

- **CLI Entry**: `src/main.rs` - Reads file and calls `execute_script()`
- **Library Entry**: `src/lib.rs` - Exports `execute_script()` function
- **Execution Pipeline**: `lib.rs:execute_script()` → Lexer → Parser → Compiler → VM

## Project Roadmap

Current phase: **Phase 1 Complete** (39/39 tests passing)

See `README.md` for detailed roadmap. Next phases include: language completeness (static members, abstract classes, traits, closures, namespaces), exception handling, PHP 8.x features, standard library expansion, and performance optimization.
