use crate::error::RuntimeError;
use crate::zend::compiler::{ClassEntry, ClassMethod, CompiledScript, FunctionEntry, Instruction, Opcode, Operand};
use crate::zend::types::{Zval, ZvalValue};
use std::collections::HashMap;

pub struct ZendVM {
    // 执行上下文
    call_stack: Vec<ExecutionFrame>,
    current_frame: ExecutionFrame,

    // 全局状态
    global_symbol_table: HashMap<String, Zval>,
    functions: HashMap<String, FunctionEntry>,
    classes: HashMap<String, ClassEntry>,

    // 常量池
    constants: Vec<Zval>,
}

struct ExecutionFrame {
    instructions: Vec<Instruction>,
    constants: Vec<Zval>,  // Function-specific constants
    pc: usize,
    symbol_table: HashMap<String, Zval>,
    temp_vars: Vec<Zval>,
    return_value: Option<Zval>,

    // 函数调用准备
    pending_call: Option<PendingCall>,
    // 方法调用准备
    pending_method_call: Option<PendingMethodCall>,
}

struct PendingCall {
    function_name: String,
    args: Vec<Zval>,
}

struct PendingMethodCall {
    object: Zval,
    method_name: String,
    args: Vec<Zval>,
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
            constants: Vec::new(),
        }
    }

    pub fn execute(&mut self, script: CompiledScript) -> Result<(), RuntimeError> {
        // 初始化
        self.constants = script.constants.clone();

        // 注册函数
        for func in script.functions {
            self.functions.insert(func.name.clone(), func);
        }

        // 注册类
        for class in script.classes {
            self.classes.insert(class.name.clone(), class);
        }

        self.current_frame.instructions = script.instructions;
        self.current_frame.constants = script.constants;  // Set frame constants

        // 执行主循环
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
        if std::env::var("RPHP_DEBUG").is_ok() {
            eprintln!("[DEBUG] Executing PC={}, inst={:?}", self.current_frame.pc - 1, inst);
        }
        match inst.opcode {
            Opcode::Nop => {}

            Opcode::ConstLong | Opcode::ConstDouble | Opcode::ConstString | Opcode::ConstBool | Opcode::ConstNull => {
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
                    if std::env::var("RPHP_DEBUG").is_ok() {
                        eprintln!("[DEBUG] StoreVar {} <- {:?}", name, value);
                    }
                    self.set_var(name.clone(), value);
                }
            }

            Opcode::Add => {
                if let (Some(Operand::Tmp(left_idx)), Some(Operand::Tmp(right_idx))) =
                    (&inst.operand1, &inst.operand2)
                {
                    let left = self.get_temp(*left_idx, inst.lineno)?;
                    let right = self.get_temp(*right_idx, inst.lineno)?;
                    let result = self.add_values(&left, &right)?;

                    if let Some(result_idx) = inst.result {
                        self.set_temp(result_idx, result);
                    }
                }
            }

            Opcode::Sub => {
                if let (Some(Operand::Tmp(left_idx)), Some(Operand::Tmp(right_idx))) =
                    (&inst.operand1, &inst.operand2)
                {
                    let left = self.get_temp(*left_idx, inst.lineno)?;
                    let right = self.get_temp(*right_idx, inst.lineno)?;
                    let result = self.sub_values(&left, &right)?;

                    if let Some(result_idx) = inst.result {
                        self.set_temp(result_idx, result);
                    }
                }
            }

            Opcode::Mul => {
                if let (Some(Operand::Tmp(left_idx)), Some(Operand::Tmp(right_idx))) =
                    (&inst.operand1, &inst.operand2)
                {
                    let left = self.get_temp(*left_idx, inst.lineno)?;
                    let right = self.get_temp(*right_idx, inst.lineno)?;
                    let result = self.mul_values(&left, &right)?;

                    if let Some(result_idx) = inst.result {
                        self.set_temp(result_idx, result);
                    }
                }
            }

            Opcode::Div => {
                if let (Some(Operand::Tmp(left_idx)), Some(Operand::Tmp(right_idx))) =
                    (&inst.operand1, &inst.operand2)
                {
                    let left = self.get_temp(*left_idx, inst.lineno)?;
                    let right = self.get_temp(*right_idx, inst.lineno)?;
                    let result = self.div_values(&left, &right, inst.lineno)?;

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
                        return Err(RuntimeError::new("Division by zero".to_string(), inst.lineno));
                    }
                    let result = Zval::new_long(l % r);

                    if let Some(result_idx) = inst.result {
                        self.set_temp(result_idx, result);
                    }
                }
            }

            Opcode::IsEqual | Opcode::IsNotEqual | Opcode::IsIdentical | Opcode::IsNotIdentical |
            Opcode::IsLess | Opcode::IsGreater | Opcode::IsLessOrEqual | Opcode::IsGreaterOrEqual => {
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
                    if std::env::var("RPHP_DEBUG").is_ok() {
                        eprintln!("[DEBUG] Echo value: {:?}", value);
                    }
                    print!("{}", value.to_string());
                }
            }

            Opcode::InitArray => {
                // 创建空数组
                if let Some(result_idx) = inst.result {
                    let array = Zval::new_array();
                    self.set_temp(result_idx, array);
                }
            }

            Opcode::AddArrayElement => {
                // 向数组添加值元素 arr[] = value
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
                            inst.lineno
                    ));
                    }
                }
            }

            Opcode::AddArrayKeyValue => {
                // 向数组添加键值对 arr[key] = value
                // result存储array_tmp, operand1是key, operand2是value
                if let (Some(result_idx), Some(Operand::Tmp(key_idx)), Some(Operand::Tmp(value_idx))) =
                    (inst.result, &inst.operand1, &inst.operand2)
                {
                    let key_zval = self.get_temp(*key_idx, inst.lineno)?;
                    let value = self.get_temp(*value_idx, inst.lineno)?;
                    let array = self.get_temp(result_idx, inst.lineno)?;

                    // 将key转换为ArrayKey
                    let key = match &key_zval.value {
                        ZvalValue::Long(l) => crate::zend::types::ArrayKey::Long(*l),
                        ZvalValue::String(s) => crate::zend::types::ArrayKey::String(s.borrow().val.clone()),
                        _ => crate::zend::types::ArrayKey::String(key_zval.to_string()),
                    };

                    if let ZvalValue::Array(arr_rc) = &array.value {
                        arr_rc.borrow_mut().insert(key, value);
                    } else {
                        return Err(RuntimeError::new(
                            format!("Type error: expected array, found {:?}", array.type_info),
                            inst.lineno
                    ));
                    }
                }
            }

            Opcode::ArrayFetch => {
                // 读取数组元素 $arr[index]
                if let (Some(Operand::Tmp(array_idx)), Some(Operand::Tmp(index_idx)), Some(result_idx)) =
                    (&inst.operand1, &inst.operand2, inst.result)
                {
                    let index_zval = self.get_temp(*index_idx, inst.lineno)?;
                    let array = self.get_temp(*array_idx, inst.lineno)?;

                    // 将index转换为ArrayKey
                    let key = match &index_zval.value {
                        ZvalValue::Long(l) => crate::zend::types::ArrayKey::Long(*l),
                        ZvalValue::String(s) => crate::zend::types::ArrayKey::String(s.borrow().val.clone()),
                        _ => crate::zend::types::ArrayKey::String(index_zval.to_string()),
                    };

                    if let ZvalValue::Array(arr_rc) = &array.value {
                        let value = arr_rc.borrow().get(&key)
                            .cloned()
                            .unwrap_or_else(|| Zval::new_null());
                        self.set_temp(result_idx, value);
                    } else {
                        return Err(RuntimeError::new(
                            format!("Type error: expected array, found {:?}", array.type_info),
                            inst.lineno
                    ));
                    }
                }
            }

            Opcode::ArrayStore => {
                // 写入数组元素 $arr[index] = value
                // result存储array_tmp, operand1是index, operand2是value
                if let (Some(result_idx), Some(Operand::Tmp(index_idx)), Some(Operand::Tmp(value_idx))) =
                    (inst.result, &inst.operand1, &inst.operand2)
                {
                    let index_zval = self.get_temp(*index_idx, inst.lineno)?;
                    let value = self.get_temp(*value_idx, inst.lineno)?;
                    let array = self.get_temp(result_idx, inst.lineno)?;

                    // 将index转换为ArrayKey
                    let key = match &index_zval.value {
                        ZvalValue::Long(l) => crate::zend::types::ArrayKey::Long(*l),
                        ZvalValue::String(s) => crate::zend::types::ArrayKey::String(s.borrow().val.clone()),
                        _ => crate::zend::types::ArrayKey::String(index_zval.to_string()),
                    };

                    if let ZvalValue::Array(arr_rc) = &array.value {
                        arr_rc.borrow_mut().insert(key, value);
                    } else {
                        return Err(RuntimeError::new(
                            format!("Type error: expected array, found {:?}", array.type_info),
                            inst.lineno
                    ));
                    }
                }
            }

            Opcode::Jmp => {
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
                    });
                }
            }

            Opcode::SendVal => {
                if let Some(Operand::Tmp(tmp_idx)) = inst.operand1 {
                    let value = self.get_temp(tmp_idx, inst.lineno)?;
                    // Try to add to method call first, then function call
                    if let Some(ref mut method_call) = self.current_frame.pending_method_call {
                        method_call.args.push(value);
                    } else if let Some(ref mut call) = self.current_frame.pending_call {
                        call.args.push(value);
                    }
                }
            }

            Opcode::DoFcall => {
                if let Some(call) = self.current_frame.pending_call.take() {
                    let result = self.call_function(&call.function_name, call.args, inst.lineno)?;
                    if std::env::var("RPHP_DEBUG").is_ok() {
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
                    if std::env::var("RPHP_DEBUG").is_ok() {
                        eprintln!("[DEBUG] Return setting return_value to: {:?}", value);
                    }
                    self.current_frame.return_value = Some(value);
                } else {
                    if std::env::var("RPHP_DEBUG").is_ok() {
                        eprintln!("[DEBUG] Return setting return_value to: Null");
                    }
                    self.current_frame.return_value = Some(Zval::new_null());
                }

                // 设置 PC 超出范围，立即退出 run() 循环
                self.current_frame.pc = self.current_frame.instructions.len();
            }

            Opcode::NewObject => {
                // 创建新对象 new ClassName()
                if let (Some(Operand::Const(class_name_idx)), Some(result_idx)) =
                    (&inst.operand1, inst.result)
                {
                    let class_name_zval = self.current_frame.constants[*class_name_idx].clone();
                    let class_name = class_name_zval.to_string();

                    // 查找类定义
                    if let Some(class_entry) = self.classes.get(&class_name).cloned() {
                        // 创建新对象
                        let obj = Zval::new_object(class_name.clone());

                        // 初始化属性的默认值（包括从父类继承的）
                        if let ZvalValue::Object(obj_rc) = &obj.value {
                            let mut obj_ref = obj_rc.borrow_mut();

                            // 首先初始化父类的属性
                            if let Some(parent_name) = &class_entry.parent {
                                if let Some(parent_entry) = self.classes.get(parent_name).cloned() {
                                    for prop in &parent_entry.properties {
                                        let default_value = prop.default_value.clone()
                                            .unwrap_or_else(|| Zval::new_null());
                                        obj_ref.set_property(prop.name.clone(), default_value);
                                    }
                                }
                            }

                            // 然后初始化自己的属性（可以覆盖父类属性）
                            for prop in &class_entry.properties {
                                let default_value = prop.default_value.clone()
                                    .unwrap_or_else(|| Zval::new_null());
                                obj_ref.set_property(prop.name.clone(), default_value);
                            }
                        }

                        self.set_temp(result_idx, obj);
                    } else {
                        return Err(RuntimeError::new(
                            format!("Class '{}' not found", class_name),
                            inst.lineno
                    ));
                    }
                }
            }

            Opcode::FetchProperty => {
                // 读取对象属性 $obj->property
                if let (Some(Operand::Tmp(obj_idx)), Some(Operand::Const(prop_name_idx)), Some(result_idx)) =
                    (&inst.operand1, &inst.operand2, inst.result)
                {
                    let obj = self.get_temp(*obj_idx, inst.lineno)?;
                    let prop_name_zval = self.current_frame.constants[*prop_name_idx].clone();
                    let prop_name = prop_name_zval.to_string();

                    if let ZvalValue::Object(obj_rc) = &obj.value {
                        let obj_ref = obj_rc.borrow();
                        let value = obj_ref.get_property(&prop_name)
                            .cloned()
                            .unwrap_or_else(|| Zval::new_null());
                        self.set_temp(result_idx, value);
                    } else {
                        return Err(RuntimeError::new(
                            format!("Type error: expected object, found {:?}", obj.type_info),
                            inst.lineno
                    ));
                    }
                }
            }

            Opcode::StoreProperty => {
                // 写入对象属性 $obj->property = value
                // operand1: object tmp, operand2: property name const, result: value tmp
                if let (Some(Operand::Tmp(obj_idx)), Some(Operand::Const(prop_name_idx)), Some(value_idx)) =
                    (&inst.operand1, &inst.operand2, inst.result)
                {
                    let obj = self.get_temp(*obj_idx, inst.lineno)?;
                    let prop_name_zval = self.current_frame.constants[*prop_name_idx].clone();
                    let prop_name = prop_name_zval.to_string();
                    let value = self.get_temp(value_idx, inst.lineno)?;

                    if let ZvalValue::Object(obj_rc) = &obj.value {
                        let mut obj_ref = obj_rc.borrow_mut();
                        obj_ref.set_property(prop_name, value);
                    } else {
                        return Err(RuntimeError::new(
                            format!("Type error: expected object, found {:?}", obj.type_info),
                            inst.lineno
                    ));
                    }
                }
            }

            Opcode::InitMethod => {
                // 初始化方法调用 $obj->method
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
                    });
                }
            }

            Opcode::DoMethodCall => {
                // 执行方法调用
                if let Some(method_call) = self.current_frame.pending_method_call.take() {
                    let result = self.call_method(method_call.object, &method_call.method_name, method_call.args, inst.lineno)?;
                    if let Some(result_idx) = inst.result {
                        self.set_temp(result_idx, result);
                    }
                }
            }

            Opcode::InitProperty => {
                // 初始化对象属性（暂时不需要实现，在NewObject中已处理）
            }
        }

        Ok(())
    }

    fn get_var(&self, name: &str, lineno: u32) -> Result<Zval, RuntimeError> {
        self.current_frame
            .symbol_table
            .get(name)
            .or_else(|| self.global_symbol_table.get(name))
            .cloned()
            .ok_or_else(|| RuntimeError::new(format!("Undefined variable: ${}", name), lineno))
    }

    fn set_var(&mut self, name: String, value: Zval) {
        self.current_frame.symbol_table.insert(name, value);
    }

    fn get_temp(&self, idx: u32, lineno: u32) -> Result<Zval, RuntimeError> {
        if std::env::var("RPHP_DEBUG").is_ok() {
            eprintln!("[DEBUG] get_temp({}), temp_vars.len()={}", idx, self.current_frame.temp_vars.len());
        }
        self.current_frame
            .temp_vars
            .get(idx as usize)
            .cloned()
            .ok_or_else(|| RuntimeError::new(format!("Invalid temporary variable: T{}", idx), lineno))
    }

    fn set_temp(&mut self, idx: u32, value: Zval) {
        let idx = idx as usize;
        if std::env::var("RPHP_DEBUG").is_ok() {
            eprintln!("[DEBUG] set_temp({}) BEFORE, temp_vars.len()={}", idx, self.current_frame.temp_vars.len());
        }
        if idx >= self.current_frame.temp_vars.len() {
            self.current_frame
                .temp_vars
                .resize(idx + 1, Zval::new_undef());
        }
        self.current_frame.temp_vars[idx] = value;
        if std::env::var("RPHP_DEBUG").is_ok() {
            eprintln!("[DEBUG] set_temp({}) AFTER, temp_vars.len()={}", idx, self.current_frame.temp_vars.len());
        }
    }

    fn add_values(&self, left: &Zval, right: &Zval) -> Result<Zval, RuntimeError> {
        use crate::zend::types::ZvalValue;
        match (&left.value, &right.value) {
            (ZvalValue::Long(l), ZvalValue::Long(r)) => Ok(Zval::new_long(l + r)),
            (ZvalValue::Double(l), ZvalValue::Double(r)) => Ok(Zval::new_double(l + r)),
            (ZvalValue::Long(l), ZvalValue::Double(r)) => Ok(Zval::new_double(*l as f64 + r)),
            (ZvalValue::Double(l), ZvalValue::Long(r)) => Ok(Zval::new_double(l + *r as f64)),
            _ => {
                let l = left.to_long();
                let r = right.to_long();
                Ok(Zval::new_long(l + r))
            }
        }
    }

    fn sub_values(&self, left: &Zval, right: &Zval) -> Result<Zval, RuntimeError> {
        use crate::zend::types::ZvalValue;
        match (&left.value, &right.value) {
            (ZvalValue::Long(l), ZvalValue::Long(r)) => Ok(Zval::new_long(l - r)),
            (ZvalValue::Double(l), ZvalValue::Double(r)) => Ok(Zval::new_double(l - r)),
            (ZvalValue::Long(l), ZvalValue::Double(r)) => Ok(Zval::new_double(*l as f64 - r)),
            (ZvalValue::Double(l), ZvalValue::Long(r)) => Ok(Zval::new_double(l - *r as f64)),
            _ => {
                let l = left.to_long();
                let r = right.to_long();
                Ok(Zval::new_long(l - r))
            }
        }
    }

    fn mul_values(&self, left: &Zval, right: &Zval) -> Result<Zval, RuntimeError> {
        use crate::zend::types::ZvalValue;
        match (&left.value, &right.value) {
            (ZvalValue::Long(l), ZvalValue::Long(r)) => Ok(Zval::new_long(l * r)),
            (ZvalValue::Double(l), ZvalValue::Double(r)) => Ok(Zval::new_double(l * r)),
            (ZvalValue::Long(l), ZvalValue::Double(r)) => Ok(Zval::new_double(*l as f64 * r)),
            (ZvalValue::Double(l), ZvalValue::Long(r)) => Ok(Zval::new_double(l * *r as f64)),
            _ => {
                let l = left.to_long();
                let r = right.to_long();
                Ok(Zval::new_long(l * r))
            }
        }
    }

    fn div_values(&self, left: &Zval, right: &Zval, lineno: u32) -> Result<Zval, RuntimeError> {
        let r = right.to_double();
        if r == 0.0 {
            return Err(RuntimeError::new("Division by zero".to_string(), lineno));
        }
        let l = left.to_double();
        Ok(Zval::new_double(l / r))
    }

    fn compare_values(&self, left: &Zval, right: &Zval, opcode: Opcode, lineno: u32) -> Result<Zval, RuntimeError> {
        let result = match opcode {
            Opcode::IsEqual => left.to_long() == right.to_long(),
            Opcode::IsNotEqual => left.to_long() != right.to_long(),
            Opcode::IsIdentical => {
                // 简化的 === 实现
                std::mem::discriminant(&left.type_info) == std::mem::discriminant(&right.type_info)
                    && left.to_long() == right.to_long()
            }
            Opcode::IsNotIdentical => {
                std::mem::discriminant(&left.type_info) != std::mem::discriminant(&right.type_info)
                    || left.to_long() != right.to_long()
            }
            Opcode::IsLess => left.to_long() < right.to_long(),
            Opcode::IsGreater => left.to_long() > right.to_long(),
            Opcode::IsLessOrEqual => left.to_long() <= right.to_long(),
            Opcode::IsGreaterOrEqual => left.to_long() >= right.to_long(),
            _ => return Err(RuntimeError::new(format!("Unimplemented opcode: {:?}", opcode), lineno)),
        };
        Ok(Zval::new_bool(result))
    }

    fn call_function(&mut self, name: &str, args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
        if std::env::var("RPHP_DEBUG").is_ok() {
            eprintln!("[DEBUG] call_function({}) START", name);
        }

        // Check for built-in functions first
        if let Some(result) = self.call_builtin_function(name, args.clone(), lineno)? {
            return Ok(result);
        }

        // User-defined function
        let func = self
            .functions
            .get(name)
            .ok_or_else(|| RuntimeError::new(format!("Call to undefined function {}()", name), lineno))?
            .clone();

        // 创建新的执行帧
        let mut new_frame = ExecutionFrame::new();
        new_frame.instructions = func.instructions;

        // 绑定参数
        for (i, param_name) in func.params.iter().enumerate() {
            if let Some(arg) = args.get(i) {
                new_frame.symbol_table.insert(param_name.clone(), arg.clone());
            }
        }

        // 保存当前帧，切换到新帧
        let old_frame = std::mem::replace(&mut self.current_frame, new_frame);
        self.call_stack.push(old_frame);

        // 执行函数
        self.run()?;

        if std::env::var("RPHP_DEBUG").is_ok() {
            eprintln!("[DEBUG] call_function({}) after run(), restoring frame", name);
        }

        // 获取返回值（在恢复帧之前）
        let return_value = self.current_frame.return_value.clone().unwrap_or_else(|| Zval::new_null());
        if std::env::var("RPHP_DEBUG").is_ok() {
            eprintln!("[DEBUG] call_function({}) return_value from function frame: {:?}", name, return_value);
        }

        // 恢复调用者帧
        if let Some(caller_frame) = self.call_stack.pop() {
            self.current_frame = caller_frame;
        }

        if std::env::var("RPHP_DEBUG").is_ok() {
            eprintln!("[DEBUG] call_function({}) END, returning {:?}", name, return_value);
        }
        Ok(return_value)
    }

    fn call_method(&mut self, object: Zval, method_name: &str, args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
        // Get class name from object
        let class_name = if let ZvalValue::Object(obj_rc) = &object.value {
            obj_rc.borrow().class_name.clone()
        } else {
            return Err(RuntimeError::new(
                format!("Type error: expected object, found {:?}", object.type_info),
                lineno
            ));
        };

        // Find the class definition
        let class_entry = self.classes.get(&class_name)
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
                lineno
            ));
        }

        let method = method_found.unwrap();

        // 创建新的执行帧
        let mut new_frame = ExecutionFrame::new();
        new_frame.instructions = method.instructions;
        new_frame.constants = method.constants;  // Set method's constants

        // 绑定 $this 变量
        new_frame.symbol_table.insert("this".to_string(), object);

        // 绑定参数
        for (i, param_name) in method.params.iter().enumerate() {
            if let Some(arg) = args.get(i) {
                new_frame.symbol_table.insert(param_name.clone(), arg.clone());
            }
        }

        // 保存当前帧，切换到新帧
        let old_frame = std::mem::replace(&mut self.current_frame, new_frame);
        self.call_stack.push(old_frame);

        // 执行方法
        self.run()?;

        // 获取返回值（在恢复帧之前）
        let return_value = self.current_frame.return_value.clone().unwrap_or_else(|| Zval::new_null());

        // 恢复调用者帧
        if let Some(caller_frame) = self.call_stack.pop() {
            self.current_frame = caller_frame;
        }

        Ok(return_value)
    }

    fn call_user_function(
        &mut self,
        func_name: &str,
        args: Vec<Zval>
    ) -> Result<Zval, RuntimeError> {
        let func_entry = self.functions.get(func_name).cloned()
            .ok_or_else(|| RuntimeError::new(
                format!("Call to undefined function {}", func_name),
                0
            ))?;

        if args.len() != func_entry.params.len() {
            return Err(RuntimeError::new(
                format!(
                    "{}() expects exactly {} parameters, {} given",
                    func_name, func_entry.params.len(), args.len()
                ),
                0
            ));
        }

        let mut new_frame = ExecutionFrame::new();
        new_frame.instructions = func_entry.instructions.clone();
        new_frame.constants = func_entry.constants.clone();  // Set function's constants

        for (param_name, arg_val) in func_entry.params.iter().zip(args.iter()) {
            new_frame.symbol_table.insert(param_name.clone(), arg_val.clone());
        }

        self.call_stack.push(std::mem::replace(&mut self.current_frame, new_frame));

        let result = self.run();

        let mut called_frame = self.call_stack.pop().unwrap();
        std::mem::swap(&mut self.current_frame, &mut called_frame);

        result?;
        Ok(called_frame.return_value.unwrap_or_else(|| Zval::new_null()))
    }

    fn call_builtin_function(&mut self, name: &str, args: Vec<Zval>, lineno: u32) -> Result<Option<Zval>, RuntimeError> {
        match name {
            // Array functions
            "count" => {
                if args.len() != 1 {
                    return Err(RuntimeError::new(
                        "count() expects exactly 1 argument".to_string(),
                        lineno
                    ));
                }
                match &args[0].value {
                    ZvalValue::Array(arr) => {
                        Ok(Some(Zval::new_long(arr.borrow().len() as i64)))
                    }
                    _ => Ok(Some(Zval::new_long(0)))
                }
            }

            "array_push" => {
                if args.len() < 2 {
                    return Err(RuntimeError::new(
                        "array_push() expects at least 2 arguments".to_string(),
                        lineno
                    ));
                }
                // Note: array_push modifies the array in place
                // For now, we return the new count
                match &args[0].value {
                    ZvalValue::Array(arr) => {
                        let mut arr_ref = arr.borrow_mut();
                        for i in 1..args.len() {
                            arr_ref.push(args[i].clone());
                        }
                        Ok(Some(Zval::new_long(arr_ref.len() as i64)))
                    }
                    _ => Err(RuntimeError::new(
                        "array_push() expects parameter 1 to be array".to_string(),
                        lineno
                    ))
                }
            }

            "array_pop" => {
                if args.len() != 1 {
                    return Err(RuntimeError::new(
                        "array_pop() expects exactly 1 argument".to_string(),
                        lineno
                    ));
                }
                match &args[0].value {
                    ZvalValue::Array(arr) => {
                        let mut arr_ref = arr.borrow_mut();
                        if arr_ref.len() > 0 {
                            // Pop the last element
                            let last_idx = (arr_ref.len() - 1) as i64;
                            let key = crate::zend::types::ArrayKey::Long(last_idx);
                            if let Some(val) = arr_ref.get(&key) {
                                let result = val.clone();
                                // Remove it (simplified - just reduce length)
                                Ok(Some(result))
                            } else {
                                Ok(Some(Zval::new_null()))
                            }
                        } else {
                            Ok(Some(Zval::new_null()))
                        }
                    }
                    _ => Err(RuntimeError::new(
                        "array_pop() expects parameter 1 to be array".to_string(),
                        lineno
                    ))
                }
            }

            "in_array" => {
                if args.len() < 2 {
                    return Err(RuntimeError::new(
                        "in_array() expects at least 2 arguments".to_string(),
                        lineno
                    ));
                }
                let needle = &args[0];
                match &args[1].value {
                    ZvalValue::Array(arr) => {
                        let arr_ref = arr.borrow();
                        for i in 0..arr_ref.len() {
                            let key = crate::zend::types::ArrayKey::Long(i as i64);
                            if let Some(val) = arr_ref.get(&key) {
                                // Simple equality check
                                if val.to_string() == needle.to_string() {
                                    return Ok(Some(Zval::new_bool(true)));
                                }
                            }
                        }
                        Ok(Some(Zval::new_bool(false)))
                    }
                    _ => Err(RuntimeError::new(
                        "in_array() expects parameter 2 to be array".to_string(),
                        lineno
                    ))
                }
            }

            // String functions
            "strlen" => {
                if args.len() != 1 {
                    return Err(RuntimeError::new(
                        "strlen() expects exactly 1 argument".to_string(),
                        lineno
                    ));
                }
                let s = args[0].to_string();
                Ok(Some(Zval::new_long(s.len() as i64)))
            }

            "substr" => {
                if args.len() < 2 || args.len() > 3 {
                    return Err(RuntimeError::new(
                        "substr() expects 2 or 3 arguments".to_string(),
                        lineno
                    ));
                }
                let s = args[0].to_string();
                let start = args[1].to_long() as usize;
                let length = if args.len() == 3 {
                    Some(args[2].to_long() as usize)
                } else {
                    None
                };

                let result = if let Some(len) = length {
                    s.chars().skip(start).take(len).collect::<String>()
                } else {
                    s.chars().skip(start).collect::<String>()
                };
                Ok(Some(Zval::new_string(result)))
            }

            "str_replace" => {
                if args.len() != 3 {
                    return Err(RuntimeError::new(
                        "str_replace() expects exactly 3 arguments".to_string(),
                        lineno
                    ));
                }
                let search = args[0].to_string();
                let replace = args[1].to_string();
                let subject = args[2].to_string();
                let result = subject.replace(&search, &replace);
                Ok(Some(Zval::new_string(result)))
            }

            "strtoupper" => {
                if args.len() != 1 {
                    return Err(RuntimeError::new(
                        "strtoupper() expects exactly 1 argument".to_string(),
                        lineno
                    ));
                }
                let s = args[0].to_string();
                Ok(Some(Zval::new_string(s.to_uppercase())))
            }

            "strtolower" => {
                if args.len() != 1 {
                    return Err(RuntimeError::new(
                        "strtolower() expects exactly 1 argument".to_string(),
                        lineno
                    ));
                }
                let s = args[0].to_string();
                Ok(Some(Zval::new_string(s.to_lowercase())))
            }

            "array_merge" => {
                if args.len() < 1 {
                    return Err(RuntimeError::new(
                        "array_merge() expects at least 1 argument".to_string(),
                        lineno
                    ));
                }
                // Create new array and merge all arrays into it
                let mut result_array = crate::zend::types::ZendArray::new();
                let mut index = 0i64;

                for arg in &args {
                    match &arg.value {
                        ZvalValue::Array(arr) => {
                            let arr_ref = arr.borrow();
                            for i in 0..arr_ref.len() {
                                let key = crate::zend::types::ArrayKey::Long(i as i64);
                                if let Some(val) = arr_ref.get(&key) {
                                    result_array.insert(
                                        crate::zend::types::ArrayKey::Long(index),
                                        val.clone()
                                    );
                                    index += 1;
                                }
                            }
                        }
                        _ => {} // Skip non-array arguments
                    }
                }
                Ok(Some(Zval {
                    value: ZvalValue::Array(std::rc::Rc::new(std::cell::RefCell::new(result_array))),
                    type_info: crate::zend::types::ZvalType::Array,
                    refcount: 1,
                    is_ref: false,
                }))
            }

            "array_keys" => {
                if args.len() != 1 {
                    return Err(RuntimeError::new(
                        "array_keys() expects exactly 1 argument".to_string(),
                        lineno
                    ));
                }
                match &args[0].value {
                    ZvalValue::Array(arr) => {
                        let arr_ref = arr.borrow();
                        let mut keys_array = crate::zend::types::ZendArray::new();
                        let mut index = 0i64;

                        for i in 0..arr_ref.len() {
                            let key = crate::zend::types::ArrayKey::Long(i as i64);
                            if arr_ref.get(&key).is_some() {
                                keys_array.insert(
                                    crate::zend::types::ArrayKey::Long(index),
                                    Zval::new_long(i as i64)
                                );
                                index += 1;
                            }
                        }
                        Ok(Some(Zval {
                            value: ZvalValue::Array(std::rc::Rc::new(std::cell::RefCell::new(keys_array))),
                            type_info: crate::zend::types::ZvalType::Array,
                            refcount: 1,
                            is_ref: false,
                        }))
                    }
                    _ => Err(RuntimeError::new(
                        "array_keys() expects parameter 1 to be array".to_string(),
                        lineno
                    ))
                }
            }

            "array_values" => {
                if args.len() != 1 {
                    return Err(RuntimeError::new(
                        "array_values() expects exactly 1 argument".to_string(),
                        lineno
                    ));
                }
                match &args[0].value {
                    ZvalValue::Array(arr) => {
                        let arr_ref = arr.borrow();
                        let mut values_array = crate::zend::types::ZendArray::new();
                        let mut index = 0i64;

                        for i in 0..arr_ref.len() {
                            let key = crate::zend::types::ArrayKey::Long(i as i64);
                            if let Some(val) = arr_ref.get(&key) {
                                values_array.insert(
                                    crate::zend::types::ArrayKey::Long(index),
                                    val.clone()
                                );
                                index += 1;
                            }
                        }
                        Ok(Some(Zval {
                            value: ZvalValue::Array(std::rc::Rc::new(std::cell::RefCell::new(values_array))),
                            type_info: crate::zend::types::ZvalType::Array,
                            refcount: 1,
                            is_ref: false,
                        }))
                    }
                    _ => Err(RuntimeError::new(
                        "array_values() expects parameter 1 to be array".to_string(),
                        lineno
                    ))
                }
            }

            "trim" => {
                if args.len() != 1 {
                    return Err(RuntimeError::new(
                        "trim() expects exactly 1 argument".to_string(),
                        lineno
                    ));
                }
                let s = args[0].to_string();
                Ok(Some(Zval::new_string(s.trim().to_string())))
            }

            "explode" => {
                if args.len() != 2 {
                    return Err(RuntimeError::new(
                        "explode() expects exactly 2 arguments".to_string(),
                        lineno
                    ));
                }
                let delimiter = args[0].to_string();
                let string = args[1].to_string();

                let parts: Vec<&str> = string.split(&delimiter).collect();
                let mut result_array = crate::zend::types::ZendArray::new();

                for (i, part) in parts.iter().enumerate() {
                    result_array.insert(
                        crate::zend::types::ArrayKey::Long(i as i64),
                        Zval::new_string(part.to_string())
                    );
                }
                Ok(Some(Zval {
                    value: ZvalValue::Array(std::rc::Rc::new(std::cell::RefCell::new(result_array))),
                    type_info: crate::zend::types::ZvalType::Array,
                    refcount: 1,
                    is_ref: false,
                }))
            }

            "implode" => {
                if args.len() != 2 {
                    return Err(RuntimeError::new(
                        "implode() expects exactly 2 arguments".to_string(),
                        lineno
                    ));
                }
                let glue = args[0].to_string();

                match &args[1].value {
                    ZvalValue::Array(arr) => {
                        let arr_ref = arr.borrow();
                        let mut parts = Vec::new();

                        for i in 0..arr_ref.len() {
                            let key = crate::zend::types::ArrayKey::Long(i as i64);
                            if let Some(val) = arr_ref.get(&key) {
                                parts.push(val.to_string());
                            }
                        }
                        Ok(Some(Zval::new_string(parts.join(&glue))))
                    }
                    _ => Err(RuntimeError::new(
                        "implode() expects parameter 2 to be array".to_string(),
                        lineno
                    ))
                }
            }

            "abs" => {
                if args.len() != 1 {
                    return Err(RuntimeError::new(
                        "abs() expects exactly 1 argument".to_string(),
                        lineno
                    ));
                }
                let n = args[0].to_long();
                Ok(Some(Zval::new_long(n.abs())))
            }

            "max" => {
                if args.len() < 1 {
                    return Err(RuntimeError::new(
                        "max() expects at least 1 argument".to_string(),
                        lineno
                    ));
                }
                let mut max_val = args[0].to_long();
                for arg in &args[1..] {
                    let val = arg.to_long();
                    if val > max_val {
                        max_val = val;
                    }
                }
                Ok(Some(Zval::new_long(max_val)))
            }

            "min" => {
                if args.len() < 1 {
                    return Err(RuntimeError::new(
                        "min() expects at least 1 argument".to_string(),
                        lineno
                    ));
                }
                let mut min_val = args[0].to_long();
                for arg in &args[1..] {
                    let val = arg.to_long();
                    if val < min_val {
                        min_val = val;
                    }
                }
                Ok(Some(Zval::new_long(min_val)))
            }

            "pow" => {
                if args.len() != 2 {
                    return Err(RuntimeError::new(
                        "pow() expects exactly 2 arguments".to_string(),
                        lineno
                    ));
                }
                let base = args[0].to_long();
                let exponent = args[1].to_long();

                if exponent < 0 {
                    let result = (base as f64).powi(exponent as i32);
                    Ok(Some(Zval::new_double(result)))
                } else {
                    let result = base.pow(exponent as u32);
                    Ok(Some(Zval::new_long(result)))
                }
            }

            "array_sum" => {
                if args.len() != 1 {
                    return Err(RuntimeError::new(
                        "array_sum() expects exactly 1 parameter".to_string(),
                        lineno
                    ));
                }

                match &args[0].value {
                    ZvalValue::Array(arr) => {
                        let arr_ref = arr.borrow();
                        let mut sum = 0i64;
                        let mut has_float = false;
                        let mut float_sum = 0.0f64;

                        for i in 0..arr_ref.len() {
                            let key = crate::zend::types::ArrayKey::Long(i as i64);
                            if let Some(val) = arr_ref.get(&key) {
                                match &val.value {
                                    ZvalValue::Long(n) => {
                                        if has_float {
                                            float_sum += *n as f64;
                                        } else {
                                            sum += n;
                                        }
                                    }
                                    ZvalValue::Double(f) => {
                                        if !has_float {
                                            float_sum = sum as f64;
                                            has_float = true;
                                        }
                                        float_sum += f;
                                    }
                                    ZvalValue::Bool(b) => {
                                        let val = if *b { 1 } else { 0 };
                                        if has_float {
                                            float_sum += val as f64;
                                        } else {
                                            sum += val;
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }

                        if has_float {
                            Ok(Some(Zval::new_double(float_sum)))
                        } else {
                            Ok(Some(Zval::new_long(sum)))
                        }
                    }
                    _ => Err(RuntimeError::new(
                        "array_sum() expects parameter 1 to be array".to_string(),
                        lineno
                    ))
                }
            }

            "array_reverse" => {
                if args.len() != 1 {
                    return Err(RuntimeError::new(
                        "array_reverse() expects exactly 1 parameter".to_string(),
                        lineno
                    ));
                }

                match &args[0].value {
                    ZvalValue::Array(arr) => {
                        let arr_ref = arr.borrow();
                        let mut reversed = crate::zend::types::ZendArray::new();

                        // Collect elements in reverse order
                        let mut elements = Vec::new();
                        for i in 0..arr_ref.len() {
                            let key = crate::zend::types::ArrayKey::Long(i as i64);
                            if let Some(val) = arr_ref.get(&key) {
                                elements.push(val.clone());
                            }
                        }

                        // Insert in reverse order with new indices
                        for (i, val) in elements.iter().rev().enumerate() {
                            reversed.insert(
                                crate::zend::types::ArrayKey::Long(i as i64),
                                val.clone()
                            );
                        }

                        Ok(Some(Zval {
                            value: ZvalValue::Array(std::rc::Rc::new(std::cell::RefCell::new(reversed))),
                            type_info: crate::zend::types::ZvalType::Array,
                            refcount: 1,
                            is_ref: false,
                        }))
                    }
                    _ => Err(RuntimeError::new(
                        "array_reverse() expects parameter 1 to be array".to_string(),
                        lineno
                    ))
                }
            }

            "array_map" => {
                if args.len() != 2 {
                    return Err(RuntimeError::new(
                        "array_map() expects exactly 2 parameters".to_string(),
                        lineno
                    ));
                }

                let func_name = match &args[0].value {
                    ZvalValue::String(s) => s.borrow().val.clone(),
                    _ => return Err(RuntimeError::new(
                        "array_map() expects parameter 1 to be a valid callback".to_string(),
                        lineno
                    )),
                };

                let array = match &args[1].value {
                    ZvalValue::Array(arr) => arr.clone(),
                    _ => return Err(RuntimeError::new(
                        "array_map() expects parameter 2 to be array".to_string(),
                        lineno
                    )),
                };

                if !self.functions.contains_key(func_name.as_str()) {
                    return Err(RuntimeError::new(
                        format!("array_map(): callback function '{}' not found", func_name),
                        lineno
                    ));
                }

                let mut result = crate::zend::types::ZendArray::new();

                // Collect all values first to avoid borrow issues
                let values: Vec<(crate::zend::types::ArrayKey, Zval)> = {
                    let arr_ref = array.borrow();
                    let mut vals = Vec::new();
                    for i in 0..arr_ref.len() {
                        let key = crate::zend::types::ArrayKey::Long(i as i64);
                        if let Some(val) = arr_ref.get(&key) {
                            vals.push((key, val.clone()));
                        }
                    }
                    vals
                };

                // Now call the function for each value
                for (key, val) in values {
                    let mapped_val = self.call_user_function(&func_name, vec![val.clone()])?;
                    result.insert(key, mapped_val);
                }

                Ok(Some(Zval {
                    value: ZvalValue::Array(std::rc::Rc::new(std::cell::RefCell::new(result))),
                    type_info: crate::zend::types::ZvalType::Array,
                    refcount: 1,
                    is_ref: false,
                }))
            }

            "array_filter" => {
                if args.is_empty() || args.len() > 2 {
                    return Err(RuntimeError::new(
                        "array_filter() expects 1 or 2 parameters".to_string(),
                        lineno
                    ));
                }

                let array = match &args[0].value {
                    ZvalValue::Array(arr) => arr.clone(),
                    _ => return Err(RuntimeError::new(
                        "array_filter() expects parameter 1 to be array".to_string(),
                        lineno
                    )),
                };

                let mut result = crate::zend::types::ZendArray::new();

                if args.len() == 1 {
                    // No callback, filter by truthiness
                    let arr_ref = array.borrow();
                    for i in 0..arr_ref.len() {
                        let key = crate::zend::types::ArrayKey::Long(i as i64);
                        if let Some(val) = arr_ref.get(&key) {
                            if val.to_bool() {
                                result.insert(key, val.clone());
                            }
                        }
                    }
                } else {
                    // With callback
                    let func_name = match &args[1].value {
                        ZvalValue::String(s) => s.borrow().val.clone(),
                        _ => return Err(RuntimeError::new(
                            "array_filter() expects parameter 2 to be a valid callback".to_string(),
                            lineno
                        )),
                    };

                    if !self.functions.contains_key(func_name.as_str()) {
                        return Err(RuntimeError::new(
                            format!("array_filter(): callback function '{}' not found", func_name),
                            lineno
                        ));
                    }

                    // Collect all values first to avoid borrow issues
                    let values: Vec<(crate::zend::types::ArrayKey, Zval)> = {
                        let arr_ref = array.borrow();
                        let mut vals = Vec::new();
                        for i in 0..arr_ref.len() {
                            let key = crate::zend::types::ArrayKey::Long(i as i64);
                            if let Some(val) = arr_ref.get(&key) {
                                vals.push((key, val.clone()));
                            }
                        }
                        vals
                    };

                    for (key, val) in values {
                        let filter_result = self.call_user_function(&func_name, vec![val.clone()])?;
                        if filter_result.to_bool() {
                            result.insert(key, val);
                        }
                    }
                }

                Ok(Some(Zval {
                    value: ZvalValue::Array(std::rc::Rc::new(std::cell::RefCell::new(result))),
                    type_info: crate::zend::types::ZvalType::Array,
                    refcount: 1,
                    is_ref: false,
                }))
            }

            "array_reduce" => {
                if args.len() < 2 || args.len() > 3 {
                    return Err(RuntimeError::new(
                        "array_reduce() expects 2 or 3 parameters".to_string(),
                        lineno
                    ));
                }

                let array = match &args[0].value {
                    ZvalValue::Array(arr) => arr.clone(),
                    _ => return Err(RuntimeError::new(
                        "array_reduce() expects parameter 1 to be array".to_string(),
                        lineno
                    )),
                };

                let func_name = match &args[1].value {
                    ZvalValue::String(s) => s.borrow().val.clone(),
                    _ => return Err(RuntimeError::new(
                        "array_reduce() expects parameter 2 to be a valid callback".to_string(),
                        lineno
                    )),
                };

                if !self.functions.contains_key(func_name.as_str()) {
                    return Err(RuntimeError::new(
                        format!("array_reduce(): callback function '{}' not found", func_name),
                        lineno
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
                    let mut vals = Vec::new();
                    for i in 0..arr_ref.len() {
                        let key = crate::zend::types::ArrayKey::Long(i as i64);
                        if let Some(val) = arr_ref.get(&key) {
                            vals.push(val.clone());
                        }
                    }
                    vals
                };

                for val in values {
                    accumulator = self.call_user_function(
                        &func_name,
                        vec![accumulator, val]
                    )?;
                }

                Ok(Some(accumulator))
            }

            _ => Ok(None) // Not a built-in function
        }
    }
}
