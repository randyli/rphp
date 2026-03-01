use crate::error::RuntimeError;
use crate::zend::types::{Zval, ZvalValue, ArrayKey, ZendArray};
use std::rc::Rc;
use std::cell::RefCell;

/// count() - Returns array length
pub fn builtin_count(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "count() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    match &args[0].value {
        ZvalValue::Array(arr) => Ok(Zval::new_long(arr.borrow().len() as i64)),
        _ => Ok(Zval::new_long(0))
    }
}

/// array_push() - Adds elements to end of array (modifies in place)
pub fn builtin_array_push(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() < 2 {
        return Err(RuntimeError {
            message: "array_push() expects at least 2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }

    match &args[0].value {
        ZvalValue::Array(arr) => {
            let mut arr_ref = arr.borrow_mut();
            for i in 1..args.len() {
                arr_ref.push(args[i].clone());
            }
            Ok(Zval::new_long(arr_ref.len() as i64))
        }
        _ => Err(RuntimeError {
            message: "array_push() expects parameter 1 to be array".to_string(),
            line: lineno,
            file: None,
        })
    }
}

/// array_pop() - Removes and returns last element
pub fn builtin_array_pop(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "array_pop() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    match &args[0].value {
        ZvalValue::Array(arr) => {
            let arr_ref = arr.borrow();
            if arr_ref.len() > 0 {
                let last_idx = (arr_ref.len() - 1) as i64;
                let key = ArrayKey::Long(last_idx);
                if let Some(val) = arr_ref.get(&key) {
                    let result = val.clone();
                    Ok(result)
                } else {
                    Ok(Zval::new_null())
                }
            } else {
                Ok(Zval::new_null())
            }
        }
        _ => Err(RuntimeError {
            message: "array_pop() expects parameter 1 to be array".to_string(),
            line: lineno,
            file: None,
        })
    }
}

/// in_array() - Checks if value exists in array
pub fn builtin_in_array(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() < 2 {
        return Err(RuntimeError {
            message: "in_array() expects at least 2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let needle = &args[0];
    match &args[1].value {
        ZvalValue::Array(arr) => {
            let arr_ref = arr.borrow();
            for i in 0..arr_ref.len() {
                let key = ArrayKey::Long(i as i64);
                if let Some(val) = arr_ref.get(&key) {
                    if needle.to_string() == val.to_string() {
                        return Ok(Zval::new_bool(true));
                    }
                }
            }
            Ok(Zval::new_bool(false))
        }
        _ => Err(RuntimeError {
            message: "in_array() expects parameter 2 to be array".to_string(),
            line: lineno,
            file: None,
        })
    }
}

/// array_merge() - Merges arrays
pub fn builtin_array_merge(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() < 2 {
        return Err(RuntimeError {
            message: "array_merge() expects at least 2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }

    let mut result = ZendArray::new();
    let mut index = 0i64;

    for arg in &args {
        match &arg.value {
            ZvalValue::Array(arr) => {
                let arr_ref = arr.borrow();
                for i in 0..arr_ref.len() {
                    let key = ArrayKey::Long(i as i64);
                    if let Some(val) = arr_ref.get(&key) {
                        result.insert(ArrayKey::Long(index), val.clone());
                        index += 1;
                    }
                }
            }
            _ => {
                return Err(RuntimeError {
                    message: "array_merge() expects all parameters to be arrays".to_string(),
                    line: lineno,
                    file: None,
                });
            }
        }
    }

    Ok(Zval {
        value: ZvalValue::Array(Rc::new(RefCell::new(result))),
        type_info: crate::zend::types::ZvalType::Array,
        refcount: 1,
        is_ref: false,
    })
}

/// array_keys() - Returns array keys
pub fn builtin_array_keys(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "array_keys() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }

    match &args[0].value {
        ZvalValue::Array(arr) => {
            let arr_ref = arr.borrow();
            let mut result = ZendArray::new();

            for i in 0..arr_ref.len() {
                let key = ArrayKey::Long(i as i64);
                if arr_ref.get(&key).is_some() {
                    result.insert(ArrayKey::Long(i as i64), Zval::new_long(i as i64));
                }
            }

            Ok(Zval {
                value: ZvalValue::Array(Rc::new(RefCell::new(result))),
                type_info: crate::zend::types::ZvalType::Array,
                refcount: 1,
                is_ref: false,
            })
        }
        _ => Err(RuntimeError {
            message: "array_keys() expects parameter 1 to be array".to_string(),
            line: lineno,
            file: None,
        })
    }
}

/// array_values() - Returns array values (reindexed)
pub fn builtin_array_values(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "array_values() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }

    match &args[0].value {
        ZvalValue::Array(arr) => {
            let arr_ref = arr.borrow();
            let mut result = ZendArray::new();

            for i in 0..arr_ref.len() {
                let key = ArrayKey::Long(i as i64);
                if let Some(val) = arr_ref.get(&key) {
                    result.insert(ArrayKey::Long(i as i64), val.clone());
                }
            }

            Ok(Zval {
                value: ZvalValue::Array(Rc::new(RefCell::new(result))),
                type_info: crate::zend::types::ZvalType::Array,
                refcount: 1,
                is_ref: false,
            })
        }
        _ => Err(RuntimeError {
            message: "array_values() expects parameter 1 to be array".to_string(),
            line: lineno,
            file: None,
        })
    }
}

/// array_sum() - Calculates sum of array elements
pub fn builtin_array_sum(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "array_sum() expects exactly 1 parameter".to_string(),
            line: lineno,
            file: None,
        });
    }

    match &args[0].value {
        ZvalValue::Array(arr) => {
            let arr_ref = arr.borrow();
            let mut sum = 0i64;
            let mut has_float = false;
            let mut float_sum = 0.0f64;

            for i in 0..arr_ref.len() {
                let key = ArrayKey::Long(i as i64);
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
                Ok(Zval::new_double(float_sum))
            } else {
                Ok(Zval::new_long(sum))
            }
        }
        _ => Err(RuntimeError {
            message: "array_sum() expects parameter 1 to be array".to_string(),
            line: lineno,
            file: None,
        })
    }
}

/// array_reverse() - Reverses array order
pub fn builtin_array_reverse(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "array_reverse() expects exactly 1 parameter".to_string(),
            line: lineno,
            file: None,
        });
    }

    match &args[0].value {
        ZvalValue::Array(arr) => {
            let arr_ref = arr.borrow();
            let mut reversed = ZendArray::new();

            // Collect elements in reverse order
            let mut elements = Vec::new();
            for i in 0..arr_ref.len() {
                let key = ArrayKey::Long(i as i64);
                if let Some(val) = arr_ref.get(&key) {
                    elements.push(val.clone());
                }
            }

            // Insert in reverse order with new indices
            for (i, val) in elements.iter().rev().enumerate() {
                reversed.insert(ArrayKey::Long(i as i64), val.clone());
            }

            Ok(Zval {
                value: ZvalValue::Array(Rc::new(RefCell::new(reversed))),
                type_info: crate::zend::types::ZvalType::Array,
                refcount: 1,
                is_ref: false,
            })
        }
        _ => Err(RuntimeError {
            message: "array_reverse() expects parameter 1 to be array".to_string(),
            line: lineno,
            file: None,
        })
    }
}
