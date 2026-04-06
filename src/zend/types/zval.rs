use crate::zend::compiler::opcode::Instruction;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// PHP value type tag
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ZvalType {
    Undef,     // Undefined
    Null,      // null
    Bool,      // boolean
    Long,      // integer
    Double,    // float
    String,    // string
    Array,     // array
    Object,    // object
    Resource,  // resource
    Reference, // reference
    Closure,   // closure/anonymous function
}

/// Zval value part
#[derive(Debug, Clone)]
pub enum ZvalValue {
    Undef,
    Null,
    Bool(bool),
    Long(i64),
    Double(f64),
    String(Rc<RefCell<super::ZendString>>),
    Array(Rc<RefCell<super::ZendArray>>),
    Object(Rc<RefCell<super::ZendObject>>),
    Resource(Rc<RefCell<String>>),
    Reference(Rc<RefCell<Zval>>),
    Closure(Rc<RefCell<ClosureValue>>),
}

/// Runtime closure value - holds compiled body + captured variable values
#[derive(Debug, Clone)]
pub struct ClosureValue {
    pub params: Vec<String>,
    pub instructions: Vec<Instruction>,
    pub constants: Vec<Zval>,
    pub captured_vars: HashMap<String, Zval>, // captured values from use()
}

/// Main Zval structure
#[derive(Debug, Clone)]
pub struct Zval {
    pub value: ZvalValue,
    pub type_info: ZvalType,
    pub refcount: u32,
    pub is_ref: bool,
}

impl Zval {
    pub fn new_undef() -> Self {
        Zval {
            value: ZvalValue::Undef,
            type_info: ZvalType::Undef,
            refcount: 1,
            is_ref: false,
        }
    }

    pub fn new_null() -> Self {
        Zval {
            value: ZvalValue::Null,
            type_info: ZvalType::Null,
            refcount: 1,
            is_ref: false,
        }
    }

    pub fn new_bool(val: bool) -> Self {
        Zval {
            value: ZvalValue::Bool(val),
            type_info: ZvalType::Bool,
            refcount: 1,
            is_ref: false,
        }
    }

    pub fn new_long(val: i64) -> Self {
        Zval {
            value: ZvalValue::Long(val),
            type_info: ZvalType::Long,
            refcount: 1,
            is_ref: false,
        }
    }

    pub fn new_double(val: f64) -> Self {
        Zval {
            value: ZvalValue::Double(val),
            type_info: ZvalType::Double,
            refcount: 1,
            is_ref: false,
        }
    }

    pub fn new_string(val: String) -> Self {
        Zval {
            value: ZvalValue::String(Rc::new(RefCell::new(super::ZendString { val, hash: None }))),
            type_info: ZvalType::String,
            refcount: 1,
            is_ref: false,
        }
    }

    pub fn new_array() -> Self {
        Zval {
            value: ZvalValue::Array(Rc::new(RefCell::new(super::ZendArray {
                elements: Vec::new(),
                next_index: 0,
            }))),
            type_info: ZvalType::Array,
            refcount: 1,
            is_ref: false,
        }
    }

    /// Create a Zval wrapping an existing ZendArray.
    pub fn new_array_from(arr: super::ZendArray) -> Self {
        Zval {
            value: ZvalValue::Array(Rc::new(RefCell::new(arr))),
            type_info: ZvalType::Array,
            refcount: 1,
            is_ref: false,
        }
    }

    pub fn new_object(class_name: String) -> Self {
        Zval {
            value: ZvalValue::Object(Rc::new(RefCell::new(super::ZendObject::new(class_name)))),
            type_info: ZvalType::Object,
            refcount: 1,
            is_ref: false,
        }
    }

    pub fn new_object_with_readonly(
        class_name: String,
        readonly_props: std::collections::HashSet<String>,
    ) -> Self {
        Zval {
            value: ZvalValue::Object(Rc::new(RefCell::new(super::ZendObject::new_with_class(
                class_name,
                readonly_props,
            )))),
            type_info: ZvalType::Object,
            refcount: 1,
            is_ref: false,
        }
    }

    pub fn new_closure(closure_val: ClosureValue) -> Self {
        Zval {
            value: ZvalValue::Closure(Rc::new(RefCell::new(closure_val))),
            type_info: ZvalType::Closure,
            refcount: 1,
            is_ref: false,
        }
    }

    pub fn addref(&mut self) {
        self.refcount += 1;
    }

    pub fn delref(&mut self) -> u32 {
        if self.refcount > 0 {
            self.refcount -= 1;
        }
        self.refcount
    }

    /// Convert to bool
    pub fn to_bool(&self) -> bool {
        match &self.value {
            ZvalValue::Undef | ZvalValue::Null => false,
            ZvalValue::Bool(b) => *b,
            ZvalValue::Long(l) => *l != 0,
            ZvalValue::Double(d) => *d != 0.0 && !d.is_nan(),
            ZvalValue::String(s) => {
                let val = &s.borrow().val;
                !val.is_empty() && val != "0"
            }
            ZvalValue::Array(arr) => !arr.borrow().elements.is_empty(),
            _ => true,
        }
    }

    /// Convert to long
    pub fn to_long(&self) -> i64 {
        match &self.value {
            ZvalValue::Undef | ZvalValue::Null => 0,
            ZvalValue::Bool(b) => {
                if *b {
                    1
                } else {
                    0
                }
            }
            ZvalValue::Long(l) => *l,
            ZvalValue::Double(d) => *d as i64,
            ZvalValue::String(s) => s.borrow().val.parse::<i64>().unwrap_or(0),
            _ => 1,
        }
    }

    /// Convert to double
    pub fn to_double(&self) -> f64 {
        match &self.value {
            ZvalValue::Undef | ZvalValue::Null => 0.0,
            ZvalValue::Bool(b) => {
                if *b {
                    1.0
                } else {
                    0.0
                }
            }
            ZvalValue::Long(l) => *l as f64,
            ZvalValue::Double(d) => *d,
            ZvalValue::String(s) => s.borrow().val.parse::<f64>().unwrap_or(0.0),
            _ => 1.0,
        }
    }

    /// Convert to string
    pub fn to_string(&self) -> String {
        match &self.value {
            ZvalValue::Undef => String::new(),
            ZvalValue::Null => String::new(),
            ZvalValue::Bool(b) => {
                if *b {
                    "1".to_string()
                } else {
                    String::new()
                }
            }
            ZvalValue::Long(l) => l.to_string(),
            ZvalValue::Double(d) => d.to_string(),
            ZvalValue::String(s) => s.borrow().val.clone(),
            ZvalValue::Array(_) => "Array".to_string(),
            ZvalValue::Object(obj) => {
                format!("Object({})", obj.borrow().class_name)
            }
            ZvalValue::Resource(_) => "Resource".to_string(),
            ZvalValue::Reference(r) => r.borrow().to_string(),
            ZvalValue::Closure(_) => "Closure".to_string(),
        }
    }
}
