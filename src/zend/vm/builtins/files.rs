use crate::error::RuntimeError;
use crate::zend::types::{ArrayKey, ZendArray, Zval};
use std::path::Path;

/// file_get_contents($filename) - Read entire file into a string
pub fn builtin_file_get_contents(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "file_get_contents() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let path = args[0].to_string();
    match std::fs::read_to_string(&path) {
        Ok(content) => Ok(Zval::new_string(content)),
        Err(_) => Ok(Zval::new_bool(false)),
    }
}

/// file_put_contents($filename, $data) - Write data to a file
pub fn builtin_file_put_contents(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() < 2 || args.len() > 3 {
        return Err(RuntimeError {
            message: "file_put_contents() expects 2-3 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let path = args[0].to_string();
    let data = args[1].to_string();
    let append = args.get(2).map_or(false, |v| v.to_long() == 8); // FILE_APPEND = 8

    let result = if append {
        use std::io::Write;
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .and_then(|mut f| f.write_all(data.as_bytes()).map(|_| data.len()))
    } else {
        std::fs::write(&path, &data).map(|_| data.len())
    };

    match result {
        Ok(len) => Ok(Zval::new_long(len as i64)),
        Err(_) => Ok(Zval::new_bool(false)),
    }
}

/// file_exists($filename) - Check whether a file or directory exists
pub fn builtin_file_exists(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "file_exists() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    Ok(Zval::new_bool(Path::new(&args[0].to_string()).exists()))
}

/// is_file($filename) - Check whether a path is a regular file
pub fn builtin_is_file(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "is_file() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    Ok(Zval::new_bool(Path::new(&args[0].to_string()).is_file()))
}

/// is_dir($path) - Check whether a path is a directory
pub fn builtin_is_dir(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "is_dir() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    Ok(Zval::new_bool(Path::new(&args[0].to_string()).is_dir()))
}

/// mkdir($pathname, $mode?, $recursive?) - Make a directory
pub fn builtin_mkdir(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.is_empty() || args.len() > 3 {
        return Err(RuntimeError {
            message: "mkdir() expects 1-3 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let path = args[0].to_string();
    let recursive = args.get(2).map_or(false, |v| v.to_bool());

    let result = if recursive {
        std::fs::create_dir_all(&path)
    } else {
        std::fs::create_dir(&path)
    };

    Ok(Zval::new_bool(result.is_ok()))
}

/// rmdir($dirname) - Remove a directory
pub fn builtin_rmdir(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "rmdir() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    Ok(Zval::new_bool(
        std::fs::remove_dir(&args[0].to_string()).is_ok(),
    ))
}

/// unlink($filename) - Delete a file
pub fn builtin_unlink(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "unlink() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    Ok(Zval::new_bool(
        std::fs::remove_file(&args[0].to_string()).is_ok(),
    ))
}

/// rename($oldname, $newname) - Rename a file or directory
pub fn builtin_rename(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 2 {
        return Err(RuntimeError {
            message: "rename() expects exactly 2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    Ok(Zval::new_bool(
        std::fs::rename(&args[0].to_string(), &args[1].to_string()).is_ok(),
    ))
}

/// copy($source, $dest) - Copy a file
pub fn builtin_copy(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 2 {
        return Err(RuntimeError {
            message: "copy() expects exactly 2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    Ok(Zval::new_bool(
        std::fs::copy(&args[0].to_string(), &args[1].to_string()).is_ok(),
    ))
}

/// realpath($path) - Returns canonicalized absolute pathname
pub fn builtin_realpath(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "realpath() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    match std::fs::canonicalize(&args[0].to_string()) {
        Ok(p) => Ok(Zval::new_string(p.to_string_lossy().to_string())),
        Err(_) => Ok(Zval::new_bool(false)),
    }
}

/// basename($path, $suffix?) - Returns trailing name component of path
pub fn builtin_basename(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.is_empty() || args.len() > 2 {
        return Err(RuntimeError {
            message: "basename() expects 1-2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let path = args[0].to_string();
    let name = Path::new(&path)
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().to_string());

    if args.len() == 2 {
        let suffix = args[1].to_string();
        if name.ends_with(&suffix) {
            Ok(Zval::new_string(
                name[..name.len() - suffix.len()].to_string(),
            ))
        } else {
            Ok(Zval::new_string(name))
        }
    } else {
        Ok(Zval::new_string(name))
    }
}

/// dirname($path, $levels?) - Returns a parent directory's path
pub fn builtin_dirname(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.is_empty() || args.len() > 2 {
        return Err(RuntimeError {
            message: "dirname() expects 1-2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let path = args[0].to_string();
    let levels = args.get(1).map_or(1i64, |v| v.to_long().max(1)) as usize;

    let mut p = Path::new(&path).to_path_buf();
    for _ in 0..levels {
        if let Some(parent) = p.parent() {
            p = parent.to_path_buf();
        } else {
            break;
        }
    }
    Ok(Zval::new_string(p.to_string_lossy().to_string()))
}

/// pathinfo($path, $flags?) - Returns information about a file path
pub fn builtin_pathinfo(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.is_empty() || args.len() > 2 {
        return Err(RuntimeError {
            message: "pathinfo() expects 1-2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let path_str = args[0].to_string();
    let path = Path::new(&path_str);

    let dir = path
        .parent()
        .map_or(".".to_string(), |p| p.to_string_lossy().to_string());
    let base = path
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().to_string());
    let ext = path
        .extension()
        .map_or(String::new(), |e| e.to_string_lossy().to_string());
    let filename = path
        .file_stem()
        .map_or(String::new(), |s| s.to_string_lossy().to_string());

    // If a specific flag is requested
    if args.len() == 2 {
        let flag = args[1].to_long();
        return match flag {
            1 => Ok(Zval::new_string(dir)),      // PATHINFO_DIRNAME
            2 => Ok(Zval::new_string(base)),     // PATHINFO_BASENAME
            4 => Ok(Zval::new_string(ext)),      // PATHINFO_EXTENSION
            8 => Ok(Zval::new_string(filename)), // PATHINFO_FILENAME
            _ => Ok(Zval::new_string(dir)),
        };
    }

    // Return full array
    let mut result = ZendArray::new();
    result.insert(
        ArrayKey::String("dirname".to_string()),
        Zval::new_string(dir),
    );
    result.insert(
        ArrayKey::String("basename".to_string()),
        Zval::new_string(base),
    );
    result.insert(
        ArrayKey::String("extension".to_string()),
        Zval::new_string(ext),
    );
    result.insert(
        ArrayKey::String("filename".to_string()),
        Zval::new_string(filename),
    );
    Ok(Zval::new_array_from(result))
}

/// glob($pattern) - Find pathnames matching a pattern
pub fn builtin_glob(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "glob() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let pattern = args[0].to_string();
    let mut result = ZendArray::new();

    // Simple glob implementation using std::fs
    // We'll support * and ? patterns
    if let Some(dir_path) = Path::new(&pattern).parent() {
        let pattern_name = Path::new(&pattern)
            .file_name()
            .map_or(String::new(), |n| n.to_string_lossy().to_string());

        let dir = if dir_path.as_os_str().is_empty() {
            Path::new(".")
        } else {
            dir_path
        };

        if let Ok(entries) = std::fs::read_dir(dir) {
            let regex_pattern = pattern_name
                .replace('.', "\\.")
                .replace('*', ".*")
                .replace('?', ".");
            let regex_pattern = format!("^{}$", regex_pattern);

            if let Ok(re) = regex::Regex::new(&regex_pattern) {
                let mut matches: Vec<String> = Vec::new();
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if re.is_match(&name) {
                        let full_path = if dir_path.as_os_str().is_empty() {
                            name
                        } else {
                            format!("{}/{}", dir_path.to_string_lossy(), name)
                        };
                        matches.push(full_path);
                    }
                }
                matches.sort();
                for m in matches {
                    result.push(Zval::new_string(m));
                }
            }
        }
    }

    Ok(Zval::new_array_from(result))
}

/// file($filename) - Read entire file into an array (one element per line)
pub fn builtin_file(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "file() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    let path = args[0].to_string();
    match std::fs::read_to_string(&path) {
        Ok(content) => {
            let mut result = ZendArray::new();
            for line in content.lines() {
                result.push(Zval::new_string(format!("{}\n", line)));
            }
            // If file doesn't end with newline, remove trailing \n from last element
            Ok(Zval::new_array_from(result))
        }
        Err(_) => Ok(Zval::new_bool(false)),
    }
}

/// tempnam($dir, $prefix) - Create a file with a unique name
pub fn builtin_tempnam(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 2 {
        return Err(RuntimeError {
            message: "tempnam() expects exactly 2 arguments".to_string(),
            line: lineno,
            file: None,
        });
    }
    let dir = args[0].to_string();
    let prefix = args[1].to_string();

    // Generate a unique filename
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let filename = format!("{}{}{}", prefix, timestamp, ".tmp");
    let full_path = Path::new(&dir).join(&filename);

    // Create the file
    match std::fs::File::create(&full_path) {
        Ok(_) => Ok(Zval::new_string(full_path.to_string_lossy().to_string())),
        Err(_) => Ok(Zval::new_bool(false)),
    }
}

/// filesize($filename) - Get file size
pub fn builtin_filesize(args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError {
            message: "filesize() expects exactly 1 argument".to_string(),
            line: lineno,
            file: None,
        });
    }
    match std::fs::metadata(&args[0].to_string()) {
        Ok(meta) => Ok(Zval::new_long(meta.len() as i64)),
        Err(_) => Ok(Zval::new_bool(false)),
    }
}
