use crate::error::RuntimeError;
use crate::zend::types::Zval;

mod arrays;
mod strings;
mod math;
mod json;
mod regex;
mod files;
mod types;

pub use arrays::*;
pub use strings::*;
pub use math::*;
pub use json::*;
pub use regex::*;
pub use files::*;
pub use types::*;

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
        "array_slice" => Ok(Some(builtin_array_slice(args, lineno)?)),
        "array_unique" => Ok(Some(builtin_array_unique(args, lineno)?)),
        "array_search" => Ok(Some(builtin_array_search(args, lineno)?)),
        "array_key_exists" => Ok(Some(builtin_array_key_exists(args, lineno)?)),
        "array_column" => Ok(Some(builtin_array_column(args, lineno)?)),
        "array_combine" => Ok(Some(builtin_array_combine(args, lineno)?)),
        "array_flip" => Ok(Some(builtin_array_flip(args, lineno)?)),
        "array_chunk" => Ok(Some(builtin_array_chunk(args, lineno)?)),
        "array_pad" => Ok(Some(builtin_array_pad(args, lineno)?)),
        "array_fill" => Ok(Some(builtin_array_fill(args, lineno)?)),
        "range" => Ok(Some(builtin_range(args, lineno)?)),
        "array_diff" => Ok(Some(builtin_array_diff(args, lineno)?)),
        "array_intersect" => Ok(Some(builtin_array_intersect(args, lineno)?)),
        "sort" => Ok(Some(builtin_sort(args, lineno)?)),
        "rsort" => Ok(Some(builtin_rsort(args, lineno)?)),
        "ksort" => Ok(Some(builtin_ksort(args, lineno)?)),
        "array_splice" => Ok(Some(builtin_array_splice(args, lineno)?)),

        // String functions
        "strlen" => Ok(Some(builtin_strlen(args, lineno)?)),
        "substr" => Ok(Some(builtin_substr(args, lineno)?)),
        "str_replace" => Ok(Some(builtin_str_replace(args, lineno)?)),
        "strtoupper" => Ok(Some(builtin_strtoupper(args, lineno)?)),
        "strtolower" => Ok(Some(builtin_strtolower(args, lineno)?)),
        "trim" => Ok(Some(builtin_trim(args, lineno)?)),
        "implode" | "join" => Ok(Some(builtin_implode(args, lineno)?)),
        "strpos" => Ok(Some(builtin_strpos(args, lineno)?)),
        "htmlspecialchars" => Ok(Some(builtin_htmlspecialchars(args, lineno)?)),
        "md5" => Ok(Some(builtin_md5(args, lineno)?)),
        "sprintf" => Ok(Some(builtin_sprintf(args, lineno)?)),
        "str_contains" => Ok(Some(builtin_str_contains(args, lineno)?)),
        "str_starts_with" => Ok(Some(builtin_str_starts_with(args, lineno)?)),
        "str_ends_with" => Ok(Some(builtin_str_ends_with(args, lineno)?)),
        "str_repeat" => Ok(Some(builtin_str_repeat(args, lineno)?)),
        "str_pad" => Ok(Some(builtin_str_pad(args, lineno)?)),
        "str_split" => Ok(Some(builtin_str_split(args, lineno)?)),
        "ucfirst" => Ok(Some(builtin_ucfirst(args, lineno)?)),
        "lcfirst" => Ok(Some(builtin_lcfirst(args, lineno)?)),
        "ltrim" => Ok(Some(builtin_ltrim(args, lineno)?)),
        "rtrim" | "chop" => Ok(Some(builtin_rtrim(args, lineno)?)),
        "nl2br" => Ok(Some(builtin_nl2br(args, lineno)?)),
        "number_format" => Ok(Some(builtin_number_format(args, lineno)?)),
        "substr_count" => Ok(Some(builtin_substr_count(args, lineno)?)),
        "str_word_count" => Ok(Some(builtin_str_word_count(args, lineno)?)),
        "chunk_split" => Ok(Some(builtin_chunk_split(args, lineno)?)),
        "wordwrap" => Ok(Some(builtin_wordwrap(args, lineno)?)),
        "ord" => Ok(Some(builtin_ord(args, lineno)?)),
        "chr" => Ok(Some(builtin_chr(args, lineno)?)),
        "crc32" => Ok(Some(builtin_crc32(args, lineno)?)),
        "sha1" => Ok(Some(builtin_sha1(args, lineno)?)),
        "base64_encode" => Ok(Some(builtin_base64_encode(args, lineno)?)),
        "base64_decode" => Ok(Some(builtin_base64_decode(args, lineno)?)),
        "urlencode" => Ok(Some(builtin_urlencode(args, lineno)?)),
        "urldecode" => Ok(Some(builtin_urldecode(args, lineno)?)),

        // Math functions
        "abs" => Ok(Some(builtin_abs(args, lineno)?)),
        "max" => Ok(Some(builtin_max(args, lineno)?)),
        "min" => Ok(Some(builtin_min(args, lineno)?)),
        "pow" => Ok(Some(builtin_pow(args, lineno)?)),
        "time" => Ok(Some(builtin_time(args, lineno)?)),
        "intval" => Ok(Some(builtin_intval(args, lineno)?)),
        "rand" => Ok(Some(builtin_rand(args, lineno)?)),
        "date" => Ok(Some(builtin_date(args, lineno)?)),

        // JSON functions
        "json_encode" => Ok(Some(builtin_json_encode(args, lineno)?)),
        "json_decode" => Ok(Some(builtin_json_decode(args, lineno)?)),

        // Regex functions
        "preg_match" => Ok(Some(builtin_preg_match(args, lineno)?)),
        "preg_match_all" => Ok(Some(builtin_preg_match_all(args, lineno)?)),
        "preg_replace" => Ok(Some(builtin_preg_replace(args, lineno)?)),
        "preg_split" => Ok(Some(builtin_preg_split(args, lineno)?)),

        // File functions
        "file_get_contents" => Ok(Some(builtin_file_get_contents(args, lineno)?)),
        "file_put_contents" => Ok(Some(builtin_file_put_contents(args, lineno)?)),
        "file_exists" => Ok(Some(builtin_file_exists(args, lineno)?)),
        "is_file" => Ok(Some(builtin_is_file(args, lineno)?)),
        "is_dir" => Ok(Some(builtin_is_dir(args, lineno)?)),
        "mkdir" => Ok(Some(builtin_mkdir(args, lineno)?)),
        "rmdir" => Ok(Some(builtin_rmdir(args, lineno)?)),
        "unlink" => Ok(Some(builtin_unlink(args, lineno)?)),
        "rename" => Ok(Some(builtin_rename(args, lineno)?)),
        "copy" => Ok(Some(builtin_copy(args, lineno)?)),
        "realpath" => Ok(Some(builtin_realpath(args, lineno)?)),
        "basename" => Ok(Some(builtin_basename(args, lineno)?)),
        "dirname" => Ok(Some(builtin_dirname(args, lineno)?)),
        "pathinfo" => Ok(Some(builtin_pathinfo(args, lineno)?)),
        "glob" => Ok(Some(builtin_glob(args, lineno)?)),
        "file" => Ok(Some(builtin_file(args, lineno)?)),
        "tempnam" => Ok(Some(builtin_tempnam(args, lineno)?)),
        "filesize" => Ok(Some(builtin_filesize(args, lineno)?)),

        // Type & misc functions
        "var_dump" => Ok(Some(builtin_var_dump(args, lineno)?)),
        "print_r" => Ok(Some(builtin_print_r(args, lineno)?)),
        "var_export" => Ok(Some(builtin_var_export(args, lineno)?)),
        "gettype" => Ok(Some(builtin_gettype(args, lineno)?)),
        "is_array" => Ok(Some(builtin_is_array(args, lineno)?)),
        "is_string" => Ok(Some(builtin_is_string(args, lineno)?)),
        "is_int" | "is_integer" | "is_long" => Ok(Some(builtin_is_int(args, lineno)?)),
        "is_float" | "is_double" => Ok(Some(builtin_is_float(args, lineno)?)),
        "is_bool" => Ok(Some(builtin_is_bool(args, lineno)?)),
        "is_null" => Ok(Some(builtin_is_null(args, lineno)?)),
        "is_numeric" => Ok(Some(builtin_is_numeric(args, lineno)?)),
        "is_object" => Ok(Some(builtin_is_object(args, lineno)?)),
        "strval" => Ok(Some(builtin_strval(args, lineno)?)),
        "floatval" | "doubleval" => Ok(Some(builtin_floatval(args, lineno)?)),
        "boolval" => Ok(Some(builtin_boolval(args, lineno)?)),
        "floor" => Ok(Some(builtin_floor(args, lineno)?)),
        "ceil" => Ok(Some(builtin_ceil(args, lineno)?)),
        "round" => Ok(Some(builtin_round(args, lineno)?)),
        "sqrt" => Ok(Some(builtin_sqrt(args, lineno)?)),
        "microtime" => Ok(Some(builtin_microtime(args, lineno)?)),
        "str_getcsv" => Ok(Some(builtin_str_getcsv(args, lineno)?)),
        "array_count_values" => Ok(Some(builtin_array_count_values(args, lineno)?)),

        _ => Ok(None), // Not a builtin function or requires callback support
    }
}

