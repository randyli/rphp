use crate::error::RuntimeError;
use crate::zend::types::{Zval, ZvalValue};

/// Generic binary numeric operation
pub fn binary_numeric_op<F, G>(
    left: &Zval,
    right: &Zval,
    int_op: F,
    float_op: G,
    _lineno: u32,
) -> Result<Zval, RuntimeError>
where
    F: Fn(i64, i64) -> i64,
    G: Fn(f64, f64) -> f64,
{
    match (&left.value, &right.value) {
        (ZvalValue::Long(l), ZvalValue::Long(r)) => Ok(Zval::new_long(int_op(*l, *r))),
        (ZvalValue::Double(l), ZvalValue::Double(r)) => Ok(Zval::new_double(float_op(*l, *r))),
        (ZvalValue::Long(l), ZvalValue::Double(r)) => Ok(Zval::new_double(float_op(*l as f64, *r))),
        (ZvalValue::Double(l), ZvalValue::Long(r)) => Ok(Zval::new_double(float_op(*l, *r as f64))),
        _ => {
            // Type coercion fallback
            let l = left.to_long();
            let r = right.to_long();
            Ok(Zval::new_long(int_op(l, r)))
        }
    }
}

/// Addition
pub fn add_values(left: &Zval, right: &Zval, lineno: u32) -> Result<Zval, RuntimeError> {
    binary_numeric_op(left, right, |l, r| l + r, |l, r| l + r, lineno)
}

/// Subtraction
pub fn sub_values(left: &Zval, right: &Zval, lineno: u32) -> Result<Zval, RuntimeError> {
    binary_numeric_op(left, right, |l, r| l - r, |l, r| l - r, lineno)
}

/// Multiplication
pub fn mul_values(left: &Zval, right: &Zval, lineno: u32) -> Result<Zval, RuntimeError> {
    binary_numeric_op(left, right, |l, r| l * r, |l, r| l * r, lineno)
}

/// Division
pub fn div_values(left: &Zval, right: &Zval, lineno: u32) -> Result<Zval, RuntimeError> {
    // Check for division by zero
    match &right.value {
        ZvalValue::Long(r) if *r == 0 => {
            return Err(RuntimeError {
                message: "Division by zero".to_string(),
                line: lineno,
                file: None,
            });
        }
        ZvalValue::Double(r) if *r == 0.0 => {
            return Err(RuntimeError {
                message: "Division by zero".to_string(),
                line: lineno,
                file: None,
            });
        }
        _ => {}
    }

    binary_numeric_op(left, right, |l, r| l / r, |l, r| l / r, lineno)
}
