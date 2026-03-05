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

    if offset > haystack.len() {
        return Ok(Zval::new_bool(false));
    }

    match haystack[offset..].find(&needle) {
        Some(pos) => Ok(Zval::new_long((pos + offset) as i64)),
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
        7, 12, 17, 22,  7, 12, 17, 22,  7, 12, 17, 22,  7, 12, 17, 22,
        5,  9, 14, 20,  5,  9, 14, 20,  5,  9, 14, 20,  5,  9, 14, 20,
        4, 11, 16, 23,  4, 11, 16, 23,  4, 11, 16, 23,  4, 11, 16, 23,
        6, 10, 15, 21,  6, 10, 15, 21,  6, 10, 15, 21,  6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee,
        0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
        0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be,
        0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
        0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa,
        0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
        0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
        0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c,
        0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
        0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05,
        0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
        0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039,
        0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1,
        0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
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
        if c == '%' {
            match chars.peek() {
                Some('%') => {
                    chars.next();
                    result.push('%');
                }
                Some('s') => {
                    chars.next();
                    if arg_idx < args.len() {
                        result.push_str(&args[arg_idx].to_string());
                        arg_idx += 1;
                    }
                }
                Some('d') => {
                    chars.next();
                    if arg_idx < args.len() {
                        result.push_str(&args[arg_idx].to_long().to_string());
                        arg_idx += 1;
                    }
                }
                Some('f') => {
                    chars.next();
                    if arg_idx < args.len() {
                        result.push_str(&format!("{}", args[arg_idx].to_double()));
                        arg_idx += 1;
                    }
                }
                Some('0') => {
                    // Handle %0Nd format (zero-padded integers)
                    chars.next();
                    let mut width_str = String::new();
                    while let Some(&ch) = chars.peek() {
                        if ch.is_ascii_digit() {
                            width_str.push(ch);
                            chars.next();
                        } else {
                            break;
                        }
                    }
                    let width: usize = width_str.parse().unwrap_or(0);
                    if let Some(&fmt_char) = chars.peek() {
                        chars.next();
                        if fmt_char == 'd' && arg_idx < args.len() {
                            let val = args[arg_idx].to_long();
                            result.push_str(&format!("{:0>width$}", val, width = width));
                            arg_idx += 1;
                        }
                    }
                }
                _ => {
                    result.push('%');
                }
            }
        } else {
            result.push(c);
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
