pub mod opcode;

pub use opcode::{ClassEntry, ClassMethod, ClassProperty, CompiledScript, FunctionEntry, Instruction, Opcode, Operand, ExceptionTableEntry, CatchTableEntry};

use crate::error::CompileError;
use crate::zend::ast::*;
use crate::zend::types::Zval;
use std::collections::HashMap;

/// Loop context for tracking break/continue jump targets
struct LoopContext {
    continue_target: usize,  // Target position for continue (loop condition or increment)
    break_positions: Vec<usize>,  // Break instruction positions that need patching
    continue_positions: Vec<usize>,  // Continue instruction positions that need patching (for for loops)
}

pub struct Compiler {
    instructions: Vec<Instruction>,
    constants: Vec<Zval>,
    functions: Vec<FunctionEntry>,
    classes: Vec<ClassEntry>,
    closures: Vec<opcode::ClosureData>,  // Compiled closures
    exception_table: Vec<opcode::ExceptionTableEntry>,
    temp_counter: u32,
    current_line: u32,
    loop_stack: Vec<LoopContext>,  // Loop stack for nested loop support
    current_namespace: Option<String>,  // Current namespace context
    use_imports: HashMap<String, String>,  // Short name -> FQN mapping
}

impl Compiler {
    pub fn new() -> Self {
        Compiler {
            instructions: Vec::new(),
            constants: Vec::new(),
            functions: Vec::new(),
            classes: Vec::new(),
            closures: Vec::new(),
            exception_table: Vec::new(),
            temp_counter: 0,
            current_line: 1,
            loop_stack: Vec::new(),
            current_namespace: None,
            use_imports: HashMap::new(),
        }
    }

    pub fn compile(&mut self, program: &Program) -> Result<CompiledScript, CompileError> {
        for stmt in &program.statements {
            self.compile_statement(stmt)?;
        }

        Ok(CompiledScript {
            instructions: self.instructions.clone(),
            constants: self.constants.clone(),
            functions: self.functions.clone(),
            classes: self.classes.clone(),
            closures: self.closures.clone(),
            exception_table: self.exception_table.clone(),
        })
    }

    /// Resolve a class/function name using namespace context and use imports.
    /// If the name starts with \, it's absolute. Otherwise:
    /// 1. Check use imports for the short name
    /// 2. Prepend current namespace
    fn resolve_name(&self, name: &str) -> String {
        // Absolute name (starts with \)
        if name.starts_with('\\') {
            return name[1..].to_string();
        }

        // Check use imports (match first segment)
        let first_segment = name.split('\\').next().unwrap_or(name);
        if let Some(fqn) = self.use_imports.get(first_segment) {
            if name.contains('\\') {
                // e.g., name = "User\Sub" and import maps "User" -> "App\Models\User"
                let rest = &name[first_segment.len()..];
                return format!("{}{}", fqn, rest);
            }
            return fqn.clone();
        }

        // Prepend current namespace
        if let Some(ref ns) = self.current_namespace {
            format!("{}\\{}", ns, name)
        } else {
            name.to_string()
        }
    }

    fn compile_statement(&mut self, stmt: &Statement) -> Result<(), CompileError> {
        self.current_line = stmt.line;

        match &stmt.kind {
            StatementKind::Expression(expr) => {
                self.compile_expr(expr)?;
            }
            StatementKind::Echo(exprs) => {
                for expr in exprs {
                    let tmp = self.compile_expr(expr)?;
                    self.emit(
                        Instruction::new(Opcode::Echo).with_operand1(Operand::Tmp(tmp)),
                    );
                }
            }
            StatementKind::If {
                condition,
                then_block,
                elseif_blocks,
                else_block,
            } => {
                self.compile_if(condition, then_block, elseif_blocks, else_block)?;
            }
            StatementKind::While { condition, body } => {
                self.compile_while(condition, body)?;
            }
            StatementKind::For {
                init,
                condition,
                increment,
                body,
            } => {
                self.compile_for(init, condition, increment, body)?;
            }
            StatementKind::Function { name, params, return_type: _, body } => {
                // For now, we store type information in AST but don't use it during compilation
                // Runtime type checking will be implemented in the VM
                self.compile_function(name, params, body)?;
            }
            StatementKind::Return(value) => {
                if let Some(expr) = value {
                    let tmp = self.compile_expr(expr)?;
                    self.emit(
                        Instruction::new(Opcode::Return).with_operand1(Operand::Tmp(tmp)),
                    );
                } else {
                    self.emit(Instruction::new(Opcode::Return));
                }
            }
            StatementKind::Foreach { array, key, value, body } => {
                self.compile_foreach(array, key.as_deref(), value, body)?;
            }
            StatementKind::Class { name, parent, interfaces, is_abstract, traits, properties, methods } => {
                self.compile_class(name, parent.as_deref(), interfaces, *is_abstract, traits, properties, methods)?;
            }
            StatementKind::Interface { name, extends, methods } => {
                self.compile_interface(name, extends, methods)?;
            }
            StatementKind::Break => {
                if self.loop_stack.is_empty() {
                    return Err(CompileError::InvalidBreak);
                }
                // Record break instruction position, will need to patch jump target later
                let break_pos = self.instructions.len();
                self.emit(
                    Instruction::new(Opcode::Break)
                        .with_operand1(Operand::JumpTarget(0))  // Placeholder, will patch later
                );
                // Add break position to current loop's break_positions
                if let Some(loop_ctx) = self.loop_stack.last_mut() {
                    loop_ctx.break_positions.push(break_pos);
                }
            }
            StatementKind::Continue => {
                if self.loop_stack.is_empty() {
                    return Err(CompileError::InvalidContinue);
                }
                // Record continue instruction position, may need to patch later
                let continue_pos = self.instructions.len();
                self.emit(
                    Instruction::new(Opcode::Continue)
                        .with_operand1(Operand::JumpTarget(0))  // Placeholder
                );
                // Add continue position to current loop's continue_positions
                if let Some(loop_ctx) = self.loop_stack.last_mut() {
                    loop_ctx.continue_positions.push(continue_pos);
                }
            }
            StatementKind::TryCatch { try_block, catches, finally_block } => {
                self.compile_try_catch(try_block, catches, finally_block)?;
            }
            StatementKind::Throw(expr) => {
                let tmp = self.compile_expr(expr)?;
                self.emit(
                    Instruction::new(Opcode::Throw)
                        .with_operand1(Operand::Tmp(tmp)),
                );
            }
            StatementKind::Trait { name, properties, methods } => {
                self.compile_trait(name, properties, methods)?;
            }
            StatementKind::NamespaceDecl { name } => {
                self.current_namespace = Some(name.clone());
            }
            StatementKind::UseImport { fqn, alias } => {
                // Extract short name from FQN: "App\Models\User" -> "User"
                let short_name = alias.clone().unwrap_or_else(|| {
                    fqn.split('\\').last().unwrap_or(fqn).to_string()
                });
                self.use_imports.insert(short_name, fqn.clone());
            }
        }
        Ok(())
    }

    fn compile_if(
        &mut self,
        condition: &Expr,
        then_block: &[Statement],
        _elseif_blocks: &[(Expr, Vec<Statement>)],
        else_block: &Option<Vec<Statement>>,
    ) -> Result<(), CompileError> {
        let cond_tmp = self.compile_expr(condition)?;

        // JmpZ jumps to else/elseif or end
        let jmpz_idx = self.instructions.len();
        self.emit(
            Instruction::new(Opcode::JmpZ)
                .with_operand1(Operand::Tmp(cond_tmp))
                .with_operand2(Operand::JumpTarget(0)), // Placeholder
        );

        // Compile then block
        for stmt in then_block {
            self.compile_statement(stmt)?;
        }

        // Skip else block
        let jmp_end_idx = self.instructions.len();
        self.emit(Instruction::new(Opcode::Jmp).with_operand1(Operand::JumpTarget(0)));

        // Update JmpZ target
        let else_start = self.instructions.len();
        if let Some(Operand::JumpTarget(_)) = &mut self.instructions[jmpz_idx].operand2 {
            self.instructions[jmpz_idx].operand2 = Some(Operand::JumpTarget(else_start));
        }

        // Compile elseif and else blocks (simplified, multiple elseifs not fully supported yet)
        if let Some(else_stmts) = else_block {
            for stmt in else_stmts {
                self.compile_statement(stmt)?;
            }
        }

        // Update jump-to-end target
        let end_idx = self.instructions.len();
        if let Some(Operand::JumpTarget(_)) = &mut self.instructions[jmp_end_idx].operand1 {
            self.instructions[jmp_end_idx].operand1 = Some(Operand::JumpTarget(end_idx));
        }

        Ok(())
    }

    fn compile_while(
        &mut self,
        condition: &Expr,
        body: &[Statement],
    ) -> Result<(), CompileError> {
        let loop_start = self.instructions.len();

        // Push loop context
        self.loop_stack.push(LoopContext {
            continue_target: loop_start,  // continue jumps back to loop start
            break_positions: Vec::new(),
            continue_positions: Vec::new(),
        });

        let cond_tmp = self.compile_expr(condition)?;

        let jmpz_idx = self.instructions.len();
        self.emit(
            Instruction::new(Opcode::JmpZ)
                .with_operand1(Operand::Tmp(cond_tmp))
                .with_operand2(Operand::JumpTarget(0)), // Placeholder
        );

        for stmt in body {
            self.compile_statement(stmt)?;
        }

        // Jump back to loop start
        self.emit(Instruction::new(Opcode::Jmp).with_operand1(Operand::JumpTarget(loop_start)));

        // Update JmpZ target
        let loop_end = self.instructions.len();
        if let Some(Operand::JumpTarget(_)) = &mut self.instructions[jmpz_idx].operand2 {
            self.instructions[jmpz_idx].operand2 = Some(Operand::JumpTarget(loop_end));
        }

        // Pop loop context, patch all break and continue instructions
        if let Some(loop_ctx) = self.loop_stack.pop() {
            // Patch break instructions
            for break_pos in loop_ctx.break_positions {
                if let Some(Operand::JumpTarget(_)) = &mut self.instructions[break_pos].operand1 {
                    self.instructions[break_pos].operand1 = Some(Operand::JumpTarget(loop_end));
                }
            }
            // Patch continue instructions
            for continue_pos in loop_ctx.continue_positions {
                if let Some(Operand::JumpTarget(_)) = &mut self.instructions[continue_pos].operand1 {
                    self.instructions[continue_pos].operand1 = Some(Operand::JumpTarget(loop_start));
                }
            }
        }

        Ok(())
    }

    fn compile_for(
        &mut self,
        init: &Option<Box<Expr>>,
        condition: &Option<Box<Expr>>,
        increment: &Option<Box<Expr>>,
        body: &[Statement],
    ) -> Result<(), CompileError> {
        // Initialization
        if let Some(init_expr) = init {
            self.compile_expr(init_expr)?;
        }

        let loop_start = self.instructions.len();

        // Condition
        let cond_tmp = if let Some(cond_expr) = condition {
            self.compile_expr(cond_expr)?
        } else {
            let tmp = self.alloc_temp();
            let const_idx = self.add_constant(Zval::new_bool(true));
            self.emit(
                Instruction::new(Opcode::ConstBool)
                    .with_operand1(Operand::Const(const_idx))
                    .with_result(tmp),
            );
            tmp
        };

        let jmpz_idx = self.instructions.len();
        self.emit(
            Instruction::new(Opcode::JmpZ)
                .with_operand1(Operand::Tmp(cond_tmp))
                .with_operand2(Operand::JumpTarget(0)),
        );

        // Push loop context(continue_target will be updated later)
        self.loop_stack.push(LoopContext {
            continue_target: 0,  // Placeholder, will update later
            break_positions: Vec::new(),
            continue_positions: Vec::new(),
        });

        // Loop body
        for stmt in body {
            self.compile_statement(stmt)?;
        }

        // Increment part (continue should jump here)
        let increment_pos = self.instructions.len();

        if let Some(inc_expr) = increment {
            self.compile_expr(inc_expr)?;
        }

        // Jump back to loop start
        self.emit(Instruction::new(Opcode::Jmp).with_operand1(Operand::JumpTarget(loop_start)));

        // Update JmpZ target
        let loop_end = self.instructions.len();
        if let Some(Operand::JumpTarget(_)) = &mut self.instructions[jmpz_idx].operand2 {
            self.instructions[jmpz_idx].operand2 = Some(Operand::JumpTarget(loop_end));
        }

        // Pop loop context, patch break and continue instructions
        if let Some(loop_ctx) = self.loop_stack.pop() {
            // Patch break instructions
            for break_pos in loop_ctx.break_positions {
                if let Some(Operand::JumpTarget(_)) = &mut self.instructions[break_pos].operand1 {
                    self.instructions[break_pos].operand1 = Some(Operand::JumpTarget(loop_end));
                }
            }

            // Patch continue instructions - jump to increment position
            for continue_pos in loop_ctx.continue_positions {
                if let Some(Operand::JumpTarget(_)) = &mut self.instructions[continue_pos].operand1 {
                    self.instructions[continue_pos].operand1 = Some(Operand::JumpTarget(increment_pos));
                }
            }
        }

        Ok(())
    }

    fn compile_foreach(
        &mut self,
        array: &Expr,
        key: Option<&str>,
        value: &str,
        body: &[Statement],
    ) -> Result<(), CompileError> {
        // Compile the array expression
        let array_tmp = self.compile_expr(array)?;

        // Use a real variable for index tracking (not temp)
        let index_var_name = format!("__foreach_idx_{}", self.temp_counter);

        // Initialize index to 0
        let zero_tmp = self.alloc_temp();
        let zero_idx = self.add_constant(Zval::new_long(0));
        self.emit(
            Instruction::new(Opcode::ConstLong)
                .with_operand1(Operand::Const(zero_idx))
                .with_result(zero_tmp),
        );
        self.emit(
            Instruction::new(Opcode::StoreVar)
                .with_operand1(Operand::Var(index_var_name.clone()))
                .with_operand2(Operand::Tmp(zero_tmp)),
        );

        let loop_start = self.instructions.len();

        // Push loop context
        self.loop_stack.push(LoopContext {
            continue_target: 0,  // Will update to increment position later
            break_positions: Vec::new(),
            continue_positions: Vec::new(),
        });

        // Load current index
        let index_tmp = self.alloc_temp();
        self.emit(
            Instruction::new(Opcode::LoadVar)
                .with_operand1(Operand::Var(index_var_name.clone()))
                .with_result(index_tmp),
        );

        // Fetch current element: $array[$index]
        let element_tmp = self.alloc_temp();
        self.emit(
            Instruction::new(Opcode::ArrayFetch)
                .with_operand1(Operand::Tmp(array_tmp))
                .with_operand2(Operand::Tmp(index_tmp))
                .with_result(element_tmp),
        );

        // Check if element is null (end of array)
        let null_tmp = self.alloc_temp();
        let null_idx = self.add_constant(Zval::new_null());
        self.emit(
            Instruction::new(Opcode::ConstNull)
                .with_operand1(Operand::Const(null_idx))
                .with_result(null_tmp),
        );

        let is_null_tmp = self.alloc_temp();
        self.emit(
            Instruction::new(Opcode::IsIdentical)
                .with_operand1(Operand::Tmp(element_tmp))
                .with_operand2(Operand::Tmp(null_tmp))
                .with_result(is_null_tmp),
        );

        // If element is null, exit loop
        let jmpnz_idx = self.instructions.len();
        self.emit(
            Instruction::new(Opcode::JmpNZ)
                .with_operand1(Operand::Tmp(is_null_tmp))
                .with_operand2(Operand::JumpTarget(0)), // placeholder
        );

        // Store element in value variable
        self.emit(
            Instruction::new(Opcode::StoreVar)
                .with_operand1(Operand::Var(value.to_string()))
                .with_operand2(Operand::Tmp(element_tmp)),
        );

        // Store key if specified
        if let Some(key_name) = key {
            self.emit(
                Instruction::new(Opcode::StoreVar)
                    .with_operand1(Operand::Var(key_name.to_string()))
                    .with_operand2(Operand::Tmp(index_tmp)),
            );
        }

        // Execute loop body
        for stmt in body {
            self.compile_statement(stmt)?;
        }

        // Increment index: index = index + 1 (continue should jump here)
        let increment_pos = self.instructions.len();

        let current_index_tmp = self.alloc_temp();
        self.emit(
            Instruction::new(Opcode::LoadVar)
                .with_operand1(Operand::Var(index_var_name.clone()))
                .with_result(current_index_tmp),
        );

        let one_tmp = self.alloc_temp();
        let one_idx = self.add_constant(Zval::new_long(1));
        self.emit(
            Instruction::new(Opcode::ConstLong)
                .with_operand1(Operand::Const(one_idx))
                .with_result(one_tmp),
        );

        let new_index_tmp = self.alloc_temp();
        self.emit(
            Instruction::new(Opcode::Add)
                .with_operand1(Operand::Tmp(current_index_tmp))
                .with_operand2(Operand::Tmp(one_tmp))
                .with_result(new_index_tmp),
        );

        self.emit(
            Instruction::new(Opcode::StoreVar)
                .with_operand1(Operand::Var(index_var_name.clone()))
                .with_operand2(Operand::Tmp(new_index_tmp)),
        );

        // Jump back to loop start
        self.emit(
            Instruction::new(Opcode::Jmp)
                .with_operand1(Operand::JumpTarget(loop_start)),
        );

        // Update JmpNZ target to exit
        let loop_end = self.instructions.len();
        if let Some(Operand::JumpTarget(_)) = &mut self.instructions[jmpnz_idx].operand2 {
            self.instructions[jmpnz_idx].operand2 = Some(Operand::JumpTarget(loop_end));
        }

        // Pop loop context, patch break and continue instructions
        if let Some(loop_ctx) = self.loop_stack.pop() {
            // Patch break instructions
            for break_pos in loop_ctx.break_positions {
                if let Some(Operand::JumpTarget(_)) = &mut self.instructions[break_pos].operand1 {
                    self.instructions[break_pos].operand1 = Some(Operand::JumpTarget(loop_end));
                }
            }

            // Patch continue instructions - jump to increment position
            for continue_pos in loop_ctx.continue_positions {
                if let Some(Operand::JumpTarget(_)) = &mut self.instructions[continue_pos].operand1 {
                    self.instructions[continue_pos].operand1 = Some(Operand::JumpTarget(increment_pos));
                }
            }
        }

        Ok(())
    }

    fn compile_function(
        &mut self,
        name: &str,
        params: &[Parameter],
        body: &[Statement],
    ) -> Result<(), CompileError> {
        let resolved_name = self.resolve_name(name);

        let mut func_compiler = Compiler::new();

        for stmt in body {
            func_compiler.compile_statement(stmt)?;
        }

        // If function has no explicit return, add a return null
        func_compiler.emit(Instruction::new(Opcode::Return));

        // Transfer closures from function compiler to parent compiler
        self.closures.append(&mut func_compiler.closures);

        let func_entry = FunctionEntry {
            name: resolved_name,
            params: params.iter().map(|p| p.name.clone()).collect(),
            instructions: func_compiler.instructions,
            constants: func_compiler.constants,
            exception_table: func_compiler.exception_table,
        };

        self.functions.push(func_entry);
        Ok(())
    }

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
        let resolved_name = self.resolve_name(name);
        let resolved_parent = parent.map(|p| self.resolve_name(p));

        let mut compiled_properties = Vec::new();
        let mut compiled_methods = Vec::new();

        // Compile properties with default values
        for prop in properties {
            let default_value = if let Some(expr) = &prop.default_value {
                // Create a mini compiler for constant expressions
                let mut prop_compiler = Compiler::new();
                let _tmp = prop_compiler.compile_expr(expr)?;
                // Extract the constant if it's a literal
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

        // Compile methods
        for method in methods {
            // Skip abstract methods (they have no body)
            if method.is_abstract {
                continue;
            }

            let mut method_compiler = Compiler::new();

            for stmt in &method.body {
                method_compiler.compile_statement(stmt)?;
            }

            // Add implicit return if no explicit return
            method_compiler.emit(Instruction::new(Opcode::Return));

            // Transfer closures from method compiler to parent compiler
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
        }

        let class_entry = ClassEntry {
            name: resolved_name,
            parent: resolved_parent,
            interfaces: interfaces.to_vec(),
            is_abstract,
            is_trait: false,
            properties: compiled_properties,
            methods: compiled_methods,
        };

        self.classes.push(class_entry);
        Ok(())
    }

    fn compile_interface(
        &mut self,
        name: &str,
        extends: &[String],
        _methods: &[InterfaceMethod],
    ) -> Result<(), CompileError> {
        let resolved_name = self.resolve_name(name);

        // Interfaces are compiled as abstract classes with all methods abstract
        // For now, we store interface information in the class table
        let class_entry = ClassEntry {
            name: resolved_name,
            parent: None,
            interfaces: extends.to_vec(), // Store parent interfaces in interfaces field
            is_abstract: true,
            is_trait: false,
            properties: Vec::new(),
            methods: Vec::new(), // Interface methods have no implementation
        };

        self.classes.push(class_entry);
        Ok(())
    }

    fn compile_trait(
        &mut self,
        name: &str,
        properties: &[Property],
        methods: &[Method],
    ) -> Result<(), CompileError> {
        let resolved_name = self.resolve_name(name);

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
            name: resolved_name,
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

    fn compile_try_catch(
        &mut self,
        try_block: &[Statement],
        catches: &[crate::zend::ast::CatchClause],
        finally_block: &Option<Vec<Statement>>,
    ) -> Result<(), CompileError> {
        let try_start = self.instructions.len();

        // Compile try block
        for stmt in try_block {
            self.compile_statement(stmt)?;
        }

        // Emit jump to skip catch/finally on normal path
        let jmp_after_try = self.instructions.len();
        self.emit(Instruction::new(Opcode::Jmp).with_operand1(Operand::JumpTarget(0))); // placeholder

        let try_end = self.instructions.len();

        // Compile catch blocks
        let mut catch_entries = Vec::new();
        let mut jmp_to_end_positions = vec![jmp_after_try]; // All jumps that need patching to end

        for catch_clause in catches {
            let catch_start = self.instructions.len();

            // EnterCatch: stores exception into the catch variable
            self.emit(
                Instruction::new(Opcode::EnterCatch)
                    .with_operand1(Operand::Var(catch_clause.variable.clone())),
            );

            // Compile catch body
            for stmt in &catch_clause.body {
                self.compile_statement(stmt)?;
            }

            // Jump to end (past finally if exists)
            let jmp_pos = self.instructions.len();
            self.emit(Instruction::new(Opcode::Jmp).with_operand1(Operand::JumpTarget(0))); // placeholder
            jmp_to_end_positions.push(jmp_pos);

            catch_entries.push(opcode::CatchTableEntry {
                class_names: catch_clause.types.clone(),
                catch_start,
                variable: catch_clause.variable.clone(),
            });
        }

        // Compile finally block if present
        let finally_start;
        let finally_end;

        if let Some(finally_stmts) = finally_block {
            finally_start = Some(self.instructions.len());
            self.emit(Instruction::new(Opcode::EnterFinally));

            for stmt in finally_stmts {
                self.compile_statement(stmt)?;
            }

            self.emit(Instruction::new(Opcode::LeaveFinally));
            finally_end = Some(self.instructions.len());
        } else {
            finally_start = None;
            finally_end = None;
        }

        // Patch all jumps to end
        let end_pos = self.instructions.len();
        for jmp_pos in jmp_to_end_positions {
            // If there's a finally block, jump to finally first; otherwise jump to end
            let target = finally_start.unwrap_or(end_pos);
            if let Some(Operand::JumpTarget(_)) = &mut self.instructions[jmp_pos].operand1 {
                self.instructions[jmp_pos].operand1 = Some(Operand::JumpTarget(target));
            }
        }

        // Add exception table entry
        self.exception_table.push(opcode::ExceptionTableEntry {
            try_start,
            try_end,
            catch_entries,
            finally_start,
            finally_end,
        });

        Ok(())
    }

    fn compile_expr(&mut self, expr: &Expr) -> Result<u32, CompileError> {
        self.current_line = expr.line;

        match &expr.kind {
            ExprKind::Literal(lit) => {
                let const_idx = self.add_constant(self.literal_to_zval(lit));
                let tmp = self.alloc_temp();
                let opcode = match lit {
                    Literal::Null => Opcode::ConstNull,
                    Literal::Bool(_) => Opcode::ConstBool,
                    Literal::Long(_) => Opcode::ConstLong,
                    Literal::Double(_) => Opcode::ConstDouble,
                    Literal::String(_) => Opcode::ConstString,
                };
                self.emit(
                    Instruction::new(opcode)
                        .with_operand1(Operand::Const(const_idx))
                        .with_result(tmp),
                );
                Ok(tmp)
            }
            ExprKind::Variable(name) => {
                let tmp = self.alloc_temp();
                self.emit(
                    Instruction::new(Opcode::LoadVar)
                        .with_operand1(Operand::Var(name.clone()))
                        .with_result(tmp),
                );
                Ok(tmp)
            }
            ExprKind::Binary { left, op, right } => {
                let left_tmp = self.compile_expr(left)?;
                let right_tmp = self.compile_expr(right)?;
                let result_tmp = self.alloc_temp();

                let opcode = match op {
                    BinaryOp::Add => Opcode::Add,
                    BinaryOp::Sub => Opcode::Sub,
                    BinaryOp::Mul => Opcode::Mul,
                    BinaryOp::Div => Opcode::Div,
                    BinaryOp::Mod => Opcode::Mod,
                    BinaryOp::Eq => Opcode::IsEqual,
                    BinaryOp::NotEq => Opcode::IsNotEqual,
                    BinaryOp::Identical => Opcode::IsIdentical,
                    BinaryOp::NotIdentical => Opcode::IsNotIdentical,
                    BinaryOp::Lt => Opcode::IsLess,
                    BinaryOp::Gt => Opcode::IsGreater,
                    BinaryOp::Le => Opcode::IsLessOrEqual,
                    BinaryOp::Ge => Opcode::IsGreaterOrEqual,
                    BinaryOp::And => Opcode::BoolAnd,
                    BinaryOp::Or => Opcode::BoolOr,
                    BinaryOp::Concat => Opcode::Concat,
                };

                self.emit(
                    Instruction::new(opcode)
                        .with_operand1(Operand::Tmp(left_tmp))
                        .with_operand2(Operand::Tmp(right_tmp))
                        .with_result(result_tmp),
                );

                Ok(result_tmp)
            }
            ExprKind::Unary { op, operand } => {
                let operand_tmp = self.compile_expr(operand)?;
                let result_tmp = self.alloc_temp();

                let opcode = match op {
                    UnaryOp::Not => Opcode::BoolNot,
                    UnaryOp::Minus => {
                        // -x compiles to 0 - x
                        let zero_tmp = self.alloc_temp();
                        let const_idx = self.add_constant(Zval::new_long(0));
                        self.emit(
                            Instruction::new(Opcode::ConstLong)
                                .with_operand1(Operand::Const(const_idx))
                                .with_result(zero_tmp),
                        );
                        self.emit(
                            Instruction::new(Opcode::Sub)
                                .with_operand1(Operand::Tmp(zero_tmp))
                                .with_operand2(Operand::Tmp(operand_tmp))
                                .with_result(result_tmp),
                        );
                        return Ok(result_tmp);
                    }
                    UnaryOp::Plus => return Ok(operand_tmp), // +x is just x
                };

                self.emit(
                    Instruction::new(opcode)
                        .with_operand1(Operand::Tmp(operand_tmp))
                        .with_result(result_tmp),
                );

                Ok(result_tmp)
            }
            ExprKind::Assign { target, value } => {
                let value_tmp = self.compile_expr(value)?;

                match &target.kind {
                    ExprKind::Variable(var_name) => {
                        self.emit(
                            Instruction::new(Opcode::StoreVar)
                                .with_operand1(Operand::Var(var_name.clone()))
                                .with_operand2(Operand::Tmp(value_tmp)),
                        );
                        Ok(value_tmp)
                    }
                    ExprKind::ArrayAccess { array, index } => {
                        // Array element assignment: $arr[index] = value
                        let array_tmp = self.compile_expr(array)?;
                        let index_tmp = self.compile_expr(index)?;

                        // ArrayStore: array_tmp[index_tmp] = value_tmp
                        // Use result to store array_tmp
                        self.emit(
                            Instruction::new(Opcode::ArrayStore)
                                .with_operand1(Operand::Tmp(index_tmp))
                                .with_operand2(Operand::Tmp(value_tmp))
                                .with_result(array_tmp),
                        );
                        Ok(value_tmp)
                    }
                    ExprKind::PropertyAccess { object, property } => {
                        // Object property assignment: $obj->property = value
                        let object_tmp = self.compile_expr(object)?;
                        let property_idx = self.add_constant(Zval::new_string(property.clone()));

                        // StoreProperty: object_tmp->property = value_tmp
                        self.emit(
                            Instruction::new(Opcode::StoreProperty)
                                .with_operand1(Operand::Tmp(object_tmp))
                                .with_operand2(Operand::Const(property_idx))
                                .with_result(value_tmp),
                        );
                        Ok(value_tmp)
                    }
                    _ => Err(CompileError::UndefinedVariable(
                        "Invalid assignment target".to_string(),
                    ))
                }
            }
            ExprKind::Call { callee, args } => {
                // Resolve function name with namespace
                let resolved_callee = self.resolve_name(callee);

                // Initialize function call
                self.emit(
                    Instruction::new(Opcode::InitFcall).with_operand1(Operand::Var(resolved_callee)),
                );

                // Pass arguments
                for arg in args {
                    let arg_tmp = self.compile_expr(arg)?;
                    self.emit(Instruction::new(Opcode::SendVal).with_operand1(Operand::Tmp(arg_tmp)));
                }

                // Execute call
                let result_tmp = self.alloc_temp();
                self.emit(Instruction::new(Opcode::DoFcall).with_result(result_tmp));

                Ok(result_tmp)
            }
            ExprKind::Ternary {
                condition,
                then_expr,
                else_expr,
            } => {
                let cond_tmp = self.compile_expr(condition)?;
                let result_tmp = self.alloc_temp();

                let jmpz_idx = self.instructions.len();
                self.emit(
                    Instruction::new(Opcode::JmpZ)
                        .with_operand1(Operand::Tmp(cond_tmp))
                        .with_operand2(Operand::JumpTarget(0)),
                );

                // Then branch
                let then_tmp = self.compile_expr(then_expr)?;
                self.emit(
                    Instruction::new(Opcode::StoreVar)
                        .with_operand1(Operand::Tmp(result_tmp))
                        .with_operand2(Operand::Tmp(then_tmp)),
                );

                let jmp_end_idx = self.instructions.len();
                self.emit(Instruction::new(Opcode::Jmp).with_operand1(Operand::JumpTarget(0)));

                // Else branch
                let else_start = self.instructions.len();
                if let Some(Operand::JumpTarget(_)) = &mut self.instructions[jmpz_idx].operand2 {
                    self.instructions[jmpz_idx].operand2 = Some(Operand::JumpTarget(else_start));
                }

                let else_tmp = self.compile_expr(else_expr)?;
                self.emit(
                    Instruction::new(Opcode::StoreVar)
                        .with_operand1(Operand::Tmp(result_tmp))
                        .with_operand2(Operand::Tmp(else_tmp)),
                );

                let end_idx = self.instructions.len();
                if let Some(Operand::JumpTarget(_)) = &mut self.instructions[jmp_end_idx].operand1 {
                    self.instructions[jmp_end_idx].operand1 = Some(Operand::JumpTarget(end_idx));
                }

                Ok(result_tmp)
            }
            ExprKind::ArrayLiteral { elements } => {
                // Create empty array
                let array_tmp = self.alloc_temp();
                self.emit(Instruction::new(Opcode::InitArray).with_result(array_tmp));

                // Add elements
                for element in elements {
                    match element {
                        crate::zend::ast::ArrayElement::Value(value_expr) => {
                            let value_tmp = self.compile_expr(value_expr)?;
                            self.emit(
                                Instruction::new(Opcode::AddArrayElement)
                                    .with_operand1(Operand::Tmp(array_tmp))
                                    .with_operand2(Operand::Tmp(value_tmp)),
                            );
                        }
                        crate::zend::ast::ArrayElement::KeyValue { key, value } => {
                            let key_tmp = self.compile_expr(key)?;
                            let value_tmp = self.compile_expr(value)?;
                            // Use three operands: array, key, value
                            // Since Instruction only has two operands, we need to use result to store array
                            self.emit(
                                Instruction::new(Opcode::AddArrayKeyValue)
                                    .with_operand1(Operand::Tmp(key_tmp))
                                    .with_operand2(Operand::Tmp(value_tmp))
                                    .with_result(array_tmp),
                            );
                        }
                    }
                }

                Ok(array_tmp)
            }
            ExprKind::ArrayAccess { array, index } => {
                let array_tmp = self.compile_expr(array)?;
                let index_tmp = self.compile_expr(index)?;
                let result_tmp = self.alloc_temp();

                self.emit(
                    Instruction::new(Opcode::ArrayFetch)
                        .with_operand1(Operand::Tmp(array_tmp))
                        .with_operand2(Operand::Tmp(index_tmp))
                        .with_result(result_tmp),
                );

                Ok(result_tmp)
            }
            ExprKind::New { class_name, args } => {
                // Resolve class name with namespace
                let resolved_class = self.resolve_name(class_name);

                // Create new object first
                let result_tmp = self.alloc_temp();
                let class_name_idx = self.add_constant(Zval::new_string(resolved_class));

                self.emit(
                    Instruction::new(Opcode::NewObject)
                        .with_operand1(Operand::Const(class_name_idx))
                        .with_result(result_tmp),
                );

                // If there are constructor arguments, call __construct
                if !args.is_empty() {
                    // Initialize constructor call first
                    let constructor_name_idx = self.add_constant(Zval::new_string("__construct".to_string()));

                    self.emit(
                        Instruction::new(Opcode::InitMethod)
                            .with_operand1(Operand::Tmp(result_tmp))
                            .with_operand2(Operand::Const(constructor_name_idx)),
                    );

                    // Then send arguments
                    for arg in args {
                        let arg_tmp = self.compile_expr(arg)?;
                        self.emit(
                            Instruction::new(Opcode::SendVal).with_operand1(Operand::Tmp(arg_tmp)),
                        );
                    }

                    // Execute constructor (ignore return value)
                    let _ignored_tmp = self.alloc_temp();
                    self.emit(
                        Instruction::new(Opcode::DoMethodCall)
                            .with_operand1(Operand::Literal(args.len() as i64))
                            .with_result(_ignored_tmp),
                    );
                }

                Ok(result_tmp)
            }
            ExprKind::PropertyAccess { object, property } => {
                let object_tmp = self.compile_expr(object)?;
                let result_tmp = self.alloc_temp();
                let property_idx = self.add_constant(Zval::new_string(property.clone()));

                self.emit(
                    Instruction::new(Opcode::FetchProperty)
                        .with_operand1(Operand::Tmp(object_tmp))
                        .with_operand2(Operand::Const(property_idx))
                        .with_result(result_tmp),
                );

                Ok(result_tmp)
            }
            ExprKind::MethodCall { object, method, args } => {
                let object_tmp = self.compile_expr(object)?;

                // Initialize method call first
                let method_idx = self.add_constant(Zval::new_string(method.clone()));

                self.emit(
                    Instruction::new(Opcode::InitMethod)
                        .with_operand1(Operand::Tmp(object_tmp))
                        .with_operand2(Operand::Const(method_idx)),
                );

                // Then send arguments
                for arg in args {
                    let arg_tmp = self.compile_expr(arg)?;
                    self.emit(
                        Instruction::new(Opcode::SendVal).with_operand1(Operand::Tmp(arg_tmp)),
                    );
                }

                // Execute method call
                let result_tmp = self.alloc_temp();
                self.emit(
                    Instruction::new(Opcode::DoMethodCall)
                        .with_operand1(Operand::Literal(args.len() as i64))
                        .with_result(result_tmp),
                );

                Ok(result_tmp)
            }
            ExprKind::StaticPropertyAccess { class_name, property } => {
                // Static property access: ClassName::$property or self::$property
                // Don't resolve "self" or "parent" - they're special keywords
                let resolved_class = if class_name == "self" || class_name == "parent" {
                    class_name.clone()
                } else {
                    self.resolve_name(class_name)
                };
                let class_idx = self.add_constant(Zval::new_string(resolved_class));
                let property_idx = self.add_constant(Zval::new_string(property.clone()));
                let result_tmp = self.alloc_temp();

                self.emit(
                    Instruction::new(Opcode::FetchStaticProperty)
                        .with_operand1(Operand::Const(class_idx))
                        .with_operand2(Operand::Const(property_idx))
                        .with_result(result_tmp),
                );

                Ok(result_tmp)
            }
            ExprKind::StaticMethodCall { class_name, method, args } => {
                // Static method call: ClassName::method() or self::method()
                // Don't resolve "self" or "parent" - they're special keywords
                let resolved_class = if class_name == "self" || class_name == "parent" {
                    class_name.clone()
                } else {
                    self.resolve_name(class_name)
                };
                let class_idx = self.add_constant(Zval::new_string(resolved_class));
                let method_idx = self.add_constant(Zval::new_string(method.clone()));

                // Initialize static method call
                self.emit(
                    Instruction::new(Opcode::InitStaticMethod)
                        .with_operand1(Operand::Const(class_idx))
                        .with_operand2(Operand::Const(method_idx)),
                );

                // Send arguments
                for arg in args {
                    let arg_tmp = self.compile_expr(arg)?;
                    self.emit(
                        Instruction::new(Opcode::SendVal).with_operand1(Operand::Tmp(arg_tmp)),
                    );
                }

                // Execute static method call
                let result_tmp = self.alloc_temp();
                self.emit(
                    Instruction::new(Opcode::DoStaticMethodCall)
                        .with_operand1(Operand::Literal(args.len() as i64))
                        .with_result(result_tmp),
                );

                Ok(result_tmp)
            }
            ExprKind::Closure { params, return_type: _, use_vars, body } => {
                // Compile closure body with independent compiler
                let mut closure_compiler = Compiler::new();
                for stmt in body {
                    closure_compiler.compile_statement(stmt)?;
                }
                closure_compiler.emit(Instruction::new(Opcode::Return));

                let closure_idx = self.closures.len();
                self.closures.push(opcode::ClosureData {
                    params: params.iter().map(|p| p.name.clone()).collect(),
                    instructions: closure_compiler.instructions,
                    constants: closure_compiler.constants,
                    use_vars: use_vars.clone(),
                });

                let tmp = self.alloc_temp();
                self.emit(
                    Instruction::new(Opcode::CreateClosure)
                        .with_operand1(Operand::Const(closure_idx as usize))
                        .with_result(tmp),
                );
                Ok(tmp)
            }
            ExprKind::ArrowFunction { params, return_type: _, expr } => {
                let mut closure_compiler = Compiler::new();
                let expr_tmp = closure_compiler.compile_expr(expr)?;
                // Return the expression result
                closure_compiler.emit(
                    Instruction::new(Opcode::Return)
                        .with_operand1(Operand::Tmp(expr_tmp)),
                );

                // Arrow functions auto-capture: collect all Variable references in the expr
                let mut use_vars = Vec::new();
                collect_variables(expr, &mut use_vars);
                // Remove parameters from use_vars (they are not captures)
                let param_names: Vec<String> = params.iter().map(|p| p.name.clone()).collect();
                use_vars.retain(|v| !param_names.contains(v));

                let closure_idx = self.closures.len();
                self.closures.push(opcode::ClosureData {
                    params: param_names,
                    instructions: closure_compiler.instructions,
                    constants: closure_compiler.constants,
                    use_vars,
                });

                let tmp = self.alloc_temp();
                self.emit(
                    Instruction::new(Opcode::CreateClosure)
                        .with_operand1(Operand::Const(closure_idx as usize))
                        .with_result(tmp),
                );
                Ok(tmp)
            }
            ExprKind::Include { path, include_type } => {
                // Compile the path expression (pushes filename onto stack)
                let path_tmp = self.compile_expr(path)?;

                // Encode include type as a constant
                let type_val = match include_type {
                    IncludeType::Include => 0i64,
                    IncludeType::IncludeOnce => 1i64,
                    IncludeType::Require => 2i64,
                    IncludeType::RequireOnce => 3i64,
                };
                let type_idx = self.add_constant(Zval::new_long(type_val));

                let result_tmp = self.alloc_temp();
                self.emit(
                    Instruction::new(Opcode::IncludeOrEval)
                        .with_operand1(Operand::Tmp(path_tmp))
                        .with_operand2(Operand::Const(type_idx))
                        .with_result(result_tmp),
                );

                Ok(result_tmp)
            }
        }
    }

    fn literal_to_zval(&self, lit: &Literal) -> Zval {
        match lit {
            Literal::Null => Zval::new_null(),
            Literal::Bool(b) => Zval::new_bool(*b),
            Literal::Long(l) => Zval::new_long(*l),
            Literal::Double(d) => Zval::new_double(*d),
            Literal::String(s) => Zval::new_string(s.clone()),
        }
    }

    fn emit(&mut self, mut instruction: Instruction) {
        if instruction.lineno == 0 {
            instruction.lineno = self.current_line;
        }
        self.instructions.push(instruction);
    }

    fn alloc_temp(&mut self) -> u32 {
        let tmp = self.temp_counter;
        self.temp_counter += 1;
        tmp
    }

    fn add_constant(&mut self, value: Zval) -> usize {
        self.constants.push(value);
        self.constants.len() - 1
    }
}

/// Recursively collect all variable names referenced in an expression
fn collect_variables(expr: &Expr, vars: &mut Vec<String>) {
    match &expr.kind {
        ExprKind::Variable(name) => {
            if !vars.contains(name) {
                vars.push(name.clone());
            }
        }
        ExprKind::Binary { left, right, .. } => {
            collect_variables(left, vars);
            collect_variables(right, vars);
        }
        ExprKind::Call { args, .. } => {
            for arg in args {
                collect_variables(arg, vars);
            }
        }
        ExprKind::Assign { target, value } => {
            collect_variables(target, vars);
            collect_variables(value, vars);
        }
        ExprKind::Unary { operand, .. } => {
            collect_variables(operand, vars);
        }
        ExprKind::Ternary { condition, then_expr, else_expr } => {
            collect_variables(condition, vars);
            collect_variables(then_expr, vars);
            collect_variables(else_expr, vars);
        }
        ExprKind::ArrayLiteral { elements } => {
            for element in elements {
                match element {
                    ArrayElement::Value(v) => collect_variables(v, vars),
                    ArrayElement::KeyValue { key, value } => {
                        collect_variables(key, vars);
                        collect_variables(value, vars);
                    }
                }
            }
        }
        ExprKind::ArrayAccess { array, index } => {
            collect_variables(array, vars);
            collect_variables(index, vars);
        }
        ExprKind::PropertyAccess { object, .. } => {
            collect_variables(object, vars);
        }
        ExprKind::MethodCall { object, args, .. } => {
            collect_variables(object, vars);
            for arg in args {
                collect_variables(arg, vars);
            }
        }
        ExprKind::StaticPropertyAccess { .. } => {
            // Static properties don't reference local variables
        }
        ExprKind::StaticMethodCall { args, .. } => {
            for arg in args {
                collect_variables(arg, vars);
            }
        }
        ExprKind::New { args, .. } => {
            for arg in args {
                collect_variables(arg, vars);
            }
        }
        ExprKind::Closure { body, .. } => {
            // Don't recurse into nested closures - they have their own scope
            // Only collect from use_vars which are already captured
            for stmt in body {
                collect_variables_from_statement(stmt, vars);
            }
        }
        ExprKind::ArrowFunction { expr, .. } => {
            // Recurse into arrow function expressions
            collect_variables(expr, vars);
        }
        ExprKind::Include { path, .. } => {
            collect_variables(path, vars);
        }
        _ => {} // Literals and other expressions don't reference variables
    }
}

/// Helper to collect variables from statements (used for closure bodies)
fn collect_variables_from_statement(stmt: &Statement, vars: &mut Vec<String>) {
    match &stmt.kind {
        StatementKind::Expression(expr) => collect_variables(expr, vars),
        StatementKind::Echo(exprs) => {
            for expr in exprs {
                collect_variables(expr, vars);
            }
        }
        StatementKind::If { condition, then_block, elseif_blocks, else_block } => {
            collect_variables(condition, vars);
            for s in then_block {
                collect_variables_from_statement(s, vars);
            }
            for (cond, block) in elseif_blocks {
                collect_variables(cond, vars);
                for s in block {
                    collect_variables_from_statement(s, vars);
                }
            }
            if let Some(block) = else_block {
                for s in block {
                    collect_variables_from_statement(s, vars);
                }
            }
        }
        StatementKind::While { condition, body } => {
            collect_variables(condition, vars);
            for s in body {
                collect_variables_from_statement(s, vars);
            }
        }
        StatementKind::For { init, condition, increment, body } => {
            if let Some(i) = init {
                collect_variables(i, vars);
            }
            if let Some(c) = condition {
                collect_variables(c, vars);
            }
            if let Some(inc) = increment {
                collect_variables(inc, vars);
            }
            for s in body {
                collect_variables_from_statement(s, vars);
            }
        }
        StatementKind::Foreach { array, body, .. } => {
            collect_variables(array, vars);
            for s in body {
                collect_variables_from_statement(s, vars);
            }
        }
        StatementKind::Return(Some(expr)) => {
            collect_variables(expr, vars);
        }
        StatementKind::Function { body, .. } => {
            // Don't recurse into nested functions - they have their own scope
            for s in body {
                collect_variables_from_statement(s, vars);
            }
        }
        StatementKind::Class { .. } => {
            // Don't recurse into class definitions
        }
        StatementKind::Interface { .. } | StatementKind::Trait { .. } => {
            // Don't recurse into interface/trait definitions
        }
        StatementKind::NamespaceDecl { .. } | StatementKind::UseImport { .. } => {
            // No variables to collect
        }
        StatementKind::TryCatch { try_block, catches, finally_block } => {
            for s in try_block {
                collect_variables_from_statement(s, vars);
            }
            for catch_clause in catches {
                for s in &catch_clause.body {
                    collect_variables_from_statement(s, vars);
                }
            }
            if let Some(finally_stmts) = finally_block {
                for s in finally_stmts {
                    collect_variables_from_statement(s, vars);
                }
            }
        }
        StatementKind::Throw(expr) => {
            collect_variables(expr, vars);
        }
        _ => {}
    }
}
