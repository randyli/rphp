# RPHP Development Roadmap

**Last Updated**: 2026-03-01
**Current Phase**: Phase 1 Complete ✅
**Test Status**: 39/39 passing (100%)
**Code Base**: ~5,280 lines of Rust code

---

## Executive Summary

RPHP has successfully completed Phase 1 with a solid foundation including:
- Complete lexer, parser, compiler, and VM pipeline
- Core language features (variables, operators, control flow, loops)
- OOP support (classes, inheritance, methods, properties)
- 21 built-in functions (arrays, strings, math)
- Robust error handling with line number tracking
- Well-organized modular codebase

**Next Priority**: Phase 2 - Language Completeness (focusing on advanced OOP and type system)

---

## Phase 2: Language Completeness (Q2 2026)

**Goal**: Implement remaining PHP language features for serious application development

### 2.1 Static Members (2-3 weeks)
**Priority**: High
**Complexity**: Medium

#### Features
- Static properties: `public static $count = 0;`
- Static methods: `public static function getInstance() {}`
- Late static binding: `static::$property`, `static::method()`
- `self::` keyword for static access

#### Implementation Tasks
1. **Lexer**: Add `static`, `self` keywords
2. **AST**: Extend `Property` and `Method` with `is_static: bool`
3. **Compiler**:
   - Add static property storage (class-level, not instance-level)
   - Generate `FetchStaticProperty`, `StoreStaticProperty` opcodes
   - Generate `InitStaticFcall`, `DoStaticFcall` opcodes
4. **VM**:
   - Add `static_properties: HashMap<String, HashMap<String, Zval>>` to store class statics
   - Implement static member access opcodes
   - Handle `self::` resolution

#### Test Cases
- Static counter pattern
- Singleton pattern
- Static factory methods
- Mixed static and instance members

**Estimated LOC**: +300 lines

---

### 2.2 Abstract Classes & Interfaces (3-4 weeks)
**Priority**: High
**Complexity**: High

#### Features
- Abstract classes: `abstract class BaseClass {}`
- Abstract methods: `abstract public function process();`
- Interfaces: `interface Drawable {}`
- Interface implementation: `class Circle implements Drawable {}`
- Multiple interface implementation

#### Implementation Tasks
1. **Lexer**: Add `abstract`, `interface`, `implements` keywords
2. **AST**:
   - Add `Statement::Interface` node
   - Add `is_abstract: bool` to `ClassEntry` and `Method`
   - Add `implements: Vec<String>` to `ClassEntry`
3. **Compiler**:
   - Compile interface definitions (method signatures only)
   - Validate abstract method implementations
   - Check interface compliance at compile time
4. **VM**:
   - Store interface definitions
   - Runtime type checking for interface compatibility
   - Prevent abstract class instantiation

#### Test Cases
- Abstract base class with concrete subclass
- Interface with multiple implementations
- Multiple interface implementation
- Abstract method enforcement
- Interface type checking

**Estimated LOC**: +400 lines

---

### 2.3 Traits (3-4 weeks)
**Priority**: Medium
**Complexity**: High

#### Features
- Trait definitions: `trait Logger {}`
- Trait usage: `use Logger, Cacheable;`
- Method conflict resolution: `use A, B { B::method insteadof A; }`
- Aliasing: `use A { method as aliasMethod; }`

#### Implementation Tasks
1. **Lexer**: Add `trait`, `insteadof`, `as` keywords in trait context
2. **AST**: Add `Statement::Trait`, `TraitUse` nodes
3. **Compiler**:
   - Compile trait definitions
   - Flatten traits into classes at compile time
   - Handle conflict resolution rules
4. **VM**: No new opcodes needed (traits resolved at compile time)

#### Test Cases
- Simple trait usage
- Multiple trait composition
- Conflict resolution
- Method aliasing
- Trait with properties

**Estimated LOC**: +350 lines

---

### 2.4 Anonymous Functions & Closures (2-3 weeks)
**Priority**: High
**Complexity**: High

#### Features
- Anonymous functions: `$fn = function($x) { return $x * 2; };`
- Closures with capture: `$fn = function($x) use ($multiplier) { ... };`
- Arrow functions (PHP 7.4+): `$fn = fn($x) => $x * 2;`
- First-class callable syntax (PHP 8.1+): `$fn = strlen(...);`

#### Implementation Tasks
1. **Lexer**: Add `function`, `use`, `fn` in expression context
2. **AST**:
   - Add `Expr::AnonymousFunction` with captures
   - Add `Expr::ArrowFunction`
3. **Compiler**:
   - Compile closures as function objects
   - Capture variables by value (implement by-reference later)
   - Generate closure creation opcodes
4. **Type System**:
   - Add `ZvalValue::Closure` type
   - Store function body + captured variables
5. **VM**:
   - Add `CreateClosure` opcode
   - Handle closure invocation (treat as function call)
   - Bind captured variables to closure scope

#### Test Cases
- Simple anonymous function
- Closure with captured variables
- Arrow function syntax
- Closure as callback (array_map)
- Nested closures

**Estimated LOC**: +450 lines

---

### 2.5 Namespaces (3-4 weeks)
**Priority**: Medium
**Complexity**: High

#### Features
- Namespace declarations: `namespace App\Controller;`
- Use statements: `use App\Model\User;`
- Aliasing: `use App\Model\User as UserModel;`
- Global namespace: `\strlen()`, `\Exception`
- Grouped use: `use App\{Model, Controller};`

#### Implementation Tasks
1. **Lexer**: Add `namespace`, `use` keywords, `\` namespace separator
2. **AST**:
   - Add `Statement::Namespace`, `Statement::Use`
   - Add namespace prefix to identifiers
3. **Compiler**:
   - Track current namespace context
   - Resolve names: relative, qualified, fully qualified
   - Import table management
4. **VM**:
   - Store fully qualified names in symbol tables
   - Namespace resolution at runtime

#### Test Cases
- Basic namespace declaration
- Use statement imports
- Namespace aliasing
- Global namespace access
- Nested namespaces

**Estimated LOC**: +500 lines

---

### 2.6 Type Declarations (2-3 weeks)
**Priority**: High
**Complexity**: Medium

#### Features
- Scalar type hints: `function add(int $a, int $b): int {}`
- Class type hints: `function process(User $user) {}`
- Return type declarations
- Property type hints (PHP 7.4+): `public int $age;`
- Nullable types: `?string $name`
- Union types (PHP 8.0+): `int|float $number`
- Mixed type: `mixed $data`

#### Implementation Tasks
1. **Lexer**: No new tokens (reuse existing)
2. **AST**:
   - Add `type_hint: Option<TypeHint>` to parameters, return, properties
   - Add `TypeHint` enum (Scalar, Class, Nullable, Union, Mixed)
3. **Compiler**:
   - Parse type declarations
   - Store type information in metadata
4. **VM**:
   - Runtime type checking on function entry
   - Type coercion for scalar types (configurable: strict vs weak)
   - Throw TypeError on mismatch

#### Test Cases
- Scalar type enforcement
- Class type checking
- Return type validation
- Nullable type handling
- Union type matching
- Type coercion (weak mode)

**Estimated LOC**: +350 lines

---

## Phase 3: Exception Handling (Q3 2026)

**Goal**: Implement robust error handling mechanism

### 3.1 Try/Catch/Finally (3-4 weeks)
**Priority**: High
**Complexity**: High

#### Features
- Try blocks with resource management
- Multiple catch handlers
- Finally blocks for cleanup
- Exception class hierarchy
- Throw statements
- Built-in exceptions: Exception, ErrorException, TypeError, etc.

#### Implementation Tasks
1. **Lexer**: Add `try`, `catch`, `finally`, `throw` keywords
2. **AST**: Add exception handling statement nodes
3. **Compiler**:
   - Compile try/catch/finally as exception tables
   - Generate `Throw`, `BeginTry`, `EndTry` opcodes
   - Track exception handler ranges
4. **Type System**: Add `ZvalValue::Exception`
5. **VM**:
   - Exception unwinding mechanism
   - Handler matching by exception type
   - Finally block execution guarantee

#### Test Cases
- Basic try/catch
- Multiple catch blocks
- Finally execution
- Nested try/catch
- Re-throwing exceptions
- Uncaught exceptions

**Estimated LOC**: +600 lines

---

## Phase 4: PHP 8.x Modern Features (Q4 2026)

**Goal**: Support modern PHP syntax and semantics

### 4.1 Match Expressions (1-2 weeks)
**Priority**: Medium
**Complexity**: Medium

```php
$result = match($value) {
    1, 2 => 'small',
    3, 4 => 'medium',
    default => 'large',
};
```

**Estimated LOC**: +200 lines

---

### 4.2 Enums (2-3 weeks)
**Priority**: Medium
**Complexity**: Medium

```php
enum Status {
    case Pending;
    case Active;
    case Completed;
}

enum StatusCode: int {
    case Success = 200;
    case NotFound = 404;
}
```

**Estimated LOC**: +350 lines

---

### 4.3 Named Arguments (2 weeks)
**Priority**: Low
**Complexity**: Medium

```php
function greet($name, $greeting = 'Hello') {}
greet(greeting: 'Hi', name: 'Alice');
```

**Estimated LOC**: +200 lines

---

### 4.4 Readonly Properties (1 week)
**Priority**: Low
**Complexity**: Low

```php
class User {
    public readonly int $id;
}
```

**Estimated LOC**: +100 lines

---

### 4.5 Constructor Property Promotion (1 week)
**Priority**: Low
**Complexity**: Low

```php
class User {
    public function __construct(
        public int $id,
        public string $name,
    ) {}
}
```

**Estimated LOC**: +150 lines

---

## Phase 5: Standard Library Extension (2027 Q1-Q2)

**Goal**: Expand built-in function library for real-world use

### 5.1 File System (2-3 weeks)
- `fopen()`, `fread()`, `fwrite()`, `fclose()`
- `file_get_contents()`, `file_put_contents()`
- `is_file()`, `is_dir()`, `file_exists()`
- `mkdir()`, `rmdir()`, `unlink()`
- `scandir()`, `glob()`

**Estimated LOC**: +400 lines

---

### 5.2 JSON Support (1 week)
- `json_encode()`, `json_decode()`
- JSON error handling
- Pretty printing options

**Estimated LOC**: +200 lines

---

### 5.3 Regular Expressions (3-4 weeks)
- `preg_match()`, `preg_match_all()`
- `preg_replace()`, `preg_split()`
- PCRE pattern support
- Capture groups

**Estimated LOC**: +500 lines (may use `regex` crate)

---

### 5.4 Date/Time (2-3 weeks)
- `date()`, `time()`, `strtotime()`
- `DateTime` class
- Timezone support
- Date formatting and parsing

**Estimated LOC**: +400 lines (may use `chrono` crate)

---

### 5.5 Hash Functions (1 week)
- `md5()`, `sha1()`, `hash()`
- `password_hash()`, `password_verify()`

**Estimated LOC**: +150 lines (use Rust crypto crates)

---

### 5.6 More Array Functions (2 weeks)
- `array_slice()`, `array_splice()`
- `array_diff()`, `array_intersect()`
- `array_unique()`, `array_flip()`
- `sort()`, `rsort()`, `asort()`, `ksort()`
- `array_walk()`, `array_column()`

**Estimated LOC**: +350 lines

---

### 5.7 More String Functions (1-2 weeks)
- `sprintf()`, `printf()`, `vsprintf()`
- `str_contains()`, `str_starts_with()`, `str_ends_with()`
- `str_pad()`, `str_repeat()`, `str_split()`
- `ucfirst()`, `lcfirst()`, `ucwords()`
- `strpos()`, `strrpos()`, `strstr()`

**Estimated LOC**: +300 lines

---

## Phase 6: Performance Optimization (2027 Q3)

**Goal**: Improve execution speed and memory efficiency

### 6.1 Opcode Caching (2 weeks)
- Cache compiled opcodes to disk
- Checksum-based invalidation
- OPcache-like mechanism

**Estimated LOC**: +300 lines

---

### 6.2 Compiler Optimizations (3-4 weeks)
- Constant folding: `1 + 2` → `3` at compile time
- Dead code elimination
- Common subexpression elimination
- Peephole optimization

**Estimated LOC**: +400 lines

---

### 6.3 Runtime Optimizations (3-4 weeks)
- Inline caching for property/method access
- Specialized opcodes for common patterns
- String interning for reduced memory
- Object pool for reduced allocations

**Estimated LOC**: +500 lines

---

### 6.4 Memory Management (2-3 weeks)
- Cycle detection GC (handle circular references)
- Memory pool allocation
- Arena allocator for temporary values

**Estimated LOC**: +600 lines

---

### 6.5 JIT Compilation (Experimental) (6-8 weeks)
- Hot path detection
- LLVM or Cranelift backend
- Compile frequently-executed functions to machine code
- Fallback to interpreter

**Estimated LOC**: +2,000 lines (major undertaking)

---

## Phase 7: Production Ready (2027 Q4)

**Goal**: Deploy RPHP in production environments

### 7.1 Web SAPI (4-6 weeks)
- CGI/FastCGI implementation
- HTTP request/response handling
- Superglobals: `$_GET`, `$_POST`, `$_SERVER`, `$_COOKIE`
- File uploads: `$_FILES`
- Session management

**Estimated LOC**: +1,000 lines

---

### 7.2 Configuration System (2 weeks)
- php.ini parsing
- Runtime configuration: `ini_set()`, `ini_get()`
- Common directives: `memory_limit`, `max_execution_time`, etc.

**Estimated LOC**: +300 lines

---

### 7.3 Debugging Support (3-4 weeks)
- Xdebug protocol compatibility
- Breakpoint support
- Step debugging
- Variable inspection

**Estimated LOC**: +800 lines

---

### 7.4 Error Reporting (1-2 weeks)
- Error levels: E_ERROR, E_WARNING, E_NOTICE, etc.
- `error_reporting()` function
- Custom error handlers: `set_error_handler()`
- Error log configuration

**Estimated LOC**: +250 lines

---

### 7.5 Documentation (2-3 weeks)
- API documentation
- User guide
- Migration guide from PHP
- Performance tuning guide

---

## Critical Missing Features (Backlog)

### High Priority
1. **References (`&$var`)**: Required for many PHP patterns
2. **Variadic functions (`...$args`)**: Common in modern PHP
3. **include/require**: Essential for multi-file projects
4. **Magic methods**: `__toString()`, `__get()`, `__set()`, `__call()`, etc.
5. **Array unpacking**: `[...$arr1, ...$arr2]`
6. **Null coalescing**: `$x ?? 'default'`
7. **Spaceship operator**: `$a <=> $b`

### Medium Priority
8. **Generators**: `yield` keyword
9. **goto**: Yes, PHP has goto
10. **Constants**: `const`, `define()`
11. **Type juggling edge cases**: Match PHP's quirky coercion rules exactly
12. **Iterable interface**: For foreach on objects
13. **SPL (Standard PHP Library)**: Iterators, data structures

### Low Priority (But Cool)
14. **Reflection API**: Inspect classes/functions at runtime
15. **Weak references**: WeakMap support
16. **Fibers**: Async/concurrency (PHP 8.1+)
17. **FFI**: Call C functions from PHP code

---

## Code Size Projections

| Phase | Estimated LOC | Cumulative LOC |
|-------|---------------|----------------|
| Phase 1 (Complete) | 5,280 | 5,280 |
| Phase 2 | +2,350 | 7,630 |
| Phase 3 | +600 | 8,230 |
| Phase 4 | +1,000 | 9,230 |
| Phase 5 | +2,300 | 11,530 |
| Phase 6 (excl. JIT) | +1,800 | 13,330 |
| Phase 6 (with JIT) | +3,800 | 15,130 |
| Phase 7 | +2,350 | 17,480 |

**Final Estimated Size**: ~15,000-17,500 lines of Rust code (without JIT)
**With JIT**: ~17,500-20,000 lines

---

## Test Suite Growth Projections

| Phase | New Tests | Cumulative Tests |
|-------|-----------|------------------|
| Phase 1 (Complete) | 39 | 39 |
| Phase 2 | +30 | 69 |
| Phase 3 | +15 | 84 |
| Phase 4 | +20 | 104 |
| Phase 5 | +40 | 144 |
| Phase 6 | +10 | 154 |
| Phase 7 | +30 | 184 |

**Target**: ~180-200 comprehensive tests covering all features

---

## Timeline Summary

| Phase | Duration | Target Completion |
|-------|----------|-------------------|
| Phase 1 | Complete ✅ | 2026-03-01 |
| Phase 2 | 15-20 weeks | 2026-07-15 |
| Phase 3 | 4 weeks | 2026-08-15 |
| Phase 4 | 8-10 weeks | 2026-10-31 |
| Phase 5 | 12-16 weeks | 2027-02-28 |
| Phase 6 (no JIT) | 10-12 weeks | 2027-05-31 |
| Phase 6 (with JIT) | 18-20 weeks | 2027-07-31 |
| Phase 7 | 12-15 weeks | 2027-10-31 |

**Conservative Estimate**: Production-ready by late 2027
**Aggressive Estimate**: Production-ready by mid-2027 (without JIT)

---

## Development Velocity Assumptions

- **Average development**: 150-200 lines of production code per week
- **Includes**: design, implementation, testing, documentation, debugging
- **Solo developer**: Timelines based on single developer
- **Team of 2-3**: Could reduce timeline by 40-50%

---

## Success Criteria

### Phase 2 Complete
- [ ] All OOP features working (static, abstract, interfaces, traits)
- [ ] Closures and anonymous functions
- [ ] Namespaces with full name resolution
- [ ] Type declarations with runtime checking
- [ ] 70+ tests passing (100% pass rate)

### Phase 3 Complete
- [ ] Exception handling with try/catch/finally
- [ ] Built-in exception hierarchy
- [ ] Proper stack unwinding
- [ ] 85+ tests passing

### Production Ready (Phase 7)
- [ ] Can run real-world PHP applications (WordPress, Laravel)
- [ ] FastCGI SAPI for web deployment
- [ ] Performance within 2-3x of php-src (interpreted mode)
- [ ] Memory usage comparable to php-src
- [ ] Full debugging support
- [ ] Comprehensive documentation
- [ ] 180+ tests passing

---

## Risk Assessment

### Technical Risks
1. **Complexity explosion**: Namespaces + traits + closures can interact in complex ways
2. **PHP quirks**: Exact type juggling behavior is notoriously hard to replicate
3. **Performance**: Interpreted Rust may be slower than C without JIT
4. **Compatibility**: Edge cases may break real-world code

### Mitigation Strategies
1. **Incremental development**: Ship working subsets early
2. **Test against PHP test suite**: Use official PHP tests for validation
3. **Benchmark early**: Profile and optimize hot paths in Phase 6
4. **Community feedback**: Release alpha/beta versions for testing

---

## Open Questions

1. **Should we support PHP 5.x features?** (Current: No, focus on 8.x)
2. **Should we implement JIT or stay interpreter-only?** (TBD in Phase 6)
3. **Should we match PHP bugs for 100% compatibility?** (Current: No, fix obvious bugs)
4. **Should we support Windows?** (Current: Focus on Linux/macOS first)
5. **Should we create a package manager integration?** (e.g., Composer compatibility)

---

## Immediate Next Steps (Phase 2 Start)

### Week 1-2: Static Members
1. Design static property storage model
2. Implement lexer/parser changes
3. Add compiler support for static opcodes
4. Implement VM execution
5. Write 5+ test cases
6. Documentation update

### Week 3-4: Abstract Classes Foundation
1. Design abstract validation system
2. Implement abstract class parsing
3. Add compile-time validation
4. Prevent abstract instantiation
5. Write 3+ test cases

### Week 5-6: Interfaces Part 1
1. Design interface system
2. Implement interface parsing
3. Begin implementation checking
4. Write initial test cases

---

## Resources Needed

### Development
- Rust 1.70+ toolchain
- Testing infrastructure (current is adequate)
- Benchmarking framework (for Phase 6)

### Reference Materials
- PHP Language Specification
- php-src source code
- Zend Engine documentation
- PHP 8.x migration guides

### Optional
- LLVM/Cranelift for JIT (Phase 6)
- FastCGI C library (Phase 7)
- Xdebug protocol documentation (Phase 7)

---

**Document Version**: 1.0
**Author**: RPHP Development Team
**Next Review**: After Phase 2 completion
