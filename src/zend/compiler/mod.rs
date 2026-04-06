//! Bytecode compiler: transforms the AST into a linear sequence of opcodes for the VM.

pub mod opcode;

pub use opcode::{
    CatchTableEntry, ClassEntry, ClassMethod, ClassProperty, CompiledScript, ExceptionTableEntry,
    FunctionEntry, Instruction, Opcode, Operand,
};

use crate::error::CompileError;
use crate::zend::ast::*;
use crate::zend::types::Zval;
use std::collections::HashMap;

/// Internal variable prefix used by foreach compilation to track iteration index.
/// This must match the constant in vm.rs that filters these during include scope merging.
pub const FOREACH_INDEX_PREFIX: &str = "__foreach_idx_";

/// Loop context for tracking break/continue jump targets
struct LoopContext {
    break_positions: Vec<usize>, // Break instruction positions that need patching
    continue_positions: Vec<usize>, // Continue instruction positions that need patching
}

pub struct Compiler {
    instructions: Vec<Instruction>,
    constants: Vec<Zval>,
    functions: Vec<FunctionEntry>,
    classes: Vec<ClassEntry>,
    closures: Vec<opcode::ClosureData>, // Compiled closures
    exception_table: Vec<opcode::ExceptionTableEntry>,
    temp_counter: u32,
    current_line: u32,
    loop_stack: Vec<LoopContext>, // Loop stack for nested loop support
    current_namespace: Option<String>, // Current namespace context
    use_imports: HashMap<String, String>, // Short name -> FQN mapping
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

    /// Look up parameter names for a user-defined function.
    /// Returns empty vec for built-in functions (resolved at runtime).
    fn lookup_function_params(&self, func_name: &str) -> Vec<String> {
        // Check compiled functions
        if let Some(func) = self.functions.iter().find(|f| f.name == func_name) {
            return func.params.clone();
        }
        // For built-in functions, params are resolved at runtime in the VM
        Vec::new()
    }

    /// Resolve named arguments to positional order based on parameter names.
    /// Positional args keep their order; named args are placed by matching param name.
    fn resolve_named_args(&self, args: &[Expr], param_names: &[String]) -> Vec<Expr> {
        if param_names.is_empty() {
            return args.to_vec();
        }

        let mut result: Vec<Option<Expr>> = vec![None; param_names.len()];
        let mut positional_count = 0usize;

        for arg in args {
            if let ExprKind::NamedArg { name, value } = &arg.kind {
                // Named arg: match to param by name
                let clean_name = name.strip_prefix('$').unwrap_or(name);
                if let Some(idx) = param_names.iter().position(|p| {
                    let pname = p.strip_prefix('$').unwrap_or(p);
                    pname == clean_name
                }) {
                    result[idx] = Some((**value).clone());
                }
                // If name not found, leave as None (VM will error)
            } else {
                // Positional arg
                if positional_count < param_names.len() {
                    result[positional_count] = Some(arg.clone());
                }
                positional_count += 1;
            }
        }

        // Convert to Vec<Expr>, using placeholder for missing args
        result
            .into_iter()
            .map(|opt| {
                opt.unwrap_or_else(|| Expr {
                    kind: ExprKind::Literal(Literal::Null),
                    line: 0,
                    column: 0,
                })
            })
            .collect()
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
                    self.emit(Instruction::new(Opcode::Echo).with_operand1(Operand::Tmp(tmp)));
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
            StatementKind::Function {
                name,
                params,
                return_type: _,
                body,
            } => {
                // For now, we store type information in AST but don't use it during compilation
                // Runtime type checking will be implemented in the VM
                self.compile_function(name, params, body)?;
            }
            StatementKind::Return(value) => {
                if let Some(expr) = value {
                    let tmp = self.compile_expr(expr)?;
                    self.emit(Instruction::new(Opcode::Return).with_operand1(Operand::Tmp(tmp)));
                } else {
                    self.emit(Instruction::new(Opcode::Return));
                }
            }
            StatementKind::Foreach {
                array,
                key,
                value,
                body,
            } => {
                self.compile_foreach(array, key.as_deref(), value, body)?;
            }
            StatementKind::Class {
                name,
                parent,
                interfaces,
                is_abstract,
                traits,
                properties,
                methods,
            } => {
                self.compile_class(
                    name,
                    parent.as_deref(),
                    interfaces,
                    *is_abstract,
                    traits,
                    properties,
                    methods,
                )?;
            }
            StatementKind::Interface {
                name,
                extends,
                methods,
            } => {
                self.compile_interface(name, extends, methods)?;
            }
            StatementKind::Break => {
                if self.loop_stack.is_empty() {
                    return Err(CompileError::InvalidBreak);
                }
                // Record break instruction position, will need to patch jump target later
                let break_pos = self.instructions.len();
                self.emit(
                    Instruction::new(Opcode::Break).with_operand1(Operand::JumpTarget(0)), // Placeholder, will patch later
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
                    Instruction::new(Opcode::Continue).with_operand1(Operand::JumpTarget(0)), // Placeholder
                );
                // Add continue position to current loop's continue_positions
                if let Some(loop_ctx) = self.loop_stack.last_mut() {
                    loop_ctx.continue_positions.push(continue_pos);
                }
            }
            StatementKind::TryCatch {
                try_block,
                catches,
                finally_block,
            } => {
                self.compile_try_catch(try_block, catches, finally_block)?;
            }
            StatementKind::Throw(expr) => {
                let tmp = self.compile_expr(expr)?;
                self.emit(Instruction::new(Opcode::Throw).with_operand1(Operand::Tmp(tmp)));
            }
            StatementKind::Trait {
                name,
                properties,
                methods,
            } => {
                self.compile_trait(name, properties, methods)?;
            }
            StatementKind::Enum {
                name,
                backing_type,
                cases,
            } => {
                self.compile_enum(name, backing_type.as_ref(), cases)?;
            }
            StatementKind::NamespaceDecl { name } => {
                self.current_namespace = Some(name.clone());
            }
            StatementKind::UseImport { fqn, alias } => {
                // Extract short name from FQN: "App\Models\User" -> "User"
                let short_name = alias
                    .clone()
                    .unwrap_or_else(|| fqn.split('\\').last().unwrap_or(fqn).to_string());
                self.use_imports.insert(short_name, fqn.clone());
            }

            StatementKind::Switch {
                expr,
                cases,
                default,
            } => {
                // Compile switch as if-elseif-else chain
                let expr_tmp = self.compile_expr(expr)?;
                let mut end_jumps = Vec::new();

                for case in cases {
                    // Compare switch expr with case value
                    let case_val_tmp = self.compile_expr(&case.value)?;
                    let cmp_tmp = self.alloc_temp();
                    self.emit(
                        Instruction::new(Opcode::IsEqual)
                            .with_operand1(Operand::Tmp(expr_tmp))
                            .with_operand2(Operand::Tmp(case_val_tmp))
                            .with_result(cmp_tmp),
                    );
                    // If not equal, jump to next case
                    let skip_jump = self.instructions.len();
                    self.emit(
                        Instruction::new(Opcode::JmpZ)
                            .with_operand1(Operand::Tmp(cmp_tmp))
                            .with_operand2(Operand::JumpTarget(0)),
                    );
                    // Compile case body
                    for s in &case.body {
                        self.compile_statement(s)?;
                    }
                    // Jump to end of switch after case body
                    end_jumps.push(self.instructions.len());
                    self.emit(Instruction::new(Opcode::Jmp).with_operand1(Operand::JumpTarget(0)));
                    // Patch skip jump to here
                    let next_case_pc = self.instructions.len();
                    self.patch_jump_operand2(skip_jump, next_case_pc);
                }

                // Compile default block if present
                if let Some(default_body) = default {
                    for s in default_body {
                        self.compile_statement(s)?;
                    }
                }

                // Patch all end jumps
                let end_pc = self.instructions.len();
                for jump_idx in end_jumps {
                    self.patch_jump_operand1(jump_idx, end_pc);
                }
            }

            StatementKind::DoWhile { body, condition } => {
                // do { body } while (condition);
                // body → condition → if true jump to body start
                let loop_start = self.instructions.len();

                // Push loop context
                self.loop_stack.push(LoopContext {
                    break_positions: Vec::new(),
                    continue_positions: Vec::new(),
                });

                for s in body {
                    self.compile_statement(s)?;
                }

                // Compile condition (continue should jump here)
                let continue_target = self.instructions.len();
                let cond_tmp = self.compile_expr(condition)?;
                self.emit(
                    Instruction::new(Opcode::JmpNZ)
                        .with_operand1(Operand::Tmp(cond_tmp))
                        .with_operand2(Operand::JumpTarget(loop_start)),
                );

                let end_pc = self.instructions.len();

                // Pop loop context, patch break and continue instructions
                if let Some(loop_ctx) = self.loop_stack.pop() {
                    self.patch_loop_jumps(loop_ctx, end_pc, continue_target);
                }
            }

            StatementKind::ConstDecl { name, value } => {
                // Compile constant value
                let value_tmp = self.compile_expr(value)?;
                let name_idx = self.add_constant(Zval::new_string(name.clone()));
                self.emit(
                    Instruction::new(Opcode::DefineConst)
                        .with_operand1(Operand::Const(name_idx))
                        .with_operand2(Operand::Tmp(value_tmp)),
                );
            }

            StatementKind::Global { variables } => {
                for var in variables {
                    self.emit(
                        Instruction::new(Opcode::BindGlobal)
                            .with_operand1(Operand::Var(var.clone())),
                    );
                }
            }

            StatementKind::Unset { variables } => {
                for var_expr in variables {
                    if let ExprKind::Variable(name) = &var_expr.kind {
                        self.emit(
                            Instruction::new(Opcode::UnsetVar)
                                .with_operand1(Operand::Var(name.clone())),
                        );
                    }
                }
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
        self.patch_jump_operand2(jmpz_idx, else_start);

        // Compile elseif and else blocks (simplified, multiple elseifs not fully supported yet)
        if let Some(else_stmts) = else_block {
            for stmt in else_stmts {
                self.compile_statement(stmt)?;
            }
        }

        // Update jump-to-end target
        let end_idx = self.instructions.len();
        self.patch_jump_operand1(jmp_end_idx, end_idx);

        Ok(())
    }

    fn compile_while(&mut self, condition: &Expr, body: &[Statement]) -> Result<(), CompileError> {
        let loop_start = self.instructions.len();

        // Push loop context
        self.loop_stack.push(LoopContext {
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
        self.patch_jump_operand2(jmpz_idx, loop_end);

        // Pop loop context, patch all break and continue instructions
        if let Some(loop_ctx) = self.loop_stack.pop() {
            self.patch_loop_jumps(loop_ctx, loop_end, loop_start);
        }

        Ok(())
    }

    fn compile_for(
        &mut self,
        init: &[Expr],
        condition: &Option<Box<Expr>>,
        increment: &[Expr],
        body: &[Statement],
    ) -> Result<(), CompileError> {
        // Initialization (multiple expressions)
        for init_expr in init {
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

        // Push loop context
        self.loop_stack.push(LoopContext {
            break_positions: Vec::new(),
            continue_positions: Vec::new(),
        });

        // Loop body
        for stmt in body {
            self.compile_statement(stmt)?;
        }

        // Increment part (continue should jump here, multiple expressions)
        let increment_pos = self.instructions.len();

        for inc_expr in increment {
            self.compile_expr(inc_expr)?;
        }

        // Jump back to loop start
        self.emit(Instruction::new(Opcode::Jmp).with_operand1(Operand::JumpTarget(loop_start)));

        // Update JmpZ target
        let loop_end = self.instructions.len();
        self.patch_jump_operand2(jmpz_idx, loop_end);

        // Pop loop context, patch break and continue instructions
        if let Some(loop_ctx) = self.loop_stack.pop() {
            self.patch_loop_jumps(loop_ctx, loop_end, increment_pos);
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
        let index_var_name = format!("{}{}", FOREACH_INDEX_PREFIX, self.temp_counter);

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
        self.emit(Instruction::new(Opcode::Jmp).with_operand1(Operand::JumpTarget(loop_start)));

        // Update JmpNZ target to exit
        let loop_end = self.instructions.len();
        self.patch_jump_operand2(jmpnz_idx, loop_end);

        // Pop loop context, patch break and continue instructions
        if let Some(loop_ctx) = self.loop_stack.pop() {
            self.patch_loop_jumps(loop_ctx, loop_end, increment_pos);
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

        // Collect constructor promoted properties before compiling
        let promoted_props = self.collect_promoted_properties(methods);
        let mut compiled_properties = self.compile_properties(properties)?;

        // Add promoted properties to the class
        for (param, _prop) in &promoted_props {
            compiled_properties.push(ClassProperty {
                name: param.name.clone(),
                visibility: param.visibility.unwrap_or(Visibility::Public),
                is_static: false,
                is_readonly: param.is_readonly,
                default_value: param.default_value.as_ref().map(|e| {
                    // Evaluate constant default value at compile time
                    self.eval_constant_expr(e)
                        .unwrap_or_else(|| Zval::new_null())
                }),
                attributes: Vec::new(), // TODO: pass through from param attributes
            });
        }

        let mut compiled_methods = self.compile_methods(methods)?;

        // Inject $this->prop = $param code into __construct for promoted properties
        if !promoted_props.is_empty() {
            if let Some(ctor) = compiled_methods
                .iter_mut()
                .find(|m| m.name == "__construct")
            {
                let temps_per_prop = 2u32; // this_tmp + val_tmp
                let total_temps = (promoted_props.len() as u32) * temps_per_prop;
                let init_instr_count = promoted_props.len() * 3; // 3 instructions per prop

                // Shift existing temp indices and jump targets in constructor body
                for instr in &mut ctor.instructions {
                    if let Some(Operand::Tmp(idx)) = &mut instr.operand1 {
                        *idx += total_temps;
                    }
                    if let Some(Operand::Tmp(idx)) = &mut instr.operand2 {
                        *idx += total_temps;
                    }
                    if let Some(ref mut idx) = instr.result {
                        *idx += total_temps;
                    }
                    // Shift jump targets since we're prepending instructions
                    if let Some(Operand::JumpTarget(idx)) = &mut instr.operand2 {
                        *idx += init_instr_count;
                    }
                }

                let mut init_instrs: Vec<Instruction> = Vec::new();
                for (i, (param, _prop)) in promoted_props.iter().enumerate() {
                    let base_tmp = (i as u32) * temps_per_prop;
                    let this_tmp = base_tmp;
                    let val_tmp = base_tmp + 1;

                    // Load $this into temp
                    init_instrs.push(
                        Instruction::new(Opcode::LoadVar)
                            .with_operand1(Operand::Var("this".to_string()))
                            .with_result(this_tmp),
                    );

                    // Load param value into temp
                    init_instrs.push(
                        Instruction::new(Opcode::LoadVar)
                            .with_operand1(Operand::Var(param.name.clone()))
                            .with_result(val_tmp),
                    );

                    // Store property: operand1=obj, operand2=prop_name_const, result=value
                    // Add constant to method's constant pool (not class compiler's)
                    let prop_idx = ctor.constants.len();
                    ctor.constants.push(Zval::new_string(param.name.clone()));
                    init_instrs.push(
                        Instruction::new(Opcode::StoreProperty)
                            .with_operand1(Operand::Tmp(this_tmp))
                            .with_operand2(Operand::Const(prop_idx))
                            .with_result(val_tmp),
                    );
                }

                // Prepend init instructions to constructor body
                let mut combined = init_instrs;
                combined.append(&mut ctor.instructions);
                ctor.instructions = combined;
            }
        }

        // Flatten trait methods and properties into this class
        for trait_name in traits {
            // Find the trait in already-compiled classes
            let trait_entry = self
                .classes
                .iter()
                .find(|c| c.name == *trait_name && c.is_trait)
                .cloned();

            if let Some(trait_entry) = trait_entry {
                // Copy trait methods (only if class doesn't already have them)
                for trait_method in &trait_entry.methods {
                    let already_defined =
                        compiled_methods.iter().any(|m| m.name == trait_method.name);
                    if !already_defined {
                        compiled_methods.push(trait_method.clone());
                    }
                }

                // Copy trait properties (only if class doesn't already have them)
                for trait_prop in &trait_entry.properties {
                    let already_defined = compiled_properties
                        .iter()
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
            enum_cases: Vec::new(),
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
            enum_cases: Vec::new(),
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

        let compiled_properties = self.compile_properties(properties)?;
        let compiled_methods = self.compile_methods(methods)?;

        let class_entry = ClassEntry {
            name: resolved_name,
            parent: None,
            interfaces: Vec::new(),
            is_abstract: false,
            is_trait: true,
            properties: compiled_properties,
            methods: compiled_methods,
            enum_cases: Vec::new(),
        };

        self.classes.push(class_entry);
        Ok(())
    }

    fn compile_enum(
        &mut self,
        name: &str,
        _backing_type: Option<&crate::zend::ast::BackedType>,
        cases: &[crate::zend::ast::EnumCase],
    ) -> Result<(), CompileError> {
        let resolved_name = self.resolve_name(name);
        let is_backed = _backing_type.is_some();

        // Build properties: backed enums have a 'value' property
        let mut properties = Vec::new();
        if is_backed {
            properties.push(ClassProperty {
                name: "value".to_string(),
                visibility: Visibility::Public,
                is_static: false,
                is_readonly: true,
                default_value: None,
                attributes: Vec::new(),
            });
        }

        // Build methods: getter for value, constructor
        let mut methods = Vec::new();

        // Constructor: __construct($value = null) { $this->value = $value; }
        let mut ctor_params = Vec::new();
        ctor_params.push("value".to_string());
        let mut ctor_instrs = Vec::new();
        if is_backed {
            // Load $this, load $value, store property 'value'
            ctor_instrs.push(
                Instruction::new(Opcode::LoadVar)
                    .with_operand1(Operand::Var("this".to_string()))
                    .with_result(0),
            );
            ctor_instrs.push(
                Instruction::new(Opcode::LoadVar)
                    .with_operand1(Operand::Var("value".to_string()))
                    .with_result(1),
            );
            // Property name constant will be at index 0
            ctor_instrs.push(
                Instruction::new(Opcode::StoreProperty)
                    .with_operand1(Operand::Tmp(0))
                    .with_operand2(Operand::Const(0))
                    .with_result(1),
            );
        }
        // return
        ctor_instrs.push(Instruction::new(Opcode::Return));

        let mut ctor_constants = Vec::new();
        if is_backed {
            ctor_constants.push(Zval::new_string("value".to_string()));
        }

        methods.push(ClassMethod {
            name: "__construct".to_string(),
            visibility: Visibility::Private,
            is_static: false,
            params: ctor_params,
            instructions: ctor_instrs,
            constants: ctor_constants,
            exception_table: Vec::new(),
            attributes: Vec::new(),
        });

        // getValue() method for backed enums
        if is_backed {
            let mut get_value_instrs = Vec::new();
            get_value_instrs.push(
                Instruction::new(Opcode::LoadVar)
                    .with_operand1(Operand::Var("this".to_string()))
                    .with_result(0),
            );
            get_value_instrs.push(
                Instruction::new(Opcode::FetchProperty)
                    .with_operand1(Operand::Tmp(0))
                    .with_operand2(Operand::Const(0))
                    .with_result(1),
            );
            get_value_instrs.push(Instruction::new(Opcode::Return).with_operand1(Operand::Tmp(1)));
            methods.push(ClassMethod {
                name: "getValue".to_string(),
                visibility: Visibility::Public,
                is_static: false,
                params: Vec::new(),
                instructions: get_value_instrs,
                constants: vec![Zval::new_string("value".to_string())],
                exception_table: Vec::new(),
                attributes: Vec::new(),
            });
        }

        // Compile enum case values
        let mut enum_cases = Vec::new();
        for case in cases {
            let case_value = if let Some(ref expr) = case.value {
                // Evaluate the case value expression at compile time
                self.eval_constant_expr(expr)
                    .unwrap_or_else(|| Zval::new_null())
            } else {
                Zval::new_null()
            };
            enum_cases.push((case.name.clone(), case_value));
        }

        // Each case becomes a constant holding an enum instance
        // For now, we store case names as static class constants
        // and register them as enum metadata
        let class_entry = ClassEntry {
            name: resolved_name,
            parent: None,
            interfaces: Vec::new(),
            is_abstract: true, // Cannot instantiate directly
            is_trait: false,
            properties,
            methods,
            enum_cases,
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
            self.patch_jump_operand1(jmp_pos, target);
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
                    BinaryOp::Spaceship => Opcode::Spaceship,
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
                    ExprKind::ArrayAppend { array } => {
                        // Array append: $arr[] = value
                        let array_tmp = self.compile_expr(array)?;
                        self.emit(
                            Instruction::new(Opcode::AddArrayElement)
                                .with_operand1(Operand::Tmp(array_tmp))
                                .with_operand2(Operand::Tmp(value_tmp)),
                        );
                        Ok(value_tmp)
                    }
                    ExprKind::List { variables } => {
                        // list($a, $b, $c) = $arr → $a = $arr[0]; $b = $arr[1]; $c = $arr[2];
                        for (i, var_opt) in variables.iter().enumerate() {
                            if let Some(var_expr) = var_opt {
                                // Create index constant
                                let idx_tmp = self.alloc_temp();
                                let idx_const = self.add_constant(Zval::new_long(i as i64));
                                self.emit(
                                    Instruction::new(Opcode::ConstLong)
                                        .with_operand1(Operand::Const(idx_const))
                                        .with_result(idx_tmp),
                                );
                                // Fetch array element
                                let elem_tmp = self.alloc_temp();
                                self.emit(
                                    Instruction::new(Opcode::ArrayFetch)
                                        .with_operand1(Operand::Tmp(value_tmp))
                                        .with_operand2(Operand::Tmp(idx_tmp))
                                        .with_result(elem_tmp),
                                );
                                // Store to variable
                                if let ExprKind::Variable(name) = &var_expr.kind {
                                    self.emit(
                                        Instruction::new(Opcode::StoreVar)
                                            .with_operand1(Operand::Var(name.clone()))
                                            .with_operand2(Operand::Tmp(elem_tmp)),
                                    );
                                }
                            }
                            // None = skipped position, do nothing
                        }
                        Ok(value_tmp)
                    }
                    _ => Err(CompileError::UndefinedVariable(
                        "Invalid assignment target".to_string(),
                    )),
                }
            }
            ExprKind::Call { callee, args } => {
                // Handle __unset pseudo-function (generated by parser for unset())
                if callee == "__unset" {
                    for arg in args {
                        if let ExprKind::Variable(name) = &arg.kind {
                            self.emit(
                                Instruction::new(Opcode::UnsetVar)
                                    .with_operand1(Operand::Var(name.clone())),
                            );
                        }
                    }
                    // Return a dummy temp for the expression result
                    let result_tmp = self.alloc_temp();
                    let null_idx = self.add_constant(Zval::new_null());
                    self.emit(
                        Instruction::new(Opcode::ConstNull)
                            .with_operand1(Operand::Const(null_idx))
                            .with_result(result_tmp),
                    );
                    return Ok(result_tmp);
                }

                // Resolve function name with namespace
                let resolved_callee = self.resolve_name(callee);

                // Resolve named arguments to positional order
                let param_names = self.lookup_function_params(&resolved_callee);
                let ordered_args = self.resolve_named_args(args, &param_names);

                // Initialize function call
                self.emit(
                    Instruction::new(Opcode::InitFcall)
                        .with_operand1(Operand::Var(resolved_callee)),
                );

                // Pass arguments in positional order
                for arg in &ordered_args {
                    let arg_tmp = self.compile_expr(arg)?;
                    self.emit(
                        Instruction::new(Opcode::SendVal).with_operand1(Operand::Tmp(arg_tmp)),
                    );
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
                self.patch_jump_operand2(jmpz_idx, else_start);

                let else_tmp = self.compile_expr(else_expr)?;
                self.emit(
                    Instruction::new(Opcode::StoreVar)
                        .with_operand1(Operand::Tmp(result_tmp))
                        .with_operand2(Operand::Tmp(else_tmp)),
                );

                let end_idx = self.instructions.len();
                self.patch_jump_operand1(jmp_end_idx, end_idx);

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
                    let constructor_name_idx =
                        self.add_constant(Zval::new_string("__construct".to_string()));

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
            ExprKind::MethodCall {
                object,
                method,
                args,
            } => {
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
                    if let ExprKind::NamedArg { name, value } = &arg.kind {
                        // Named arg: compile the value and emit SendNamed with the name
                        let arg_tmp = self.compile_expr(value)?;
                        let name_idx = self.add_constant(Zval::new_string(name.clone()));
                        self.emit(
                            Instruction::new(Opcode::SendNamed)
                                .with_operand1(Operand::Tmp(arg_tmp))
                                .with_operand2(Operand::Const(name_idx)),
                        );
                    } else {
                        let arg_tmp = self.compile_expr(arg)?;
                        self.emit(
                            Instruction::new(Opcode::SendVal).with_operand1(Operand::Tmp(arg_tmp)),
                        );
                    }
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
            ExprKind::StaticPropertyAccess {
                class_name,
                property,
            } => {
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
            ExprKind::ClassConst {
                class_name,
                const_name,
            } => {
                // Class constant or enum case access: ClassName::CONST or EnumName::Case
                let resolved_class = self.resolve_name(class_name);
                let class_idx = self.add_constant(Zval::new_string(resolved_class));
                let const_idx = self.add_constant(Zval::new_string(const_name.clone()));
                let result_tmp = self.alloc_temp();

                self.emit(
                    Instruction::new(Opcode::FetchClassConst)
                        .with_operand1(Operand::Const(class_idx))
                        .with_operand2(Operand::Const(const_idx))
                        .with_result(result_tmp),
                );

                Ok(result_tmp)
            }
            ExprKind::StaticMethodCall {
                class_name,
                method,
                args,
            } => {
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
                    if let ExprKind::NamedArg { name, value } = &arg.kind {
                        let arg_tmp = self.compile_expr(value)?;
                        let name_idx = self.add_constant(Zval::new_string(name.clone()));
                        self.emit(
                            Instruction::new(Opcode::SendNamed)
                                .with_operand1(Operand::Tmp(arg_tmp))
                                .with_operand2(Operand::Const(name_idx)),
                        );
                    } else {
                        let arg_tmp = self.compile_expr(arg)?;
                        self.emit(
                            Instruction::new(Opcode::SendVal).with_operand1(Operand::Tmp(arg_tmp)),
                        );
                    }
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
            ExprKind::Closure {
                params,
                return_type: _,
                use_vars,
                body,
            } => {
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
            ExprKind::ArrowFunction {
                params,
                return_type: _,
                expr,
            } => {
                let mut closure_compiler = Compiler::new();
                let expr_tmp = closure_compiler.compile_expr(expr)?;
                // Return the expression result
                closure_compiler
                    .emit(Instruction::new(Opcode::Return).with_operand1(Operand::Tmp(expr_tmp)));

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
            ExprKind::PreIncrement(operand) => {
                // Pre-increment: ++$x → $x = $x + 1, result is new value
                if let ExprKind::Variable(name) = &operand.kind {
                    let var_tmp = self.alloc_temp();
                    self.emit(
                        Instruction::new(Opcode::LoadVar)
                            .with_operand1(Operand::Var(name.clone()))
                            .with_result(var_tmp),
                    );
                    let one_idx = self.add_constant(Zval::new_long(1));
                    let one_tmp = self.alloc_temp();
                    self.emit(
                        Instruction::new(Opcode::ConstLong)
                            .with_operand1(Operand::Const(one_idx))
                            .with_result(one_tmp),
                    );
                    let result_tmp = self.alloc_temp();
                    self.emit(
                        Instruction::new(Opcode::Add)
                            .with_operand1(Operand::Tmp(var_tmp))
                            .with_operand2(Operand::Tmp(one_tmp))
                            .with_result(result_tmp),
                    );
                    self.emit(
                        Instruction::new(Opcode::StoreVar)
                            .with_operand1(Operand::Var(name.clone()))
                            .with_operand2(Operand::Tmp(result_tmp)),
                    );
                    Ok(result_tmp)
                } else {
                    Err(CompileError::UndefinedVariable(
                        "Invalid pre-increment operand".to_string(),
                    ))
                }
            }

            ExprKind::PreDecrement(operand) => {
                // Pre-decrement: --$x → $x = $x - 1, result is new value
                if let ExprKind::Variable(name) = &operand.kind {
                    let var_tmp = self.alloc_temp();
                    self.emit(
                        Instruction::new(Opcode::LoadVar)
                            .with_operand1(Operand::Var(name.clone()))
                            .with_result(var_tmp),
                    );
                    let one_idx = self.add_constant(Zval::new_long(1));
                    let one_tmp = self.alloc_temp();
                    self.emit(
                        Instruction::new(Opcode::ConstLong)
                            .with_operand1(Operand::Const(one_idx))
                            .with_result(one_tmp),
                    );
                    let result_tmp = self.alloc_temp();
                    self.emit(
                        Instruction::new(Opcode::Sub)
                            .with_operand1(Operand::Tmp(var_tmp))
                            .with_operand2(Operand::Tmp(one_tmp))
                            .with_result(result_tmp),
                    );
                    self.emit(
                        Instruction::new(Opcode::StoreVar)
                            .with_operand1(Operand::Var(name.clone()))
                            .with_operand2(Operand::Tmp(result_tmp)),
                    );
                    Ok(result_tmp)
                } else {
                    Err(CompileError::UndefinedVariable(
                        "Invalid pre-decrement operand".to_string(),
                    ))
                }
            }

            ExprKind::PostIncrement(operand) => {
                // Post-increment: $x++ → result is old value, then $x = $x + 1
                if let ExprKind::Variable(name) = &operand.kind {
                    let old_val_tmp = self.alloc_temp();
                    self.emit(
                        Instruction::new(Opcode::LoadVar)
                            .with_operand1(Operand::Var(name.clone()))
                            .with_result(old_val_tmp),
                    );
                    let one_idx = self.add_constant(Zval::new_long(1));
                    let one_tmp = self.alloc_temp();
                    self.emit(
                        Instruction::new(Opcode::ConstLong)
                            .with_operand1(Operand::Const(one_idx))
                            .with_result(one_tmp),
                    );
                    let new_val_tmp = self.alloc_temp();
                    self.emit(
                        Instruction::new(Opcode::Add)
                            .with_operand1(Operand::Tmp(old_val_tmp))
                            .with_operand2(Operand::Tmp(one_tmp))
                            .with_result(new_val_tmp),
                    );
                    self.emit(
                        Instruction::new(Opcode::StoreVar)
                            .with_operand1(Operand::Var(name.clone()))
                            .with_operand2(Operand::Tmp(new_val_tmp)),
                    );
                    Ok(old_val_tmp)
                } else {
                    Err(CompileError::UndefinedVariable(
                        "Invalid post-increment operand".to_string(),
                    ))
                }
            }

            ExprKind::PostDecrement(operand) => {
                // Post-decrement: $x-- → result is old value, then $x = $x - 1
                if let ExprKind::Variable(name) = &operand.kind {
                    let old_val_tmp = self.alloc_temp();
                    self.emit(
                        Instruction::new(Opcode::LoadVar)
                            .with_operand1(Operand::Var(name.clone()))
                            .with_result(old_val_tmp),
                    );
                    let one_idx = self.add_constant(Zval::new_long(1));
                    let one_tmp = self.alloc_temp();
                    self.emit(
                        Instruction::new(Opcode::ConstLong)
                            .with_operand1(Operand::Const(one_idx))
                            .with_result(one_tmp),
                    );
                    let new_val_tmp = self.alloc_temp();
                    self.emit(
                        Instruction::new(Opcode::Sub)
                            .with_operand1(Operand::Tmp(old_val_tmp))
                            .with_operand2(Operand::Tmp(one_tmp))
                            .with_result(new_val_tmp),
                    );
                    self.emit(
                        Instruction::new(Opcode::StoreVar)
                            .with_operand1(Operand::Var(name.clone()))
                            .with_operand2(Operand::Tmp(new_val_tmp)),
                    );
                    Ok(old_val_tmp)
                } else {
                    Err(CompileError::UndefinedVariable(
                        "Invalid post-decrement operand".to_string(),
                    ))
                }
            }

            ExprKind::NullCoalesce { left, right } => {
                // $a ?? $b: if $a is not null, use $a; otherwise use $b
                let left_tmp = self.compile_expr(left)?;

                // Check if left is null
                let is_null_tmp = self.alloc_temp();
                self.emit(
                    Instruction::new(Opcode::IsNull)
                        .with_operand1(Operand::Tmp(left_tmp))
                        .with_result(is_null_tmp),
                );

                // If not null, jump past the right-side evaluation
                let jump_to_end = self.instructions.len();
                self.emit(
                    Instruction::new(Opcode::JmpZ)
                        .with_operand1(Operand::Tmp(is_null_tmp))
                        .with_operand2(Operand::JumpTarget(0)), // patched later
                );

                // Null case: evaluate right
                let right_tmp = self.compile_expr(right)?;

                // Store right into internal var
                self.emit(
                    Instruction::new(Opcode::StoreVar)
                        .with_operand1(Operand::Var("__null_coalesce_result".to_string()))
                        .with_operand2(Operand::Tmp(right_tmp)),
                );
                let jump_past_left = self.instructions.len();
                self.emit(
                    Instruction::new(Opcode::Jmp).with_operand1(Operand::JumpTarget(0)), // patched later
                );

                // Not-null case: store left value
                let not_null_pc = self.instructions.len();
                self.patch_jump_operand2(jump_to_end, not_null_pc);
                self.emit(
                    Instruction::new(Opcode::StoreVar)
                        .with_operand1(Operand::Var("__null_coalesce_result".to_string()))
                        .with_operand2(Operand::Tmp(left_tmp)),
                );

                // End: load result
                let end_pc = self.instructions.len();
                self.patch_jump_operand1(jump_past_left, end_pc);
                let result_tmp = self.alloc_temp();
                self.emit(
                    Instruction::new(Opcode::LoadVar)
                        .with_operand1(Operand::Var("__null_coalesce_result".to_string()))
                        .with_result(result_tmp),
                );

                Ok(result_tmp)
            }

            ExprKind::ArrayAppend { array } => {
                // $arr[] used as assignment target — handled in Assign compilation
                // If we get here standalone, just compile the array expression
                self.compile_expr(array)
            }

            ExprKind::Cast { target_type, expr } => {
                let expr_tmp = self.compile_expr(expr)?;
                let type_tag = match target_type {
                    CastType::Int => 0i64,
                    CastType::Float => 1i64,
                    CastType::String => 2i64,
                    CastType::Bool => 3i64,
                    CastType::Array => 4i64,
                };
                let type_idx = self.add_constant(Zval::new_long(type_tag));
                let result_tmp = self.alloc_temp();
                self.emit(
                    Instruction::new(Opcode::Cast)
                        .with_operand1(Operand::Tmp(expr_tmp))
                        .with_operand2(Operand::Const(type_idx))
                        .with_result(result_tmp),
                );
                Ok(result_tmp)
            }

            ExprKind::Instanceof { expr, class_name } => {
                let expr_tmp = self.compile_expr(expr)?;
                let class_idx = self.add_constant(Zval::new_string(class_name.clone()));
                let result_tmp = self.alloc_temp();
                self.emit(
                    Instruction::new(Opcode::InstanceofCheck)
                        .with_operand1(Operand::Tmp(expr_tmp))
                        .with_operand2(Operand::Const(class_idx))
                        .with_result(result_tmp),
                );
                Ok(result_tmp)
            }

            ExprKind::Isset { args } => {
                // isset($var) or isset($var1, $var2, ...) - all must be set
                // For simplicity, compile first arg only for now
                if let Some(first_arg) = args.first() {
                    if let ExprKind::Variable(name) = &first_arg.kind {
                        let result_tmp = self.alloc_temp();
                        self.emit(
                            Instruction::new(Opcode::IssetCheck)
                                .with_operand1(Operand::Var(name.clone()))
                                .with_result(result_tmp),
                        );

                        // If multiple args, AND them together
                        if args.len() > 1 {
                            for arg in &args[1..] {
                                if let ExprKind::Variable(name2) = &arg.kind {
                                    let next_tmp = self.alloc_temp();
                                    self.emit(
                                        Instruction::new(Opcode::IssetCheck)
                                            .with_operand1(Operand::Var(name2.clone()))
                                            .with_result(next_tmp),
                                    );
                                    let and_tmp = self.alloc_temp();
                                    self.emit(
                                        Instruction::new(Opcode::BoolAnd)
                                            .with_operand1(Operand::Tmp(result_tmp))
                                            .with_operand2(Operand::Tmp(next_tmp))
                                            .with_result(and_tmp),
                                    );
                                    // We need to return the combined result
                                    // Reuse result_tmp for the running AND
                                    self.emit(
                                        Instruction::new(Opcode::StoreVar)
                                            .with_operand1(Operand::Var(
                                                "__isset_result".to_string(),
                                            ))
                                            .with_operand2(Operand::Tmp(and_tmp)),
                                    );
                                    let reload = self.alloc_temp();
                                    self.emit(
                                        Instruction::new(Opcode::LoadVar)
                                            .with_operand1(Operand::Var(
                                                "__isset_result".to_string(),
                                            ))
                                            .with_result(reload),
                                    );
                                    return Ok(reload);
                                }
                            }
                        }
                        Ok(result_tmp)
                    } else {
                        // For non-variable args, evaluate and check not null
                        let val_tmp = self.compile_expr(first_arg)?;
                        let is_null = self.alloc_temp();
                        self.emit(
                            Instruction::new(Opcode::IsNull)
                                .with_operand1(Operand::Tmp(val_tmp))
                                .with_result(is_null),
                        );
                        let result_tmp = self.alloc_temp();
                        self.emit(
                            Instruction::new(Opcode::BoolNot)
                                .with_operand1(Operand::Tmp(is_null))
                                .with_result(result_tmp),
                        );
                        Ok(result_tmp)
                    }
                } else {
                    // No args, return false
                    let idx = self.add_constant(Zval::new_bool(false));
                    let result = self.alloc_temp();
                    self.emit(
                        Instruction::new(Opcode::ConstBool)
                            .with_operand1(Operand::Const(idx))
                            .with_result(result),
                    );
                    Ok(result)
                }
            }

            ExprKind::Empty { expr } => {
                let expr_tmp = self.compile_expr(expr)?;
                let result_tmp = self.alloc_temp();
                self.emit(
                    Instruction::new(Opcode::EmptyCheck)
                        .with_operand1(Operand::Tmp(expr_tmp))
                        .with_result(result_tmp),
                );
                Ok(result_tmp)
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

            ExprKind::List { .. } => {
                // List expressions should only appear as assignment targets.
                // If used standalone, return null.
                let result_tmp = self.alloc_temp();
                let null_idx = self.add_constant(Zval::new_null());
                self.emit(
                    Instruction::new(Opcode::ConstNull)
                        .with_operand1(Operand::Const(null_idx))
                        .with_result(result_tmp),
                );
                Ok(result_tmp)
            }

            ExprKind::Match { expr, arms } => {
                // Compile match expression as if-elseif-else chain with strict comparison
                let match_tmp = self.compile_expr(expr)?;
                let result_var = format!("__match_result_{}", self.temp_counter);

                // First pass: compute the starting PC of each arm by dry-compiling sizes
                // Actually, we can't know sizes ahead of time. Instead, record PCs as we go.
                let mut arm_start_pcs = Vec::new();
                let mut arm_jumps_to_end = Vec::new();
                // For each non-default arm, record (jump_instr_idx, target_arm_index)
                let mut next_arm_jumps = Vec::new();

                for (arm_idx, arm) in arms.iter().enumerate() {
                    arm_start_pcs.push(self.instructions.len());

                    if arm.is_default {
                        let body_tmp = self.compile_expr(&arm.body)?;
                        self.emit(
                            Instruction::new(Opcode::StoreVar)
                                .with_operand1(Operand::Var(result_var.clone()))
                                .with_operand2(Operand::Tmp(body_tmp)),
                        );
                    } else {
                        let mut pattern_match_jumps = Vec::new();

                        for pattern in &arm.patterns {
                            let pat_tmp = self.compile_expr(pattern)?;
                            let cmp_tmp = self.alloc_temp();
                            self.emit(
                                Instruction::new(Opcode::IsIdentical)
                                    .with_operand1(Operand::Tmp(match_tmp))
                                    .with_operand2(Operand::Tmp(pat_tmp))
                                    .with_result(cmp_tmp),
                            );
                            let match_jump = self.instructions.len();
                            self.emit(
                                Instruction::new(Opcode::JmpNZ)
                                    .with_operand1(Operand::Tmp(cmp_tmp))
                                    .with_operand2(Operand::JumpTarget(0)),
                            );
                            pattern_match_jumps.push(match_jump);
                        }

                        // None matched: will jump to next arm's start
                        let next_arm_jump = self.instructions.len();
                        self.emit(
                            Instruction::new(Opcode::Jmp).with_operand1(Operand::JumpTarget(0)),
                        );
                        next_arm_jumps.push((next_arm_jump, arm_idx + 1));

                        let body_pc = self.instructions.len();
                        let body_tmp = self.compile_expr(&arm.body)?;
                        self.emit(
                            Instruction::new(Opcode::StoreVar)
                                .with_operand1(Operand::Var(result_var.clone()))
                                .with_operand2(Operand::Tmp(body_tmp)),
                        );
                        // Jump to end after storing result
                        let jump_to_end = self.instructions.len();
                        self.emit(
                            Instruction::new(Opcode::Jmp).with_operand1(Operand::JumpTarget(0)), // patched to end_pc
                        );
                        arm_jumps_to_end.push(jump_to_end);

                        for jump_idx in pattern_match_jumps {
                            self.patch_jump_operand2(jump_idx, body_pc);
                        }
                    }
                }

                let end_pc = self.instructions.len();

                // Patch end jumps
                for jump_idx in arm_jumps_to_end {
                    self.patch_jump_operand1(jump_idx, end_pc);
                }

                // Patch next-arm jumps: each jumps to the start of its target arm,
                // or to end_pc if the target arm is beyond the list (shouldn't happen)
                for (jump_idx, target_arm_idx) in &next_arm_jumps {
                    let target = if *target_arm_idx < arm_start_pcs.len() {
                        arm_start_pcs[*target_arm_idx]
                    } else {
                        end_pc
                    };
                    self.patch_jump_operand1(*jump_idx, target);
                }

                let result_tmp = self.alloc_temp();
                self.emit(
                    Instruction::new(Opcode::LoadVar)
                        .with_operand1(Operand::Var(result_var))
                        .with_result(result_tmp),
                );

                Ok(result_tmp)
            }
            ExprKind::NamedArg { value, .. } => {
                // NamedArg should normally be handled by call compilation,
                // but if it leaks through, compile the inner value
                self.compile_expr(value)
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

    /// Patch a jump target in operand1 of an already-emitted instruction.
    fn patch_jump_operand1(&mut self, instruction_idx: usize, target: usize) {
        self.instructions[instruction_idx].operand1 = Some(Operand::JumpTarget(target));
    }

    /// Patch a jump target in operand2 of an already-emitted instruction.
    fn patch_jump_operand2(&mut self, instruction_idx: usize, target: usize) {
        self.instructions[instruction_idx].operand2 = Some(Operand::JumpTarget(target));
    }

    /// Patch all break/continue positions from a loop context.
    /// `break_target` is where break jumps to (loop end).
    /// `continue_target` is where continue jumps to (loop start or increment).
    fn patch_loop_jumps(
        &mut self,
        loop_ctx: LoopContext,
        break_target: usize,
        continue_target: usize,
    ) {
        for pos in loop_ctx.break_positions {
            self.patch_jump_operand1(pos, break_target);
        }
        for pos in loop_ctx.continue_positions {
            self.patch_jump_operand1(pos, continue_target);
        }
    }

    /// Scan __construct for promoted properties.
    /// Returns Vec of (Parameter, Property) pairs.
    fn collect_promoted_properties(
        &self,
        methods: &[Method],
    ) -> Vec<(Parameter, crate::zend::ast::Property)> {
        let mut result = Vec::new();
        for method in methods {
            if method.name == "__construct" {
                for param in &method.params {
                    if param.visibility.is_some() {
                        // This is a promoted property
                        let ast_prop = crate::zend::ast::Property {
                            visibility: param.visibility.unwrap(),
                            is_static: false,
                            is_readonly: param.is_readonly,
                            name: param.name.clone(),
                            type_decl: param.type_decl.clone(),
                            default_value: param.default_value.clone(),
                            attributes: Vec::new(),
                        };
                        result.push((param.clone(), ast_prop));
                    }
                }
                break;
            }
        }
        result
    }

    /// Evaluate a constant expression at compile time (for promoted property defaults).
    fn eval_constant_expr(&self, expr: &Expr) -> Option<Zval> {
        match &expr.kind {
            ExprKind::Literal(lit) => match lit {
                Literal::Null => Some(Zval::new_null()),
                Literal::Bool(b) => Some(Zval::new_bool(*b)),
                Literal::Long(n) => Some(Zval::new_long(*n)),
                Literal::Double(f) => Some(Zval::new_double(*f)),
                Literal::String(s) => Some(Zval::new_string(s.clone())),
            },
            ExprKind::Unary { op, operand } => {
                let val = self.eval_constant_expr(operand)?;
                match op {
                    crate::zend::ast::UnaryOp::Not => Some(Zval::new_bool(!val.to_bool())),
                    crate::zend::ast::UnaryOp::Minus => {
                        if let crate::zend::types::ZvalValue::Long(n) = &val.value {
                            Some(Zval::new_long(-n))
                        } else {
                            None
                        }
                    }
                    crate::zend::ast::UnaryOp::Plus => Some(val),
                }
            }
            _ => None,
        }
    }

    /// Compile a list of properties with default values into ClassProperty entries.
    fn compile_properties(
        &mut self,
        properties: &[Property],
    ) -> Result<Vec<ClassProperty>, CompileError> {
        let mut compiled = Vec::new();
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
            compiled.push(ClassProperty {
                name: prop.name.clone(),
                visibility: prop.visibility,
                is_static: prop.is_static,
                is_readonly: prop.is_readonly,
                default_value,
                attributes: prop
                    .attributes
                    .iter()
                    .map(|a| a.class_name.clone())
                    .collect(),
            });
        }
        Ok(compiled)
    }

    /// Compile a list of methods into ClassMethod entries.
    fn compile_methods(&mut self, methods: &[Method]) -> Result<Vec<ClassMethod>, CompileError> {
        let mut compiled = Vec::new();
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
            compiled.push(ClassMethod {
                name: method.name.clone(),
                visibility: method.visibility,
                is_static: method.is_static,
                params: method.params.iter().map(|p| p.name.clone()).collect(),
                instructions: method_compiler.instructions,
                constants: method_compiler.constants,
                exception_table: method_compiler.exception_table,
                attributes: method
                    .attributes
                    .iter()
                    .map(|a| a.class_name.clone())
                    .collect(),
            });
        }
        Ok(compiled)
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
        ExprKind::Ternary {
            condition,
            then_expr,
            else_expr,
        } => {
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
        ExprKind::PreIncrement(operand)
        | ExprKind::PreDecrement(operand)
        | ExprKind::PostIncrement(operand)
        | ExprKind::PostDecrement(operand) => {
            collect_variables(operand, vars);
        }
        ExprKind::NullCoalesce { left, right } => {
            collect_variables(left, vars);
            collect_variables(right, vars);
        }
        ExprKind::ArrayAppend { array } => {
            collect_variables(array, vars);
        }
        ExprKind::Cast { expr, .. } => {
            collect_variables(expr, vars);
        }
        ExprKind::Instanceof { expr, .. } => {
            collect_variables(expr, vars);
        }
        ExprKind::Isset { args } => {
            for arg in args {
                collect_variables(arg, vars);
            }
        }
        ExprKind::Empty { expr } => {
            collect_variables(expr, vars);
        }
        ExprKind::List { variables } => {
            for var_opt in variables {
                if let Some(var_expr) = var_opt {
                    collect_variables(var_expr, vars);
                }
            }
        }
        ExprKind::Match { expr, arms } => {
            collect_variables(expr, vars);
            for arm in arms {
                for pattern in &arm.patterns {
                    collect_variables(pattern, vars);
                }
                collect_variables(&arm.body, vars);
            }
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
        StatementKind::If {
            condition,
            then_block,
            elseif_blocks,
            else_block,
        } => {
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
        StatementKind::For {
            init,
            condition,
            increment,
            body,
        } => {
            for i in init {
                collect_variables(i, vars);
            }
            if let Some(c) = condition {
                collect_variables(c, vars);
            }
            for inc in increment {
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
        StatementKind::Interface { .. }
        | StatementKind::Trait { .. }
        | StatementKind::Enum { .. } => {
            // Don't recurse into interface/trait/enum definitions
        }
        StatementKind::NamespaceDecl { .. } | StatementKind::UseImport { .. } => {
            // No variables to collect
        }
        StatementKind::Switch {
            expr,
            cases,
            default,
        } => {
            collect_variables(expr, vars);
            for case in cases {
                collect_variables(&case.value, vars);
                for s in &case.body {
                    collect_variables_from_statement(s, vars);
                }
            }
            if let Some(body) = default {
                for s in body {
                    collect_variables_from_statement(s, vars);
                }
            }
        }
        StatementKind::DoWhile { body, condition } => {
            for s in body {
                collect_variables_from_statement(s, vars);
            }
            collect_variables(condition, vars);
        }
        StatementKind::ConstDecl { value, .. } => {
            collect_variables(value, vars);
        }
        StatementKind::Global { .. } | StatementKind::Unset { .. } => {
            // Global/unset don't introduce new variable references to collect
        }
        StatementKind::TryCatch {
            try_block,
            catches,
            finally_block,
        } => {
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
