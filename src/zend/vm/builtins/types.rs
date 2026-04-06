use crate::error::RuntimeError;
use crate::zend::types::{ArrayKey, ZendArray, Zval, ZvalValue};

/// Helper: format a Zval for var_dump output
fn var_dump_format(val: &Zval, indent: usize) -> String {
    let prefix = "  ".repeat(indent);
    match &val.value {
        ZvalValue::Null => format!("{}NULL\n", prefix),
        ZvalValue::Bool(b) => format!("{}bool({})\n", prefix, b),
        ZvalValue::Long(n) => format!("{}int({})\n", prefix, n),
        ZvalValue::Double(f) => {
            if *f == f.floor() && f.is_finite() {
                format!("{}float({})\n", prefix, *f as i64)
            } else {
                format!("{}float({})\n", prefix, f)
            }
        }
        ZvalValue::String(s) => {
            let sv = s.borrow();
            format!("{}string({}) \"{}\"\n", prefix, sv.val.len(), sv.val)
        }
        ZvalValue::Array(arr) => {
            let arr_ref = arr.borrow();
            let mut result = format!("{}array({}) {{\n", prefix, arr_ref.len());
            for (key, value) in &arr_ref.elements {
                match key {
                    ArrayKey::Long(k) => result.push_str(&format!("{}  [{}]=>\n", prefix, k)),
                    ArrayKey::String(k) => result.push_str(&format!("{}  [\"{}\"]=>\n", prefix, k)),
                }
                result.push_str(&var_dump_format(value, indent + 1));
            }
            result.push_str(&format!("{}}}\n", prefix));
            result
        }
        ZvalValue::Object(obj) => {
            format!("{}object({})\n", prefix, obj.borrow().class_name)
        }
        _ => format!("{}unknown\n", prefix),
    }
}

/// var_dump($value, ...) - Dumps information about a variable
/// Note: In RPHP, returns the dump as a string (PHP outputs directly)
pub fn builtin_var_dump(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.is_empty() {
        return Err(RuntimeError {
            message: "var_dump() expects at least 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let mut result = String::new();
    for arg in &args {
        result.push_str(&var_dump_format(arg, 0));
    }
    // Remove trailing newline for cleaner output
    if result.ends_with('\n') {
        result.pop();
    }
    Ok(Zval::new_string(result))
}

/// Helper: format a Zval for print_r output
fn print_r_format(val: &Zval, indent: usize) -> String {
    let prefix = "    ".repeat(indent);
    match &val.value {
        ZvalValue::Null => String::new(),
        ZvalValue::Bool(b) => {
            if *b {
                "1".to_string()
            } else {
                String::new()
            }
        }
        ZvalValue::Long(n) => n.to_string(),
        ZvalValue::Double(f) => format!("{}", f),
        ZvalValue::String(s) => s.borrow().val.clone(),
        ZvalValue::Array(arr) => {
            let arr_ref = arr.borrow();
            let mut result = "Array\n".to_string();
            result.push_str(&format!("{}(\n", prefix));
            for (key, value) in &arr_ref.elements {
                let key_str = match key {
                    ArrayKey::Long(k) => k.to_string(),
                    ArrayKey::String(k) => k.clone(),
                };
                let val_str = print_r_format(value, indent + 1);
                result.push_str(&format!("{}    [{}] => {}\n", prefix, key_str, val_str));
            }
            result.push_str(&format!("{})\n", prefix));
            result
        }
        _ => val.to_string(),
    }
}

/// print_r($value, $return?) - Prints human-readable information
pub fn builtin_print_r(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.is_empty() || args.len() > 2 {
        return Err(RuntimeError {
            message: "print_r() expects 1-2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let output = print_r_format(&args[0], 0);
    // Remove trailing newline
    let output = output.trim_end_matches('\n').to_string();
    Ok(Zval::new_string(output))
}

/// gettype($var) - Get the type of a variable
pub fn builtin_gettype(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "gettype() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let type_name = match &args[0].value {
        ZvalValue::Null => "NULL",
        ZvalValue::Bool(_) => "boolean",
        ZvalValue::Long(_) => "integer",
        ZvalValue::Double(_) => "double",
        ZvalValue::String(_) => "string",
        ZvalValue::Array(_) => "array",
        ZvalValue::Object(_) => "object",
        _ => "unknown type",
    };
    Ok(Zval::new_string(type_name.to_string()))
}

/// is_array($var) - Check if variable is an array
pub fn builtin_is_array(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "is_array() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    Ok(Zval::new_bool(matches!(
        &args[0].value,
        ZvalValue::Array(_)
    )))
}

/// is_string($var) - Check if variable is a string
pub fn builtin_is_string(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "is_string() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    Ok(Zval::new_bool(matches!(
        &args[0].value,
        ZvalValue::String(_)
    )))
}

/// is_int($var) / is_integer($var) / is_long($var) - Check if variable is an integer
pub fn builtin_is_int(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "is_int() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    Ok(Zval::new_bool(matches!(&args[0].value, ZvalValue::Long(_))))
}

/// is_float($var) / is_double($var) - Check if variable is a float
pub fn builtin_is_float(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "is_float() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    Ok(Zval::new_bool(matches!(
        &args[0].value,
        ZvalValue::Double(_)
    )))
}

/// is_bool($var) - Check if variable is a boolean
pub fn builtin_is_bool(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "is_bool() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    Ok(Zval::new_bool(matches!(&args[0].value, ZvalValue::Bool(_))))
}

/// is_null($var) - Check if variable is null
pub fn builtin_is_null(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "is_null() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    Ok(Zval::new_bool(matches!(&args[0].value, ZvalValue::Null)))
}

/// is_numeric($var) - Check if variable is numeric or a numeric string
pub fn builtin_is_numeric(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "is_numeric() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let is_num = match &args[0].value {
        ZvalValue::Long(_) | ZvalValue::Double(_) => true,
        ZvalValue::String(s) => s.borrow().val.parse::<f64>().is_ok(),
        _ => false,
    };
    Ok(Zval::new_bool(is_num))
}

/// is_object($var) - Check if variable is an object
pub fn builtin_is_object(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "is_object() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    Ok(Zval::new_bool(matches!(
        &args[0].value,
        ZvalValue::Object(_)
    )))
}

/// strval($var) - Get string value
pub fn builtin_strval(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "strval() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    Ok(Zval::new_string(args[0].to_string()))
}

/// floatval($var) / doubleval($var) - Get float value
pub fn builtin_floatval(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "floatval() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    Ok(Zval::new_double(args[0].to_double()))
}

/// boolval($var) - Get boolean value
pub fn builtin_boolval(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "boolval() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    Ok(Zval::new_bool(args[0].to_bool()))
}

/// var_export($value, $return?) - Output or return a parsable string representation
pub fn builtin_var_export(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.is_empty() || args.len() > 2 {
        return Err(RuntimeError {
            message: "var_export() expects 1-2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let output = var_export_format(&args[0], 0);
    Ok(Zval::new_string(output))
}

fn var_export_format(val: &Zval, indent: usize) -> String {
    let prefix = "  ".repeat(indent);
    match &val.value {
        ZvalValue::Null => "NULL".to_string(),
        ZvalValue::Bool(b) => {
            if *b {
                "true".to_string()
            } else {
                "false".to_string()
            }
        }
        ZvalValue::Long(n) => n.to_string(),
        ZvalValue::Double(f) => {
            if *f == f.floor() && f.is_finite() {
                format!("{}.0", *f as i64)
            } else {
                format!("{}", f)
            }
        }
        ZvalValue::String(s) => {
            let sv = s.borrow();
            format!("'{}'", sv.val.replace('\\', "\\\\").replace('\'', "\\'"))
        }
        ZvalValue::Array(arr) => {
            let arr_ref = arr.borrow();
            if arr_ref.elements.is_empty() {
                return "array (\n)".to_string();
            }
            let mut result = "array (\n".to_string();
            for (key, value) in &arr_ref.elements {
                let key_str = match key {
                    ArrayKey::Long(k) => k.to_string(),
                    ArrayKey::String(k) => format!("'{}'", k),
                };
                result.push_str(&format!(
                    "{}  {} => {},\n",
                    prefix,
                    key_str,
                    var_export_format(value, indent + 1)
                ));
            }
            result.push_str(&format!("{})", prefix));
            result
        }
        _ => val.to_string(),
    }
}

/// number functions that go in math but are type-related
/// floor($value) - Round fractions down
pub fn builtin_floor(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "floor() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    Ok(Zval::new_double(args[0].to_double().floor()))
}

/// ceil($value) - Round fractions up
pub fn builtin_ceil(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "ceil() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    Ok(Zval::new_double(args[0].to_double().ceil()))
}

/// round($value, $precision?) - Round a float
pub fn builtin_round(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.is_empty() || args.len() > 2 {
        return Err(RuntimeError {
            message: "round() expects 1-2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let val = args[0].to_double();
    let precision = args.get(1).map_or(0i64, |v| v.to_long());

    if precision == 0 {
        Ok(Zval::new_double(val.round()))
    } else {
        let factor = 10f64.powi(precision as i32);
        Ok(Zval::new_double((val * factor).round() / factor))
    }
}

/// sqrt($value) - Square root
pub fn builtin_sqrt(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "sqrt() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    Ok(Zval::new_double(args[0].to_double().sqrt()))
}

/// microtime($as_float?) - Return current Unix timestamp with microseconds
pub fn builtin_microtime(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() > 1 {
        return Err(RuntimeError {
            message: "microtime() expects 0-1 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let as_float = args.first().map_or(false, |v| v.to_bool());
    let duration = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();

    if as_float {
        let secs = duration.as_secs() as f64 + duration.subsec_nanos() as f64 / 1_000_000_000.0;
        Ok(Zval::new_double(secs))
    } else {
        let secs = duration.as_secs();
        let micros = duration.subsec_micros();
        Ok(Zval::new_string(format!("0.{:06} {}", micros, secs)))
    }
}

/// str_getcsv($string, $separator?, $enclosure?, $escape?) - Parse a CSV string into an array
pub fn builtin_str_getcsv(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.is_empty() || args.len() > 4 {
        return Err(RuntimeError {
            message: "str_getcsv() expects 1-4 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let input = args[0].to_string();
    let separator = args
        .get(1)
        .map_or(',', |v| v.to_string().chars().next().unwrap_or(','));
    let enclosure = args
        .get(2)
        .map_or('"', |v| v.to_string().chars().next().unwrap_or('"'));

    let mut result = ZendArray::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut chars = input.chars().peekable();

    while let Some(c) = chars.next() {
        if c == enclosure {
            if in_quotes {
                if chars.peek() == Some(&enclosure) {
                    current.push(enclosure);
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                in_quotes = true;
            }
        } else if c == separator && !in_quotes {
            result.push(Zval::new_string(current.clone()));
            current.clear();
        } else {
            current.push(c);
        }
    }
    result.push(Zval::new_string(current));

    Ok(Zval::new_array_from(result))
}

/// array_count_values($array) - Count all the values of an array
pub fn builtin_array_count_values(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "array_count_values() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    match &args[0].value {
        ZvalValue::Array(arr) => {
            let arr_ref = arr.borrow();
            let mut counts = ZendArray::new();
            for (_key, val) in &arr_ref.elements {
                let val_str = val.to_string();
                let key = ArrayKey::String(val_str.clone());
                if let Some(existing) = counts.get(&key) {
                    let new_count = existing.to_long() + 1;
                    counts.insert(key, Zval::new_long(new_count));
                } else {
                    counts.insert(key, Zval::new_long(1));
                }
            }
            Ok(Zval::new_array_from(counts))
        }
        _ => Err(RuntimeError {
            message: "array_count_values() expects parameter 1 to be array".to_string(),
            line: lineno,
            file: None,
        }),
    }
}

/// compact($varnames...) - Create array from variables and their values
/// Note: This can't truly work in builtins since we don't have access to the symbol table.
/// It's handled as a placeholder - real implementation needs VM-level support.
#[allow(dead_code)]
pub fn builtin_compact_placeholder(_args: Vec<Zval>, _lineno: u32) -> Result<Zval, RuntimeError> {
    // compact() needs VM-level support to access variables by name
    // Return empty array as placeholder
    Ok(Zval::new_array_from(ZendArray::new()))
}
