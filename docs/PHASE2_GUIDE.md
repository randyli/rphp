# Phase 2 Implementation Guide - Quick Reference

**Target**: Language Completeness
**Duration**: 15-20 weeks
**Test Goal**: 70+ tests (from current 39)

---

## Implementation Order (Recommended)

### Priority 1: Foundation Features (Weeks 1-8)
1. **Static Members** (2-3 weeks)
2. **Type Declarations** (2-3 weeks)
3. **Abstract Classes & Interfaces** (3-4 weeks)

**Rationale**: These are most commonly used and enable realistic OOP patterns.

### Priority 2: Advanced Features (Weeks 9-16)
4. **Closures & Anonymous Functions** (2-3 weeks)
5. **Traits** (3-4 weeks)

**Rationale**: More complex, but essential for modern PHP code.

### Priority 3: Organizational Features (Weeks 17-20)
6. **Namespaces** (3-4 weeks)

**Rationale**: Important but can work without it initially. Large implementation.

---

## 1. Static Members Implementation

### Step 1: Data Structures

```rust
// In src/zend/compiler/mod.rs - ClassEntry
pub struct ClassEntry {
    pub name: String,
    pub parent: Option<String>,
    pub properties: Vec<Property>,
    pub methods: Vec<ClassMethod>,
    pub static_properties: Vec<Property>,  // NEW
    pub static_methods: Vec<ClassMethod>,  // NEW
}

pub struct Property {
    pub name: String,
    pub visibility: Visibility,
    pub default_value: Option<Zval>,
    pub is_static: bool,  // NEW
}

pub struct ClassMethod {
    pub name: String,
    pub visibility: Visibility,
    pub is_static: bool,  // NEW
    // ... rest
}
```

### Step 2: VM Storage

```rust
// In src/zend/vm/vm.rs - ZendVM
pub struct ZendVM {
    // ... existing fields

    // Class-level static storage: ClassName -> PropertyName -> Value
    static_properties: HashMap<String, HashMap<String, Zval>>,
}
```

### Step 3: New Opcodes

```rust
// In src/zend/compiler/opcode.rs
pub enum Opcode {
    // ... existing opcodes

    // Static property access
    FetchStaticProperty,  // Load static property: ClassName::$prop
    StoreStaticProperty,  // Store static property: ClassName::$prop = value

    // Static method call
    InitStaticFcall,      // Prepare static call: ClassName::method
    DoStaticFcall,        // Execute static call
}
```

### Step 4: Parser Changes

```rust
// In src/zend/parser/mod.rs
fn parse_static_member_access(&mut self) -> Result<Expr, ParseError> {
    // Parse: ClassName::$property or ClassName::method()
    let class_name = self.parse_identifier()?;
    self.expect(TokenType::DoubleColon)?;  // ::

    if self.check(TokenType::Dollar) {
        // Static property
        let property = self.parse_variable()?;
        Ok(Expr::StaticPropertyAccess { class_name, property })
    } else {
        // Static method
        let method = self.parse_identifier()?;
        self.expect(TokenType::LeftParen)?;
        let args = self.parse_arguments()?;
        Ok(Expr::StaticMethodCall { class_name, method, args })
    }
}
```

### Test Cases

```php
// tests/fixtures/40_static_property.php
<?php
class Counter {
    public static $count = 0;

    public static function increment() {
        self::$count = self::$count + 1;
    }
}

Counter::increment();
Counter::increment();
echo Counter::$count;  // Expected: 2
```

---

## 2. Type Declarations Implementation

### Step 1: Type Hint AST

```rust
// In src/zend/ast/mod.rs
#[derive(Debug, Clone)]
pub enum TypeHint {
    Scalar(ScalarType),
    Class(String),
    Nullable(Box<TypeHint>),
    Union(Vec<TypeHint>),
    Mixed,
}

#[derive(Debug, Clone)]
pub enum ScalarType {
    Int,
    Float,
    String,
    Bool,
    Array,
}

pub struct Parameter {
    pub name: String,
    pub type_hint: Option<TypeHint>,  // NEW
    pub default: Option<Expr>,
}

pub struct FunctionDecl {
    pub name: String,
    pub params: Vec<Parameter>,
    pub return_type: Option<TypeHint>,  // NEW
    pub body: Vec<Statement>,
}
```

### Step 2: Runtime Type Checking

```rust
// In src/zend/vm/vm.rs
fn check_type(&self, value: &Zval, hint: &TypeHint) -> Result<(), RuntimeError> {
    match hint {
        TypeHint::Scalar(ScalarType::Int) => {
            if !matches!(value.value, ZvalValue::Long(_)) {
                return Err(RuntimeError::TypeError(
                    format!("Expected int, got {:?}", value.value)
                ));
            }
        }
        TypeHint::Class(class_name) => {
            // Check if value is instance of class_name
            match &value.value {
                ZvalValue::Object(obj) => {
                    if !self.is_instance_of(&obj.borrow().class_name, class_name) {
                        return Err(RuntimeError::TypeError(/*...*/));
                    }
                }
                _ => return Err(RuntimeError::TypeError(/*...*/)),
            }
        }
        TypeHint::Nullable(inner) => {
            if matches!(value.value, ZvalValue::Null) {
                return Ok(());
            }
            self.check_type(value, inner)?;
        }
        // ... other types
    }
    Ok(())
}
```

### Test Cases

```php
// tests/fixtures/45_type_int.php
<?php
function double(int $x): int {
    return $x * 2;
}

echo double(21);  // Expected: 42

// tests/fixtures/46_type_error.php
<?php
function double(int $x): int {
    return $x * 2;
}

double("hello");  // Expected: TypeError
```

---

## 3. Abstract Classes & Interfaces

### Step 1: Class Metadata

```rust
// In src/zend/compiler/mod.rs
pub struct ClassEntry {
    pub name: String,
    pub is_abstract: bool,        // NEW
    pub is_interface: bool,       // NEW
    pub implements: Vec<String>,  // NEW
    // ... rest
}

pub struct ClassMethod {
    pub name: String,
    pub is_abstract: bool,  // NEW
    pub body: Option<Vec<Statement>>,  // None for abstract/interface methods
    // ... rest
}
```

### Step 2: Compile-Time Validation

```rust
// In src/zend/compiler/mod.rs
fn validate_class(&self, class: &ClassEntry) -> Result<(), CompileError> {
    // Check: abstract methods only in abstract classes
    for method in &class.methods {
        if method.is_abstract && !class.is_abstract && !class.is_interface {
            return Err(CompileError::AbstractMethodInConcreteClass(
                class.name.clone(), method.name.clone()
            ));
        }
    }

    // Check: all abstract methods implemented
    if !class.is_abstract {
        let missing = self.find_unimplemented_abstract_methods(class)?;
        if !missing.is_empty() {
            return Err(CompileError::UnimplementedAbstractMethods(
                class.name.clone(), missing
            ));
        }
    }

    // Check: interface contract fulfilled
    for interface_name in &class.implements {
        self.validate_interface_implementation(class, interface_name)?;
    }

    Ok(())
}
```

### Step 3: Runtime Check

```rust
// In src/zend/vm/vm.rs - NewObject opcode handler
Opcode::NewObject => {
    // ... existing code

    let class = self.classes.get(&class_name).ok_or(/*...*/)?;

    // Prevent abstract class instantiation
    if class.is_abstract {
        return Err(RuntimeError::AbstractClassInstantiation(class_name));
    }

    // Prevent interface instantiation
    if class.is_interface {
        return Err(RuntimeError::InterfaceInstantiation(class_name));
    }

    // ... continue with object creation
}
```

### Test Cases

```php
// tests/fixtures/50_abstract_class.php
<?php
abstract class Animal {
    abstract public function speak();
}

class Dog extends Animal {
    public function speak() {
        echo "Woof";
    }
}

$dog = new Dog();
$dog->speak();  // Expected: Woof

// tests/fixtures/51_interface.php
<?php
interface Drawable {
    public function draw();
}

class Circle implements Drawable {
    public function draw() {
        echo "Circle";
    }
}

$c = new Circle();
$c->draw();  // Expected: Circle
```

---

## 4. Closures Implementation

### Step 1: Closure Type

```rust
// In src/zend/types/zval.rs
pub enum ZvalValue {
    // ... existing types
    Closure(Rc<RefCell<ZendClosure>>),
}

pub struct ZendClosure {
    pub params: Vec<Parameter>,
    pub body: Vec<Instruction>,      // Compiled opcodes
    pub constants: Vec<Zval>,        // Constant pool
    pub captures: HashMap<String, Zval>,  // Captured variables
}
```

### Step 2: AST Node

```rust
// In src/zend/ast/mod.rs
#[derive(Debug, Clone)]
pub enum Expr {
    // ... existing variants

    AnonymousFunction {
        params: Vec<Parameter>,
        captures: Vec<String>,  // use ($x, $y)
        body: Vec<Statement>,
    },

    ArrowFunction {
        params: Vec<Parameter>,
        expr: Box<Expr>,  // Single expression
    },
}
```

### Step 3: Compilation

```rust
// In src/zend/compiler/mod.rs
fn compile_closure(&mut self,
                   params: &[Parameter],
                   captures: &[String],
                   body: &[Statement]) -> Result<(), CompileError> {
    // Create nested compiler
    let mut closure_compiler = Compiler::new();

    // Compile body
    for stmt in body {
        closure_compiler.compile_statement(stmt)?;
    }

    // Generate CreateClosure opcode
    let closure_idx = self.constants.len();
    self.constants.push(Zval::new_closure(
        params.to_vec(),
        closure_compiler.instructions,
        closure_compiler.constants,
        captures.to_vec(),
    ));

    let result = self.allocate_temp();
    self.emit_with_operand(
        Opcode::CreateClosure,
        Some(Operand::Const(closure_idx)),
        Some(result),
    );

    Ok(())
}
```

### Step 4: VM Execution

```rust
// In src/zend/vm/vm.rs
Opcode::CreateClosure => {
    // Load closure template from constants
    let template = self.get_const(/*...*/)?;

    // Capture current values of specified variables
    let mut captures = HashMap::new();
    for var_name in &template.captures {
        let value = self.get_var(var_name)?;
        captures.insert(var_name.clone(), value.clone());
    }

    // Create closure with captured values
    let closure = Zval::new_closure(
        template.params.clone(),
        template.body.clone(),
        template.constants.clone(),
        captures,
    );

    self.set_temp(result, closure);
}

Opcode::CallClosure => {
    // Similar to DoFcall but use closure's stored code
    let closure_val = self.get_temp(/*...*/)?;
    match &closure_val.value {
        ZvalValue::Closure(closure) => {
            // Create new frame with closure's captured vars
            let mut frame = ExecutionFrame::new();
            frame.symbol_table.extend(closure.borrow().captures.clone());
            // ... execute closure body
        }
        _ => return Err(RuntimeError::NotCallable),
    }
}
```

### Test Cases

```php
// tests/fixtures/55_closure_basic.php
<?php
$multiplier = 3;
$fn = function($x) use ($multiplier) {
    return $x * $multiplier;
};

echo $fn(7);  // Expected: 21

// tests/fixtures/56_arrow_function.php
<?php
$double = fn($x) => $x * 2;
echo $double(21);  // Expected: 42
```

---

## 5. Traits Implementation

### Key Insight
Traits are a **compile-time feature**. Flatten traits into classes during compilation.

### Step 1: Trait Storage

```rust
// In src/zend/compiler/mod.rs
pub struct TraitEntry {
    pub name: String,
    pub properties: Vec<Property>,
    pub methods: Vec<ClassMethod>,
}

pub struct TraitUse {
    pub trait_name: String,
    pub adaptations: Vec<TraitAdaptation>,
}

pub enum TraitAdaptation {
    Precedence { method: String, winner: String, losers: Vec<String> },
    Alias { method: String, alias: String, visibility: Option<Visibility> },
}
```

### Step 2: Trait Resolution

```rust
// In src/zend/compiler/mod.rs
fn resolve_traits(&self, class: &mut ClassEntry) -> Result<(), CompileError> {
    for trait_use in &class.trait_uses {
        let trait_entry = self.traits.get(&trait_use.trait_name).ok_or(/*...*/)?;

        // Copy trait methods into class
        for method in &trait_entry.methods {
            // Check for conflicts with existing methods
            if class.has_method(&method.name) {
                // Apply precedence rules from adaptations
                if !self.resolve_conflict(class, trait_use, method)? {
                    return Err(CompileError::TraitConflict(/*...*/));
                }
            } else {
                class.methods.push(method.clone());
            }
        }

        // Apply aliases
        for adaptation in &trait_use.adaptations {
            self.apply_adaptation(class, adaptation)?;
        }
    }

    Ok(())
}
```

### Test Cases

```php
// tests/fixtures/60_trait_basic.php
<?php
trait Logger {
    public function log($msg) {
        echo $msg;
    }
}

class Service {
    use Logger;
}

$s = new Service();
$s->log("Hello");  // Expected: Hello
```

---

## 6. Namespaces Implementation

### Step 1: Name Resolution Context

```rust
// In src/zend/compiler/mod.rs
pub struct Compiler {
    // ... existing fields

    current_namespace: Vec<String>,  // e.g., ["App", "Controller"]
    imports: HashMap<String, String>, // Alias -> Fully Qualified Name
}

impl Compiler {
    fn resolve_name(&self, name: &str) -> String {
        // Check if it's fully qualified (\Foo\Bar)
        if name.starts_with('\\') {
            return name[1..].to_string();
        }

        // Check imports
        if let Some(fqn) = self.imports.get(name) {
            return fqn.clone();
        }

        // Relative to current namespace
        if !self.current_namespace.is_empty() {
            let mut fqn = self.current_namespace.join("\\");
            fqn.push_str("\\");
            fqn.push_str(name);
            return fqn;
        }

        // Global namespace
        name.to_string()
    }
}
```

### Step 2: VM Symbol Tables

```rust
// In src/zend/vm/vm.rs
pub struct ZendVM {
    // Store with fully qualified names
    functions: HashMap<String, FunctionEntry>,  // "App\\Controller\\index"
    classes: HashMap<String, ClassEntry>,       // "App\\Model\\User"
    // ... rest
}
```

### Test Cases

```php
// tests/fixtures/65_namespace_basic.php
<?php
namespace App\Controller;

class HomeController {
    public function index() {
        echo "Home";
    }
}

$c = new HomeController();
$c->index();  // Expected: Home

// tests/fixtures/66_namespace_use.php
<?php
namespace App\Controller;
use App\Model\User;

// ... test with imported class
```

---

## Testing Strategy

### For Each Feature
1. **Basic functionality test** - Happy path
2. **Error handling test** - Expected failures
3. **Edge case test** - Combinations and limits
4. **Integration test** - Works with other features

### Test Naming Convention
```
40_static_property.php
41_static_method.php
42_static_inheritance.php
45_type_int.php
46_type_class.php
47_type_nullable.php
50_abstract_class.php
51_interface.php
52_multiple_interfaces.php
55_closure_basic.php
56_closure_capture.php
57_arrow_function.php
60_trait_basic.php
61_trait_conflict.php
65_namespace_basic.php
66_namespace_use.php
```

---

## Common Pitfalls & Solutions

### Pitfall 1: Constant Pool Confusion
**Problem**: Each function/method/closure has its own constant pool.
**Solution**: Always switch constant pools when entering new execution context.

### Pitfall 2: Symbol Table Scoping
**Problem**: Captured closure variables vs. local variables.
**Solution**: Store captures in separate HashMap, merge into frame on execution.

### Pitfall 3: Name Resolution Timing
**Problem**: When to resolve names - compile time vs runtime?
**Solution**: Resolve at compile time for classes/functions, runtime for dynamic cases.

### Pitfall 4: Type Checking Performance
**Problem**: Type checking on every function call is expensive.
**Solution**: Cache type check results, optimize for common cases.

---

## Debug Checklist

When a test fails:

1. ✓ Check `RPHP_DEBUG=1` output for execution trace
2. ✓ Print generated opcodes after compilation
3. ✓ Inspect symbol table contents at failure point
4. ✓ Verify constant pool is correct for current context
5. ✓ Check if name resolution produced expected FQN
6. ✓ Validate AST structure matches expected parse
7. ✓ Ensure test expectation in test_config.txt is correct

---

## Progress Tracking

Create `docs/phase2_progress.md` to track:

```markdown
# Phase 2 Progress

## Week 1-2: Static Members
- [ ] Lexer: static, self keywords
- [ ] AST: is_static fields
- [ ] Compiler: static opcodes
- [ ] VM: static storage
- [ ] Tests: 40-44 (5 tests)
- [ ] Documentation

## Week 3-4: Type Declarations
- [ ] AST: TypeHint enum
...
```

---

**Next Step**: Start with Static Members (Week 1-2)

Run `cargo build` after each change. Keep all 39 existing tests passing.
