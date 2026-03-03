# Exception Handling Design

Date: 2026-03-02

## Overview

Implement PHP exception handling: `try/catch/finally` blocks, `throw` statements, built-in `Exception` class, custom exception classes, and multi-catch support.

## Architecture: Exception Table + Stack Unwinding

Each compilation scope (main script, function, method) has an **exception table** — a list of entries mapping try block ranges to catch/finally handlers. When a throw occurs, the VM searches the current frame's exception table, then unwinds the call stack if no handler is found.

## Tokens

New tokens: `Try`, `Catch`, `Finally`, `Throw`

## AST Nodes

```rust
// In StatementKind:
TryCatch {
    try_block: Vec<Statement>,
    catches: Vec<CatchClause>,
    finally_block: Option<Vec<Statement>>,
}
Throw(Expr)

// New struct:
pub struct CatchClause {
    pub types: Vec<String>,    // Exception types to catch (supports multi-catch with |)
    pub variable: String,      // The $e variable name
    pub body: Vec<Statement>,
}
```

## Opcodes

- `SetupTry` — marks try block start (operand: exception table index)
- `Throw` — throws exception object from temp register
- `EnterCatch` — stores exception into catch variable
- `EnterFinally` — marks entry to finally block
- `LeaveFinally` — end of finally, may re-throw pending exception

## Exception Table

```rust
pub struct ExceptionTableEntry {
    pub try_start: usize,
    pub try_end: usize,
    pub catch_entries: Vec<CatchEntry>,
    pub finally_start: Option<usize>,
    pub finally_end: Option<usize>,
}

pub struct CatchEntry {
    pub class_names: Vec<String>,
    pub catch_start: usize,
    pub variable: String,
}
```

Stored in `FunctionEntry`, `ClassMethod`, and `CompiledScript` alongside instructions.

## Compiler

1. Record `try_start` PC
2. Compile try body
3. Emit `Jmp` past catch/finally (normal path)
4. Record `try_end`
5. For each catch: record `catch_start`, emit `EnterCatch`, compile body, emit `Jmp` to end
6. If finally: record `finally_start`, emit `EnterFinally`, compile body, emit `LeaveFinally`
7. Patch jump targets, add ExceptionTableEntry

## VM Execution

### Throw Flow
1. `Throw` opcode: set `current_exception = Some(exception_object)`
2. Call `handle_exception()`
3. Search current frame's exception table for matching entry (`try_start <= throw_pc <= try_end`)
4. If matching catch found (class matches or is subclass): jump to `catch_start`, clear exception
5. If finally exists: jump to `finally_start`, keep exception pending
6. If no handler: pop frame, repeat in caller
7. If stack empty: convert to RuntimeError (uncaught exception)

### Exception Class Matching
Walk class inheritance chain to check if thrown object's class matches catch type.

### Finally Semantics
Always executes. `LeaveFinally` re-throws pending exception if one exists.

## Built-in Exception Class

```
class Exception {
    protected $message;
    protected $code;

    public function __construct($message = "", $code = 0) {
        $this->message = $message;
        $this->code = $code;
    }

    public function getMessage() { return $this->message; }
    public function getCode() { return $this->code; }
}
```

Registered as a built-in class during VM initialization.

## Test Cases

1. `56_try_catch_basic.php` — Basic try/catch with throw and getMessage()
2. `57_try_catch_finally.php` — finally always runs (with and without exception)
3. `58_exception_hierarchy.php` — Custom exception extending Exception, catch by class
4. `59_exception_multicatch.php` — Multiple catch blocks, multi-catch with |
5. `60_exception_rethrow.php` — Catch and re-throw, propagation across functions
