use crate::error::RuntimeError;
use crate::zend::types::{ArrayKey, ZendArray, Zval, ZvalValue};
use std::cell::RefCell;
use std::rc::Rc;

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
    let char_count = s.chars().count();
    let raw_start = args[1].to_long();

    // Handle negative offset: count from end
    let start = if raw_start < 0 {
        let from_end = (-raw_start) as usize;
        if from_end > char_count {
            0
        } else {
            char_count - from_end
        }
    } else {
        raw_start as usize
    };

    let result = if args.len() == 3 {
        let raw_length = args[2].to_long();
        if raw_length < 0 {
            // Negative length: omit that many chars from the end
            let end_omit = (-raw_length) as usize;
            if start + end_omit >= char_count {
                String::new()
            } else {
                let end = char_count - end_omit;
                s.chars()
                    .skip(start)
                    .take(end.saturating_sub(start))
                    .collect()
            }
        } else {
            s.chars().skip(start).take(raw_length as usize).collect()
        }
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

/// strpos() - Find position of first occurrence of a substring
pub fn builtin_strpos(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() < 2 || args.len() > 3 {
        return Err(RuntimeError {
            message: "strpos() expects 2-3 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let haystack = args[0].to_string();
    let needle = args[1].to_string();
    let offset = if args.len() == 3 {
        args[2].to_long() as usize
    } else {
        0
    };

    // Use char-based offset to avoid UTF-8 boundary panics
    let byte_offset: usize = haystack
        .char_indices()
        .nth(offset)
        .map_or(haystack.len(), |(i, _)| i);

    if byte_offset > haystack.len() {
        return Ok(Zval::new_bool(false));
    }

    match haystack[byte_offset..].find(&needle) {
        Some(byte_pos) => {
            // Convert byte position back to char position
            let char_pos = haystack[..byte_offset + byte_pos].chars().count();
            Ok(Zval::new_long(char_pos as i64))
        }
        None => Ok(Zval::new_bool(false)),
    }
}

/// htmlspecialchars() - Convert special characters to HTML entities
pub fn builtin_htmlspecialchars(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.is_empty() {
        return Err(RuntimeError {
            message: "htmlspecialchars() expects at least 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let s = args[0].to_string();
    let result = s
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#039;");
    Ok(Zval::new_string(result))
}

/// md5() - Calculate MD5 hash
pub fn builtin_md5(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "md5() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let s = args[0].to_string();
    let digest = md5_hash(s.as_bytes());
    Ok(Zval::new_string(digest))
}

/// Simple MD5 implementation (RFC 1321)
fn md5_hash(input: &[u8]) -> String {
    // Constants
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];

    let mut a0: u32 = 0x67452301;
    let mut b0: u32 = 0xefcdab89;
    let mut c0: u32 = 0x98badcfe;
    let mut d0: u32 = 0x10325476;

    // Pre-processing: add padding
    let orig_len_bits = (input.len() as u64) * 8;
    let mut msg = input.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0x00);
    }
    msg.extend_from_slice(&orig_len_bits.to_le_bytes());

    // Process each 512-bit block
    for chunk in msg.chunks(64) {
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }

        let mut a = a0;
        let mut b = b0;
        let mut c = c0;
        let mut d = d0;

        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };

            let f = f.wrapping_add(a).wrapping_add(K[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f.rotate_left(S[i]));
        }

        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    format!(
        "{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        a0 as u8, (a0 >> 8) as u8, (a0 >> 16) as u8, (a0 >> 24) as u8,
        b0 as u8, (b0 >> 8) as u8, (b0 >> 16) as u8, (b0 >> 24) as u8,
        c0 as u8, (c0 >> 8) as u8, (c0 >> 16) as u8, (c0 >> 24) as u8,
        d0 as u8, (d0 >> 8) as u8, (d0 >> 16) as u8, (d0 >> 24) as u8,
    )
}

/// sprintf() - Format a string
pub fn builtin_sprintf(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.is_empty() {
        return Err(RuntimeError {
            message: "sprintf() expects at least 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let format = args[0].to_string();
    let mut result = String::new();
    let mut arg_idx = 1;
    let mut chars = format.chars().peekable();

    while let Some(c) = chars.next() {
        if c != '%' {
            result.push(c);
            continue;
        }

        // Literal %%
        if chars.peek() == Some(&'%') {
            chars.next();
            result.push('%');
            continue;
        }

        // Parse format specifier: %[flags][width][.precision]type
        // Flags
        let mut left_align = false;
        let mut zero_pad = false;
        let mut plus_sign = false;
        let mut space_sign = false;
        let pad_char;
        loop {
            match chars.peek() {
                Some('-') => {
                    left_align = true;
                    chars.next();
                }
                Some('+') => {
                    plus_sign = true;
                    chars.next();
                }
                Some(' ') => {
                    space_sign = true;
                    chars.next();
                }
                Some('0') => {
                    zero_pad = true;
                    chars.next();
                }
                _ => break,
            }
        }
        pad_char = if zero_pad && !left_align { '0' } else { ' ' };

        // Width
        let mut width: usize = 0;
        while let Some(&ch) = chars.peek() {
            if ch.is_ascii_digit() {
                width = width * 10 + (ch as usize - '0' as usize);
                chars.next();
            } else {
                break;
            }
        }

        // Precision
        let mut precision: Option<usize> = None;
        if chars.peek() == Some(&'.') {
            chars.next();
            let mut prec: usize = 0;
            while let Some(&ch) = chars.peek() {
                if ch.is_ascii_digit() {
                    prec = prec * 10 + (ch as usize - '0' as usize);
                    chars.next();
                } else {
                    break;
                }
            }
            precision = Some(prec);
        }

        // Type specifier
        let type_char = match chars.next() {
            Some(ch) => ch,
            None => {
                result.push('%');
                break;
            }
        };

        if arg_idx >= args.len() {
            // Not enough arguments, output the format specifier as-is
            result.push('%');
            result.push(type_char);
            continue;
        }

        let formatted = match type_char {
            's' => {
                let s = args[arg_idx].to_string();
                arg_idx += 1;
                let s = if let Some(prec) = precision {
                    s.chars().take(prec).collect::<String>()
                } else {
                    s
                };
                s
            }
            'd' => {
                let val = args[arg_idx].to_long();
                arg_idx += 1;
                let prefix = if val >= 0 && plus_sign {
                    "+".to_string()
                } else if val >= 0 && space_sign {
                    " ".to_string()
                } else {
                    String::new()
                };
                format!("{}{}", prefix, val)
            }
            'f' => {
                let val = args[arg_idx].to_double();
                arg_idx += 1;
                let prec = precision.unwrap_or(6);
                let prefix = if val >= 0.0 && plus_sign {
                    "+".to_string()
                } else if val >= 0.0 && space_sign {
                    " ".to_string()
                } else {
                    String::new()
                };
                format!("{}{:.prec$}", prefix, val, prec = prec)
            }
            'x' => {
                let val = args[arg_idx].to_long();
                arg_idx += 1;
                format!("{:x}", val)
            }
            'X' => {
                let val = args[arg_idx].to_long();
                arg_idx += 1;
                format!("{:X}", val)
            }
            'o' => {
                let val = args[arg_idx].to_long();
                arg_idx += 1;
                format!("{:o}", val)
            }
            'b' => {
                let val = args[arg_idx].to_long();
                arg_idx += 1;
                format!("{:b}", val)
            }
            'c' => {
                let val = args[arg_idx].to_long();
                arg_idx += 1;
                let ch = (val & 0xFF) as u8 as char;
                ch.to_string()
            }
            'e' => {
                let val = args[arg_idx].to_double();
                arg_idx += 1;
                let prec = precision.unwrap_or(6);
                format!("{:.prec$e}", val, prec = prec)
            }
            _ => {
                // Unknown specifier, output as-is
                result.push('%');
                result.push(type_char);
                continue;
            }
        };

        // Apply width and alignment
        if width > 0 && formatted.len() < width {
            let pad_needed = width - formatted.len();
            if left_align {
                result.push_str(&formatted);
                for _ in 0..pad_needed {
                    result.push(' ');
                }
            } else {
                for _ in 0..pad_needed {
                    result.push(pad_char);
                }
                result.push_str(&formatted);
            }
        } else {
            result.push_str(&formatted);
        }
    }

    Ok(Zval::new_string(result))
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
            let parts: Vec<String> = arr_ref
                .elements
                .iter()
                .map(|(_, val)| val.to_string())
                .collect();
            Ok(Zval::new_string(parts.join(&glue)))
        }
        _ => Err(RuntimeError {
            message: "implode() expects parameter 2 to be array".to_string(),
            line: lineno,
            file: None,
        }),
    }
}

/// str_contains($haystack, $needle) - Check if string contains substring (PHP 8.0)
pub fn builtin_str_contains(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 2 {
        return Err(RuntimeError {
            message: "str_contains() expects exactly 2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let haystack = args[0].to_string();
    let needle = args[1].to_string();
    Ok(Zval::new_bool(haystack.contains(&needle)))
}

/// str_starts_with($haystack, $prefix) - Check if string starts with prefix (PHP 8.0)
pub fn builtin_str_starts_with(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 2 {
        return Err(RuntimeError {
            message: "str_starts_with() expects exactly 2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    Ok(Zval::new_bool(
        args[0].to_string().starts_with(&args[1].to_string()),
    ))
}

/// str_ends_with($haystack, $suffix) - Check if string ends with suffix (PHP 8.0)
pub fn builtin_str_ends_with(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 2 {
        return Err(RuntimeError {
            message: "str_ends_with() expects exactly 2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    Ok(Zval::new_bool(
        args[0].to_string().ends_with(&args[1].to_string()),
    ))
}

/// str_repeat($str, $times) - Repeat a string
pub fn builtin_str_repeat(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 2 {
        return Err(RuntimeError {
            message: "str_repeat() expects exactly 2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let s = args[0].to_string();
    let times = args[1].to_long().max(0) as usize;
    Ok(Zval::new_string(s.repeat(times)))
}

/// str_pad($str, $length, $pad_string?, $pad_type?) - Pad a string to a certain length
pub fn builtin_str_pad(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() < 2 || args.len() > 4 {
        return Err(RuntimeError {
            message: "str_pad() expects 2-4 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let input = args[0].to_string();
    let length = args[1].to_long() as usize;
    let pad_str = args.get(2).map_or(" ".to_string(), |v| v.to_string());
    let pad_type = args.get(3).map_or(1i64, |v| v.to_long()); // 1=RIGHT, 0=LEFT, 2=BOTH

    if input.len() >= length || pad_str.is_empty() {
        return Ok(Zval::new_string(input));
    }

    let pad_needed = length - input.len();
    let padding: String = pad_str.chars().cycle().take(pad_needed).collect();

    let result = match pad_type {
        0 => format!("{}{}", padding, input), // STR_PAD_LEFT
        2 => {
            // STR_PAD_BOTH
            let left = pad_needed / 2;
            let right = pad_needed - left;
            let left_pad: String = pad_str.chars().cycle().take(left).collect();
            let right_pad: String = pad_str.chars().cycle().take(right).collect();
            format!("{}{}{}", left_pad, input, right_pad)
        }
        _ => format!("{}{}", input, padding), // STR_PAD_RIGHT (default)
    };
    Ok(Zval::new_string(result))
}

/// str_split($str, $length?) - Convert string to array
pub fn builtin_str_split(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.is_empty() || args.len() > 2 {
        return Err(RuntimeError {
            message: "str_split() expects 1-2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let s = args[0].to_string();
    let chunk_len = args.get(1).map_or(1usize, |v| v.to_long().max(1) as usize);

    let mut result = ZendArray::new();
    let chars: Vec<char> = s.chars().collect();
    for chunk in chars.chunks(chunk_len) {
        let piece: String = chunk.iter().collect();
        result.push(Zval::new_string(piece));
    }
    if result.elements.is_empty() {
        result.push(Zval::new_string(String::new()));
    }
    Ok(Zval {
        value: ZvalValue::Array(Rc::new(RefCell::new(result))),
        type_info: crate::zend::types::ZvalType::Array,
        refcount: 1,
        is_ref: false,
    })
}

/// ucfirst($str) - Make first character uppercase
pub fn builtin_ucfirst(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "ucfirst() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let s = args[0].to_string();
    let mut chars = s.chars();
    let result = match chars.next() {
        None => String::new(),
        Some(c) => c.to_uppercase().to_string() + chars.as_str(),
    };
    Ok(Zval::new_string(result))
}

/// lcfirst($str) - Make first character lowercase
pub fn builtin_lcfirst(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "lcfirst() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let s = args[0].to_string();
    let mut chars = s.chars();
    let result = match chars.next() {
        None => String::new(),
        Some(c) => c.to_lowercase().to_string() + chars.as_str(),
    };
    Ok(Zval::new_string(result))
}

/// ltrim($str, $chars?) - Strip whitespace from beginning
pub fn builtin_ltrim(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.is_empty() || args.len() > 2 {
        return Err(RuntimeError {
            message: "ltrim() expects 1-2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let s = args[0].to_string();
    if args.len() == 2 {
        let chars: Vec<char> = args[1].to_string().chars().collect();
        Ok(Zval::new_string(
            s.trim_start_matches(|c: char| chars.contains(&c))
                .to_string(),
        ))
    } else {
        Ok(Zval::new_string(s.trim_start().to_string()))
    }
}

/// rtrim($str, $chars?) - Strip whitespace from end
pub fn builtin_rtrim(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.is_empty() || args.len() > 2 {
        return Err(RuntimeError {
            message: "rtrim() expects 1-2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let s = args[0].to_string();
    if args.len() == 2 {
        let chars: Vec<char> = args[1].to_string().chars().collect();
        Ok(Zval::new_string(
            s.trim_end_matches(|c: char| chars.contains(&c)).to_string(),
        ))
    } else {
        Ok(Zval::new_string(s.trim_end().to_string()))
    }
}

/// nl2br($str) - Insert HTML line breaks before newlines
pub fn builtin_nl2br(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "nl2br() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let s = args[0].to_string();
    Ok(Zval::new_string(s.replace('\n', "<br />\n")))
}

/// number_format($num, $decimals?, $dec_point?, $thousands_sep?) - Format a number
pub fn builtin_number_format(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.is_empty() || args.len() > 4 {
        return Err(RuntimeError {
            message: "number_format() expects 1-4 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let num = args[0].to_double();
    let decimals = args.get(1).map_or(0i64, |v| v.to_long()) as usize;
    let dec_point = args.get(2).map_or(".".to_string(), |v| v.to_string());
    let thousands_sep = args.get(3).map_or(",".to_string(), |v| v.to_string());

    let formatted = format!("{:.prec$}", num, prec = decimals);
    let parts: Vec<&str> = formatted.split('.').collect();
    let int_part = parts[0];

    // Add thousands separator
    let negative = int_part.starts_with('-');
    let digits: &str = if negative { &int_part[1..] } else { int_part };
    let mut with_sep = String::new();
    for (i, ch) in digits.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 && !thousands_sep.is_empty() {
            with_sep = format!("{}{}{}", ch, thousands_sep, with_sep);
        } else {
            with_sep.insert(0, ch);
        }
    }
    if negative {
        with_sep.insert(0, '-');
    }

    if decimals > 0 {
        let frac = if parts.len() > 1 { parts[1] } else { "" };
        let frac_padded = format!("{:0<width$}", frac, width = decimals);
        Ok(Zval::new_string(format!(
            "{}{}{}",
            with_sep,
            dec_point,
            &frac_padded[..decimals]
        )))
    } else {
        Ok(Zval::new_string(with_sep))
    }
}

/// substr_count($haystack, $needle) - Count occurrences of substring
pub fn builtin_substr_count(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 2 {
        return Err(RuntimeError {
            message: "substr_count() expects exactly 2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let haystack = args[0].to_string();
    let needle = args[1].to_string();
    if needle.is_empty() {
        return Ok(Zval::new_long(0));
    }
    Ok(Zval::new_long(haystack.matches(&needle).count() as i64))
}

/// str_word_count($str) - Count words in a string
pub fn builtin_str_word_count(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "str_word_count() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let s = args[0].to_string();
    Ok(Zval::new_long(s.split_whitespace().count() as i64))
}

/// chunk_split($str, $chunklen?, $end?) - Split string into chunks with separator
pub fn builtin_chunk_split(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.is_empty() || args.len() > 3 {
        return Err(RuntimeError {
            message: "chunk_split() expects 1-3 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let s = args[0].to_string();
    let chunklen = args.get(1).map_or(76usize, |v| v.to_long().max(1) as usize);
    let end = args.get(2).map_or("\r\n".to_string(), |v| v.to_string());

    let mut result = String::new();
    let chars: Vec<char> = s.chars().collect();
    for chunk in chars.chunks(chunklen) {
        let piece: String = chunk.iter().collect();
        result.push_str(&piece);
        result.push_str(&end);
    }
    Ok(Zval::new_string(result))
}

/// wordwrap($str, $width?, $break?, $cut_long_words?) - Wrap string at specified width
pub fn builtin_wordwrap(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.is_empty() || args.len() > 4 {
        return Err(RuntimeError {
            message: "wordwrap() expects 1-4 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let s = args[0].to_string();
    let width = args.get(1).map_or(75usize, |v| v.to_long().max(1) as usize);
    let brk = args.get(2).map_or("\n".to_string(), |v| v.to_string());
    let cut = args.get(3).map_or(false, |v| v.to_bool());

    let mut result = String::new();
    let mut line_len = 0;

    for word in s.split(' ') {
        if cut && word.len() > width {
            // Cut long words
            for ch in word.chars() {
                if line_len >= width {
                    result.push_str(&brk);
                    line_len = 0;
                }
                result.push(ch);
                line_len += 1;
            }
        } else {
            if line_len > 0 && line_len + 1 + word.len() > width {
                result.push_str(&brk);
                line_len = 0;
            } else if line_len > 0 {
                result.push(' ');
                line_len += 1;
            }
            result.push_str(word);
            line_len += word.len();
        }
    }
    Ok(Zval::new_string(result))
}

/// ord($char) - Return ASCII value of character
pub fn builtin_ord(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "ord() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let s = args[0].to_string();
    let code = s.bytes().next().unwrap_or(0);
    Ok(Zval::new_long(code as i64))
}

/// chr($code) - Return character from ASCII value
pub fn builtin_chr(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "chr() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let code = (args[0].to_long() & 0xFF) as u8;
    Ok(Zval::new_string((code as char).to_string()))
}

/// crc32($str) - Calculates CRC32 checksum
pub fn builtin_crc32(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "crc32() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let s = args[0].to_string();
    let mut crc: u32 = 0xFFFFFFFF;
    for byte in s.bytes() {
        crc ^= byte as u32;
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xEDB88320;
            } else {
                crc >>= 1;
            }
        }
    }
    let result = (crc ^ 0xFFFFFFFF) as i32; // PHP returns signed
    Ok(Zval::new_long(result as i64))
}

/// sha1($str) - Calculate SHA-1 hash
pub fn builtin_sha1(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "sha1() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let data = args[0].to_string().into_bytes();

    // SHA-1 implementation (FIPS 180-4)
    let mut h0: u32 = 0x67452301;
    let mut h1: u32 = 0xEFCDAB89;
    let mut h2: u32 = 0x98BADCFE;
    let mut h3: u32 = 0x10325476;
    let mut h4: u32 = 0xC3D2E1F0;

    let ml = (data.len() as u64) * 8;
    let mut msg = data;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&ml.to_be_bytes());

    for chunk in msg.chunks(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }

        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for i in 0..80 {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDCu32),
                _ => (b ^ c ^ d, 0xCA62C1D6u32),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(w[i]);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }

    Ok(Zval::new_string(format!(
        "{:08x}{:08x}{:08x}{:08x}{:08x}",
        h0, h1, h2, h3, h4
    )))
}

/// base64_encode($str) - Encode data with MIME base64
pub fn builtin_base64_encode(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "base64_encode() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let data = args[0].to_string().into_bytes();
    const CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut result = String::new();
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        result.push(CHARS[((n >> 18) & 63) as usize] as char);
        result.push(CHARS[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            result.push(CHARS[((n >> 6) & 63) as usize] as char);
        } else {
            result.push('=');
        }
        if chunk.len() > 2 {
            result.push(CHARS[(n & 63) as usize] as char);
        } else {
            result.push('=');
        }
    }
    Ok(Zval::new_string(result))
}

/// base64_decode($str) - Decode MIME base64 data
pub fn builtin_base64_decode(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "base64_decode() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let input = args[0].to_string();
    let decode_char = |c: u8| -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };

    let filtered: Vec<u8> = input
        .bytes()
        .filter(|&b| b != b'=' && b != b'\n' && b != b'\r' && b != b' ')
        .collect();
    let mut result = Vec::new();
    for chunk in filtered.chunks(4) {
        let vals: Vec<u8> = chunk.iter().filter_map(|&b| decode_char(b)).collect();
        if vals.len() >= 2 {
            result.push((vals[0] << 2) | (vals[1] >> 4));
        }
        if vals.len() >= 3 {
            result.push((vals[1] << 4) | (vals[2] >> 2));
        }
        if vals.len() >= 4 {
            result.push((vals[2] << 6) | vals[3]);
        }
    }
    Ok(Zval::new_string(
        String::from_utf8_lossy(&result).to_string(),
    ))
}

/// urlencode($str) - URL-encode string
pub fn builtin_urlencode(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "urlencode() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let s = args[0].to_string();
    let mut result = String::new();
    for byte in s.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => {
                result.push(byte as char);
            }
            b' ' => result.push('+'),
            _ => result.push_str(&format!("%{:02X}", byte)),
        }
    }
    Ok(Zval::new_string(result))
}

/// urldecode($str) - Decode URL-encoded string
pub fn builtin_urldecode(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "urldecode() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let input = args[0].to_string().replace('+', " ");
    let mut bytes = Vec::with_capacity(input.len());
    let mut chars = input.chars();
    while let Some(c) = chars.next() {
        if c == '%' {
            let hex: String = chars.by_ref().take(2).collect();
            if let Ok(byte) = u8::from_str_radix(&hex, 16) {
                bytes.push(byte);
            } else {
                bytes.push(b'%');
                bytes.extend_from_slice(hex.as_bytes());
            }
        } else {
            bytes.extend_from_slice(c.to_string().as_bytes());
        }
    }
    Ok(Zval::new_string(
        String::from_utf8(bytes).unwrap_or_default(),
    ))
}
