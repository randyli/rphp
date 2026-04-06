use crate::error::RuntimeError;
use crate::zend::types::{ArrayKey, ZendArray, Zval, ZvalValue};
use std::cell::RefCell;
use std::rc::Rc;

/// Convert a Zval to serde_json::Value
fn zval_to_json(zval: &Zval) -> serde_json::Value {
    match &zval.value {
        ZvalValue::Null | ZvalValue::Undef => serde_json::Value::Null,
        ZvalValue::Bool(b) => serde_json::Value::Bool(*b),
        ZvalValue::Long(n) => serde_json::Value::Number(serde_json::Number::from(*n)),
        ZvalValue::Double(f) => {
            if let Some(n) = serde_json::Number::from_f64(*f) {
                serde_json::Value::Number(n)
            } else {
                serde_json::Value::Null // NaN, Infinity -> null (PHP behavior)
            }
        }
        ZvalValue::String(s) => serde_json::Value::String(s.borrow().val.clone()),
        ZvalValue::Array(arr) => {
            let arr_ref = arr.borrow();
            // Check if it's a sequential numeric array (0, 1, 2, ...) or associative
            let is_sequential = arr_ref
                .elements
                .iter()
                .enumerate()
                .all(|(i, (k, _))| matches!(k, ArrayKey::Long(n) if *n == i as i64));

            if is_sequential {
                let items: Vec<serde_json::Value> = arr_ref
                    .elements
                    .iter()
                    .map(|(_, v)| zval_to_json(v))
                    .collect();
                serde_json::Value::Array(items)
            } else {
                let mut map = serde_json::Map::new();
                for (k, v) in &arr_ref.elements {
                    map.insert(k.to_string(), zval_to_json(v));
                }
                serde_json::Value::Object(map)
            }
        }
        ZvalValue::Object(obj) => {
            let obj_ref = obj.borrow();
            let mut map = serde_json::Map::new();
            for (k, v) in &obj_ref.properties {
                map.insert(k.clone(), zval_to_json(v));
            }
            serde_json::Value::Object(map)
        }
        _ => serde_json::Value::Null, // Closure, Resource, Reference -> null
    }
}

/// Convert a serde_json::Value to Zval (with $assoc=true producing arrays)
fn json_to_zval(value: &serde_json::Value, assoc: bool) -> Zval {
    match value {
        serde_json::Value::Null => Zval::new_null(),
        serde_json::Value::Bool(b) => Zval::new_bool(*b),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Zval::new_long(i)
            } else if let Some(f) = n.as_f64() {
                Zval::new_double(f)
            } else {
                Zval::new_null()
            }
        }
        serde_json::Value::String(s) => Zval::new_string(s.clone()),
        serde_json::Value::Array(items) => {
            let mut arr = ZendArray::new();
            for item in items {
                arr.push(json_to_zval(item, assoc));
            }
            Zval {
                value: ZvalValue::Array(Rc::new(RefCell::new(arr))),
                type_info: crate::zend::types::ZvalType::Array,
                refcount: 1,
                is_ref: false,
            }
        }
        serde_json::Value::Object(map) => {
            if assoc {
                let mut arr = ZendArray::new();
                for (k, v) in map {
                    arr.insert(ArrayKey::String(k.clone()), json_to_zval(v, assoc));
                }
                Zval {
                    value: ZvalValue::Array(Rc::new(RefCell::new(arr))),
                    type_info: crate::zend::types::ZvalType::Array,
                    refcount: 1,
                    is_ref: false,
                }
            } else {
                // Return as stdClass object
                let mut properties = std::collections::HashMap::new();
                for (k, v) in map {
                    properties.insert(k.clone(), json_to_zval(v, assoc));
                }
                let obj = crate::zend::types::ZendObject {
                    class_name: "stdClass".to_string(),
                    properties,
                };
                Zval {
                    value: ZvalValue::Object(Rc::new(RefCell::new(obj))),
                    type_info: crate::zend::types::ZvalType::Object,
                    refcount: 1,
                    is_ref: false,
                }
            }
        }
    }
}

/// json_encode($value) - Returns the JSON representation of a value
pub fn builtin_json_encode(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.is_empty() {
        return Err(RuntimeError {
            message: "json_encode() expects at least 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let json_value = zval_to_json(&args[0]);
    match serde_json::to_string(&json_value) {
        Ok(s) => Ok(Zval::new_string(s)),
        Err(_) => Ok(Zval::new_bool(false)),
    }
}

/// json_decode($json, $assoc?) - Decodes a JSON string
pub fn builtin_json_decode(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.is_empty() {
        return Err(RuntimeError {
            message: "json_decode() expects at least 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let json_str = args[0].to_string();
    let assoc = args.get(1).map_or(false, |v| v.to_bool());

    match serde_json::from_str::<serde_json::Value>(&json_str) {
        Ok(value) => Ok(json_to_zval(&value, assoc)),
        Err(_) => Ok(Zval::new_null()),
    }
}
