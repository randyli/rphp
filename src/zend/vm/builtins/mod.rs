use crate::error::RuntimeError;
use crate::zend::types::Zval;

mod arrays;
mod strings;
mod math;

pub use arrays::*;
pub use strings::*;
pub use math::*;

/// Call a builtin function by name (pure functions only - no callbacks)
///
/// Returns Ok(Some(result)) if the function exists and executed successfully
/// Returns Ok(None) if the function doesn't exist (not a builtin)
/// Returns Err if the function execution failed
///
/// Note: array_map, array_filter, and array_reduce are handled separately in vm.rs
/// because they need access to call_user_function
pub fn call_builtin(
    name: &str,
    args: Vec<Zval>,
    lineno: u32,
) -> Result<Option<Zval>, RuntimeError> {
    match name {
        // Array functions (pure only)
        "count" => Ok(Some(builtin_count(args, lineno)?)),
        "array_push" => Ok(Some(builtin_array_push(args, lineno)?)),
        "array_pop" => Ok(Some(builtin_array_pop(args, lineno)?)),
        "in_array" => Ok(Some(builtin_in_array(args, lineno)?)),
        "array_merge" => Ok(Some(builtin_array_merge(args, lineno)?)),
        "array_keys" => Ok(Some(builtin_array_keys(args, lineno)?)),
        "array_values" => Ok(Some(builtin_array_values(args, lineno)?)),
        "explode" => Ok(Some(builtin_explode(args, lineno)?)),
        "array_sum" => Ok(Some(builtin_array_sum(args, lineno)?)),
        "array_reverse" => Ok(Some(builtin_array_reverse(args, lineno)?)),

        // String functions
        "strlen" => Ok(Some(builtin_strlen(args, lineno)?)),
        "substr" => Ok(Some(builtin_substr(args, lineno)?)),
        "str_replace" => Ok(Some(builtin_str_replace(args, lineno)?)),
        "strtoupper" => Ok(Some(builtin_strtoupper(args, lineno)?)),
        "strtolower" => Ok(Some(builtin_strtolower(args, lineno)?)),
        "trim" => Ok(Some(builtin_trim(args, lineno)?)),
        "implode" => Ok(Some(builtin_implode(args, lineno)?)),
        "strpos" => Ok(Some(builtin_strpos(args, lineno)?)),
        "htmlspecialchars" => Ok(Some(builtin_htmlspecialchars(args, lineno)?)),
        "md5" => Ok(Some(builtin_md5(args, lineno)?)),
        "sprintf" => Ok(Some(builtin_sprintf(args, lineno)?)),

        // Math functions
        "abs" => Ok(Some(builtin_abs(args, lineno)?)),
        "max" => Ok(Some(builtin_max(args, lineno)?)),
        "min" => Ok(Some(builtin_min(args, lineno)?)),
        "pow" => Ok(Some(builtin_pow(args, lineno)?)),
        "time" => Ok(Some(builtin_time(args, lineno)?)),
        "intval" => Ok(Some(builtin_intval(args, lineno)?)),
        "rand" => Ok(Some(builtin_rand(args, lineno)?)),
        "date" => Ok(Some(builtin_date(args, lineno)?)),

        _ => Ok(None), // Not a builtin function or requires callback support
    }
}

