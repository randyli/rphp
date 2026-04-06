use super::builtins;
use super::{WebContext, WebResponse};
use crate::error::RuntimeError;
use crate::zend::ast::Visibility;
use crate::zend::compiler::opcode::{ClosureData, ExceptionTableEntry};
use crate::zend::compiler::{
    ClassEntry, ClassMethod, CompiledScript, FunctionEntry, Instruction, Opcode, Operand,
    FOREACH_INDEX_PREFIX,
};
use crate::zend::types::zval::ClosureValue;
use crate::zend::types::{ArrayKey, ZendObject, Zval, ZvalValue};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

/// Include type constants matching compiler encoding in IncludeOrEval opcode.
#[allow(dead_code)]
const INCLUDE_TYPE_INCLUDE: i64 = 0;
const INCLUDE_TYPE_INCLUDE_ONCE: i64 = 1;
const INCLUDE_TYPE_REQUIRE: i64 = 2;
const INCLUDE_TYPE_REQUIRE_ONCE: i64 = 3;

pub struct ZendVM {
    // Execution context
    call_stack: Vec<ExecutionFrame>,
    current_frame: ExecutionFrame,

    // Global state
    global_symbol_table: HashMap<String, Zval>,
    functions: HashMap<String, FunctionEntry>,
    classes: HashMap<String, ClassEntry>,
    closures: Vec<ClosureData>,

    // Static member storage: ClassName -> PropertyName -> Value
    static_properties: HashMap<String, HashMap<String, Zval>>,

    // Constant pool
    constants: Vec<Zval>,

    // User-defined constants: const FOO = 42;
    user_constants: HashMap<String, Zval>,

    // Current class context (for resolving 'self')
    current_class: Option<String>,

    // Exception handling state
    current_exception: Option<Zval>, // Currently thrown exception
    in_finally: bool,                // Whether we're executing a finally block

    // File path of the currently executing script (for include resolution)
    script_path: Option<String>,

    // Already-included files (for include_once/require_once)
    included_files: HashSet<String>,

    // Web mode: output buffering and response metadata
    output_buffer: Option<Vec<u8>>, // None = CLI mode (direct stdout)
    response_headers: Vec<(String, String)>,
    response_code: u16,

    // Extension function lookup: function_name -> Arc<Extension>  (O(1) dispatch)
    extension_functions: HashMap<String, Arc<dyn crate::ext::Extension>>,

    // Cached debug flag (avoids repeated std::env::var calls per instruction)
    debug: bool,
}

struct ExecutionFrame {
    instructions: Vec<Instruction>,
    constants: Vec<Zval>, // Function-specific constants
    pc: usize,
    symbol_table: HashMap<String, Zval>,
    temp_vars: Vec<Zval>,
    return_value: Option<Zval>,

    // Function call preparation
    pending_call: Option<PendingCall>,
    // Method call preparation
    pending_method_call: Option<PendingMethodCall>,
    // Static method call preparation
    pending_static_method_call: Option<PendingStaticMethodCall>,

    // Exception table for this frame
    exception_table: Vec<ExceptionTableEntry>,
}

struct PendingCall {
    function_name: String,
    args: Vec<Zval>,
    named_args: Vec<(String, Zval)>,
}

struct PendingMethodCall {
    object: Zval,
    method_name: String,
    args: Vec<Zval>,
    named_args: Vec<(String, Zval)>,
}

struct PendingStaticMethodCall {
    class_name: String,
    method_name: String,
    args: Vec<Zval>,
    named_args: Vec<(String, Zval)>,
}

impl ExecutionFrame {
    fn new() -> Self {
        ExecutionFrame {
            instructions: Vec::new(),
            constants: Vec::new(),
            pc: 0,
            symbol_table: HashMap::new(),
            temp_vars: Vec::new(),
            return_value: None,
            pending_call: None,
            pending_method_call: None,
            pending_static_method_call: None,
            exception_table: Vec::new(),
        }
    }
}

impl ZendVM {
    pub fn new() -> Self {
        ZendVM {
            call_stack: Vec::new(),
            current_frame: ExecutionFrame::new(),
            global_symbol_table: HashMap::new(),
            functions: HashMap::new(),
            classes: HashMap::new(),
            closures: Vec::new(),
            static_properties: HashMap::new(),
            constants: Vec::new(),
            user_constants: HashMap::new(),
            current_class: None,
            current_exception: None,
            in_finally: false,
            script_path: None,
            included_files: HashSet::new(),
            output_buffer: None,
            response_headers: Vec::new(),
            response_code: 200,
            extension_functions: HashMap::new(),
            debug: std::env::var("RPHP_DEBUG").is_ok(),
        }
    }

    pub fn set_script_path(&mut self, path: &str) {
        self.script_path = Some(path.to_string());
    }

    /// Inject extensions (shared across requests via Arc).
    pub fn with_extensions(&mut self, extensions: Vec<Arc<dyn crate::ext::Extension>>) {
        let mut map = HashMap::new();
        for ext in &extensions {
            for func_name in ext.functions() {
                map.insert(func_name.to_string(), Arc::clone(ext));
            }
        }
        self.extension_functions = map;
    }

    /// Enable web mode: activates output buffering and injects superglobals.
    pub fn with_web_context(&mut self, ctx: WebContext) {
        use crate::zend::types::{ArrayKey, ZendArray};

        // Enable output buffering
        self.output_buffer = Some(Vec::new());

        // Build $_GET
        let mut get_array = ZendArray::new();
        for (k, v) in &ctx.get {
            get_array.insert(ArrayKey::String(k.clone()), Zval::new_string(v.clone()));
        }
        self.global_symbol_table
            .insert("_GET".to_string(), Zval::new_array_from(get_array));

        // Build $_POST
        let mut post_array = ZendArray::new();
        for (k, v) in &ctx.post {
            post_array.insert(ArrayKey::String(k.clone()), Zval::new_string(v.clone()));
        }
        self.global_symbol_table
            .insert("_POST".to_string(), Zval::new_array_from(post_array));

        // Build $_SERVER
        let mut server_array = ZendArray::new();
        for (k, v) in &ctx.server {
            server_array.insert(ArrayKey::String(k.clone()), Zval::new_string(v.clone()));
        }
        self.global_symbol_table
            .insert("_SERVER".to_string(), Zval::new_array_from(server_array));

        // Build $_COOKIE
        let mut cookie_array = ZendArray::new();
        for (k, v) in &ctx.cookies {
            cookie_array.insert(ArrayKey::String(k.clone()), Zval::new_string(v.clone()));
        }
        self.global_symbol_table
            .insert("_COOKIE".to_string(), Zval::new_array_from(cookie_array));
    }

    /// Execute script in web mode and return the collected response.
    pub fn execute_web(&mut self, script: CompiledScript) -> Result<WebResponse, RuntimeError> {
        self.execute(script)?;

        let body = self.output_buffer.take().unwrap_or_default();
        Ok(WebResponse {
            body,
            status_code: self.response_code,
            headers: std::mem::take(&mut self.response_headers),
        })
    }

    /// Add a response header (called by header() builtin).
    pub fn add_response_header(&mut self, name: String, value: String) {
        self.response_headers.push((name, value));
    }

    /// Set the HTTP response status code (called by http_response_code() builtin).
    pub fn set_response_code(&mut self, code: u16) {
        self.response_code = code;
    }

    /// Get the current HTTP response status code.
    pub fn get_response_code(&self) -> u16 {
        self.response_code
    }

    fn register_builtin_classes(&mut self) {
        use crate::zend::ast::Visibility;
        use crate::zend::compiler::ClassProperty;

        // Built-in Exception class
        let exception_class = ClassEntry {
            name: "Exception".to_string(),
            parent: None,
            interfaces: Vec::new(),
            is_abstract: false,
            is_trait: false,
            properties: vec![
                ClassProperty {
                    name: "message".to_string(),
                    visibility: Visibility::Protected,
                    is_static: false,
                    is_readonly: false,
                    default_value: Some(Zval::new_string("".to_string())),
                    attributes: Vec::new(),
                },
                ClassProperty {
                    name: "code".to_string(),
                    visibility: Visibility::Protected,
                    is_static: false,
                    is_readonly: false,
                    default_value: Some(Zval::new_long(0)),
                    attributes: Vec::new(),
                },
            ],
            methods: vec![
                // __construct($message = "", $code = 0)
                ClassMethod {
                    name: "__construct".to_string(),
                    visibility: Visibility::Public,
                    is_static: false,
                    params: vec!["message".to_string(), "code".to_string()],
                    instructions: vec![
                        // $this->message = $message
                        Instruction::new(Opcode::LoadVar)
                            .with_operand1(Operand::Var("this".to_string()))
                            .with_result(0),
                        Instruction::new(Opcode::LoadVar)
                            .with_operand1(Operand::Var("message".to_string()))
                            .with_result(1),
                        Instruction::new(Opcode::StoreProperty)
                            .with_operand1(Operand::Tmp(0))
                            .with_operand2(Operand::Const(0))
                            .with_result(1),
                        // $this->code = $code
                        Instruction::new(Opcode::LoadVar)
                            .with_operand1(Operand::Var("this".to_string()))
                            .with_result(2),
                        Instruction::new(Opcode::LoadVar)
                            .with_operand1(Operand::Var("code".to_string()))
                            .with_result(3),
                        Instruction::new(Opcode::StoreProperty)
                            .with_operand1(Operand::Tmp(2))
                            .with_operand2(Operand::Const(1))
                            .with_result(3),
                        // return
                        Instruction::new(Opcode::Return),
                    ],
                    constants: vec![
                        Zval::new_string("message".to_string()),
                        Zval::new_string("code".to_string()),
                    ],
                    exception_table: Vec::new(),
                    attributes: Vec::new(),
                },
                // getMessage()
                ClassMethod {
                    name: "getMessage".to_string(),
                    visibility: Visibility::Public,
                    is_static: false,
                    params: vec![],
                    instructions: vec![
                        Instruction::new(Opcode::LoadVar)
                            .with_operand1(Operand::Var("this".to_string()))
                            .with_result(0),
                        Instruction::new(Opcode::FetchProperty)
                            .with_operand1(Operand::Tmp(0))
                            .with_operand2(Operand::Const(0))
                            .with_result(1),
                        Instruction::new(Opcode::Return).with_operand1(Operand::Tmp(1)),
                    ],
                    constants: vec![Zval::new_string("message".to_string())],
                    exception_table: Vec::new(),
                    attributes: Vec::new(),
                },
                // getCode()
                ClassMethod {
                    name: "getCode".to_string(),
                    visibility: Visibility::Public,
                    is_static: false,
                    params: vec![],
                    instructions: vec![
                        Instruction::new(Opcode::LoadVar)
                            .with_operand1(Operand::Var("this".to_string()))
                            .with_result(0),
                        Instruction::new(Opcode::FetchProperty)
                            .with_operand1(Operand::Tmp(0))
                            .with_operand2(Operand::Const(0))
                            .with_result(1),
                        Instruction::new(Opcode::Return).with_operand1(Operand::Tmp(1)),
                    ],
                    constants: vec![Zval::new_string("code".to_string())],
                    exception_table: Vec::new(),
                    attributes: Vec::new(),
                },
            ],
            enum_cases: Vec::new(),
        };

        self.classes
            .insert("Exception".to_string(), exception_class);
    }

    pub fn execute(&mut self, script: CompiledScript) -> Result<(), RuntimeError> {
        // Register built-in classes first
        self.register_builtin_classes();

        // Initialization
        self.constants = script.constants.clone();

        // Register functions
        for func in script.functions {
            self.functions.insert(func.name.clone(), func);
        }

        // Register classes
        for class in script.classes {
            self.classes.insert(class.name.clone(), class);
        }

        // Register closures
        for closure_data in &script.closures {
            self.closures.push(closure_data.clone());
        }

        self.current_frame.instructions = script.instructions;
        self.current_frame.constants = script.constants; // Set frame constants
        self.current_frame.exception_table = script.exception_table;

        // Execute main loop
        self.run()
    }

    fn run(&mut self) -> Result<(), RuntimeError> {
        loop {
            if self.current_frame.pc >= self.current_frame.instructions.len() {
                break;
            }

            let instruction = self.current_frame.instructions[self.current_frame.pc].clone();
            self.current_frame.pc += 1;

            self.execute_instruction(instruction)?;
        }

        Ok(())
    }

    fn execute_instruction(&mut self, inst: Instruction) -> Result<(), RuntimeError> {
        if self.debug {
            eprintln!(
                "[DEBUG] Executing PC={}, inst={:?}",
                self.current_frame.pc - 1,
                inst
            );
        }
        match inst.opcode {
            Opcode::Nop => {}

            Opcode::ConstLong
            | Opcode::ConstDouble
            | Opcode::ConstString
            | Opcode::ConstBool
            | Opcode::ConstNull => {
                if let Some(Operand::Const(idx)) = inst.operand1 {
                    let value = self.current_frame.constants[idx].clone();
                    if let Some(result_idx) = inst.result {
                        self.set_temp(result_idx, value);
                    }
                }
            }

            Opcode::LoadVar => {
                if let Some(Operand::Var(name)) = inst.operand1 {
                    let value = self.get_var(&name, inst.lineno)?;
                    if let Some(result_idx) = inst.result {
                        self.set_temp(result_idx, value);
                    }
                }
            }

            Opcode::StoreVar => {
                if let (Some(Operand::Var(name)), Some(Operand::Tmp(tmp_idx))) =
                    (&inst.operand1, &inst.operand2)
                {
                    let value = self.get_temp(*tmp_idx, inst.lineno)?;
                    if self.debug {
                        eprintln!("[DEBUG] StoreVar {} <- {:?}", name, value);
                    }
                    self.set_var(name.clone(), value);
                }
            }

            Opcode::Add | Opcode::Sub | Opcode::Mul | Opcode::Div => {
                if let (Some(Operand::Tmp(left_idx)), Some(Operand::Tmp(right_idx))) =
                    (&inst.operand1, &inst.operand2)
                {
                    let left = self.get_temp(*left_idx, inst.lineno)?;
                    let right = self.get_temp(*right_idx, inst.lineno)?;
                    let result = match inst.opcode {
                        Opcode::Add => self.add_values(&left, &right)?,
                        Opcode::Sub => self.sub_values(&left, &right)?,
                        Opcode::Mul => self.mul_values(&left, &right)?,
                        Opcode::Div => self.div_values(&left, &right, inst.lineno)?,
                        _ => unreachable!(),
                    };

                    if let Some(result_idx) = inst.result {
                        self.set_temp(result_idx, result);
                    }
                }
            }

            Opcode::Mod => {
                if let (Some(Operand::Tmp(left_idx)), Some(Operand::Tmp(right_idx))) =
                    (&inst.operand1, &inst.operand2)
                {
                    let left = self.get_temp(*left_idx, inst.lineno)?;
                    let right = self.get_temp(*right_idx, inst.lineno)?;
                    let l = left.to_long();
                    let r = right.to_long();
                    if r == 0 {
                        return Err(RuntimeError::new(
                            "Division by zero".to_string(),
                            inst.lineno,
                        ));
                    }
                    let result = Zval::new_long(l % r);

                    if let Some(result_idx) = inst.result {
                        self.set_temp(result_idx, result);
                    }
                }
            }

            Opcode::IsEqual
            | Opcode::IsNotEqual
            | Opcode::IsIdentical
            | Opcode::IsNotIdentical
            | Opcode::IsLess
            | Opcode::IsGreater
            | Opcode::IsLessOrEqual
            | Opcode::IsGreaterOrEqual => {
                if let (Some(Operand::Tmp(left_idx)), Some(Operand::Tmp(right_idx))) =
                    (&inst.operand1, &inst.operand2)
                {
                    let left = self.get_temp(*left_idx, inst.lineno)?;
                    let right = self.get_temp(*right_idx, inst.lineno)?;
                    let result = self.compare_values(&left, &right, inst.opcode, inst.lineno)?;

                    if let Some(result_idx) = inst.result {
                        self.set_temp(result_idx, result);
                    }
                }
            }

            Opcode::BoolNot => {
                if let Some(Operand::Tmp(operand_idx)) = inst.operand1 {
                    let operand = self.get_temp(operand_idx, inst.lineno)?;
                    let result = Zval::new_bool(!operand.to_bool());

                    if let Some(result_idx) = inst.result {
                        self.set_temp(result_idx, result);
                    }
                }
            }

            Opcode::BoolAnd => {
                if let (Some(Operand::Tmp(left_idx)), Some(Operand::Tmp(right_idx))) =
                    (&inst.operand1, &inst.operand2)
                {
                    let left = self.get_temp(*left_idx, inst.lineno)?;
                    let right = self.get_temp(*right_idx, inst.lineno)?;
                    let result = Zval::new_bool(left.to_bool() && right.to_bool());

                    if let Some(result_idx) = inst.result {
                        self.set_temp(result_idx, result);
                    }
                }
            }

            Opcode::BoolOr => {
                if let (Some(Operand::Tmp(left_idx)), Some(Operand::Tmp(right_idx))) =
                    (&inst.operand1, &inst.operand2)
                {
                    let left = self.get_temp(*left_idx, inst.lineno)?;
                    let right = self.get_temp(*right_idx, inst.lineno)?;
                    let result = Zval::new_bool(left.to_bool() || right.to_bool());

                    if let Some(result_idx) = inst.result {
                        self.set_temp(result_idx, result);
                    }
                }
            }

            Opcode::Concat => {
                if let (Some(Operand::Tmp(left_idx)), Some(Operand::Tmp(right_idx))) =
                    (&inst.operand1, &inst.operand2)
                {
                    let left = self.get_temp(*left_idx, inst.lineno)?;
                    let right = self.get_temp(*right_idx, inst.lineno)?;
                    let result = Zval::new_string(left.to_string() + &right.to_string());

                    if let Some(result_idx) = inst.result {
                        self.set_temp(result_idx, result);
                    }
                }
            }

            Opcode::Echo => {
                if let Some(Operand::Tmp(tmp_idx)) = inst.operand1 {
                    let value = self.get_temp(tmp_idx, inst.lineno)?;
                    if self.debug {
                        eprintln!("[DEBUG] Echo value: {:?}", value);
                    }
                    let text = value.to_string();
                    match &mut self.output_buffer {
                        Some(buf) => buf.extend_from_slice(text.as_bytes()),
                        None => print!("{}", text),
                    }
                }
            }

            Opcode::InitArray => {
                // Create empty array
                if let Some(result_idx) = inst.result {
                    let array = Zval::new_array();
                    self.set_temp(result_idx, array);
                }
            }

            Opcode::AddArrayElement => {
                // Add value element to array: arr[] = value
                if let (Some(Operand::Tmp(array_idx)), Some(Operand::Tmp(value_idx))) =
                    (&inst.operand1, &inst.operand2)
                {
                    let value = self.get_temp(*value_idx, inst.lineno)?;
                    let array = self.get_temp(*array_idx, inst.lineno)?;

                    if let ZvalValue::Array(arr_rc) = &array.value {
                        arr_rc.borrow_mut().push(value);
                    } else {
                        return Err(RuntimeError::new(
                            format!("Type error: expected array, found {:?}", array.type_info),
                            inst.lineno,
                        ));
                    }
                }
            }

            Opcode::AddArrayKeyValue => {
                // Add key-value pair to array: arr[key] = value
                // result stores array_tmp, operand1 is key, operand2 is value
                if let (
                    Some(result_idx),
                    Some(Operand::Tmp(key_idx)),
                    Some(Operand::Tmp(value_idx)),
                ) = (inst.result, &inst.operand1, &inst.operand2)
                {
                    let key_zval = self.get_temp(*key_idx, inst.lineno)?;
                    let value = self.get_temp(*value_idx, inst.lineno)?;
                    let array = self.get_temp(result_idx, inst.lineno)?;

                    // Convert key to ArrayKey
                    let key = match &key_zval.value {
                        ZvalValue::Long(l) => crate::zend::types::ArrayKey::Long(*l),
                        ZvalValue::String(s) => {
                            crate::zend::types::ArrayKey::String(s.borrow().val.clone())
                        }
                        _ => crate::zend::types::ArrayKey::String(key_zval.to_string()),
                    };

                    if let ZvalValue::Array(arr_rc) = &array.value {
                        arr_rc.borrow_mut().insert(key, value);
                    } else {
                        return Err(RuntimeError::new(
                            format!("Type error: expected array, found {:?}", array.type_info),
                            inst.lineno,
                        ));
                    }
                }
            }

            Opcode::ArrayFetch => {
                // Read array element: $arr[index]
                if let (
                    Some(Operand::Tmp(array_idx)),
                    Some(Operand::Tmp(index_idx)),
                    Some(result_idx),
                ) = (&inst.operand1, &inst.operand2, inst.result)
                {
                    let index_zval = self.get_temp(*index_idx, inst.lineno)?;
                    let array = self.get_temp(*array_idx, inst.lineno)?;

                    // Convert index to ArrayKey
                    let key = match &index_zval.value {
                        ZvalValue::Long(l) => crate::zend::types::ArrayKey::Long(*l),
                        ZvalValue::String(s) => {
                            crate::zend::types::ArrayKey::String(s.borrow().val.clone())
                        }
                        _ => crate::zend::types::ArrayKey::String(index_zval.to_string()),
                    };

                    if let ZvalValue::Array(arr_rc) = &array.value {
                        let value = arr_rc
                            .borrow()
                            .get(&key)
                            .cloned()
                            .unwrap_or_else(|| Zval::new_null());
                        self.set_temp(result_idx, value);
                    } else {
                        return Err(RuntimeError::new(
                            format!("Type error: expected array, found {:?}", array.type_info),
                            inst.lineno,
                        ));
                    }
                }
            }

            Opcode::ArrayStore => {
                // Write array element: $arr[index] = value
                // result stores array_tmp, operand1 is index, operand2 is value
                if let (
                    Some(result_idx),
                    Some(Operand::Tmp(index_idx)),
                    Some(Operand::Tmp(value_idx)),
                ) = (inst.result, &inst.operand1, &inst.operand2)
                {
                    let index_zval = self.get_temp(*index_idx, inst.lineno)?;
                    let value = self.get_temp(*value_idx, inst.lineno)?;
                    let array = self.get_temp(result_idx, inst.lineno)?;

                    // Convert index to ArrayKey
                    let key = match &index_zval.value {
                        ZvalValue::Long(l) => crate::zend::types::ArrayKey::Long(*l),
                        ZvalValue::String(s) => {
                            crate::zend::types::ArrayKey::String(s.borrow().val.clone())
                        }
                        _ => crate::zend::types::ArrayKey::String(index_zval.to_string()),
                    };

                    if let ZvalValue::Array(arr_rc) = &array.value {
                        arr_rc.borrow_mut().insert(key, value);
                    } else {
                        return Err(RuntimeError::new(
                            format!("Type error: expected array, found {:?}", array.type_info),
                            inst.lineno,
                        ));
                    }
                }
            }

            Opcode::Jmp => {
                if let Some(Operand::JumpTarget(target)) = inst.operand1 {
                    self.current_frame.pc = target;
                }
            }

            Opcode::Break => {
                // Break jumps to loop end position
                if let Some(Operand::JumpTarget(target)) = inst.operand1 {
                    self.current_frame.pc = target;
                }
            }

            Opcode::Continue => {
                // Continue jumps to loop continue position (loop start or increment)
                if let Some(Operand::JumpTarget(target)) = inst.operand1 {
                    self.current_frame.pc = target;
                }
            }

            Opcode::JmpZ => {
                if let (Some(Operand::Tmp(tmp_idx)), Some(Operand::JumpTarget(target))) =
                    (&inst.operand1, &inst.operand2)
                {
                    let value = self.get_temp(*tmp_idx, inst.lineno)?;
                    if !value.to_bool() {
                        self.current_frame.pc = *target;
                    }
                }
            }

            Opcode::JmpNZ => {
                if let (Some(Operand::Tmp(tmp_idx)), Some(Operand::JumpTarget(target))) =
                    (&inst.operand1, &inst.operand2)
                {
                    let value = self.get_temp(*tmp_idx, inst.lineno)?;
                    if value.to_bool() {
                        self.current_frame.pc = *target;
                    }
                }
            }

            Opcode::InitFcall => {
                if let Some(Operand::Var(func_name)) = inst.operand1 {
                    self.current_frame.pending_call = Some(PendingCall {
                        function_name: func_name,
                        args: Vec::new(),
                        named_args: Vec::new(),
                    });
                }
            }

            Opcode::SendVal => {
                if let Some(Operand::Tmp(tmp_idx)) = inst.operand1 {
                    let value = self.get_temp(tmp_idx, inst.lineno)?;
                    // Try to add to static method call first, then method call, then function call
                    if let Some(ref mut static_call) = self.current_frame.pending_static_method_call
                    {
                        static_call.args.push(value);
                    } else if let Some(ref mut method_call) = self.current_frame.pending_method_call
                    {
                        method_call.args.push(value);
                    } else if let Some(ref mut call) = self.current_frame.pending_call {
                        call.args.push(value);
                    }
                }
            }

            Opcode::SendNamed => {
                if let (Some(Operand::Tmp(tmp_idx)), Some(Operand::Const(name_idx))) =
                    (&inst.operand1, &inst.operand2)
                {
                    let value = self.get_temp(*tmp_idx, inst.lineno)?;
                    let name_zval = self.current_frame.constants[*name_idx].clone();
                    let name = name_zval.to_string();
                    if let Some(ref mut static_call) = self.current_frame.pending_static_method_call
                    {
                        static_call.named_args.push((name, value));
                    } else if let Some(ref mut method_call) = self.current_frame.pending_method_call
                    {
                        method_call.named_args.push((name, value));
                    } else if let Some(ref mut call) = self.current_frame.pending_call {
                        call.named_args.push((name, value));
                    }
                }
            }

            Opcode::DoFcall => {
                if let Some(call) = self.current_frame.pending_call.take() {
                    let result = self.call_function(
                        &call.function_name,
                        call.args,
                        call.named_args,
                        inst.lineno,
                    )?;
                    if self.debug {
                        eprintln!("[DEBUG] DoFcall got return value: {:?}", result);
                    }
                    if let Some(result_idx) = inst.result {
                        self.set_temp(result_idx, result);
                    }
                }
            }

            Opcode::Return => {
                if let Some(Operand::Tmp(tmp_idx)) = inst.operand1 {
                    let value = self.get_temp(tmp_idx, inst.lineno)?;
                    if self.debug {
                        eprintln!("[DEBUG] Return setting return_value to: {:?}", value);
                    }
                    self.current_frame.return_value = Some(value);
                } else {
                    if self.debug {
                        eprintln!("[DEBUG] Return setting return_value to: Null");
                    }
                    self.current_frame.return_value = Some(Zval::new_null());
                }

                // Set PC out of range to immediately exit run() loop
                self.current_frame.pc = self.current_frame.instructions.len();
            }

            Opcode::NewObject => {
                // Create new object: new ClassName()
                if let (Some(Operand::Const(class_name_idx)), Some(result_idx)) =
                    (&inst.operand1, inst.result)
                {
                    let class_name_zval = self.current_frame.constants[*class_name_idx].clone();
                    let class_name = class_name_zval.to_string();

                    // Find class definition with namespace fallback
                    let class_entry = self.resolve_class(&class_name).cloned();

                    if let Some(class_entry) = class_entry {
                        // Check if class is abstract
                        if class_entry.is_abstract {
                            return Err(RuntimeError::new(
                                format!("Cannot instantiate abstract class '{}'", class_name),
                                inst.lineno,
                            ));
                        }

                        // Check if class is a trait
                        if class_entry.is_trait {
                            return Err(RuntimeError::new(
                                format!("Cannot instantiate trait '{}'", class_name),
                                inst.lineno,
                            ));
                        }

                        // Collect readonly property names from parent and self
                        let mut readonly_props = std::collections::HashSet::new();
                        if let Some(parent_name) = &class_entry.parent {
                            if let Some(parent_entry) = self.classes.get(parent_name) {
                                for prop in &parent_entry.properties {
                                    if prop.is_readonly {
                                        readonly_props.insert(prop.name.clone());
                                    }
                                }
                            }
                        }
                        for prop in &class_entry.properties {
                            if prop.is_readonly {
                                readonly_props.insert(prop.name.clone());
                            }
                        }

                        // Create new object with readonly info
                        let obj =
                            Zval::new_object_with_readonly(class_name.clone(), readonly_props);

                        // Initialize default property values (including inherited from parent class)
                        if let ZvalValue::Object(obj_rc) = &obj.value {
                            let mut obj_ref = obj_rc.borrow_mut();

                            // First initialize parent class properties
                            if let Some(parent_name) = &class_entry.parent {
                                if let Some(parent_entry) = self.classes.get(parent_name).cloned() {
                                    for prop in &parent_entry.properties {
                                        let default_value = prop
                                            .default_value
                                            .clone()
                                            .unwrap_or_else(|| Zval::new_null());
                                        obj_ref
                                            .set_default_property(prop.name.clone(), default_value);
                                    }
                                }
                            }

                            // Then initialize own properties (can override parent class properties)
                            for prop in &class_entry.properties {
                                let default_value = prop
                                    .default_value
                                    .clone()
                                    .unwrap_or_else(|| Zval::new_null());
                                obj_ref.set_default_property(prop.name.clone(), default_value);
                            }
                        }

                        self.set_temp(result_idx, obj);
                    } else {
                        return Err(RuntimeError::new(
                            format!("Class '{}' not found", class_name),
                            inst.lineno,
                        ));
                    }
                }
            }

            Opcode::FetchProperty => {
                // Read object property: $obj->property
                if let (
                    Some(Operand::Tmp(obj_idx)),
                    Some(Operand::Const(prop_name_idx)),
                    Some(result_idx),
                ) = (&inst.operand1, &inst.operand2, inst.result)
                {
                    let obj = self.get_temp(*obj_idx, inst.lineno)?;
                    let prop_name_zval = self.current_frame.constants[*prop_name_idx].clone();
                    let prop_name = prop_name_zval.to_string();

                    if let ZvalValue::Object(obj_rc) = &obj.value {
                        let obj_ref = obj_rc.borrow();
                        let value = obj_ref
                            .get_property(&prop_name)
                            .cloned()
                            .unwrap_or_else(|| Zval::new_null());
                        self.set_temp(result_idx, value);
                    } else {
                        return Err(RuntimeError::new(
                            format!("Type error: expected object, found {:?}", obj.type_info),
                            inst.lineno,
                        ));
                    }
                }
            }

            Opcode::StoreProperty => {
                // Write object property: $obj->property = value
                // operand1: object tmp, operand2: property name const, result: value tmp
                if let (
                    Some(Operand::Tmp(obj_idx)),
                    Some(Operand::Const(prop_name_idx)),
                    Some(value_idx),
                ) = (&inst.operand1, &inst.operand2, inst.result)
                {
                    let obj = self.get_temp(*obj_idx, inst.lineno)?;
                    let prop_name_zval = self.current_frame.constants[*prop_name_idx].clone();
                    let prop_name = prop_name_zval.to_string();
                    let value = self.get_temp(value_idx, inst.lineno)?;

                    if let ZvalValue::Object(obj_rc) = &obj.value {
                        let mut obj_ref = obj_rc.borrow_mut();
                        if let Err(msg) = obj_ref.set_property(prop_name, value) {
                            return Err(RuntimeError::new(msg, inst.lineno));
                        }
                    } else {
                        return Err(RuntimeError::new(
                            format!("Type error: expected object, found {:?}", obj.type_info),
                            inst.lineno,
                        ));
                    }
                }
            }

            Opcode::InitMethod => {
                // Initialize method call: $obj->method
                if let (Some(Operand::Tmp(obj_idx)), Some(Operand::Const(method_name_idx))) =
                    (&inst.operand1, &inst.operand2)
                {
                    let obj = self.get_temp(*obj_idx, inst.lineno)?;
                    let method_name_zval = self.current_frame.constants[*method_name_idx].clone();
                    let method_name = method_name_zval.to_string();

                    self.current_frame.pending_method_call = Some(PendingMethodCall {
                        object: obj,
                        method_name,
                        args: Vec::new(),
                        named_args: Vec::new(),
                    });
                }
            }

            Opcode::DoMethodCall => {
                // Execute method call
                if let Some(method_call) = self.current_frame.pending_method_call.take() {
                    let result = self.call_method(
                        method_call.object,
                        &method_call.method_name,
                        method_call.args,
                        method_call.named_args,
                        inst.lineno,
                    )?;
                    if let Some(result_idx) = inst.result {
                        self.set_temp(result_idx, result);
                    }
                }
            }

            Opcode::FetchStaticProperty => {
                // Read static property: ClassName::$property or self::$property
                if let (Some(Operand::Const(class_idx)), Some(Operand::Const(prop_idx))) =
                    (&inst.operand1, &inst.operand2)
                {
                    let class_name_val = &self.current_frame.constants[*class_idx];
                    let class_name = match &class_name_val.value {
                        ZvalValue::String(s) => s.borrow().val.clone(),
                        _ => {
                            return Err(RuntimeError::new(
                                "Expected string for class name".to_string(),
                                inst.lineno,
                            ))
                        }
                    };

                    // Resolve 'self' to current class
                    let resolved_class = if class_name == "self" {
                        self.current_class
                            .as_ref()
                            .ok_or_else(|| {
                                RuntimeError::new(
                                    "'self' used outside class context".to_string(),
                                    inst.lineno,
                                )
                            })?
                            .clone()
                    } else {
                        class_name
                    };

                    let prop_name_val = &self.current_frame.constants[*prop_idx];
                    let prop_name = match &prop_name_val.value {
                        ZvalValue::String(s) => s.borrow().val.clone(),
                        _ => {
                            return Err(RuntimeError::new(
                                "Expected string for property name".to_string(),
                                inst.lineno,
                            ))
                        }
                    };

                    // Initialize static properties for class if not exists
                    if !self.static_properties.contains_key(&resolved_class) {
                        self.initialize_static_properties(&resolved_class)?;
                    }

                    // Get static property value
                    let value = self
                        .static_properties
                        .get(&resolved_class)
                        .and_then(|props| props.get(&prop_name))
                        .cloned()
                        .unwrap_or_else(|| Zval::new_null());

                    if let Some(result_idx) = inst.result {
                        self.set_temp(result_idx, value);
                    }
                }
            }

            Opcode::StoreStaticProperty => {
                // Write static property: ClassName::$property = value
                // TODO: Implement static property assignment
                // For now, this opcode is not used
            }

            Opcode::InitStaticMethod => {
                // Initialize static method call: ClassName::method() or self::method()
                if let (Some(Operand::Const(class_idx)), Some(Operand::Const(method_idx))) =
                    (&inst.operand1, &inst.operand2)
                {
                    let class_name_val = &self.current_frame.constants[*class_idx];
                    let class_name = match &class_name_val.value {
                        ZvalValue::String(s) => s.borrow().val.clone(),
                        _ => {
                            return Err(RuntimeError::new(
                                "Expected string for class name".to_string(),
                                inst.lineno,
                            ))
                        }
                    };

                    let method_name_val = &self.current_frame.constants[*method_idx];
                    let method_name = match &method_name_val.value {
                        ZvalValue::String(s) => s.borrow().val.clone(),
                        _ => {
                            return Err(RuntimeError::new(
                                "Expected string for method name".to_string(),
                                inst.lineno,
                            ))
                        }
                    };

                    self.current_frame.pending_static_method_call = Some(PendingStaticMethodCall {
                        class_name,
                        method_name,
                        args: Vec::new(),
                        named_args: Vec::new(),
                    });
                }
            }

            Opcode::DoStaticMethodCall => {
                // Execute static method call
                if let Some(static_call) = self.current_frame.pending_static_method_call.take() {
                    // Resolve 'self' to current class
                    let resolved_class = if static_call.class_name == "self" {
                        self.current_class
                            .as_ref()
                            .ok_or_else(|| {
                                RuntimeError::new(
                                    "'self' used outside class context".to_string(),
                                    inst.lineno,
                                )
                            })?
                            .clone()
                    } else {
                        static_call.class_name.clone()
                    };

                    let result = self.call_static_method(
                        &resolved_class,
                        &static_call.method_name,
                        static_call.args,
                        static_call.named_args,
                        inst.lineno,
                    )?;
                    if let Some(result_idx) = inst.result {
                        self.set_temp(result_idx, result);
                    }
                }
            }

            Opcode::FetchClassConst => {
                // Fetch class constant or enum case: ClassName::CONST or EnumName::Case
                if let (
                    Some(Operand::Const(class_idx)),
                    Some(Operand::Const(const_idx)),
                    Some(result_idx),
                ) = (&inst.operand1, &inst.operand2, inst.result)
                {
                    let class_name_val = &self.current_frame.constants[*class_idx];
                    let class_name = match &class_name_val.value {
                        ZvalValue::String(s) => s.borrow().val.clone(),
                        _ => {
                            return Err(RuntimeError::new(
                                "Expected string for class name".to_string(),
                                inst.lineno,
                            ))
                        }
                    };
                    let const_name_val = &self.current_frame.constants[*const_idx];
                    let const_name = match &const_name_val.value {
                        ZvalValue::String(s) => s.borrow().val.clone(),
                        _ => {
                            return Err(RuntimeError::new(
                                "Expected string for constant name".to_string(),
                                inst.lineno,
                            ))
                        }
                    };

                    // Check if it's an enum class and the const_name is a case
                    if let Some(class_entry) = self.classes.get(&class_name) {
                        // For now, treat enum cases specially - check if class looks like an enum (has __construct as private)
                        let is_enum = class_entry.methods.iter().any(|m| {
                            m.name == "__construct" && m.visibility == Visibility::Private
                        });
                        if is_enum {
                            // Look up case value from enum_cases
                            let case_value = class_entry
                                .enum_cases
                                .iter()
                                .find(|(name, _)| name == &const_name)
                                .map(|(_, v)| v.clone())
                                .unwrap_or_else(|| Zval::new_null());

                            // Create an enum case instance
                            let obj_rc = Rc::new(RefCell::new(ZendObject::new(class_name.clone())));
                            let mut obj_ref = obj_rc.borrow_mut();
                            // Store case name as a property for identification
                            obj_ref
                                .properties
                                .insert("name".to_string(), Zval::new_string(const_name.clone()));
                            // Store case value for backed enums
                            if let ZvalValue::Null = &case_value.value {
                                // pure enum case, no value to store
                            } else {
                                obj_ref.properties.insert("value".to_string(), case_value);
                            }
                            drop(obj_ref);
                            let obj_val = ZvalValue::Object(obj_rc);
                            let mut result_zval = Zval::new_null();
                            result_zval.value = obj_val;
                            self.set_temp(result_idx, result_zval);
                        } else {
                            // Regular class constant - not yet implemented
                            self.set_temp(result_idx, Zval::new_null());
                        }
                    } else {
                        return Err(RuntimeError::new(
                            format!("Class '{}' not found", class_name),
                            inst.lineno,
                        ));
                    }
                }
            }

            Opcode::CreateClosure => {
                // Create closure from compiled data
                if let (Some(Operand::Const(closure_idx)), Some(result_idx)) =
                    (&inst.operand1, inst.result)
                {
                    let closure_data = self.closures[*closure_idx].clone();

                    // Capture variables from current scope
                    let mut captured = HashMap::new();
                    for var_name in &closure_data.use_vars {
                        if let Some(val) = self.current_frame.symbol_table.get(var_name as &str) {
                            captured.insert(var_name.clone(), val.clone());
                        } else if let Some(val) = self.global_symbol_table.get(var_name as &str) {
                            captured.insert(var_name.clone(), val.clone());
                        }
                    }

                    let closure_val = ClosureValue {
                        params: closure_data.params.clone(),
                        instructions: closure_data.instructions.clone(),
                        constants: closure_data.constants.clone(),
                        captured_vars: captured,
                    };

                    self.set_temp(result_idx, Zval::new_closure(closure_val));
                }
            }

            Opcode::InitProperty => {
                // Initialize object property (not needed for now, already handled in NewObject)
            }

            Opcode::Throw => {
                if let Some(Operand::Tmp(tmp_idx)) = inst.operand1 {
                    let exception = self.get_temp(tmp_idx, inst.lineno)?;
                    // Verify it's an object
                    if !matches!(&exception.value, ZvalValue::Object(_)) {
                        return Err(RuntimeError::new(
                            "Cannot throw a non-object".to_string(),
                            inst.lineno,
                        ));
                    }
                    self.current_exception = Some(exception);
                    let handled = self.handle_exception()?;
                    if !handled {
                        // No handler in current frame, exit run() to unwind
                        self.current_frame.pc = self.current_frame.instructions.len();
                    }
                }
            }

            Opcode::EnterCatch => {
                // Store exception into catch variable
                if let Some(Operand::Var(var_name)) = inst.operand1 {
                    if let Some(exception) = self.current_exception.take() {
                        self.current_frame.symbol_table.insert(var_name, exception);
                    }
                }
            }

            Opcode::EnterFinally => {
                self.in_finally = true;
            }

            Opcode::LeaveFinally => {
                self.in_finally = false;
                // If there's a pending exception, re-throw it
                if self.current_exception.is_some() {
                    let handled = self.handle_exception()?;
                    if !handled {
                        // Exit run() to continue unwinding
                        self.current_frame.pc = self.current_frame.instructions.len();
                    }
                }
            }

            Opcode::IncludeOrEval => {
                if let (Some(Operand::Tmp(path_idx)), Some(Operand::Const(type_idx))) =
                    (&inst.operand1, &inst.operand2)
                {
                    let path_zval = self.get_temp(*path_idx, inst.lineno)?;
                    let file_path_raw = path_zval.to_string();
                    let type_val = self.current_frame.constants[*type_idx].to_long();

                    let result = self.execute_include(&file_path_raw, type_val, inst.lineno)?;
                    if let Some(result_idx) = inst.result {
                        self.set_temp(result_idx, result);
                    }
                }
            }

            Opcode::IsNull => {
                if let Some(Operand::Tmp(operand_idx)) = inst.operand1 {
                    let operand = self.get_temp(operand_idx, inst.lineno)?;
                    let is_null = matches!(&operand.value, ZvalValue::Null);
                    if let Some(result_idx) = inst.result {
                        self.set_temp(result_idx, Zval::new_bool(is_null));
                    }
                }
            }

            Opcode::Spaceship => {
                if let (Some(Operand::Tmp(left_idx)), Some(Operand::Tmp(right_idx))) =
                    (&inst.operand1, &inst.operand2)
                {
                    let left = self.get_temp(*left_idx, inst.lineno)?;
                    let right = self.get_temp(*right_idx, inst.lineno)?;

                    let result = match (&left.value, &right.value) {
                        (ZvalValue::Long(l), ZvalValue::Long(r)) => {
                            if l < r {
                                -1
                            } else if l > r {
                                1
                            } else {
                                0
                            }
                        }
                        (ZvalValue::Double(l), ZvalValue::Double(r)) => {
                            if l < r {
                                -1.0 as i64
                            } else if l > r {
                                1
                            } else {
                                0
                            }
                        }
                        (ZvalValue::Long(l), ZvalValue::Double(r)) => {
                            let l = *l as f64;
                            if l < *r {
                                -1
                            } else if l > *r {
                                1
                            } else {
                                0
                            }
                        }
                        (ZvalValue::Double(l), ZvalValue::Long(r)) => {
                            let r = *r as f64;
                            if *l < r {
                                -1
                            } else if *l > r {
                                1
                            } else {
                                0
                            }
                        }
                        (ZvalValue::String(l), ZvalValue::String(r)) => {
                            let l_str = l.borrow().val.clone();
                            let r_str = r.borrow().val.clone();
                            match l_str.cmp(&r_str) {
                                std::cmp::Ordering::Less => -1,
                                std::cmp::Ordering::Equal => 0,
                                std::cmp::Ordering::Greater => 1,
                            }
                        }
                        _ => {
                            let l = left.to_long();
                            let r = right.to_long();
                            if l < r {
                                -1
                            } else if l > r {
                                1
                            } else {
                                0
                            }
                        }
                    };

                    if let Some(result_idx) = inst.result {
                        self.set_temp(result_idx, Zval::new_long(result));
                    }
                }
            }

            Opcode::Cast => {
                if let (Some(Operand::Tmp(expr_idx)), Some(Operand::Const(type_idx))) =
                    (&inst.operand1, &inst.operand2)
                {
                    let val = self.get_temp(*expr_idx, inst.lineno)?;
                    let type_tag = self.get_constant(*type_idx, inst.lineno)?.to_long();
                    let casted = match type_tag {
                        0 => Zval::new_long(val.to_long()),     // (int)
                        1 => Zval::new_double(val.to_double()), // (float)
                        2 => Zval::new_string(val.to_string()), // (string)
                        3 => Zval::new_bool(val.to_bool()),     // (bool)
                        4 => {
                            // (array) — wrap scalar in array
                            match &val.value {
                                ZvalValue::Array(_) => val,
                                _ => {
                                    let arr = Zval::new_array();
                                    if let ZvalValue::Array(ref a) = arr.value {
                                        a.borrow_mut().push(val);
                                    }
                                    arr
                                }
                            }
                        }
                        _ => val,
                    };
                    if let Some(result_idx) = inst.result {
                        self.set_temp(result_idx, casted);
                    }
                }
            }

            Opcode::InstanceofCheck => {
                if let (Some(Operand::Tmp(expr_idx)), Some(Operand::Const(class_idx))) =
                    (&inst.operand1, &inst.operand2)
                {
                    let val = self.get_temp(*expr_idx, inst.lineno)?;
                    let class_name = self.get_constant(*class_idx, inst.lineno)?.to_string();
                    let result = match &val.value {
                        ZvalValue::Object(obj) => {
                            let obj_class = obj.borrow().class_name.clone();
                            self.is_class_or_subclass(&obj_class, &class_name)
                        }
                        _ => false,
                    };
                    if let Some(result_idx) = inst.result {
                        self.set_temp(result_idx, Zval::new_bool(result));
                    }
                }
            }

            Opcode::IssetCheck => {
                if let Some(Operand::Var(name)) = inst.operand1 {
                    let is_set = self
                        .current_frame
                        .symbol_table
                        .get(&name)
                        .or_else(|| self.global_symbol_table.get(&name))
                        .map(|v| !matches!(v.value, ZvalValue::Null))
                        .unwrap_or(false);
                    if let Some(result_idx) = inst.result {
                        self.set_temp(result_idx, Zval::new_bool(is_set));
                    }
                }
            }

            Opcode::EmptyCheck => {
                if let Some(Operand::Tmp(expr_idx)) = inst.operand1 {
                    let val = self.get_temp(expr_idx, inst.lineno)?;
                    let is_empty = match &val.value {
                        ZvalValue::Null => true,
                        ZvalValue::Bool(b) => !b,
                        ZvalValue::Long(n) => *n == 0,
                        ZvalValue::Double(d) => *d == 0.0,
                        ZvalValue::String(s) => {
                            let sv = s.borrow().val.clone();
                            sv.is_empty() || sv == "0"
                        }
                        ZvalValue::Array(a) => a.borrow().len() == 0,
                        _ => false,
                    };
                    if let Some(result_idx) = inst.result {
                        self.set_temp(result_idx, Zval::new_bool(is_empty));
                    }
                }
            }

            Opcode::UnsetVar => {
                if let Some(Operand::Var(name)) = inst.operand1 {
                    self.current_frame.symbol_table.remove(&name);
                }
            }

            Opcode::DefineConst => {
                if let (Some(Operand::Const(name_idx)), Some(Operand::Tmp(value_idx))) =
                    (&inst.operand1, &inst.operand2)
                {
                    let name = self.get_constant(*name_idx, inst.lineno)?.to_string();
                    let value = self.get_temp(*value_idx, inst.lineno)?;
                    self.user_constants.insert(name, value);
                }
            }

            Opcode::FetchConst => {
                if let Some(Operand::Const(name_idx)) = inst.operand1 {
                    let name = self.get_constant(name_idx, inst.lineno)?.to_string();
                    let value = self.user_constants.get(&name).cloned().unwrap_or_else(|| {
                        // PHP uses the constant name as a string if undefined
                        Zval::new_string(name)
                    });
                    if let Some(result_idx) = inst.result {
                        self.set_temp(result_idx, value);
                    }
                }
            }

            Opcode::BindGlobal => {
                if let Some(Operand::Var(name)) = inst.operand1 {
                    // Copy global variable value into local scope
                    // Check global_symbol_table first, then the top-level frame (call_stack[0])
                    // which is where top-level PHP variables are stored
                    let val = self.global_symbol_table.get(&name).cloned().or_else(|| {
                        if !self.call_stack.is_empty() {
                            self.call_stack[0].symbol_table.get(&name).cloned()
                        } else {
                            None
                        }
                    });
                    if let Some(val) = val {
                        self.current_frame.symbol_table.insert(name, val);
                    } else {
                        // If not in any global scope, initialize as null
                        self.current_frame
                            .symbol_table
                            .insert(name, Zval::new_null());
                    }
                }
            }
        }

        Ok(())
    }

    /// Resolve named arguments to positional based on function/method parameter names.
    /// Positional args come first, named args fill in remaining slots by name.
    fn resolve_named_args(
        &self,
        positional_args: Vec<Zval>,
        named_args: Vec<(String, Zval)>,
        param_names: &[String],
        lineno: u32,
    ) -> Result<Vec<Zval>, RuntimeError> {
        let num_params = param_names.len();
        let mut resolved =
            vec![Zval::new_null(); num_params.max(positional_args.len() + named_args.len())];

        // Fill in positional args first
        for (i, arg) in positional_args.into_iter().enumerate() {
            if i < resolved.len() {
                resolved[i] = arg;
            }
        }

        // Fill in named args by matching name to param index
        for (name, value) in named_args {
            // Strip leading $ if present
            let clean_name = name.strip_prefix('$').unwrap_or(&name);
            if let Some(idx) = param_names
                .iter()
                .position(|p| p == clean_name || p.strip_prefix('$').unwrap_or(p) == clean_name)
            {
                if idx < resolved.len() {
                    resolved[idx] = value;
                }
            } else {
                return Err(RuntimeError::new(
                    format!("Unknown named parameter '${}'", name),
                    lineno,
                ));
            }
        }

        // Trim to actual param count
        resolved.truncate(num_params);
        Ok(resolved)
    }

    fn is_class_or_subclass(&self, object_class: &str, target_class: &str) -> bool {
        if object_class == target_class {
            return true;
        }
        // Walk parent chain
        let mut current = object_class.to_string();
        loop {
            if let Some(class_entry) = self.classes.get(&current) {
                if let Some(parent) = &class_entry.parent {
                    if parent == target_class {
                        return true;
                    }
                    current = parent.clone();
                } else {
                    return false;
                }
            } else {
                return false;
            }
        }
    }

    fn handle_exception(&mut self) -> Result<bool, RuntimeError> {
        // Returns Ok(true) if exception was handled (PC adjusted),
        //         Ok(false) if no handler found in current frame (caller must handle)

        let exception_class = if let Some(ref exc) = self.current_exception {
            if let ZvalValue::Object(obj_rc) = &exc.value {
                obj_rc.borrow().class_name.clone()
            } else {
                return Err(RuntimeError::new(
                    "throw value is not an object".to_string(),
                    0,
                ));
            }
        } else {
            return Ok(true); // No exception
        };

        let throw_pc = self.current_frame.pc.saturating_sub(1);

        for entry in &self.current_frame.exception_table.clone() {
            if throw_pc >= entry.try_start && throw_pc < entry.try_end {
                // Check catch entries
                for catch_entry in &entry.catch_entries {
                    for class_name in &catch_entry.class_names {
                        if self.is_class_or_subclass(&exception_class, class_name) {
                            self.current_frame.pc = catch_entry.catch_start;
                            return Ok(true);
                        }
                    }
                }

                // No matching catch, check for finally
                if let Some(finally_start) = entry.finally_start {
                    self.current_frame.pc = finally_start;
                    return Ok(true); // finally will re-throw via LeaveFinally
                }
            }
        }

        // No handler in current frame
        // Set PC to exit run() loop
        self.current_frame.pc = self.current_frame.instructions.len();
        Ok(false)
    }

    fn get_var(&self, name: &str, lineno: u32) -> Result<Zval, RuntimeError> {
        self.current_frame
            .symbol_table
            .get(name)
            .or_else(|| self.global_symbol_table.get(name))
            .or_else(|| self.user_constants.get(name))
            .cloned()
            .ok_or_else(|| RuntimeError::new(format!("Undefined variable: ${}", name), lineno))
    }

    fn set_var(&mut self, name: String, value: Zval) {
        self.current_frame.symbol_table.insert(name, value);
    }

    fn get_temp(&self, idx: u32, lineno: u32) -> Result<Zval, RuntimeError> {
        if self.debug {
            eprintln!(
                "[DEBUG] get_temp({}), temp_vars.len()={}",
                idx,
                self.current_frame.temp_vars.len()
            );
        }
        self.current_frame
            .temp_vars
            .get(idx as usize)
            .cloned()
            .ok_or_else(|| {
                RuntimeError::new(format!("Invalid temporary variable: T{}", idx), lineno)
            })
    }

    fn get_constant(&self, idx: usize, lineno: u32) -> Result<Zval, RuntimeError> {
        self.current_frame
            .constants
            .get(idx)
            .cloned()
            .ok_or_else(|| RuntimeError::new(format!("Invalid constant index: {}", idx), lineno))
    }

    fn set_temp(&mut self, idx: u32, value: Zval) {
        let idx = idx as usize;
        if self.debug {
            eprintln!(
                "[DEBUG] set_temp({}) BEFORE, temp_vars.len()={}",
                idx,
                self.current_frame.temp_vars.len()
            );
        }
        if idx >= self.current_frame.temp_vars.len() {
            self.current_frame
                .temp_vars
                .resize(idx + 1, Zval::new_undef());
        }
        self.current_frame.temp_vars[idx] = value;
        if self.debug {
            eprintln!(
                "[DEBUG] set_temp({}) AFTER, temp_vars.len()={}",
                idx,
                self.current_frame.temp_vars.len()
            );
        }
    }

    fn add_values(&self, left: &Zval, right: &Zval) -> Result<Zval, RuntimeError> {
        use crate::zend::types::ZvalValue;
        match (&left.value, &right.value) {
            (ZvalValue::Long(l), ZvalValue::Long(r)) => match l.checked_add(*r) {
                Some(result) => Ok(Zval::new_long(result)),
                None => Ok(Zval::new_double(*l as f64 + *r as f64)),
            },
            (ZvalValue::Double(l), ZvalValue::Double(r)) => Ok(Zval::new_double(l + r)),
            (ZvalValue::Long(l), ZvalValue::Double(r)) => Ok(Zval::new_double(*l as f64 + r)),
            (ZvalValue::Double(l), ZvalValue::Long(r)) => Ok(Zval::new_double(l + *r as f64)),
            _ => {
                let l = left.to_long();
                let r = right.to_long();
                match l.checked_add(r) {
                    Some(result) => Ok(Zval::new_long(result)),
                    None => Ok(Zval::new_double(l as f64 + r as f64)),
                }
            }
        }
    }

    fn sub_values(&self, left: &Zval, right: &Zval) -> Result<Zval, RuntimeError> {
        use crate::zend::types::ZvalValue;
        match (&left.value, &right.value) {
            (ZvalValue::Long(l), ZvalValue::Long(r)) => match l.checked_sub(*r) {
                Some(result) => Ok(Zval::new_long(result)),
                None => Ok(Zval::new_double(*l as f64 - *r as f64)),
            },
            (ZvalValue::Double(l), ZvalValue::Double(r)) => Ok(Zval::new_double(l - r)),
            (ZvalValue::Long(l), ZvalValue::Double(r)) => Ok(Zval::new_double(*l as f64 - r)),
            (ZvalValue::Double(l), ZvalValue::Long(r)) => Ok(Zval::new_double(l - *r as f64)),
            _ => {
                let l = left.to_long();
                let r = right.to_long();
                match l.checked_sub(r) {
                    Some(result) => Ok(Zval::new_long(result)),
                    None => Ok(Zval::new_double(l as f64 - r as f64)),
                }
            }
        }
    }

    fn mul_values(&self, left: &Zval, right: &Zval) -> Result<Zval, RuntimeError> {
        use crate::zend::types::ZvalValue;
        match (&left.value, &right.value) {
            (ZvalValue::Long(l), ZvalValue::Long(r)) => match l.checked_mul(*r) {
                Some(result) => Ok(Zval::new_long(result)),
                None => Ok(Zval::new_double(*l as f64 * *r as f64)),
            },
            (ZvalValue::Double(l), ZvalValue::Double(r)) => Ok(Zval::new_double(l * r)),
            (ZvalValue::Long(l), ZvalValue::Double(r)) => Ok(Zval::new_double(*l as f64 * r)),
            (ZvalValue::Double(l), ZvalValue::Long(r)) => Ok(Zval::new_double(l * *r as f64)),
            _ => {
                let l = left.to_long();
                let r = right.to_long();
                match l.checked_mul(r) {
                    Some(result) => Ok(Zval::new_long(result)),
                    None => Ok(Zval::new_double(l as f64 * r as f64)),
                }
            }
        }
    }

    fn div_values(&self, left: &Zval, right: &Zval, lineno: u32) -> Result<Zval, RuntimeError> {
        let r = right.to_double();
        if r == 0.0 {
            return Err(RuntimeError::new("Division by zero".to_string(), lineno));
        }
        let l = left.to_double();
        let result = l / r;
        // Return int when the division is exact and both operands are integers
        if result == result.floor() && result.is_finite() {
            if let (ZvalValue::Long(_), ZvalValue::Long(_)) = (&left.value, &right.value) {
                return Ok(Zval::new_long(result as i64));
            }
        }
        Ok(Zval::new_double(result))
    }

    fn compare_values(
        &self,
        left: &Zval,
        right: &Zval,
        opcode: Opcode,
        lineno: u32,
    ) -> Result<Zval, RuntimeError> {
        use crate::zend::types::ZvalValue;

        // Helper: compare two Zvals loosely (PHP == semantics)
        let loose_eq = |l: &Zval, r: &Zval| -> bool {
            match (&l.value, &r.value) {
                (ZvalValue::Long(a), ZvalValue::Long(b)) => a == b,
                (ZvalValue::Double(a), ZvalValue::Double(b)) => a == b,
                (ZvalValue::Long(a), ZvalValue::Double(b)) => (*a as f64) == *b,
                (ZvalValue::Double(a), ZvalValue::Long(b)) => *a == (*b as f64),
                (ZvalValue::String(a), ZvalValue::String(b)) => a.borrow().val == b.borrow().val,
                (ZvalValue::String(a), ZvalValue::Long(b)) => {
                    a.borrow().val.parse::<i64>().map_or(false, |v| v == *b)
                }
                (ZvalValue::Long(a), ZvalValue::String(b)) => {
                    b.borrow().val.parse::<i64>().map_or(false, |v| *a == v)
                }
                (ZvalValue::String(a), ZvalValue::Double(b)) => {
                    a.borrow().val.parse::<f64>().map_or(false, |v| v == *b)
                }
                (ZvalValue::Double(a), ZvalValue::String(b)) => {
                    b.borrow().val.parse::<f64>().map_or(false, |v| *a == v)
                }
                (ZvalValue::Bool(a), ZvalValue::Bool(b)) => a == b,
                (ZvalValue::Null, ZvalValue::Null) => true,
                (ZvalValue::Null, ZvalValue::Bool(b)) => !b,
                (ZvalValue::Bool(a), ZvalValue::Null) => !a,
                (ZvalValue::Null, ZvalValue::String(s)) => s.borrow().val.is_empty(),
                (ZvalValue::String(s), ZvalValue::Null) => s.borrow().val.is_empty(),
                (ZvalValue::Null, ZvalValue::Long(n)) => *n == 0,
                (ZvalValue::Long(n), ZvalValue::Null) => *n == 0,
                _ => l.to_string() == r.to_string(),
            }
        };

        // Helper: compare two Zvals strictly (PHP === semantics)
        let strict_eq = |l: &Zval, r: &Zval| -> bool {
            match (&l.value, &r.value) {
                (ZvalValue::Long(a), ZvalValue::Long(b)) => a == b,
                (ZvalValue::Double(a), ZvalValue::Double(b)) => a == b,
                (ZvalValue::String(a), ZvalValue::String(b)) => a.borrow().val == b.borrow().val,
                (ZvalValue::Bool(a), ZvalValue::Bool(b)) => a == b,
                (ZvalValue::Null, ZvalValue::Null) => true,
                _ => false, // different types => not identical
            }
        };

        // Helper: ordering comparison (for < > <= >=)
        let compare_order = |l: &Zval, r: &Zval| -> std::cmp::Ordering {
            match (&l.value, &r.value) {
                (ZvalValue::Long(a), ZvalValue::Long(b)) => a.cmp(b),
                (ZvalValue::Double(a), ZvalValue::Double(b)) => {
                    a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)
                }
                (ZvalValue::Long(a), ZvalValue::Double(b)) => (*a as f64)
                    .partial_cmp(b)
                    .unwrap_or(std::cmp::Ordering::Equal),
                (ZvalValue::Double(a), ZvalValue::Long(b)) => a
                    .partial_cmp(&(*b as f64))
                    .unwrap_or(std::cmp::Ordering::Equal),
                (ZvalValue::String(a), ZvalValue::String(b)) => {
                    let a_val = a.borrow().val.clone();
                    let b_val = b.borrow().val.clone();
                    // If both parse as numbers, compare numerically
                    if let (Ok(a_n), Ok(b_n)) = (a_val.parse::<f64>(), b_val.parse::<f64>()) {
                        a_n.partial_cmp(&b_n).unwrap_or(std::cmp::Ordering::Equal)
                    } else {
                        a_val.cmp(&b_val)
                    }
                }
                _ => {
                    let l_f = l.to_double();
                    let r_f = r.to_double();
                    l_f.partial_cmp(&r_f).unwrap_or(std::cmp::Ordering::Equal)
                }
            }
        };

        let result = match opcode {
            Opcode::IsEqual => loose_eq(left, right),
            Opcode::IsNotEqual => !loose_eq(left, right),
            Opcode::IsIdentical => strict_eq(left, right),
            Opcode::IsNotIdentical => !strict_eq(left, right),
            Opcode::IsLess => compare_order(left, right) == std::cmp::Ordering::Less,
            Opcode::IsGreater => compare_order(left, right) == std::cmp::Ordering::Greater,
            Opcode::IsLessOrEqual => compare_order(left, right) != std::cmp::Ordering::Greater,
            Opcode::IsGreaterOrEqual => compare_order(left, right) != std::cmp::Ordering::Less,
            _ => {
                return Err(RuntimeError::new(
                    format!("Unimplemented opcode: {:?}", opcode),
                    lineno,
                ))
            }
        };
        Ok(Zval::new_bool(result))
    }

    fn call_function(
        &mut self,
        name: &str,
        args: Vec<Zval>,
        named_args: Vec<(String, Zval)>,
        lineno: u32,
    ) -> Result<Zval, RuntimeError> {
        if self.debug {
            eprintln!("[DEBUG] call_function({}) START", name);
        }

        // Handle __unset pseudo-function (generated by parser for unset())
        if name == "__unset" {
            // Args are the variable values, but we need the variable names
            // Since unset needs to remove from symbol table, and args are already
            // evaluated values, we handle this via UnsetVar opcode instead.
            // Return null for now.
            return Ok(Zval::new_null());
        }

        // Check if name is a variable holding a closure
        let closure_val = self
            .current_frame
            .symbol_table
            .get(name)
            .cloned()
            .or_else(|| self.global_symbol_table.get(name).cloned());

        if let Some(ref zval) = closure_val {
            if let ZvalValue::Closure(closure_rc) = &zval.value {
                let closure = closure_rc.borrow();
                // For closures, resolve named args against closure params
                let resolved_args = if !named_args.is_empty() {
                    let param_names: Vec<String> = closure.params.iter().cloned().collect();
                    self.resolve_named_args(args, named_args, &param_names, lineno)?
                } else {
                    args
                };
                return self.call_closure(&closure, resolved_args, lineno);
            }
        }

        // Resolve named arguments to positional
        let mut resolved_args = args;
        if !named_args.is_empty() {
            // Look up param names from user-defined function
            let param_names: Vec<String> = if let Some(ref func) = self.resolve_function(name) {
                func.params.clone()
            } else {
                Vec::new()
            };
            resolved_args =
                self.resolve_named_args(resolved_args, named_args, &param_names, lineno)?;
        }

        // Check for built-in functions first
        if let Some(result) = self.call_builtin_function(name, resolved_args.clone(), lineno)? {
            return Ok(result);
        }

        // User-defined function with namespace fallback
        let func = self
            .resolve_function(name)
            .ok_or_else(|| {
                RuntimeError::new(format!("Call to undefined function {}()", name), lineno)
            })?
            .clone();

        // Create new execution frame
        let mut new_frame = ExecutionFrame::new();
        new_frame.instructions = func.instructions;
        new_frame.constants = func.constants; // Set function's constants
        new_frame.exception_table = func.exception_table;

        // Bind parameters
        for (i, param_name) in func.params.iter().enumerate() {
            if let Some(arg) = resolved_args.get(i) {
                new_frame
                    .symbol_table
                    .insert(param_name.clone(), arg.clone());
            }
        }

        // Save current frame, switch to new frame
        let old_frame = std::mem::replace(&mut self.current_frame, new_frame);
        self.call_stack.push(old_frame);

        // Execute function
        self.run()?;

        if self.debug {
            eprintln!(
                "[DEBUG] call_function({}) after run(), restoring frame",
                name
            );
        }

        // Get return value (before restoring frame)
        let return_value = self
            .current_frame
            .return_value
            .clone()
            .unwrap_or_else(|| Zval::new_null());
        if self.debug {
            eprintln!(
                "[DEBUG] call_function({}) return_value from function frame: {:?}",
                name, return_value
            );
        }

        // Restore caller frame
        if let Some(caller_frame) = self.call_stack.pop() {
            self.current_frame = caller_frame;
        }

        // Check for pending exception that wasn't handled in the function
        if self.current_exception.is_some() {
            let handled = self.handle_exception()?;
            if !handled {
                // Exit caller's run() too, to continue unwinding
                self.current_frame.pc = self.current_frame.instructions.len();
            }
            return Ok(Zval::new_null());
        }

        if self.debug {
            eprintln!(
                "[DEBUG] call_function({}) END, returning {:?}",
                name, return_value
            );
        }
        Ok(return_value)
    }

    fn call_method(
        &mut self,
        object: Zval,
        method_name: &str,
        args: Vec<Zval>,
        named_args: Vec<(String, Zval)>,
        lineno: u32,
    ) -> Result<Zval, RuntimeError> {
        // Get class name from object
        let class_name = if let ZvalValue::Object(obj_rc) = &object.value {
            obj_rc.borrow().class_name.clone()
        } else {
            return Err(RuntimeError::new(
                format!("Type error: expected object, found {:?}", object.type_info),
                lineno,
            ));
        };

        // Find the class definition with namespace fallback
        let class_entry = self
            .resolve_class(&class_name)
            .ok_or_else(|| RuntimeError::new(format!("Class '{}' not found", class_name), lineno))?
            .clone();

        // Find the method in the current class or parent classes
        let mut method_found: Option<ClassMethod> = None;

        // First check current class
        if let Some(m) = class_entry.methods.iter().find(|m| m.name == method_name) {
            method_found = Some(m.clone());
        }

        // If not found in current class, search in parent classes
        let mut parent_class_name = class_entry.parent.clone();
        while method_found.is_none() && parent_class_name.is_some() {
            if let Some(parent_name) = &parent_class_name {
                if let Some(parent_entry) = self.classes.get(parent_name).cloned() {
                    if let Some(m) = parent_entry.methods.iter().find(|m| m.name == method_name) {
                        method_found = Some(m.clone());
                        break;
                    }
                    parent_class_name = parent_entry.parent.clone();
                } else {
                    break;
                }
            }
        }

        // If method doesn't exist and it's __construct, just return null (constructor is optional)
        if method_found.is_none() {
            if method_name == "__construct" {
                return Ok(Zval::new_null());
            }
            return Err(RuntimeError::new(
                format!("Call to undefined method {}::{}", class_name, method_name),
                lineno,
            ));
        }

        let method = method_found.unwrap();

        // Resolve named arguments to positional
        let mut resolved_args = args;
        if !named_args.is_empty() {
            resolved_args =
                self.resolve_named_args(resolved_args, named_args, &method.params, lineno)?;
        }

        // Create new execution frame
        let mut new_frame = ExecutionFrame::new();
        new_frame.instructions = method.instructions;
        new_frame.constants = method.constants; // Set method's constants
        new_frame.exception_table = method.exception_table;

        // Bind $this variable
        new_frame.symbol_table.insert("this".to_string(), object);

        // Bind parameters (with default values for built-in Exception and subclasses)
        let mut padded_args = resolved_args.clone();
        if self.is_class_or_subclass(&class_name, "Exception") && method_name == "__construct" {
            while padded_args.len() < method.params.len() {
                if padded_args.len() == 0 {
                    padded_args.push(Zval::new_string("".to_string()));
                } else if padded_args.len() == 1 {
                    padded_args.push(Zval::new_long(0));
                }
            }
        }
        for (i, param_name) in method.params.iter().enumerate() {
            if let Some(arg) = padded_args.get(i) {
                new_frame
                    .symbol_table
                    .insert(param_name.clone(), arg.clone());
            }
        }

        // Save current frame, switch to new frame
        let old_frame = std::mem::replace(&mut self.current_frame, new_frame);
        self.call_stack.push(old_frame);

        // Execute method
        self.run()?;

        // Get return value (before restoring frame)
        let return_value = self
            .current_frame
            .return_value
            .clone()
            .unwrap_or_else(|| Zval::new_null());

        // Restore caller frame
        if let Some(caller_frame) = self.call_stack.pop() {
            self.current_frame = caller_frame;
        }

        // Check for pending exception that wasn't handled in the method
        if self.current_exception.is_some() {
            let handled = self.handle_exception()?;
            if !handled {
                // Exit caller's run() too, to continue unwinding
                self.current_frame.pc = self.current_frame.instructions.len();
            }
            return Ok(Zval::new_null());
        }

        Ok(return_value)
    }

    fn call_static_method(
        &mut self,
        class_name: &str,
        method_name: &str,
        args: Vec<Zval>,
        named_args: Vec<(String, Zval)>,
        lineno: u32,
    ) -> Result<Zval, RuntimeError> {
        // Find the class definition with namespace fallback
        let class_entry = self
            .resolve_class(class_name)
            .ok_or_else(|| RuntimeError::new(format!("Class '{}' not found", class_name), lineno))?
            .clone();

        // Find the static method in the current class or parent classes
        let mut method_found: Option<ClassMethod> = None;

        // First check current class
        if let Some(m) = class_entry
            .methods
            .iter()
            .find(|m| m.name == method_name && m.is_static)
        {
            method_found = Some(m.clone());
        }

        // If not found in current class, search in parent classes
        let mut parent_class_name = class_entry.parent.clone();
        while method_found.is_none() && parent_class_name.is_some() {
            if let Some(parent_name) = &parent_class_name {
                if let Some(parent_entry) = self.classes.get(parent_name).cloned() {
                    if let Some(m) = parent_entry
                        .methods
                        .iter()
                        .find(|m| m.name == method_name && m.is_static)
                    {
                        method_found = Some(m.clone());
                        break;
                    }
                    parent_class_name = parent_entry.parent.clone();
                } else {
                    break;
                }
            }
        }

        // If method doesn't exist, return error
        if method_found.is_none() {
            return Err(RuntimeError::new(
                format!(
                    "Call to undefined static method {}::{}",
                    class_name, method_name
                ),
                lineno,
            ));
        }

        let method = method_found.unwrap();

        // Resolve named arguments to positional
        let mut resolved_args = args;
        if !named_args.is_empty() {
            resolved_args =
                self.resolve_named_args(resolved_args, named_args, &method.params, lineno)?;
        }

        // Create new execution frame
        let mut new_frame = ExecutionFrame::new();
        new_frame.instructions = method.instructions;
        new_frame.constants = method.constants; // Set method's constants
        new_frame.exception_table = method.exception_table;

        // Bind parameters (no $this for static methods)
        for (i, param_name) in method.params.iter().enumerate() {
            if let Some(arg) = resolved_args.get(i) {
                new_frame
                    .symbol_table
                    .insert(param_name.clone(), arg.clone());
            }
        }

        // Save current frame and class context, switch to new frame
        let old_frame = std::mem::replace(&mut self.current_frame, new_frame);
        let old_class = self.current_class.clone();
        self.call_stack.push(old_frame);
        self.current_class = Some(class_name.to_string());

        // Execute method
        self.run()?;

        // Get return value (before restoring frame)
        let return_value = self
            .current_frame
            .return_value
            .clone()
            .unwrap_or_else(|| Zval::new_null());

        // Restore caller frame and class context
        if let Some(caller_frame) = self.call_stack.pop() {
            self.current_frame = caller_frame;
        }
        self.current_class = old_class;

        // Check for pending exception that wasn't handled in the static method
        if self.current_exception.is_some() {
            let handled = self.handle_exception()?;
            if !handled {
                // Exit caller's run() too, to continue unwinding
                self.current_frame.pc = self.current_frame.instructions.len();
            }
            return Ok(Zval::new_null());
        }

        Ok(return_value)
    }

    fn initialize_static_properties(&mut self, class_name: &str) -> Result<(), RuntimeError> {
        // Find the class definition
        let class_entry = self
            .classes
            .get(class_name)
            .ok_or_else(|| RuntimeError::new(format!("Class '{}' not found", class_name), 0))?
            .clone();

        // Create static properties map for this class
        let mut static_props = HashMap::new();

        // Initialize static properties with their default values
        for prop in &class_entry.properties {
            if prop.is_static {
                let default_value = prop
                    .default_value
                    .clone()
                    .unwrap_or_else(|| Zval::new_null());
                static_props.insert(prop.name.clone(), default_value);
            }
        }

        // Store in VM
        self.static_properties
            .insert(class_name.to_string(), static_props);

        Ok(())
    }

    fn call_closure(
        &mut self,
        closure: &ClosureValue,
        args: Vec<Zval>,
        _lineno: u32,
    ) -> Result<Zval, RuntimeError> {
        let mut new_frame = ExecutionFrame::new();
        new_frame.instructions = closure.instructions.clone();
        new_frame.constants = closure.constants.clone();
        // Note: closures don't have exception_table yet (would need compiler support)

        // Inject captured variables first
        for (name, val) in &closure.captured_vars {
            new_frame.symbol_table.insert(name.clone(), val.clone());
        }

        // Bind parameters (can override captured vars if same name)
        for (i, param_name) in closure.params.iter().enumerate() {
            if let Some(arg) = args.get(i) {
                new_frame
                    .symbol_table
                    .insert(param_name.clone(), arg.clone());
            }
        }

        let old_frame = std::mem::replace(&mut self.current_frame, new_frame);
        self.call_stack.push(old_frame);

        self.run()?;

        let return_value = self
            .current_frame
            .return_value
            .clone()
            .unwrap_or_else(|| Zval::new_null());

        if let Some(caller_frame) = self.call_stack.pop() {
            self.current_frame = caller_frame;
        }

        // Check for pending exception that wasn't handled in the closure
        if self.current_exception.is_some() {
            let handled = self.handle_exception()?;
            if !handled {
                // Exit caller's run() too, to continue unwinding
                self.current_frame.pc = self.current_frame.instructions.len();
            }
            return Ok(Zval::new_null());
        }

        Ok(return_value)
    }

    fn call_closure_zval(
        &mut self,
        closure_zval: &Zval,
        args: Vec<Zval>,
        lineno: u32,
    ) -> Result<Zval, RuntimeError> {
        if let ZvalValue::Closure(closure_rc) = &closure_zval.value {
            let closure = closure_rc.borrow();
            self.call_closure(&closure, args, lineno)
        } else {
            Err(RuntimeError::new("Expected closure".to_string(), lineno))
        }
    }

    fn call_user_function(
        &mut self,
        func_name: &str,
        args: Vec<Zval>,
    ) -> Result<Zval, RuntimeError> {
        let func_entry = self.functions.get(func_name).cloned().ok_or_else(|| {
            RuntimeError::new(format!("Call to undefined function {}", func_name), 0)
        })?;

        if args.len() != func_entry.params.len() {
            return Err(RuntimeError::new(
                format!(
                    "{}() expects exactly {} parameters, {} given",
                    func_name,
                    func_entry.params.len(),
                    args.len()
                ),
                0,
            ));
        }

        let mut new_frame = ExecutionFrame::new();
        new_frame.instructions = func_entry.instructions.clone();
        new_frame.constants = func_entry.constants.clone(); // Set function's constants

        for (param_name, arg_val) in func_entry.params.iter().zip(args.iter()) {
            new_frame
                .symbol_table
                .insert(param_name.clone(), arg_val.clone());
        }

        self.call_stack
            .push(std::mem::replace(&mut self.current_frame, new_frame));

        let result = self.run();

        let mut called_frame = self.call_stack.pop().unwrap();
        std::mem::swap(&mut self.current_frame, &mut called_frame);

        result?;
        Ok(called_frame
            .return_value
            .unwrap_or_else(|| Zval::new_null()))
    }

    /// Look up an entry in a HashMap, falling back to the unqualified name
    /// if the fully-qualified name contains a namespace separator (`\`).
    /// This enables global fallback for built-in classes and functions.
    fn resolve_class<'a>(&'a self, name: &str) -> Option<&'a ClassEntry> {
        self.classes.get(name).or_else(|| {
            if name.contains('\\') {
                let short_name = name.rsplit('\\').next().unwrap_or(name);
                self.classes.get(short_name)
            } else {
                None
            }
        })
    }

    /// Look up a function entry, falling back to unqualified name for namespace support.
    fn resolve_function<'a>(&'a self, name: &str) -> Option<&'a FunctionEntry> {
        self.functions.get(name).or_else(|| {
            if name.contains('\\') {
                let short_name = name.rsplit('\\').next().unwrap_or(name);
                self.functions.get(short_name)
            } else {
                None
            }
        })
    }

    /// Execute an include/require operation: read file, compile, register definitions, and execute.
    ///
    /// `type_val` encodes the include variant:
    /// - `INCLUDE_TYPE_INCLUDE` (0): include
    /// - `INCLUDE_TYPE_INCLUDE_ONCE` (1): include_once
    /// - `INCLUDE_TYPE_REQUIRE` (2): require
    /// - `INCLUDE_TYPE_REQUIRE_ONCE` (3): require_once
    fn execute_include(
        &mut self,
        file_path_raw: &str,
        type_val: i64,
        lineno: u32,
    ) -> Result<Zval, RuntimeError> {
        let is_require = type_val == INCLUDE_TYPE_REQUIRE || type_val == INCLUDE_TYPE_REQUIRE_ONCE;
        let is_once =
            type_val == INCLUDE_TYPE_INCLUDE_ONCE || type_val == INCLUDE_TYPE_REQUIRE_ONCE;

        let resolved_path = self.resolve_include_path(file_path_raw);

        // For _once variants, skip if already included
        if is_once && self.included_files.contains(&resolved_path) {
            return Ok(Zval::new_bool(true));
        }

        // Read the file
        let source = match std::fs::read_to_string(&resolved_path) {
            Ok(source) => source,
            Err(err) => {
                if is_require {
                    return Err(RuntimeError::new(
                        format!(
                            "require(): Failed opening required '{}' (resolved to '{}'): {}",
                            file_path_raw, resolved_path, err
                        ),
                        lineno,
                    ));
                } else {
                    return Ok(Zval::new_bool(false));
                }
            }
        };

        self.included_files.insert(resolved_path.clone());

        // Compile the included file
        let compiled = crate::compile_script(&source).map_err(|e| {
            RuntimeError::new(
                format!("Error compiling '{}': {}", file_path_raw, e),
                lineno,
            )
        })?;

        // Register definitions into VM's global tables
        for func in compiled.functions {
            self.functions.insert(func.name.clone(), func);
        }
        for class in compiled.classes {
            self.classes.insert(class.name.clone(), class);
        }
        for closure_data in &compiled.closures {
            self.closures.push(closure_data.clone());
        }

        // Execute the included file in a new frame sharing the caller's scope
        let old_script_path = self.script_path.clone();
        self.script_path = Some(resolved_path);

        let mut include_frame = ExecutionFrame::new();
        include_frame.instructions = compiled.instructions;
        include_frame.constants = compiled.constants;
        include_frame.exception_table = compiled.exception_table;
        include_frame.symbol_table = self.current_frame.symbol_table.clone();

        let old_frame = std::mem::replace(&mut self.current_frame, include_frame);
        self.call_stack.push(old_frame);

        self.run()?;

        let return_value = self
            .current_frame
            .return_value
            .clone()
            .unwrap_or_else(|| Zval::new_bool(true));
        let included_symbols = self.current_frame.symbol_table.clone();

        // Restore caller frame
        if let Some(caller_frame) = self.call_stack.pop() {
            self.current_frame = caller_frame;
        }

        // Merge variable changes back, excluding internal foreach variables
        for (k, v) in included_symbols {
            if !k.starts_with(FOREACH_INDEX_PREFIX) {
                self.current_frame.symbol_table.insert(k, v);
            }
        }

        self.script_path = old_script_path;

        // Propagate any unhandled exception from included file
        if self.current_exception.is_some() {
            let handled = self.handle_exception()?;
            if !handled {
                self.current_frame.pc = self.current_frame.instructions.len();
            }
        }

        Ok(return_value)
    }

    /// Resolve an include/require file path relative to the current script directory.
    /// Absolute paths are returned as-is. Relative paths are resolved from the
    /// directory of the currently executing script, or from CWD if no script path is set.
    fn resolve_include_path(&self, path: &str) -> String {
        use std::path::{Path, PathBuf};

        let path_obj = Path::new(path);

        // If absolute path, use as-is
        if path_obj.is_absolute() {
            return path.to_string();
        }

        // Resolve relative to current script's directory
        if let Some(ref script_path) = self.script_path {
            let script_dir = Path::new(script_path)
                .parent()
                .unwrap_or_else(|| Path::new("."));
            let resolved = script_dir.join(path);
            // Canonicalize if possible, otherwise use joined path
            resolved
                .canonicalize()
                .unwrap_or(resolved)
                .to_string_lossy()
                .to_string()
        } else {
            // No script path, resolve relative to CWD
            let resolved = PathBuf::from(path);
            resolved
                .canonicalize()
                .unwrap_or(resolved)
                .to_string_lossy()
                .to_string()
        }
    }

    fn call_builtin_function(
        &mut self,
        name: &str,
        args: Vec<Zval>,
        lineno: u32,
    ) -> Result<Option<Zval>, RuntimeError> {
        // First, try to call pure builtin functions from the builtins module
        if let Some(result) = builtins::call_builtin(name, args.clone(), lineno)? {
            return Ok(Some(result));
        }

        // Try global fallback for namespaced names
        if name.contains('\\') {
            let short_name = name.rsplit('\\').next().unwrap_or(name);
            if let Some(result) = builtins::call_builtin(short_name, args.clone(), lineno)? {
                return Ok(Some(result));
            }
        }

        // Try extension functions (O(1) HashMap lookup)
        if let Some(ext) = self.extension_functions.get(name) {
            let handle = tokio::runtime::Handle::current();
            let result = ext.call(name, args, lineno, &handle)?;
            return Ok(Some(result));
        }

        // Handle callback-based array functions that need access to self.call_user_function
        match name {
            "array_map" => {
                if args.len() != 2 {
                    return Err(RuntimeError::new(
                        "array_map() expects exactly 2 parameters".to_string(),
                        lineno,
                    ));
                }

                let callback = args[0].clone();
                let is_closure = matches!(&callback.value, ZvalValue::Closure(_));
                let func_name = if !is_closure {
                    match &callback.value {
                        ZvalValue::String(s) => Some(s.borrow().val.clone()),
                        _ => {
                            return Err(RuntimeError::new(
                                "array_map() expects parameter 1 to be a valid callback"
                                    .to_string(),
                                lineno,
                            ))
                        }
                    }
                } else {
                    None
                };

                let array = match &args[1].value {
                    ZvalValue::Array(arr) => arr.clone(),
                    _ => {
                        return Err(RuntimeError::new(
                            "array_map() expects parameter 2 to be array".to_string(),
                            lineno,
                        ))
                    }
                };

                if !is_closure
                    && !self
                        .functions
                        .contains_key(func_name.as_ref().unwrap().as_str())
                {
                    return Err(RuntimeError::new(
                        format!(
                            "array_map(): callback function '{}' not found",
                            func_name.as_ref().unwrap()
                        ),
                        lineno,
                    ));
                }

                let mut result = crate::zend::types::ZendArray::new();

                // Collect all values first to avoid borrow issues
                let values: Vec<(crate::zend::types::ArrayKey, Zval)> = {
                    let arr_ref = array.borrow();
                    arr_ref
                        .elements
                        .iter()
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect()
                };

                // Now call the function for each value
                for (key, val) in values {
                    let mapped_val = if is_closure {
                        self.call_closure_zval(&callback, vec![val.clone()], lineno)?
                    } else {
                        self.call_user_function(func_name.as_ref().unwrap(), vec![val.clone()])?
                    };
                    result.insert(key, mapped_val);
                }

                Ok(Some(Zval::new_array_from(result)))
            }

            "array_filter" => {
                if args.is_empty() || args.len() > 2 {
                    return Err(RuntimeError::new(
                        "array_filter() expects 1 or 2 parameters".to_string(),
                        lineno,
                    ));
                }

                let array = match &args[0].value {
                    ZvalValue::Array(arr) => arr.clone(),
                    _ => {
                        return Err(RuntimeError::new(
                            "array_filter() expects parameter 1 to be array".to_string(),
                            lineno,
                        ))
                    }
                };

                let mut result = crate::zend::types::ZendArray::new();

                if args.len() == 1 {
                    // No callback, filter by truthiness
                    let arr_ref = array.borrow();
                    for (key, val) in &arr_ref.elements {
                        if val.to_bool() {
                            result.insert(key.clone(), val.clone());
                        }
                    }
                } else {
                    // With callback
                    let callback = args[1].clone();
                    let is_closure = matches!(&callback.value, ZvalValue::Closure(_));
                    let func_name = if !is_closure {
                        match &callback.value {
                            ZvalValue::String(s) => Some(s.borrow().val.clone()),
                            _ => {
                                return Err(RuntimeError::new(
                                    "array_filter() expects parameter 2 to be a valid callback"
                                        .to_string(),
                                    lineno,
                                ))
                            }
                        }
                    } else {
                        None
                    };

                    if !is_closure
                        && !self
                            .functions
                            .contains_key(func_name.as_ref().unwrap().as_str())
                    {
                        return Err(RuntimeError::new(
                            format!(
                                "array_filter(): callback function '{}' not found",
                                func_name.as_ref().unwrap()
                            ),
                            lineno,
                        ));
                    }

                    // Collect all values first to avoid borrow issues
                    let values: Vec<(crate::zend::types::ArrayKey, Zval)> = {
                        let arr_ref = array.borrow();
                        arr_ref
                            .elements
                            .iter()
                            .map(|(k, v)| (k.clone(), v.clone()))
                            .collect()
                    };

                    for (key, val) in values {
                        let filter_result = if is_closure {
                            self.call_closure_zval(&callback, vec![val.clone()], lineno)?
                        } else {
                            self.call_user_function(func_name.as_ref().unwrap(), vec![val.clone()])?
                        };
                        if filter_result.to_bool() {
                            result.insert(key, val);
                        }
                    }
                }

                Ok(Some(Zval::new_array_from(result)))
            }

            "array_reduce" => {
                if args.len() < 2 || args.len() > 3 {
                    return Err(RuntimeError::new(
                        "array_reduce() expects 2 or 3 parameters".to_string(),
                        lineno,
                    ));
                }

                let array = match &args[0].value {
                    ZvalValue::Array(arr) => arr.clone(),
                    _ => {
                        return Err(RuntimeError::new(
                            "array_reduce() expects parameter 1 to be array".to_string(),
                            lineno,
                        ))
                    }
                };

                let callback = args[1].clone();
                let is_closure = matches!(&callback.value, ZvalValue::Closure(_));
                let func_name = if !is_closure {
                    match &callback.value {
                        ZvalValue::String(s) => Some(s.borrow().val.clone()),
                        _ => {
                            return Err(RuntimeError::new(
                                "array_reduce() expects parameter 2 to be a valid callback"
                                    .to_string(),
                                lineno,
                            ))
                        }
                    }
                } else {
                    None
                };

                if !is_closure
                    && !self
                        .functions
                        .contains_key(func_name.as_ref().unwrap().as_str())
                {
                    return Err(RuntimeError::new(
                        format!(
                            "array_reduce(): callback function '{}' not found",
                            func_name.as_ref().unwrap()
                        ),
                        lineno,
                    ));
                }

                let mut accumulator = if args.len() == 3 {
                    args[2].clone()
                } else {
                    Zval::new_null()
                };

                // Collect all values first to avoid borrow issues
                let values: Vec<Zval> = {
                    let arr_ref = array.borrow();
                    arr_ref.elements.iter().map(|(_, v)| v.clone()).collect()
                };

                for val in values {
                    accumulator = if is_closure {
                        self.call_closure_zval(&callback, vec![accumulator, val], lineno)?
                    } else {
                        self.call_user_function(
                            func_name.as_ref().unwrap(),
                            vec![accumulator, val],
                        )?
                    };
                }

                Ok(Some(accumulator))
            }

            // Web builtins: header() and http_response_code()
            "header" => {
                if args.is_empty() {
                    return Err(RuntimeError::new(
                        "header() expects at least 1 parameter".to_string(),
                        lineno,
                    ));
                }
                let header_str = args[0].to_string();
                // Parse "Name: Value" format
                if let Some(colon_pos) = header_str.find(':') {
                    let name = header_str[..colon_pos].trim().to_string();
                    let value = header_str[colon_pos + 1..].trim().to_string();
                    self.add_response_header(name, value);
                }
                Ok(Some(Zval::new_null()))
            }

            "http_response_code" => {
                if args.is_empty() {
                    // No argument: return current code
                    Ok(Some(Zval::new_long(self.get_response_code() as i64)))
                } else {
                    let code = args[0].to_long() as u16;
                    self.set_response_code(code);
                    Ok(Some(Zval::new_long(code as i64)))
                }
            }

            // usort($arr, $callback) - Sort array with user comparison function
            "usort" => {
                if args.len() != 2 {
                    return Err(RuntimeError::new(
                        "usort() expects exactly 2 parameters".to_string(),
                        lineno,
                    ));
                }
                let callback = args[1].clone();
                let is_closure = matches!(&callback.value, ZvalValue::Closure(_));
                let func_name = if !is_closure {
                    match &callback.value {
                        ZvalValue::String(s) => Some(s.borrow().val.clone()),
                        _ => {
                            return Err(RuntimeError::new(
                                "usort() expects parameter 2 to be a valid callback".to_string(),
                                lineno,
                            ))
                        }
                    }
                } else {
                    None
                };

                if let ZvalValue::Array(arr) = &args[0].value {
                    // Collect elements, sort, write back
                    let mut elements: Vec<(ArrayKey, Zval)> = {
                        let arr_ref = arr.borrow();
                        arr_ref.elements.clone()
                    };

                    // Bubble sort using callback (stable, simple, avoids borrowing issues)
                    let len = elements.len();
                    for i in 0..len {
                        for j in 0..len - 1 - i {
                            let cmp_result = if is_closure {
                                self.call_closure_zval(
                                    &callback,
                                    vec![elements[j].1.clone(), elements[j + 1].1.clone()],
                                    lineno,
                                )?
                            } else {
                                self.call_user_function(
                                    func_name.as_ref().unwrap(),
                                    vec![elements[j].1.clone(), elements[j + 1].1.clone()],
                                )?
                            };
                            if cmp_result.to_long() > 0 {
                                elements.swap(j, j + 1);
                            }
                        }
                    }

                    // Reindex and write back
                    let mut arr_ref = arr.borrow_mut();
                    arr_ref.elements.clear();
                    for (i, (_, val)) in elements.into_iter().enumerate() {
                        arr_ref.elements.push((ArrayKey::Long(i as i64), val));
                    }
                    arr_ref.next_index = arr_ref.elements.len();
                    return Ok(Some(Zval::new_bool(true)));
                }
                Err(RuntimeError::new(
                    "usort() expects parameter 1 to be array".to_string(),
                    lineno,
                ))
            }

            _ => Ok(None), // Not a builtin function
        }
    }
}
