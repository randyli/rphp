use crate::error::RuntimeError;
use crate::zend::types::Zval;
use std::time::SystemTime;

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
        // Use checked_pow to avoid overflow panic; promote to float on overflow
        match base.checked_pow(exponent as u32) {
            Some(result) => Ok(Zval::new_long(result)),
            None => {
                let result = (base as f64).powi(exponent as i32);
                Ok(Zval::new_double(result))
            }
        }
    }
}

/// time() - Returns current Unix timestamp
pub fn builtin_time(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if !args.is_empty() {
        return Err(RuntimeError {
            message: "time() expects 0 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let secs = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    Ok(Zval::new_long(secs as i64))
}

/// intval() - Get integer value of a variable
pub fn builtin_intval(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.is_empty() || args.len() > 2 {
        return Err(RuntimeError {
            message: "intval() expects 1-2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    Ok(Zval::new_long(args[0].to_long()))
}

// Persistent PRNG state (xorshift64) — thread-local so no mutex needed.
thread_local! {
    static PRNG_STATE: std::cell::Cell<u64> = {
        let seed = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        // Ensure non-zero seed (xorshift requires it)
        std::cell::Cell::new(if seed == 0 { 1 } else { seed })
    };
}

/// Advance the xorshift64 PRNG and return the next value.
fn prng_next() -> u64 {
    PRNG_STATE.with(|state| {
        let mut x = state.get();
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        state.set(x);
        x
    })
}

/// rand() - Generate a random integer
pub fn builtin_rand(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() > 2 {
        return Err(RuntimeError {
            message: "rand() expects 0-2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }

    let x = prng_next();

    if args.len() == 2 {
        let min = args[0].to_long();
        let max = args[1].to_long();
        if max > min {
            let range = (max - min + 1) as u64;
            let val = min + (x % range) as i64;
            Ok(Zval::new_long(val))
        } else {
            Ok(Zval::new_long(min))
        }
    } else {
        Ok(Zval::new_long((x % 2147483647) as i64))
    }
}

/// date() - Format a local date/time
pub fn builtin_date(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.is_empty() || args.len() > 2 {
        return Err(RuntimeError {
            message: "date() expects 1-2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let format = args[0].to_string();
    let timestamp = if args.len() == 2 {
        args[1].to_long()
    } else {
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64
    };

    // Simple date formatting: Y=year, m=month, d=day, H=hour, i=minute, s=second
    let secs = timestamp;
    // Calculate date components from Unix timestamp (UTC)
    let days_since_epoch = secs / 86400;
    let time_of_day = secs % 86400;
    let hours = time_of_day / 3600;
    let minutes = (time_of_day % 3600) / 60;
    let seconds = time_of_day % 60;

    // Calculate year/month/day from days since epoch (civil calendar)
    let (year, month, day) = days_to_ymd(days_since_epoch);

    let mut result = String::new();
    let mut chars = format.chars();
    while let Some(c) = chars.next() {
        match c {
            'Y' => result.push_str(&format!("{:04}", year)),
            'm' => result.push_str(&format!("{:02}", month)),
            'd' => result.push_str(&format!("{:02}", day)),
            'H' => result.push_str(&format!("{:02}", hours)),
            'i' => result.push_str(&format!("{:02}", minutes)),
            's' => result.push_str(&format!("{:02}", seconds)),
            '\\' => {
                if let Some(next) = chars.next() {
                    result.push(next);
                }
            }
            _ => result.push(c),
        }
    }

    Ok(Zval::new_string(result))
}

/// Convert days since Unix epoch to (year, month, day)
fn days_to_ymd(days: i64) -> (i64, i64, i64) {
    // Algorithm from http://howardhinnant.github.io/date_algorithms.html
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m as i64, d as i64)
}
