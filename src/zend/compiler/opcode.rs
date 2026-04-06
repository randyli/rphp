use crate::zend::types::Zval;

/// Opcode definitions
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Opcode {
    // Literals and variables
    Nop,
    ConstLong,
    ConstDouble,
    ConstString,
    ConstBool,
    ConstNull,
    LoadVar,
    StoreVar,

    // Arithmetic operations
    Add,
    Sub,
    Mul,
    Div,
    Mod,

    // Comparison operations
    IsEqual,
    IsNotEqual,
    IsIdentical,
    IsNotIdentical,
    IsLess,
    IsGreater,
    IsLessOrEqual,
    IsGreaterOrEqual,

    // Logical operations
    BoolNot,
    BoolAnd,
    BoolOr,

    // String operations
    Concat,

    // Control flow
    Jmp,
    JmpZ,
    JmpNZ,
    Break,    // Break out of loop
    Continue, // Continue to next iteration

    // Function calls
    InitFcall,
    SendVal,
    SendNamed, // Named argument: operand2 = param name const
    DoFcall,
    Return,

    // Output
    Echo,

    // Array operations
    InitArray,        // Create empty array
    AddArrayElement,  // Add array element (value)
    AddArrayKeyValue, // Add key-value pair (key, value)
    ArrayFetch,       // Read array element $arr[index]
    ArrayStore,       // Write array element $arr[index] = value

    // Object operations
    NewObject,     // Create object instance: new ClassName()
    InitProperty,  // Initialize object property
    FetchProperty, // Read object property: $obj->property
    StoreProperty, // Write object property: $obj->property = value
    InitMethod,    // Initialize method call
    DoMethodCall,  // Execute method call

    // Static member operations
    FetchStaticProperty, // Read static property: ClassName::$property
    StoreStaticProperty, // Write static property: ClassName::$property = value
    InitStaticMethod,    // Initialize static method call
    DoStaticMethodCall,  // Execute static method call
    FetchClassConst,     // Read class constant or enum case: ClassName::CONST or Enum::Case

    // Closure operations
    CreateClosure, // Create closure from compiled data

    // Exception handling
    Throw,        // Throw exception object
    EnterCatch,   // Store exception into catch variable
    EnterFinally, // Enter finally block
    LeaveFinally, // Leave finally block, may re-throw pending exception

    // File inclusion
    IncludeOrEval, // Include/require file at runtime

    // Null check and spaceship comparison
    IsNull,    // Check if value is null, result is bool
    Spaceship, // Three-way comparison (<=>), result is -1, 0, or 1

    // Type casting and checks
    Cast,            // Cast value to target type (operand2 = type tag)
    InstanceofCheck, // Check if object is instance of class, result is bool

    // Language constructs
    IssetCheck,  // Check if variable is set and not null
    EmptyCheck,  // Check if value is empty
    UnsetVar,    // Remove variable from scope
    DefineConst, // Define a constant: name + value
    FetchConst,  // Fetch a constant by name
    BindGlobal,  // Bind a local variable to global scope
}

/// Instruction operand
#[derive(Debug, Clone)]
pub enum Operand {
    Const(usize),      // Constant pool index
    Var(String),       // Variable name
    Tmp(u32),          // Temporary variable index
    JumpTarget(usize), // Jump target (instruction index)
    Literal(i64),      // Immediate value
}

/// Instruction
#[derive(Debug, Clone)]
pub struct Instruction {
    pub opcode: Opcode,
    pub operand1: Option<Operand>,
    pub operand2: Option<Operand>,
    pub result: Option<u32>,
    pub lineno: u32, // Source code line number
}

impl Instruction {
    pub fn new(opcode: Opcode) -> Self {
        Instruction {
            opcode,
            operand1: None,
            operand2: None,
            result: None,
            lineno: 0,
        }
    }

    pub fn with_operand1(mut self, operand: Operand) -> Self {
        self.operand1 = Some(operand);
        self
    }

    pub fn with_operand2(mut self, operand: Operand) -> Self {
        self.operand2 = Some(operand);
        self
    }

    pub fn with_result(mut self, result: u32) -> Self {
        self.result = Some(result);
        self
    }

    pub fn with_lineno(mut self, lineno: u32) -> Self {
        self.lineno = lineno;
        self
    }
}

impl Default for Instruction {
    fn default() -> Self {
        Self {
            opcode: Opcode::Nop,
            operand1: None,
            operand2: None,
            result: None,
            lineno: 0,
        }
    }
}

/// Function entry
#[derive(Debug, Clone)]
pub struct FunctionEntry {
    pub name: String,
    pub params: Vec<String>,
    pub instructions: Vec<Instruction>,
    pub constants: Vec<Zval>,
    pub exception_table: Vec<ExceptionTableEntry>,
}

/// Class property
#[derive(Debug, Clone)]
pub struct ClassProperty {
    pub name: String,
    pub visibility: crate::zend::ast::Visibility,
    pub is_static: bool,
    pub is_readonly: bool,
    pub default_value: Option<Zval>,
    pub attributes: Vec<String>, // Simplified: just attribute class names
}

/// Class method
#[derive(Debug, Clone)]
pub struct ClassMethod {
    pub name: String,
    pub visibility: crate::zend::ast::Visibility,
    pub is_static: bool,
    pub params: Vec<String>,
    pub instructions: Vec<Instruction>,
    pub constants: Vec<Zval>,
    pub exception_table: Vec<ExceptionTableEntry>,
    pub attributes: Vec<String>, // Simplified: just attribute class names
}

/// Class entry
#[derive(Debug, Clone)]
pub struct ClassEntry {
    pub name: String,
    pub parent: Option<String>,  // Parent class name
    pub interfaces: Vec<String>, // Implemented interfaces
    pub is_abstract: bool,       // Whether this is an abstract class
    pub is_trait: bool,          // Whether this is a trait
    pub properties: Vec<ClassProperty>,
    pub methods: Vec<ClassMethod>,
    pub enum_cases: Vec<(String, Zval)>, // (case_name, value) for backed enums
}

/// Closure data - compiled anonymous function with captured variables
#[derive(Debug, Clone)]
pub struct ClosureData {
    pub params: Vec<String>,
    pub instructions: Vec<Instruction>,
    pub constants: Vec<Zval>,
    pub use_vars: Vec<String>, // names of variables to capture at creation time
}

/// Catch entry in exception table
#[derive(Debug, Clone)]
pub struct CatchTableEntry {
    pub class_names: Vec<String>, // Exception types to catch
    pub catch_start: usize,       // PC to jump to for this catch
    pub variable: String,         // Variable name for $e
}

/// Exception table entry - maps try block range to handlers
#[derive(Debug, Clone)]
pub struct ExceptionTableEntry {
    pub try_start: usize,                    // PC where try block starts
    pub try_end: usize,                      // PC where try block ends
    pub catch_entries: Vec<CatchTableEntry>, // Catch handlers
    pub finally_start: Option<usize>,        // PC where finally starts
    pub finally_end: Option<usize>,          // PC where finally ends
}

/// Compiled script
#[derive(Debug, Clone)]
pub struct CompiledScript {
    pub instructions: Vec<Instruction>,
    pub constants: Vec<Zval>,
    pub functions: Vec<FunctionEntry>,
    pub classes: Vec<ClassEntry>,
    pub closures: Vec<ClosureData>, // Compiled closures
    pub exception_table: Vec<ExceptionTableEntry>,
}
