use crate::error::RuntimeError;
use crate::zend::types::Zval;

/// abs() - Returns absolute value
pub fn builtin_abs(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "abs() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let n = args[0].to_long();
    Ok(Zval::new_long(n.abs()))
}

/// max() - Returns maximum value
pub fn builtin_max(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() < 1 {
        return Err(RuntimeError {
            message: "max() expects at least 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let mut max_val = args[0].to_long();
    for arg in &args[1..] {
        let val = arg.to_long();
        if val > max_val {
            max_val = val;
        }
    }
    Ok(Zval::new_long(max_val))
}

/// min() - Returns minimum value
pub fn builtin_min(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() < 1 {
        return Err(RuntimeError {
            message: "min() expects at least 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let mut min_val = args[0].to_long();
    for arg in &args[1..] {
        let val = arg.to_long();
        if val < min_val {
            min_val = val;
        }
    }
    Ok(Zval::new_long(min_val))
}

/// pow() - Power/exponentiation
pub fn builtin_pow(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 2 {
        return Err(RuntimeError {
            message: "pow() expects exactly 2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let base = args[0].to_long();
    let exponent = args[1].to_long();

    if exponent < 0 {
        let result = (base as f64).powi(exponent as i32);
        Ok(Zval::new_double(result))
    } else {
        let result = base.pow(exponent as u32);
        Ok(Zval::new_long(result))
    }
}
