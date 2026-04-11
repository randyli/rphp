# RPHP - Rust PHP Interpreter

A PHP interpreter written in Rust, implementing a subset of PHP 8.x features.

## Project Status

This is an early-stage implementation that demonstrates the core architecture of a PHP interpreter. The project successfully implements:

- ✅ Lexical analysis (tokenization)
- ✅ Syntax analysis (parsing to AST)
- ✅ Compilation (AST to bytecode/opcodes)
- ✅ Virtual machine execution engine
- ✅ Basic type system (Zval)
- ✅ Extension system architecture (SQLite, MySQL)
- ✅ CLI SAPI
- ✅ Web server SAPI (axum-based, `rphp serve`)

## Currently Supported Features

### Control Flow
- ✅ **Conditional statements**: `if`, `else`, `elseif`
- ✅ **Loops**: `while`, `for`, `foreach` with full support
- ✅ **Loop control**: `break` and `continue` statements

### Data Types & Operations
- ✅ **Variables**: Declaration and assignment (`$x = 10;`)
- ✅ **Integers and floats**: Full arithmetic support
- ✅ **Strings**: Literals and concatenation (`.` operator)
- ✅ **Booleans**: `true`, `false` with logical operations
- ✅ **Null**: `null` type
- ✅ **Arrays**: Indexed and associative arrays with full manipulation

### Operators
- ✅ **Arithmetic**: `+`, `-`, `*`, `/`, `%`
- ✅ **Comparison**: `<`, `>`, `<=`, `>=`, `==`, `!=`, `===`, `!==`
- ✅ **Logical**: `&&`, `||`, `!`
- ✅ **String**: `.` (concatenation)

### Functions
- ✅ **User-defined functions**: Declaration, parameters, return values
- ✅ **Function calls**: With argument passing
- ✅ **Anonymous functions/Closures**: `function($x) use ($y) { ... }`
- ✅ **Arrow functions**: `fn($x) => $x * 2` (PHP 7.4+)
- ✅ **Variable capture**: `use()` clause with value semantics, auto-capture in arrow functions
- ✅ **Built-in functions**:
  - Array: `count`, `array_push`, `array_pop`, `in_array`, `array_merge`, `array_keys`, `array_values`, `array_sum`, `array_reverse`, `array_map`, `array_filter`, `array_reduce`, `array_slice`, `array_unique`, `array_search`, `array_key_exists`, `array_combine`, `array_flip`, `array_fill`, `range`, `array_diff`, `array_intersect`, `sort`, `rsort`, `ksort`, `usort`, `array_chunk`, `array_pad`, `array_column`, `array_splice`
  - String: `strlen`, `substr`, `str_replace`, `strtoupper`, `strtolower`, `trim`, `explode`, `implode`, `str_repeat`, `strpos`, `str_pad`, `ltrim`, `rtrim`, `htmlspecialchars`, `strrev`, `number_format`, `ord`, `chr`, `sha1`, `base64_encode`, `base64_decode`, `urlencode`, `urldecode`
  - Math: `abs`, `max`, `min`, `pow`, `ceil`, `floor`, `round`, `rand`, `sqrt`
  - JSON: `json_encode`, `json_decode`
  - Regex: `preg_match`, `preg_match_all`, `preg_replace`, `preg_split`
  - File: `mkdir`, `file_exists`, `file_get_contents`, `file_put_contents`, `is_dir`, `is_file`, `copy`, `rename`, `unlink`, `rmdir`, `basename`, `dirname`, `pathinfo`, `fileperms`, `filesize`, `chmod`
  - Type/Other: `gettype`, `is_int`, `is_float`, `is_string`, `is_bool`, `is_null`, `is_array`, `is_object`, `intval`, `floatval`, `strval`, `boolval`, `sleep`, `time`, `microtime`, `date`, `bin2hex`, `hex2bin`, `md5`

### Object-Oriented Programming
- ✅ **Classes**: Definition with properties and methods
- ✅ **Objects**: Instantiation with `new`
- ✅ **Constructors**: `__construct` method
- ✅ **Property access**: `$obj->property`
- ✅ **Method calls**: `$obj->method()`
- ✅ **Inheritance**: Single inheritance with `extends`
- ✅ **Visibility**: `public`, `private`, `protected` modifiers
- ✅ **Static members**: Static properties and methods
- ✅ **Abstract classes**: Cannot be instantiated, can have abstract methods
- ✅ **Interfaces**: Define method contracts
- ✅ **Traits**: Method and property reuse across classes
- ✅ **Type declarations**: Parameter, return, and property types with nullable/union support

### Exception Handling
- ✅ **try/catch/finally**: Full exception handling blocks
- ✅ **throw**: Throw exception objects
- ✅ **Exception class**: Built-in Exception with getMessage()/getCode()
- ✅ **Custom exceptions**: User-defined exception classes extending Exception
- ✅ **Multi-catch**: `catch (TypeError | ValueError $e)`
- ✅ **Stack unwinding**: Exceptions propagate across function calls

### I/O
- ✅ **Output**: `echo` statement with multiple expressions
- ✅ **File system**: `mkdir`, `file_exists`, `file_get_contents`, `file_put_contents`, `is_dir`, `is_file`, `copy`, `rename`, `unlink`, `rmdir`, `basename`, `dirname`, `pathinfo`, `fileperms`, `filesize`, `chmod`

### File Inclusion
- ✅ **include/require**: `include`, `include_once`, `require`, `require_once`
- ✅ **Runtime inclusion**: Full pipeline (lex → parse → compile → execute) at runtime
- ✅ **Once tracking**: `include_once`/`require_once` skip already-loaded files
- ✅ **Shared scope**: Included files share the caller's variable scope
- ✅ **Path resolution**: Relative paths resolved from current script's directory

### Namespaces
- ✅ **Namespace declarations**: `namespace App\Models;`
- ✅ **Use imports**: `use App\Models\User;`
- ✅ **Aliasing**: `use App\Models\User as UserModel;`
- ✅ **Qualified names**: `new App\Models\User()` in expressions
- ✅ **Global fallback**: Built-in functions/classes accessible from any namespace

### Comments
- ✅ **Single-line**: `//`, `#`
- ✅ **Multi-line**: `/* */`

### PHP 8.x Modern Features
- ✅ **Match expression**: `match ($x) { 1 => "one", default => "other" }`
- ✅ **Named arguments**: `function_call(name: "value", other: 42)`
- ✅ **Readonly properties**: `public readonly string $name;`
- ✅ **Constructor property promotion**: `public function __construct(public string $name, public int $age) {}`
- ✅ **Enumerations (Enums)**: Pure enums, backed enums (string/int), `->value`, `::from()`, `::tryFrom()`
- ✅ **Attributes**: `#[Attr]` syntax with reflection support

### Expressions & Operators
- ✅ **Compound assignment**: `+=`, `-=`, `*=`, `/=`, `%=`, `.=` 
- ✅ **Increment/decrement**: `++$x`, `$x++`, `--$x`, `$x--` (as expressions)
- ✅ **Null coalescing**: `??`, chained `??` (`$a ?? $b ?? $c`)
- ✅ **Spaceship operator**: `<=>`
- ✅ **Array append**: `$arr[] = $value`
- ✅ **Property/array append compound**: `$arr[] += 1`

### Control Flow
- ✅ **Switch/case**: `switch`, `case`, `default` with fall-through and break
- ✅ **Do-while loop**: `do { ... } while ($cond);`
- ✅ **Type casting**: `(int)`, `(float)`, `(string)`, `(bool)`, `(array)`, `(object)`
- ✅ **instanceof**: Type checking for objects
- ✅ **Constants**: `const` declarations in classes and global scope
- ✅ **global keyword**: Access global scope from functions
- ✅ **isset/empty/unset**: Variable state checking and deletion

### String & Variables
- ✅ **String interpolation**: `"Hello $name"`, `"{$obj->prop}"`, `"${var}"`
- ✅ **List destructuring**: `list($a, $b) = $arr;`, `[$a, $b] = $arr;`
- ✅ **For loop multi-expression**: `for ($i = 0, $j = 10; ...)`
- ✅ **Complex string interpolation**: `"{$obj->prop} = $value"`, nested expressions

### Standard Library
- ✅ **JSON**: `json_encode`, `json_decode` with options
- ✅ **Regex**: `preg_match`, `preg_match_all`, `preg_replace`, `preg_split`
- ✅ **Date/Time**: `time`, `microtime`, `date`
- ✅ **Hashing**: `md5`, `sha1`, `bin2hex`, `hex2bin`
- ✅ **Encoding**: `base64_encode`, `base64_decode`, `urlencode`, `urldecode`

### Web Server SAPI
- ✅ **Built-in server**: `rphp serve --port 8080 --docroot ./public`
- ✅ **Static file serving**: CSS, JS, images served directly
- ✅ **PHP routing**: `.php` files executed through the interpreter
- ✅ **Extension support**: SQLite, MySQL extensions available in server mode
- ✅ **Config file**: `rphp.toml` for project-level configuration

### Extensions
- ✅ **SQLite**: `db_query()`, `db_execute()`, `db_last_insert_id()`, `db_row_count()`
- ✅ **MySQL**: (via `mysql` feature flag, using sqlx)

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
  - Loop context tracking for break/continue
  - Jump target patching
- **`src/zend/vm/`**: Virtual machine that executes opcodes
  - `vm.rs`: Main VM execution engine
  - `operations.rs`: Generic arithmetic operations
  - `builtins/`: Modular builtin function implementation
    - `mod.rs`: Central dispatcher
    - `arrays.rs`: Array functions
    - `strings.rs`: String functions
    - `math.rs`: Math functions
    - `json.rs`: JSON encoding/decoding
    - `regex.rs`: Regular expression functions
    - `files.rs`: File system operations
    - `types.rs`: Type checking and conversion
- **`src/zend/types/`**: Zval and PHP type system
- **`src/error/`**: Error handling with line number tracking
- **`src/ext/`**: Extension system
  - `sqlite/`: SQLite database extension
  - `mysql/`: MySQL database extension
- **`src/sapi/`**: Server API layer
  - `server.rs`: axum-based web server
  - `config.rs`: `rphp.toml` configuration loader

## Building

Requires Rust 1.70 or later.

```bash
# Build the project (default features)
cargo build

# Build with SQLite support
cargo build --features sqlite

# Build with MySQL support
cargo build --features mysql

# Optimized build
cargo build --release

# Or use make
make build
```

## Running

### CLI Mode

```bash
# Run a PHP script
cargo run -- <script.php>

# Run with a specific feature
cargo run --features sqlite -- <script.php>

# Or use make
make run FILE=<script.php>
```

### Web Server Mode

```bash
# Start the built-in web server (default: 127.0.0.1:8080)
cargo run --features sqlite -- serve --docroot ./demo

# Custom port and host
cargo run --features sqlite -- serve --port 3000 --host 0.0.0.0 --docroot ./demo
```

Then open `http://127.0.0.1:8080` in your browser.

### Demo BBS

The project includes a demo forum application in the `demo/` directory:

```bash
# Start the demo server
cargo run --features sqlite -- serve --docroot demo
```

The demo features:
- User registration and login with session-based auth
- Creating and viewing forum posts
- SQLite database with auto-created tables
- Pagination, HTML templates, and CSS styling
- Configuration via `demo/rphp.toml`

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

Current test status: **108/108 passing** (100%)

✅ All features tested and working:
- Basic arithmetic and expressions
- Conditional statements (if/else/elseif)
- All comparison and logical operators
- While, for, foreach, and do-while loops
- Break and continue statements
- Switch/case with fall-through and break
- String operations and concatenation
- String interpolation (`"$var"`, `"{$obj->prop}"`)
- Arrays (indexed and associative)
- Array manipulation functions (20+ functions)
- Higher-order array functions (map, filter, reduce, usort)
- Array sorting (sort, rsort, ksort)
- User-defined functions with parameters and returns
- Classes with inheritance
- Object properties and methods
- Constructors
- Static properties and methods
- **Type declarations**
  - Parameter types
  - Return types
  - Property types
  - Nullable types
  - Union types
  - Mixed and void types
- **Abstract classes and interfaces**
  - Abstract class declarations
  - Abstract method declarations
  - Interface definitions
  - Class implements interface
  - Runtime checks for abstract class instantiation
- **Traits**
  - Trait declarations with methods and properties
  - Class uses one or multiple traits
  - Trait method/property flattening at compile time
  - Class overrides trait methods
  - Trait methods override parent class methods
- **Closures and anonymous functions**
  - Traditional anonymous functions with `function() {}`
  - Arrow functions with `fn() =>`
  - Variable capture with `use()` clause
  - Auto-capture in arrow functions
  - Closures as callbacks to built-in functions
  - Higher-order functions (functions returning closures)
- **Exception handling**
  - try/catch/finally blocks
  - throw statements
  - Built-in Exception class
  - Custom exception classes with inheritance
  - Multi-catch with | operator
  - Stack unwinding across function calls
- **Include/Require**
  - Basic file inclusion with functions and classes
  - require_once deduplication
  - Shared variable scope between files
- **Namespaces**
  - Namespace-qualified class instantiation
  - Use imports with alias support
  - Global fallback for built-in functions
- **Expression extensions**
  - Compound assignment (`+=`, `-=`, `.=` etc.)
  - Increment/decrement as expressions
  - Null coalescing (`??`) with chaining
  - Spaceship operator (`<=>`)
  - Array append (`$arr[] =`)
- **Advanced control flow**
  - Type casting (`(int)`, `(string)`, etc.)
  - instanceof operator
  - Class constants
  - global keyword
  - isset/empty/unset
  - list destructuring
- **Standard library**
  - JSON: `json_encode`, `json_decode`
  - Regex: `preg_match`, `preg_replace`, `preg_split`
  - File: `mkdir`, `file_get_contents`, `file_put_contents`, etc.
  - Type checking: `gettype`, `is_int`, `is_string`, etc.
  - Hashing: `md5`, `sha1`, `base64_encode/decode`
- **PHP 8.x features**
  - Match expression
  - Named arguments
  - Readonly properties
  - Constructor property promotion
  - Enumerations (pure and backed)
  - Attributes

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
$ cargo run -- test.php
30
```

### Match Expression (PHP 8.0+)

```php
<?php
$status = 2;
$result = match ($status) {
    1 => "pending",
    2 => "active",
    default => "unknown",
};
echo $result;  // Output: active
```

### Constructor Property Promotion (PHP 8.0+)

```php
<?php
class User {
    public function __construct(
        public string $name,
        public int $age,
        private ?string $email = null,
    ) {}

    public function getInfo(): string {
        return $this->name . " is " . $this->age;
    }
}

$user = new User("Alice", 30);
echo $user->getInfo();  // Output: Alice is 30
```

### Enums (PHP 8.1+)

```php
<?php
enum Status {
    case Pending;
    case Active;
    case Inactive;
}

echo Status::Active->name;  // Output: Active
```

### Readonly Properties (PHP 8.1+)

```php
<?php
class User {
    public function __construct(
        public readonly string $name,
    ) {}
}

$user = new User("Alice");
echo $user->name;  // Output: Alice
```

### Named Arguments (PHP 8.0+)

```php
<?php
function greet(string $name, string $greeting = "Hello"): string {
    return $greeting . ", " . $name;
}

echo greet(name: "Alice");              // Output: Hello, Alice
echo greet(greeting: "Hi", name: "Bob"); // Output: Hi, Bob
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

### Loops with Break and Continue

```php
<?php
// Break example
for ($i = 0; $i < 10; $i = $i + 1) {
    if ($i == 5) {
        break;  // Exit loop at 5
    }
    echo $i;
}
// Output: 01234

// Continue example
for ($i = 0; $i < 5; $i = $i + 1) {
    if ($i == 2) {
        continue;  // Skip iteration 2
    }
    echo $i;
}
// Output: 0134
```

### Arrays and Functions

```php
<?php
$arr = [1, 2, 3, 4, 5];
echo count($arr);  // Output: 5

function double($x) {
    return $x * 2;
}

$result = array_map("double", $arr);
foreach ($result as $val) {
    echo $val;  // Output: 246810
}
```

### Object-Oriented Programming

```php
<?php
class Animal {
    public $name;

    public function __construct($name) {
        $this->name = $name;
    }

    public function speak() {
        echo $this->name;
    }
}

class Dog extends Animal {
    public function bark() {
        echo "Woof";
    }
}

$dog = new Dog("Buddy");
$dog->speak();  // Output: Buddy
$dog->bark();   // Output: Woof
```

### Type Declarations (PHP 7.0+ / 8.0+)

```php
<?php
// Parameter and return type declarations
function add(int $a, int $b): int {
    return $a + $b;
}

// Nullable types
function greet(?string $name): string {
    if ($name === null) {
        return "Hello, Guest!";
    }
    return "Hello, " . $name;
}

// Union types (PHP 8.0+)
function process(int|float|string $value): string {
    return "Value: " . $value;
}

// Property type declarations
class User {
    public string $name;
    public int $age;
    private ?string $email = null;

    public function __construct(string $name, int $age) {
        $this->name = $name;
        $this->age = $age;
    }

    public function getInfo(): string {
        return $this->name . " is " . $this->age;
    }
}

$user = new User("Alice", 30);
echo $user->getInfo();  // Output: Alice is 30
```

## Design Documentation

See `docs/plans/2026-02-27-rphp-design.md` for detailed design documentation.

## Development Roadmap

### Phase 1: Core Foundation ✅ (Completed)
- ✅ Basic lexer, parser, compiler, VM
- ✅ Variables, arithmetic, and type system
- ✅ Control flow (if/else)
- ✅ Loops (while, for, foreach)
- ✅ Break and continue statements
- ✅ Functions with parameters and returns
- ✅ Arrays (indexed and associative)
- ✅ String operations
- ✅ Classes, objects, inheritance
- ✅ 21 built-in functions
- ✅ Error reporting with line numbers
- ✅ VM refactoring for maintainability

**Status**: All tests passing

### Phase 2: Language Completeness ✅ (Completed)
- ✅ **Static properties and methods**
- ✅ **Type declarations**
  - Parameter type declarations: `function foo(int $x, string $y)`
  - Return type declarations: `function foo(): int`
  - Property type declarations: `public int $age;`
  - Nullable types: `?int`, `?string`
  - Union types: `int|string`, `int|float`
  - Built-in types: `int`, `float`, `string`, `bool`, `array`, `object`, `void`, `mixed`
- ✅ **Abstract classes and interfaces**
- ✅ **Anonymous functions and closures**
- ✅ **Traits**
- ✅ **Namespaces**
- ✅ **use/import statements**
- ✅ **include/require**

### Phase 3: Exception Handling ✅ (Completed)
- ✅ try/catch/finally blocks
- ✅ throw statements
- ✅ Exception class hierarchy (built-in Exception + custom subclasses)
- ✅ Multi-catch support
- ✅ Stack unwinding across function/method calls

### Phase 4: PHP 8.x Modern Features ✅ (Completed)
- ✅ Match expression (`match ($x) { 1 => "one" }`)
- ✅ Named arguments (`func(name: "value")`)
- ✅ Readonly properties (`public readonly string $name`)
- ✅ Constructor property promotion (`public function __construct(public string $name)`)
- ✅ Enumerations (pure and backed enums)
- ✅ Attributes (`#[Attr]`)

### Phase 5: Standard Library Extension ✅ (Mostly Completed)
- ✅ File system operations (`mkdir`, `file_get_contents`, `file_put_contents`, etc.)
- ✅ JSON support (`json_encode`, `json_decode`)
- ✅ Regular expressions (`preg_match`, `preg_replace`, `preg_split`)
- ✅ Date/time handling (`date`, `time`, `microtime`)
- ✅ Hashing (`md5`, `sha1`, `base64_encode/decode`)
- ✅ Type checking and conversion (15+ functions)
- ✅ Extended array functions (sort, ksort, usort, array_chunk, etc.)
- ✅ Extended string functions (str_pad, number_format, htmlspecialchars, etc.)
- ⏳ Network operations (curl, sockets)
- ✅ Database support (SQLite extension, MySQL via feature flag)

### Phase 6: Web Server SAPI ✅ (Completed)
- ✅ Built-in axum-based web server
- ✅ Static file serving
- ✅ PHP script routing
- ✅ `rphp.toml` configuration
- ✅ Extension support in server mode

### Phase 7: Performance Optimization
- Opcode caching
- Constant folding and dead code elimination
- Inline caching for property access
- JIT compilation (experimental)
- Memory pool optimization

### Phase 8: Production Ready
- CGI/FastCGI SAPI
- Web server integration (Nginx, Apache)
- Configuration system (php.ini parsing)
- Debugging support (xdebug compatibility)
- Profiling and performance monitoring

## Known Limitations

1. **No reference support**: Variables are copied by value, not reference (no `&$var`)
2. **No variadic functions**: `...$args` syntax not yet implemented
3. **Memory management**: Cycle detection GC not implemented (simple reference counting only)
4. **No error-to-exception conversion**: `set_error_handler`, etc. not available
5. **Foreach limitations**: Optimized for numeric arrays (associative iteration works but uses numeric indices)
6. **No superglobals**: `$_GET`, `$_POST`, `$_SESSION` etc. are partially available through the web server SAPI (`$_SERVER`, `$_GET`, `$_POST` in server mode)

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
