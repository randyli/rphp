use crate::error::RuntimeError;
use crate::zend::types::{ArrayKey, ZendArray, Zval, ZvalValue};

/// Parse a PHP-style regex pattern like "/pattern/flags" into (pattern, flags)
fn parse_php_regex(pattern: &str) -> Result<(String, String), String> {
    if pattern.is_empty() {
        return Err("Empty pattern".to_string());
    }
    let delimiter = pattern.chars().next().unwrap();
    if delimiter.is_alphanumeric() || delimiter == '\\' {
        return Err(format!(
            "Delimiter must not be alphanumeric or backslash, got '{}'",
            delimiter
        ));
    }
    let closing = match delimiter {
        '(' => ')',
        '{' => '}',
        '[' => ']',
        '<' => '>',
        _ => delimiter,
    };

    // Find closing delimiter (searching from end)
    if let Some(last_pos) = pattern.rfind(closing) {
        if last_pos == 0 {
            return Err("No closing delimiter found".to_string());
        }
        let regex_body = &pattern[delimiter.len_utf8()..last_pos];
        let flags = &pattern[last_pos + closing.len_utf8()..];
        Ok((regex_body.to_string(), flags.to_string()))
    } else {
        Err("No closing delimiter found".to_string())
    }
}

/// Build a regex::Regex from pattern and flags
fn build_regex(body: &str, flags: &str) -> Result<regex::Regex, String> {
    let mut regex_str = String::new();

    // Apply flags as inline modifiers
    if !flags.is_empty() {
        regex_str.push_str("(?");
        for f in flags.chars() {
            match f {
                'i' => regex_str.push('i'),
                's' => regex_str.push('s'), // dotall
                'm' => regex_str.push('m'), // multiline
                'x' => regex_str.push('x'), // extended
                'U' => {}                   // ungreedy - not supported by Rust regex crate, ignored
                _ => {}                     // ignore unknown flags
            }
        }
        regex_str.push(')');
    }

    regex_str.push_str(body);

    regex::Regex::new(&regex_str).map_err(|e| format!("Regex error: {}", e))
}

/// preg_match($pattern, $subject, &$matches?) - Perform a regular expression match
/// Returns 1 if matched, 0 if not
/// When 3rd arg present, populates matches array via the Rc<RefCell<>> sharing,
/// and still returns int 1/0.
pub fn builtin_preg_match(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() < 2 || args.len() > 3 {
        return Err(RuntimeError {
            message: "preg_match() expects 2-3 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let pattern_str = args[0].to_string();
    let subject = args[1].to_string();

    let (body, flags) = parse_php_regex(&pattern_str).map_err(|e| RuntimeError {
        message: format!("preg_match(): {}", e),
        line: lineno,
        file: None,
    })?;

    let re = build_regex(&body, &flags).map_err(|e| RuntimeError {
        message: format!("preg_match(): {}", e),
        line: lineno,
        file: None,
    })?;

    match re.captures(&subject) {
        Some(caps) => {
            if args.len() == 3 {
                // Populate the matches array in-place via Rc sharing
                if let ZvalValue::Array(arr) = &args[2].value {
                    let mut arr_ref = arr.borrow_mut();
                    arr_ref.elements.clear();
                    arr_ref.next_index = 0;
                    for i in 0..caps.len() {
                        if let Some(m) = caps.get(i) {
                            arr_ref.push(Zval::new_string(m.as_str().to_string()));
                        } else {
                            arr_ref.push(Zval::new_string(String::new()));
                        }
                    }
                }
            }
            Ok(Zval::new_long(1))
        }
        None => {
            if args.len() == 3 {
                // Clear the matches array
                if let ZvalValue::Array(arr) = &args[2].value {
                    let mut arr_ref = arr.borrow_mut();
                    arr_ref.elements.clear();
                    arr_ref.next_index = 0;
                }
            }
            Ok(Zval::new_long(0))
        }
    }
}

/// preg_match_all($pattern, $subject, &$matches?) - Perform a global regular expression match
pub fn builtin_preg_match_all(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() < 2 || args.len() > 3 {
        return Err(RuntimeError {
            message: "preg_match_all() expects 2-3 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let pattern_str = args[0].to_string();
    let subject = args[1].to_string();

    let (body, flags) = parse_php_regex(&pattern_str).map_err(|e| RuntimeError {
        message: format!("preg_match_all(): {}", e),
        line: lineno,
        file: None,
    })?;

    let re = build_regex(&body, &flags).map_err(|e| RuntimeError {
        message: format!("preg_match_all(): {}", e),
        line: lineno,
        file: None,
    })?;

    let all_caps: Vec<regex::Captures> = re.captures_iter(&subject).collect();
    let count = all_caps.len() as i64;

    if args.len() == 3 {
        // Build matches array in PREG_PATTERN_ORDER style (default)
        // matches[0] = all full matches, matches[1] = all group 1, etc.
        let num_groups = if all_caps.is_empty() {
            1 // At least group 0
        } else {
            all_caps[0].len()
        };

        let mut result = ZendArray::new();
        for g in 0..num_groups {
            let mut group_arr = ZendArray::new();
            for caps in &all_caps {
                if let Some(m) = caps.get(g) {
                    group_arr.push(Zval::new_string(m.as_str().to_string()));
                } else {
                    group_arr.push(Zval::new_string(String::new()));
                }
            }
            result.insert(ArrayKey::Long(g as i64), Zval::new_array_from(group_arr));
        }
        Ok(Zval::new_array_from(result))
    } else {
        Ok(Zval::new_long(count))
    }
}

/// preg_replace($pattern, $replacement, $subject) - Perform a regular expression search and replace
pub fn builtin_preg_replace(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 3 {
        return Err(RuntimeError {
            message: "preg_replace() expects exactly 3 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let pattern_str = args[0].to_string();
    let replacement = args[1].to_string();
    let subject = args[2].to_string();

    let (body, flags) = parse_php_regex(&pattern_str).map_err(|e| RuntimeError {
        message: format!("preg_replace(): {}", e),
        line: lineno,
        file: None,
    })?;

    let re = build_regex(&body, &flags).map_err(|e| RuntimeError {
        message: format!("preg_replace(): {}", e),
        line: lineno,
        file: None,
    })?;

    // Convert PHP-style backreferences ($1, $2, \\1, \\2) to Rust regex style ($1, $2)
    let rust_replacement = replacement
        .replace("\\1", "$1")
        .replace("\\2", "$2")
        .replace("\\3", "$3")
        .replace("\\4", "$4")
        .replace("\\5", "$5")
        .replace("\\6", "$6")
        .replace("\\7", "$7")
        .replace("\\8", "$8")
        .replace("\\9", "$9");

    // Check if /g flag or default replace all
    let result = re.replace_all(&subject, rust_replacement.as_str());
    Ok(Zval::new_string(result.to_string()))
}

/// preg_split($pattern, $subject, $limit?) - Split string by a regular expression
pub fn builtin_preg_split(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.is_empty() || args.len() > 3 {
        return Err(RuntimeError {
            message: "preg_split() expects 2-3 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let pattern_str = args[0].to_string();
    let subject = args[1].to_string();
    let limit = args.get(2).map_or(-1i64, |v| v.to_long());

    let (body, flags) = parse_php_regex(&pattern_str).map_err(|e| RuntimeError {
        message: format!("preg_split(): {}", e),
        line: lineno,
        file: None,
    })?;

    let re = build_regex(&body, &flags).map_err(|e| RuntimeError {
        message: format!("preg_split(): {}", e),
        line: lineno,
        file: None,
    })?;

    let mut result = ZendArray::new();

    if limit <= 0 {
        // No limit - split all
        for part in re.split(&subject) {
            result.push(Zval::new_string(part.to_string()));
        }
    } else {
        let limit = limit as usize;
        let parts: Vec<&str> = re.splitn(&subject, limit).collect();
        for part in parts {
            result.push(Zval::new_string(part.to_string()));
        }
    }

    Ok(Zval::new_array_from(result))
}
