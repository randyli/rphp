# Traits Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Implement PHP traits — reusable method/property sets that get merged into classes at compile time.

**Architecture:** Traits compile to ClassEntry with `is_trait: true`. When a class `use`s traits, the compiler copies trait methods/properties into the class at compile time. The VM sees only the flattened class — no runtime trait resolution. Precedence: class own > traits (left-to-right) > parent.

**Tech Stack:** Rust, existing RPHP pipeline (lexer → parser → compiler → VM)

---

### Task 1: Add Trait token, AST nodes, and update Class AST

**Files:**
- Modify: `src/zend/lexer/token.rs:38` (add Trait token after Use)
- Modify: `src/zend/lexer/mod.rs:397` (add "trait" keyword mapping)
- Modify: `src/zend/ast/mod.rs:43-56` (add Trait variant, add traits field to Class)

**Step 1: Add Trait token**

In `src/zend/lexer/token.rs`, add after `Use` (line 38):

```rust
    Trait,        // trait keyword
```

**Step 2: Add keyword recognition**

In `src/zend/lexer/mod.rs`, add after `"use" => TokenType::Use,` (around line 401):

```rust
            "trait" => TokenType::Trait,
```

**Step 3: Add Trait AST node and update Class**

In `src/zend/ast/mod.rs`, add `Trait` variant to `StatementKind` (after the `Interface` variant):

```rust
    Trait {
        name: String,
        properties: Vec<Property>,
        methods: Vec<Method>,
    },
```

Also modify the `Class` variant to add a `traits` field after `is_abstract`:

```rust
    Class {
        name: String,
        parent: Option<String>,
        interfaces: Vec<String>,
        is_abstract: bool,
        traits: Vec<String>,       // Used trait names
        properties: Vec<Property>,
        methods: Vec<Method>,
    },
```

**Step 4: Fix all compilation errors from the Class change**

The `traits` field addition to Class will break every place that constructs or destructures StatementKind::Class. Fix these:

1. In `src/zend/compiler/mod.rs` — the `compile_statement` match arm for Class:
   ```rust
   StatementKind::Class { name, parent, interfaces, is_abstract, traits, properties, methods } => {
       self.compile_class(name, parent.as_deref(), interfaces, *is_abstract, traits, properties, methods)?;
   }
   ```

2. In `src/zend/parser/mod.rs` — every place that constructs StatementKind::Class needs `traits: Vec::new()` or the parsed trait list. There are two places:
   - `parse_class_declaration()` — add `traits: used_traits,` (we'll implement parsing later, use `Vec::new()` for now)
   - `parse_abstract_class_declaration()` — add `traits: used_traits,` (same, `Vec::new()` for now)

3. In `src/zend/compiler/mod.rs` — `collect_variables_from_statement` match arm for Class needs the extra field:
   ```rust
   StatementKind::Class { .. } => {
       // Don't recurse into class definitions
   }
   ```
   This uses `..` so it should already work. Verify.

4. Add a stub match arm for `StatementKind::Trait` in `compile_statement()`:
   ```rust
   StatementKind::Trait { name, properties, methods } => {
       self.compile_trait(name, properties, methods)?;
   }
   ```
   And a stub `compile_trait`:
   ```rust
   fn compile_trait(&mut self, name: &str, properties: &[Property], methods: &[Method]) -> Result<(), CompileError> {
       // TODO: implement in Task 3
       Ok(())
   }
   ```

5. Add stub match arm for `StatementKind::Trait` in `collect_variables_from_statement`:
   ```rust
   StatementKind::Trait { .. } => {
       // Don't recurse into trait definitions
   }
   ```

**Step 5: Verify compilation**

Run: `cargo check`
Expected: Compiles (may have warnings about unused fields)

**Step 6: Run tests**

Run: `./run_tests.sh`
Expected: 60/60 passing

**Step 7: Commit**

```bash
git add src/zend/lexer/token.rs src/zend/lexer/mod.rs src/zend/ast/mod.rs src/zend/compiler/mod.rs src/zend/parser/mod.rs
git commit -m "feat(ast): add Trait token, AST node, and traits field on Class"
```

---

### Task 2: Add is_trait to ClassEntry and update compiler/VM

**Files:**
- Modify: `src/zend/compiler/opcode.rs` (add is_trait field to ClassEntry)
- Modify: `src/zend/compiler/mod.rs` (set is_trait in compile_class, compile_interface, compile_trait)
- Modify: `src/zend/vm/vm.rs` (prevent trait instantiation in NewObject, add is_trait to builtin Exception)

**Step 1: Add is_trait field to ClassEntry**

In `src/zend/compiler/opcode.rs`, add to `ClassEntry` struct after `is_abstract`:

```rust
    pub is_trait: bool,
```

**Step 2: Fix all ClassEntry construction sites**

1. In `src/zend/compiler/mod.rs` `compile_class()` — add `is_trait: false,` to the ClassEntry construction
2. In `src/zend/compiler/mod.rs` `compile_interface()` — add `is_trait: false,` to the ClassEntry construction
3. In `src/zend/vm/vm.rs` `register_builtin_classes()` — add `is_trait: false,` to the Exception ClassEntry

**Step 3: Prevent trait instantiation**

In `src/zend/vm/vm.rs`, in the `NewObject` handler (around line 633), after the `is_abstract` check, add:

```rust
                        if class_entry.is_trait {
                            return Err(RuntimeError::new(
                                format!("Cannot instantiate trait '{}'", class_name),
                                inst.lineno
                            ));
                        }
```

**Step 4: Verify compilation**

Run: `cargo check`
Expected: Compiles

**Step 5: Run tests**

Run: `./run_tests.sh`
Expected: 60/60 passing

**Step 6: Commit**

```bash
git add src/zend/compiler/opcode.rs src/zend/compiler/mod.rs src/zend/vm/vm.rs
git commit -m "feat(compiler): add is_trait flag to ClassEntry"
```

---

### Task 3: Implement trait compilation with method/property flattening

**Files:**
- Modify: `src/zend/compiler/mod.rs` (implement compile_trait, update compile_class to flatten traits)

**Step 1: Implement compile_trait**

Replace the stub `compile_trait` method with a full implementation. A trait compiles exactly like a class but with `is_trait: true`:

```rust
    fn compile_trait(
        &mut self,
        name: &str,
        properties: &[Property],
        methods: &[Method],
    ) -> Result<(), CompileError> {
        let mut compiled_properties = Vec::new();
        let mut compiled_methods = Vec::new();

        // Compile properties (same as compile_class)
        for prop in properties {
            let default_value = if let Some(expr) = &prop.default_value {
                let mut prop_compiler = Compiler::new();
                let _tmp = prop_compiler.compile_expr(expr)?;
                if !prop_compiler.constants.is_empty() {
                    Some(prop_compiler.constants[0].clone())
                } else {
                    None
                }
            } else {
                None
            };

            compiled_properties.push(ClassProperty {
                name: prop.name.clone(),
                visibility: prop.visibility,
                is_static: prop.is_static,
                default_value,
            });
        }

        // Compile methods (same as compile_class)
        for method in methods {
            if method.is_abstract {
                continue;
            }

            let mut method_compiler = Compiler::new();
            for stmt in &method.body {
                method_compiler.compile_statement(stmt)?;
            }
            method_compiler.emit(Instruction::new(Opcode::Return));
            self.closures.append(&mut method_compiler.closures);

            compiled_methods.push(ClassMethod {
                name: method.name.clone(),
                visibility: method.visibility,
                is_static: method.is_static,
                params: method.params.iter().map(|p| p.name.clone()).collect(),
                instructions: method_compiler.instructions,
                constants: method_compiler.constants,
                exception_table: method_compiler.exception_table,
            });
        }

        let class_entry = ClassEntry {
            name: name.to_string(),
            parent: None,
            interfaces: Vec::new(),
            is_abstract: false,
            is_trait: true,
            properties: compiled_properties,
            methods: compiled_methods,
        };

        self.classes.push(class_entry);
        Ok(())
    }
```

**Step 2: Update compile_class signature to accept traits**

Update `compile_class` signature to include traits parameter:

```rust
    fn compile_class(
        &mut self,
        name: &str,
        parent: Option<&str>,
        interfaces: &[String],
        is_abstract: bool,
        traits: &[String],
        properties: &[Property],
        methods: &[Method],
    ) -> Result<(), CompileError> {
```

**Step 3: Add trait flattening logic to compile_class**

After compiling the class's own methods (after the method compilation loop, before ClassEntry construction), add trait flattening:

```rust
        // Flatten trait methods and properties into this class
        for trait_name in traits {
            // Find the trait in already-compiled classes
            let trait_entry = self.classes.iter()
                .find(|c| c.name == *trait_name && c.is_trait)
                .cloned();

            if let Some(trait_entry) = trait_entry {
                // Copy trait methods (only if class doesn't already have them)
                for trait_method in &trait_entry.methods {
                    let already_defined = compiled_methods.iter()
                        .any(|m| m.name == trait_method.name);
                    if !already_defined {
                        compiled_methods.push(trait_method.clone());
                    }
                }

                // Copy trait properties (only if class doesn't already have them)
                for trait_prop in &trait_entry.properties {
                    let already_defined = compiled_properties.iter()
                        .any(|p| p.name == trait_prop.name);
                    if !already_defined {
                        compiled_properties.push(trait_prop.clone());
                    }
                }
            }
            // If trait not found, it may be defined later - skip silently for now
        }
```

**Step 4: Verify compilation**

Run: `cargo check`
Expected: Compiles

**Step 5: Run tests**

Run: `./run_tests.sh`
Expected: 60/60 passing

**Step 6: Commit**

```bash
git add src/zend/compiler/mod.rs
git commit -m "feat(compiler): implement trait compilation and method flattening"
```

---

### Task 4: Implement parser support for trait declarations and use in classes

**Files:**
- Modify: `src/zend/parser/mod.rs`

**Step 1: Add Trait to parse_statement dispatch**

In `parse_statement()`, add before the `_ => self.parse_expression_statement()` arm:

```rust
            TokenType::Trait => self.parse_trait_declaration(),
```

**Step 2: Implement parse_trait_declaration**

Add this method. It's like parse_class_declaration but simpler — no extends, no implements, no abstract:

```rust
    fn parse_trait_declaration(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        self.advance(); // consume 'trait'

        // Parse trait name
        let name = if let TokenType::Identifier(name) = &self.current_token().token_type.clone() {
            let n = name.clone();
            self.advance();
            n
        } else {
            return Err(ParseError::UnexpectedToken {
                expected: "trait name".to_string(),
                found: format!("{:?}", self.current_token().token_type),
                line: self.current_token().line,
                column: self.current_token().column,
            });
        };

        self.consume(&TokenType::OpenBrace, "Expected '{' after trait name")?;

        let mut properties = Vec::new();
        let mut methods = Vec::new();

        // Parse trait body (same as class body but no abstract methods)
        while !self.check(&TokenType::CloseBrace) && !self.is_at_end() {
            // Parse visibility (required)
            let visibility = self.parse_visibility()?;

            // Check for static
            let is_static = if self.check(&TokenType::Static) {
                self.advance();
                true
            } else {
                false
            };

            // Check for optional type declaration before property or function keyword
            if self.check(&TokenType::Function) {
                // Method
                self.advance(); // consume 'function'
                let method_name = if let TokenType::Identifier(name) = &self.current_token().token_type.clone() {
                    let n = name.clone();
                    self.advance();
                    n
                } else {
                    return Err(ParseError::UnexpectedToken {
                        expected: "method name".to_string(),
                        found: format!("{:?}", self.current_token().token_type),
                        line: self.current_token().line,
                        column: self.current_token().column,
                    });
                };

                let params = self.parse_parameter_list()?;
                let return_type = self.parse_optional_return_type()?;

                // Parse method body
                self.consume(&TokenType::OpenBrace, "Expected '{' for method body")?;
                let mut body = Vec::new();
                while !self.check(&TokenType::CloseBrace) && !self.is_at_end() {
                    body.push(self.parse_statement()?);
                }
                self.consume(&TokenType::CloseBrace, "Expected '}' after method body")?;

                methods.push(Method {
                    visibility,
                    is_static,
                    is_abstract: false,
                    name: method_name,
                    params,
                    return_type,
                    body,
                });
            } else {
                // Property: [type] $name [= default];
                let type_decl = self.try_parse_type_declaration();

                if let TokenType::Variable(var_name) = &self.current_token().token_type.clone() {
                    let prop_name = var_name.clone();
                    self.advance();

                    let default_value = if self.check(&TokenType::Assign) {
                        self.advance();
                        Some(self.parse_expression()?)
                    } else {
                        None
                    };

                    self.consume(&TokenType::Semicolon, "Expected ';' after property")?;

                    properties.push(Property {
                        visibility,
                        is_static,
                        name: prop_name,
                        type_decl,
                        default_value,
                    });
                } else {
                    return Err(ParseError::UnexpectedToken {
                        expected: "property or method".to_string(),
                        found: format!("{:?}", self.current_token().token_type),
                        line: self.current_token().line,
                        column: self.current_token().column,
                    });
                }
            }
        }

        self.consume(&TokenType::CloseBrace, "Expected '}' after trait body")?;

        Ok(Statement {
            kind: StatementKind::Trait {
                name,
                properties,
                methods,
            },
            line,
            column,
        })
    }
```

**Step 3: Add trait use parsing in class body**

In both `parse_class_declaration()` and `parse_abstract_class_declaration()`, add trait use parsing. Inside the class body parsing loop, before visibility parsing, check for `use` keyword:

Add a `used_traits` vec at the start of class body parsing:
```rust
        let mut used_traits: Vec<String> = Vec::new();
```

Then in the body loop, before visibility parsing:
```rust
            // Check for trait use statement: use TraitName1, TraitName2;
            if self.check(&TokenType::Use) {
                self.advance(); // consume 'use'
                // Parse comma-separated trait names
                loop {
                    if let TokenType::Identifier(name) = &self.current_token().token_type.clone() {
                        used_traits.push(name.clone());
                        self.advance();
                    } else {
                        return Err(ParseError::UnexpectedToken {
                            expected: "trait name".to_string(),
                            found: format!("{:?}", self.current_token().token_type),
                            line: self.current_token().line,
                            column: self.current_token().column,
                        });
                    }
                    if self.check(&TokenType::Comma) {
                        self.advance();
                    } else {
                        break;
                    }
                }
                self.consume(&TokenType::Semicolon, "Expected ';' after use statement")?;
                continue;
            }
```

Then in the StatementKind::Class construction, replace `traits: Vec::new()` with `traits: used_traits`.

**Step 4: Verify compilation**

Run: `cargo check`
Expected: Compiles

**Step 5: Run tests**

Run: `./run_tests.sh`
Expected: 60/60 passing

**Step 6: Commit**

```bash
git add src/zend/parser/mod.rs
git commit -m "feat(parser): implement trait declaration and use-in-class parsing"
```

---

### Task 5: Create test 61 — basic trait usage

**Files:**
- Create: `tests/fixtures/61_trait_basic.php`
- Modify: `tests/test_config.txt`

**Step 1: Create test file**

```php
<?php
trait Greetable {
    public function greet() {
        echo "Hello";
    }
}

class Person {
    use Greetable;
}

$p = new Person();
$p->greet();
```

Expected output: `Hello`

**Step 2: Add to test config**

Append to `tests/test_config.txt`:

```
# =============================================================================
# Traits (Tests 61-64)
# =============================================================================
# Trait declarations, usage, multiple traits, and property support

61_trait_basic.php:Hello
```

**Step 3: Run test**

Run: `cargo run tests/fixtures/61_trait_basic.php`
Expected: `Hello`

**Step 4: Run all tests**

Run: `./run_tests.sh`
Expected: 61/61 passing

**Step 5: Commit**

```bash
git add tests/fixtures/61_trait_basic.php tests/test_config.txt
git commit -m "test: add basic trait usage test (61)"
```

---

### Task 6: Create test 62 — multiple traits

**Files:**
- Create: `tests/fixtures/62_trait_multiple.php`
- Modify: `tests/test_config.txt`

**Step 1: Create test file**

```php
<?php
trait Sayable {
    public function say() {
        echo "say";
    }
}

trait Walkable {
    public function walk() {
        echo "walk";
    }
}

class Human {
    use Sayable, Walkable;
}

$h = new Human();
$h->say();
$h->walk();
```

Expected output: `saywalk`

**Step 2: Add to test config**

```
62_trait_multiple.php:saywalk
```

**Step 3: Run test and full suite**

Run: `cargo run tests/fixtures/62_trait_multiple.php`
Expected: `saywalk`

Run: `./run_tests.sh`
Expected: 62/62 passing

**Step 4: Commit**

```bash
git add tests/fixtures/62_trait_multiple.php tests/test_config.txt
git commit -m "test: add multiple traits test (62)"
```

---

### Task 7: Create test 63 — class overrides trait method

**Files:**
- Create: `tests/fixtures/63_trait_override.php`
- Modify: `tests/test_config.txt`

**Step 1: Create test file**

```php
<?php
trait DefaultGreet {
    public function greet() {
        echo "default";
    }
}

class Custom {
    use DefaultGreet;

    public function greet() {
        echo "custom";
    }
}

$c = new Custom();
$c->greet();

// Also test trait with inheritance
class Base {
    public function hello() {
        echo "base";
    }
}

trait ExtraHello {
    public function hello() {
        echo "trait";
    }
}

class Child extends Base {
    use ExtraHello;
}

$ch = new Child();
$ch->hello();
```

Expected output: `customtrait`

Note: Class own methods override trait methods, but trait methods override parent methods. This matches PHP semantics.

**Step 2: Add to test config**

```
63_trait_override.php:customtrait
```

**Step 3: Run test and full suite**

Run: `cargo run tests/fixtures/63_trait_override.php`
Expected: `customtrait`

Run: `./run_tests.sh`
Expected: 63/63 passing

**Step 4: Commit**

```bash
git add tests/fixtures/63_trait_override.php tests/test_config.txt
git commit -m "test: add trait method override test (63)"
```

---

### Task 8: Create test 64 — trait with properties

**Files:**
- Create: `tests/fixtures/64_trait_properties.php`
- Modify: `tests/test_config.txt`

**Step 1: Create test file**

```php
<?php
trait HasName {
    public $name;

    public function getName() {
        return $this->name;
    }
}

class User {
    use HasName;

    public function __construct($name) {
        $this->name = $name;
    }
}

$u = new User("Alice");
echo $u->getName();
echo $u->name;
```

Expected output: `AliceAlice`

**Step 2: Add to test config**

```
64_trait_properties.php:AliceAlice
```

**Step 3: Run test and full suite**

Run: `cargo run tests/fixtures/64_trait_properties.php`
Expected: `AliceAlice`

Run: `./run_tests.sh`
Expected: 64/64 passing

**Step 4: Commit**

```bash
git add tests/fixtures/64_trait_properties.php tests/test_config.txt
git commit -m "test: add trait properties test (64)"
```

---

### Task 9: Update documentation

**Files:**
- Modify: `README.md`
- Modify: `CLAUDE.md`

**Step 1: Update README.md**

- Update test count from 60/60 to 64/64
- In "Object-Oriented Programming" section, add: `- ✅ **Traits**: Method and property reuse across classes`
- In test features list, add trait entries
- In Phase 2 roadmap, mark Traits as completed

**Step 2: Update CLAUDE.md**

- In "Fully Implemented" section, add traits mention
- Remove "No traits" from Known Limitations

**Step 3: Commit**

```bash
git add README.md CLAUDE.md
git commit -m "docs: update documentation for traits support"
```
