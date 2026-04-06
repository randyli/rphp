use crate::error::RuntimeError;
use crate::zend::types::{ArrayKey, ZendArray, Zval, ZvalValue};
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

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
        _ => Ok(Zval::new_long(0)),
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
        }),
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
            let mut arr_ref = arr.borrow_mut();
            if let Some((_, val)) = arr_ref.elements.pop() {
                arr_ref.next_index = arr_ref.elements.len();
                Ok(val)
            } else {
                Ok(Zval::new_null())
            }
        }
        _ => Err(RuntimeError {
            message: "array_pop() expects parameter 1 to be array".to_string(),
            line: lineno,
            file: None,
        }),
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
            for (_, val) in &arr_ref.elements {
                if needle.to_string() == val.to_string() {
                    return Ok(Zval::new_bool(true));
                }
            }
            Ok(Zval::new_bool(false))
        }
        _ => Err(RuntimeError {
            message: "in_array() expects parameter 2 to be array".to_string(),
            line: lineno,
            file: None,
        }),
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
                for (key, val) in &arr_ref.elements {
                    match key {
                        ArrayKey::Long(_) => {
                            // Numeric keys are always re-indexed
                            result.insert(ArrayKey::Long(index), val.clone());
                            index += 1;
                        }
                        ArrayKey::String(s) => {
                            // String keys are preserved (overwritten if duplicate)
                            result.insert(ArrayKey::String(s.clone()), val.clone());
                        }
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

    Ok(Zval::new_array_from(result))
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

            for (i, (key, _)) in arr_ref.elements.iter().enumerate() {
                let key_val = match key {
                    ArrayKey::Long(n) => Zval::new_long(*n),
                    ArrayKey::String(s) => Zval::new_string(s.clone()),
                };
                result.insert(ArrayKey::Long(i as i64), key_val);
            }

            Ok(Zval::new_array_from(result))
        }
        _ => Err(RuntimeError {
            message: "array_keys() expects parameter 1 to be array".to_string(),
            line: lineno,
            file: None,
        }),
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

            for (_, val) in &arr_ref.elements {
                result.push(val.clone());
            }

            Ok(Zval::new_array_from(result))
        }
        _ => Err(RuntimeError {
            message: "array_values() expects parameter 1 to be array".to_string(),
            line: lineno,
            file: None,
        }),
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

            for (_, val) in &arr_ref.elements {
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
        }),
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

            // Collect elements and insert in reverse order
            let elements: Vec<&Zval> = arr_ref.elements.iter().map(|(_, v)| v).collect();

            // Insert in reverse order with new indices
            for (i, val) in elements.iter().rev().enumerate() {
                reversed.insert(ArrayKey::Long(i as i64), (*val).clone());
            }

            Ok(Zval::new_array_from(reversed))
        }
        _ => Err(RuntimeError {
            message: "array_reverse() expects parameter 1 to be array".to_string(),
            line: lineno,
            file: None,
        }),
    }
}

/// Helper: extract a ZendArray reference from args at given index
fn expect_array<'a>(
    args: &'a [Zval],
    idx: usize,
    func_name: &str,
    lineno: u32,
) -> Result<&'a Rc<RefCell<ZendArray>>, RuntimeError> {
    match &args[idx].value {
        ZvalValue::Array(arr) => Ok(arr),
        _ => Err(RuntimeError {
            message: format!("{}() expects parameter {} to be array", func_name, idx + 1),
            line: lineno,
            file: None,
        }),
    }
}

/// array_slice($arr, $offset, $length?) - Extract a slice of the array
pub fn builtin_array_slice(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() < 2 || args.len() > 3 {
        return Err(RuntimeError {
            message: "array_slice() expects 2-3 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let arr = expect_array(&args, 0, "array_slice", lineno)?;
    let arr_ref = arr.borrow();
    let len = arr_ref.elements.len() as i64;
    let mut offset = args[1].to_long();

    if offset < 0 {
        offset = (len + offset).max(0);
    }
    let offset = offset.min(len) as usize;

    let slice_len = if args.len() == 3 {
        let l = args[2].to_long();
        if l < 0 {
            ((len - offset as i64) + l).max(0) as usize
        } else {
            l as usize
        }
    } else {
        arr_ref.elements.len().saturating_sub(offset)
    };

    let mut result = ZendArray::new();
    for (_, val) in arr_ref.elements.iter().skip(offset).take(slice_len) {
        result.push(val.clone());
    }
    Ok(Zval::new_array_from(result))
}

/// array_unique($arr) - Remove duplicate values
pub fn builtin_array_unique(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "array_unique() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let arr = expect_array(&args, 0, "array_unique", lineno)?;
    let arr_ref = arr.borrow();
    let mut result = ZendArray::new();
    let mut seen = HashSet::new();

    for (key, val) in &arr_ref.elements {
        let s = val.to_string();
        if seen.insert(s) {
            result.insert(key.clone(), val.clone());
        }
    }
    Ok(Zval::new_array_from(result))
}

/// array_search($needle, $arr) - Search for value, return key or false
pub fn builtin_array_search(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() < 2 {
        return Err(RuntimeError {
            message: "array_search() expects at least 2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let needle = args[0].to_string();
    let arr = expect_array(&args, 1, "array_search", lineno)?;
    let arr_ref = arr.borrow();

    for (key, val) in &arr_ref.elements {
        if val.to_string() == needle {
            return match key {
                ArrayKey::Long(n) => Ok(Zval::new_long(*n)),
                ArrayKey::String(s) => Ok(Zval::new_string(s.clone())),
            };
        }
    }
    Ok(Zval::new_bool(false))
}

/// array_key_exists($key, $arr) - Check if key exists
pub fn builtin_array_key_exists(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 2 {
        return Err(RuntimeError {
            message: "array_key_exists() expects exactly 2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let arr = expect_array(&args, 1, "array_key_exists", lineno)?;
    let arr_ref = arr.borrow();

    let key = match &args[0].value {
        ZvalValue::Long(n) => ArrayKey::Long(*n),
        ZvalValue::String(s) => ArrayKey::String(s.borrow().val.clone()),
        _ => ArrayKey::String(args[0].to_string()),
    };

    Ok(Zval::new_bool(arr_ref.get(&key).is_some()))
}

/// array_column($arr, $column_key, $index_key?) - Return values from a single column
pub fn builtin_array_column(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() < 2 || args.len() > 3 {
        return Err(RuntimeError {
            message: "array_column() expects 2-3 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let arr = expect_array(&args, 0, "array_column", lineno)?;
    let arr_ref = arr.borrow();
    let col_key = ArrayKey::String(args[1].to_string());
    let index_key = if args.len() == 3 {
        Some(ArrayKey::String(args[2].to_string()))
    } else {
        None
    };

    let mut result = ZendArray::new();
    for (_, row_val) in &arr_ref.elements {
        if let ZvalValue::Array(row_arr) = &row_val.value {
            let row_ref = row_arr.borrow();
            if let Some(col_val) = row_ref.get(&col_key) {
                if let Some(ref idx_key) = index_key {
                    if let Some(idx_val) = row_ref.get(idx_key) {
                        let result_key = match &idx_val.value {
                            ZvalValue::Long(n) => ArrayKey::Long(*n),
                            _ => ArrayKey::String(idx_val.to_string()),
                        };
                        result.insert(result_key, col_val.clone());
                    } else {
                        result.push(col_val.clone());
                    }
                } else {
                    result.push(col_val.clone());
                }
            }
        }
    }
    Ok(Zval::new_array_from(result))
}

/// array_combine($keys, $values) - Create array using keys and values arrays
pub fn builtin_array_combine(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 2 {
        return Err(RuntimeError {
            message: "array_combine() expects exactly 2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let keys_arr = expect_array(&args, 0, "array_combine", lineno)?;
    let vals_arr = expect_array(&args, 1, "array_combine", lineno)?;
    let keys_ref = keys_arr.borrow();
    let vals_ref = vals_arr.borrow();

    if keys_ref.elements.len() != vals_ref.elements.len() {
        return Err(RuntimeError {
            message: "array_combine(): Both parameters should have an equal number of elements"
                .to_string(),
            line: lineno,
            file: None,
        });
    }

    let mut result = ZendArray::new();
    for (i, (_, key_val)) in keys_ref.elements.iter().enumerate() {
        let key = match &key_val.value {
            ZvalValue::Long(n) => ArrayKey::Long(*n),
            _ => ArrayKey::String(key_val.to_string()),
        };
        if let Some((_, val)) = vals_ref.elements.get(i) {
            result.insert(key, val.clone());
        }
    }
    Ok(Zval::new_array_from(result))
}

/// array_flip($arr) - Exchange keys and values
pub fn builtin_array_flip(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "array_flip() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let arr = expect_array(&args, 0, "array_flip", lineno)?;
    let arr_ref = arr.borrow();
    let mut result = ZendArray::new();

    for (key, val) in &arr_ref.elements {
        let new_key = match &val.value {
            ZvalValue::Long(n) => ArrayKey::Long(*n),
            ZvalValue::String(s) => ArrayKey::String(s.borrow().val.clone()),
            _ => ArrayKey::String(val.to_string()),
        };
        let new_val = match key {
            ArrayKey::Long(n) => Zval::new_long(*n),
            ArrayKey::String(s) => Zval::new_string(s.clone()),
        };
        result.insert(new_key, new_val);
    }
    Ok(Zval::new_array_from(result))
}

/// array_chunk($arr, $size, $preserve_keys?) - Split array into chunks
pub fn builtin_array_chunk(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() < 2 || args.len() > 3 {
        return Err(RuntimeError {
            message: "array_chunk() expects 2-3 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let arr = expect_array(&args, 0, "array_chunk", lineno)?;
    let size = args[1].to_long();
    if size < 1 {
        return Err(RuntimeError {
            message: "array_chunk(): Size parameter expected to be greater than 0".to_string(),
            line: lineno,
            file: None,
        });
    }
    let preserve_keys = args.get(2).map_or(false, |v| v.to_bool());
    let arr_ref = arr.borrow();

    let mut result = ZendArray::new();
    let mut chunk = ZendArray::new();
    let mut count = 0i64;

    for (key, val) in &arr_ref.elements {
        if preserve_keys {
            chunk.insert(key.clone(), val.clone());
        } else {
            chunk.push(val.clone());
        }
        count += 1;
        if count == size {
            result.push(Zval::new_array_from(chunk));
            chunk = ZendArray::new();
            count = 0;
        }
    }
    if !chunk.elements.is_empty() {
        result.push(Zval::new_array_from(chunk));
    }
    Ok(Zval::new_array_from(result))
}

/// array_pad($arr, $size, $value) - Pad array to specified length
pub fn builtin_array_pad(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 3 {
        return Err(RuntimeError {
            message: "array_pad() expects exactly 3 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let arr = expect_array(&args, 0, "array_pad", lineno)?;
    let arr_ref = arr.borrow();
    let size = args[1].to_long();
    let pad_val = &args[2];
    let current_len = arr_ref.elements.len() as i64;
    let abs_size = size.unsigned_abs() as i64;

    if abs_size <= current_len {
        let mut result = ZendArray::new();
        for (_, val) in &arr_ref.elements {
            result.push(val.clone());
        }
        return Ok(Zval::new_array_from(result));
    }

    let pad_count = (abs_size - current_len) as usize;
    let mut result = ZendArray::new();

    if size < 0 {
        for _ in 0..pad_count {
            result.push(pad_val.clone());
        }
        for (_, val) in &arr_ref.elements {
            result.push(val.clone());
        }
    } else {
        for (_, val) in &arr_ref.elements {
            result.push(val.clone());
        }
        for _ in 0..pad_count {
            result.push(pad_val.clone());
        }
    }
    Ok(Zval::new_array_from(result))
}

/// array_fill($start, $num, $value) - Fill array with values
pub fn builtin_array_fill(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 3 {
        return Err(RuntimeError {
            message: "array_fill() expects exactly 3 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let start = args[0].to_long();
    let num = args[1].to_long();
    let fill_val = &args[2];

    if num < 0 {
        return Err(RuntimeError {
            message: "array_fill(): Number of elements can't be negative".to_string(),
            line: lineno,
            file: None,
        });
    }

    let mut result = ZendArray::new();
    for i in 0..num {
        result.insert(ArrayKey::Long(start + i), fill_val.clone());
    }
    Ok(Zval::new_array_from(result))
}

/// range($start, $end, $step?) - Create array of sequential values
pub fn builtin_range(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() < 2 || args.len() > 3 {
        return Err(RuntimeError {
            message: "range() expects 2-3 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }

    // Check for character range
    let start_str = args[0].to_string();
    let end_str = args[1].to_string();
    if start_str.len() == 1 && end_str.len() == 1 {
        let start_ch = start_str.as_bytes()[0];
        let end_ch = end_str.as_bytes()[0];
        if start_ch.is_ascii_alphabetic() && end_ch.is_ascii_alphabetic() {
            let step = args.get(2).map_or(1u8, |v| v.to_long().max(1) as u8);
            let mut result = ZendArray::new();
            if start_ch <= end_ch {
                let mut c = start_ch;
                loop {
                    result.push(Zval::new_string((c as char).to_string()));
                    if c >= end_ch {
                        break;
                    }
                    let next = c.saturating_add(step);
                    if next <= c {
                        break;
                    } // overflow
                    c = next;
                }
            } else {
                let mut c = start_ch;
                loop {
                    result.push(Zval::new_string((c as char).to_string()));
                    if c <= end_ch {
                        break;
                    }
                    if c < step {
                        break;
                    } // underflow
                    let next = c.saturating_sub(step);
                    if next >= c {
                        break;
                    }
                    c = next;
                }
            }
            return Ok(Zval::new_array_from(result));
        }
    }

    // Numeric range
    let start = args[0].to_long();
    let end = args[1].to_long();
    let step = args.get(2).map_or(1i64, |v| {
        let s = v.to_long();
        if s == 0 {
            1
        } else {
            s.abs()
        }
    });

    let mut result = ZendArray::new();
    if start <= end {
        let mut i = start;
        while i <= end {
            result.push(Zval::new_long(i));
            i += step;
        }
    } else {
        let mut i = start;
        while i >= end {
            result.push(Zval::new_long(i));
            i -= step;
        }
    }
    Ok(Zval::new_array_from(result))
}

/// array_diff($arr1, $arr2, ...) - Compute the difference of arrays
pub fn builtin_array_diff(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() < 2 {
        return Err(RuntimeError {
            message: "array_diff() expects at least 2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let arr1 = expect_array(&args, 0, "array_diff", lineno)?;
    let arr1_ref = arr1.borrow();

    let mut exclude: HashSet<String> = HashSet::new();
    for i in 1..args.len() {
        let arr = expect_array(&args, i, "array_diff", lineno)?;
        let arr_ref = arr.borrow();
        for (_, val) in &arr_ref.elements {
            exclude.insert(val.to_string());
        }
    }

    let mut result = ZendArray::new();
    for (key, val) in &arr1_ref.elements {
        if !exclude.contains(&val.to_string()) {
            result.insert(key.clone(), val.clone());
        }
    }
    Ok(Zval::new_array_from(result))
}

/// array_intersect($arr1, $arr2, ...) - Compute the intersection of arrays
pub fn builtin_array_intersect(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() < 2 {
        return Err(RuntimeError {
            message: "array_intersect() expects at least 2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let arr1 = expect_array(&args, 0, "array_intersect", lineno)?;
    let arr1_ref = arr1.borrow();

    let mut common: Option<HashSet<String>> = None;
    for i in 1..args.len() {
        let arr = expect_array(&args, i, "array_intersect", lineno)?;
        let arr_ref = arr.borrow();
        let vals: HashSet<String> = arr_ref
            .elements
            .iter()
            .map(|(_, v)| v.to_string())
            .collect();
        common = Some(match common {
            None => vals,
            Some(prev) => prev.intersection(&vals).cloned().collect(),
        });
    }
    let common = common.unwrap_or_default();

    let mut result = ZendArray::new();
    for (key, val) in &arr1_ref.elements {
        if common.contains(&val.to_string()) {
            result.insert(key.clone(), val.clone());
        }
    }
    Ok(Zval::new_array_from(result))
}

/// sort($arr) - Sort array in place by values (ascending)
pub fn builtin_sort(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.is_empty() {
        return Err(RuntimeError {
            message: "sort() expects at least 1 parameter".to_string(),
            line: lineno,
            file: None,
        });
    }
    let arr = expect_array(&args, 0, "sort", lineno)?;
    let mut arr_ref = arr.borrow_mut();
    arr_ref
        .elements
        .sort_by(|a, b| match (&a.1.value, &b.1.value) {
            (ZvalValue::Long(a_n), ZvalValue::Long(b_n)) => a_n.cmp(b_n),
            (ZvalValue::Double(a_f), ZvalValue::Double(b_f)) => {
                a_f.partial_cmp(b_f).unwrap_or(std::cmp::Ordering::Equal)
            }
            (ZvalValue::Long(a_n), ZvalValue::Double(b_f)) => (*a_n as f64)
                .partial_cmp(b_f)
                .unwrap_or(std::cmp::Ordering::Equal),
            (ZvalValue::Double(a_f), ZvalValue::Long(b_n)) => a_f
                .partial_cmp(&(*b_n as f64))
                .unwrap_or(std::cmp::Ordering::Equal),
            _ => a.1.to_string().cmp(&b.1.to_string()),
        });
    // Reindex with 0..n
    for (i, elem) in arr_ref.elements.iter_mut().enumerate() {
        elem.0 = ArrayKey::Long(i as i64);
    }
    arr_ref.next_index = arr_ref.elements.len();
    Ok(Zval::new_bool(true))
}

/// rsort($arr) - Sort array in place by values (descending)
pub fn builtin_rsort(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.is_empty() {
        return Err(RuntimeError {
            message: "rsort() expects at least 1 parameter".to_string(),
            line: lineno,
            file: None,
        });
    }
    let arr = expect_array(&args, 0, "rsort", lineno)?;
    let mut arr_ref = arr.borrow_mut();
    arr_ref
        .elements
        .sort_by(|a, b| match (&a.1.value, &b.1.value) {
            (ZvalValue::Long(a_n), ZvalValue::Long(b_n)) => b_n.cmp(a_n),
            (ZvalValue::Double(a_f), ZvalValue::Double(b_f)) => {
                b_f.partial_cmp(a_f).unwrap_or(std::cmp::Ordering::Equal)
            }
            (ZvalValue::Long(a_n), ZvalValue::Double(b_f)) => b_f
                .partial_cmp(&(*a_n as f64))
                .unwrap_or(std::cmp::Ordering::Equal),
            (ZvalValue::Double(a_f), ZvalValue::Long(b_n)) => (*b_n as f64)
                .partial_cmp(a_f)
                .unwrap_or(std::cmp::Ordering::Equal),
            _ => b.1.to_string().cmp(&a.1.to_string()),
        });
    for (i, elem) in arr_ref.elements.iter_mut().enumerate() {
        elem.0 = ArrayKey::Long(i as i64);
    }
    arr_ref.next_index = arr_ref.elements.len();
    Ok(Zval::new_bool(true))
}

/// ksort($arr) - Sort array by keys
pub fn builtin_ksort(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.is_empty() {
        return Err(RuntimeError {
            message: "ksort() expects at least 1 parameter".to_string(),
            line: lineno,
            file: None,
        });
    }
    let arr = expect_array(&args, 0, "ksort", lineno)?;
    let mut arr_ref = arr.borrow_mut();
    arr_ref.elements.sort_by(|a, b| match (&a.0, &b.0) {
        (ArrayKey::Long(a_n), ArrayKey::Long(b_n)) => a_n.cmp(b_n),
        (ArrayKey::String(a_s), ArrayKey::String(b_s)) => a_s.cmp(b_s),
        (ArrayKey::Long(_), ArrayKey::String(_)) => std::cmp::Ordering::Less,
        (ArrayKey::String(_), ArrayKey::Long(_)) => std::cmp::Ordering::Greater,
    });
    Ok(Zval::new_bool(true))
}

/// array_splice(&$arr, $offset, $length?, $replacement?) - Remove/replace part of array
pub fn builtin_array_splice(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() < 2 || args.len() > 4 {
        return Err(RuntimeError {
            message: "array_splice() expects 2-4 parameters".to_string(),
            line: lineno,
            file: None,
        });
    }
    let arr = expect_array(&args, 0, "array_splice", lineno)?;
    let mut arr_ref = arr.borrow_mut();
    let len = arr_ref.elements.len() as i64;
    let mut offset = args[1].to_long();
    if offset < 0 {
        offset = (len + offset).max(0);
    }
    let offset = offset.min(len) as usize;

    let remove_len = if args.len() >= 3 {
        let l = args[2].to_long();
        if l < 0 {
            ((len - offset as i64) + l).max(0) as usize
        } else {
            l as usize
        }
    } else {
        arr_ref.elements.len().saturating_sub(offset)
    };

    // Collect removed elements for return
    let end = (offset + remove_len).min(arr_ref.elements.len());
    let removed: Vec<(ArrayKey, Zval)> = arr_ref.elements.drain(offset..end).collect();

    // Insert replacement elements
    if args.len() == 4 {
        if let ZvalValue::Array(repl) = &args[3].value {
            let repl_ref = repl.borrow();
            let repl_elements: Vec<Zval> =
                repl_ref.elements.iter().map(|(_, v)| v.clone()).collect();
            for (i, val) in repl_elements.into_iter().enumerate() {
                arr_ref
                    .elements
                    .insert(offset + i, (ArrayKey::Long(0), val));
            }
        }
    }

    // Reindex
    for (i, elem) in arr_ref.elements.iter_mut().enumerate() {
        elem.0 = ArrayKey::Long(i as i64);
    }
    arr_ref.next_index = arr_ref.elements.len();

    // Build return value (removed elements)
    let mut result = ZendArray::new();
    for (_, val) in removed {
        result.push(val);
    }
    Ok(Zval::new_array_from(result))
}
