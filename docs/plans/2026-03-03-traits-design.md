# Traits Design

Date: 2026-03-03

## Overview

Implement PHP traits — reusable method/property sets that get copied into classes at compile time.

## Architecture: Compile-Time Method Flattening

Traits are compiled to ClassEntry with `is_trait: true`. When a class uses traits, the compiler copies trait methods/properties into the class's own method/property lists at compile time. The VM never sees traits at runtime — they're already merged into the using class.

## Token

New token: `Trait`

## AST

```rust
// New StatementKind variant:
Trait {
    name: String,
    properties: Vec<Property>,
    methods: Vec<Method>,
}

// Modified Class variant — add traits field:
Class {
    name: String,
    parent: Option<String>,
    interfaces: Vec<String>,
    is_abstract: bool,
    traits: Vec<String>,          // NEW: used trait names
    properties: Vec<Property>,
    methods: Vec<Method>,
}
```

## Parser

- `trait Foo { ... }` parsed like a class body (methods + properties) but no extends/implements
- Inside class body, `use TraitName1, TraitName2;` parsed as trait usage

## Compiler

- `compile_trait()` compiles like `compile_class()` but sets `is_trait: true`
- ClassEntry gets new field: `is_trait: bool`
- After compiling a class's own methods, iterate used traits:
  - Look up trait ClassEntry from compiled classes
  - Copy methods not already defined by the class
  - Copy properties not already defined by the class
  - Error on collision between two traits (same method name, class doesn't override)

## VM

- Prevent trait instantiation in NewObject handler (check `is_trait`)
- No other changes — method resolution works on the flattened method list

## Test Cases

1. `61_trait_basic.php` — Basic trait with method, class uses it
2. `62_trait_multiple.php` — Class uses two traits
3. `63_trait_override.php` — Class overrides trait method
4. `64_trait_properties.php` — Trait with properties
