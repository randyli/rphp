use crate::error::RuntimeError;
use crate::zend::types::{Zval, ZvalValue, ArrayKey, ZendArray};
use std::rc::Rc;
use std::cell::RefCell;

/// strlen() - Returns string length
pub fn builtin_strlen(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "strlen() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let s = args[0].to_string();
    Ok(Zval::new_long(s.len() as i64))
}

/// substr() - Extracts substring
pub fn builtin_substr(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() < 2 || args.len() > 3 {
        return Err(RuntimeError {
            message: "substr() expects 2 or 3 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let s = args[0].to_string();
    let start = args[1].to_long() as usize;

    let result = if args.len() == 3 {
        let length = args[2].to_long() as usize;
        s.chars().skip(start).take(length).collect()
    } else {
        s.chars().skip(start).collect()
    };

    Ok(Zval::new_string(result))
}

/// str_replace() - String replacement
pub fn builtin_str_replace(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 3 {
        return Err(RuntimeError {
            message: "str_replace() expects exactly 3 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let search = args[0].to_string();
    let replace = args[1].to_string();
    let subject = args[2].to_string();

    let result = subject.replace(&search, &replace);
    Ok(Zval::new_string(result))
}

/// strtoupper() - Converts to uppercase
pub fn builtin_strtoupper(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "strtoupper() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let s = args[0].to_string();
    Ok(Zval::new_string(s.to_uppercase()))
}

/// strtolower() - Converts to lowercase
pub fn builtin_strtolower(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "strtolower() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let s = args[0].to_string();
    Ok(Zval::new_string(s.to_lowercase()))
}

/// trim() - Removes whitespace
pub fn builtin_trim(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "trim() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let s = args[0].to_string();
    Ok(Zval::new_string(s.trim().to_string()))
}

/// explode() - Splits string into array
pub fn builtin_explode(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 2 {
        return Err(RuntimeError {
            message: "explode() expects exactly 2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }

    let delimiter = args[0].to_string();
    let string = args[1].to_string();

    let mut result = ZendArray::new();
    let parts: Vec<&str> = string.split(&delimiter).collect();

    for (i, part) in parts.iter().enumerate() {
        result.insert(ArrayKey::Long(i as i64), Zval::new_string(part.to_string()));
    }

    Ok(Zval {
        value: ZvalValue::Array(Rc::new(RefCell::new(result))),
        type_info: crate::zend::types::ZvalType::Array,
        refcount: 1,
        is_ref: false,
    })
}

/// implode() - Joins array into string
pub fn builtin_implode(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 2 {
        return Err(RuntimeError {
            message: "implode() expects exactly 2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }

    let glue = args[0].to_string();

    match &args[1].value {
        ZvalValue::Array(arr) => {
            let arr_ref = arr.borrow();
            let mut parts = Vec::new();

            for i in 0..arr_ref.len() {
                let key = ArrayKey::Long(i as i64);
                if let Some(val) = arr_ref.get(&key) {
                    parts.push(val.to_string());
                }
            }
            Ok(Zval::new_string(parts.join(&glue)))
        }
        _ => Err(RuntimeError {
            message: "implode() expects parameter 2 to be array".to_string(),
            line: lineno,
            file: None,
        })
    }
}
