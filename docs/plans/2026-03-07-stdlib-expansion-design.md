# RPHP Standard Library Expansion Design

## Overview

Expand RPHP's built-in function library from 29 to ~113 functions across 6 domains.
Goal: bring the standard library to a level where most common PHP scripts work without modification.

## Current State

29 built-in functions: 10 array, 11 string, 8 math/date.

## Implementation Batches

### Batch 1: Array Operations (19 functions)

No external dependencies. Sort functions require VM-level special handling (write back to symbol table) since RPHP has no reference (`&$var`) support.

| Function | Signature | Notes |
|----------|-----------|-------|
| `sort` | `sort(&$arr): bool` | VM special: in-place, reindex |
| `rsort` | `rsort(&$arr): bool` | VM special: reverse sort |
| `ksort` | `ksort(&$arr): bool` | VM special: sort by keys |
| `usort` | `usort(&$arr, $callback): bool` | VM special: custom comparator |
| `array_slice` | `array_slice($arr, $offset, $length?): array` | |
| `array_splice` | `array_splice(&$arr, $offset, $length?, $replacement?): array` | VM special |
| `array_unique` | `array_unique($arr): array` | |
| `array_search` | `array_search($needle, $arr): mixed` | Returns key or false |
| `array_key_exists` | `array_key_exists($key, $arr): bool` | |
| `array_column` | `array_column($arr, $column_key, $index_key?): array` | |
| `array_combine` | `array_combine($keys, $values): array` | |
| `array_flip` | `array_flip($arr): array` | |
| `array_chunk` | `array_chunk($arr, $size, $preserve_keys?): array` | |
| `array_pad` | `array_pad($arr, $size, $value): array` | |
| `array_fill` | `array_fill($start, $num, $value): array` | |
| `range` | `range($start, $end, $step?): array` | Numeric and char |
| `compact` | `compact(...$varnames): array` | VM special: reads symbol table |
| `array_diff` | `array_diff($arr1, $arr2): array` | Value difference |
| `array_intersect` | `array_intersect($arr1, $arr2): array` | Value intersection |

**VM special handling:** `sort`, `rsort`, `ksort`, `usort`, `array_splice`, `compact` need direct access to the symbol table. Implementation approach:
- Detect these function names in `DoFcall` handler
- Resolve the variable name from the `SendVal` operand
- Operate directly on the Zval in the symbol table
- Similar to how `unset` is handled as a language construct

### Batch 2: JSON (2 functions)

**Dependency:** `serde_json` crate (add to Cargo.toml).

| Function | Signature | Notes |
|----------|-----------|-------|
| `json_encode` | `json_encode($value): string\|false` | Recursive Zval -> JSON |
| `json_decode` | `json_decode($json, $assoc?): mixed` | JSON -> Zval; `$assoc=true` returns arrays |

**Implementation details:**
- `json_encode`: Walk Zval tree, map to serde_json::Value, serialize
  - Null -> null, Bool -> bool, Long -> number, Double -> number, String -> string
  - Array (sequential) -> JSON array, Array (assoc) -> JSON object
  - Object -> JSON object (from properties)
- `json_decode`: Parse with serde_json, walk JSON tree, construct Zval
  - `$assoc=true` (default recommended): objects become ZendArray
  - `$assoc=false`: objects become ZendObject (class "stdClass")

### Batch 3: String Functions (22 functions)

No external dependencies. Pure Rust string operations.

| Function | Signature | Notes |
|----------|-----------|-------|
| `str_contains` | `str_contains($haystack, $needle): bool` | PHP 8.0 |
| `str_starts_with` | `str_starts_with($haystack, $prefix): bool` | PHP 8.0 |
| `str_ends_with` | `str_ends_with($haystack, $suffix): bool` | PHP 8.0 |
| `str_repeat` | `str_repeat($str, $times): string` | |
| `str_pad` | `str_pad($str, $len, $pad?, $type?): string` | STR_PAD_RIGHT/LEFT/BOTH |
| `str_split` | `str_split($str, $length?): array` | |
| `ucfirst` | `ucfirst($str): string` | |
| `lcfirst` | `lcfirst($str): string` | |
| `ltrim` | `ltrim($str, $chars?): string` | |
| `rtrim` | `rtrim($str, $chars?): string` | |
| `nl2br` | `nl2br($str): string` | `\n` -> `<br />\n` |
| `number_format` | `number_format($num, $dec?, $dec_point?, $thousands?): string` | |
| `substr_count` | `substr_count($haystack, $needle): int` | |
| `str_word_count` | `str_word_count($str): int` | |
| `chunk_split` | `chunk_split($str, $chunklen?, $end?): string` | |
| `wordwrap` | `wordwrap($str, $width?, $break?, $cut?): string` | |
| `ord` | `ord($char): int` | |
| `chr` | `chr($code): string` | |
| `crc32` | `crc32($str): int` | |
| `sha1` | `sha1($str): string` | |
| `base64_encode` | `base64_encode($str): string` | |
| `base64_decode` | `base64_decode($str): string\|false` | |
| `urlencode` | `urlencode($str): string` | |
| `urldecode` | `urldecode($str): string` | |

### Batch 4: Regular Expressions (4 functions)

**Dependency:** `regex` crate (add to Cargo.toml).

| Function | Signature | Notes |
|----------|-----------|-------|
| `preg_match` | `preg_match($pattern, $subject, &$matches?): int\|false` | VM special for &$matches |
| `preg_match_all` | `preg_match_all($pattern, $subject, &$matches?): int\|false` | VM special for &$matches |
| `preg_replace` | `preg_replace($pattern, $replacement, $subject): string` | |
| `preg_split` | `preg_split($pattern, $subject, $limit?): array` | |

**PHP PCRE pattern parsing:**
PHP patterns use `/pattern/flags` delimiter syntax. Implementation:
1. Strip leading `/` and find last `/` to separate pattern from flags
2. Parse flags: `i` (case-insensitive), `m` (multiline), `s` (dotall), `x` (extended), `u` (unicode)
3. Build `regex::RegexBuilder` with corresponding settings
4. Rust's `regex` crate uses a different syntax from PCRE — need a translation layer for common constructs:
   - `\d`, `\w`, `\s` work as-is
   - Named groups: `(?P<name>...)` works in both
   - Backreferences `\1` not supported by regex crate (use `regex` crate's `$1` in replacements)

**VM special handling for `&$matches`:**
- `preg_match`: If 3rd argument provided, write match results array to that variable in symbol table
- `preg_match_all`: Same but with all matches

### Batch 5: File Operations (17 functions)

No external dependencies. Uses `std::fs` and `std::path`.

| Function | Signature | Notes |
|----------|-----------|-------|
| `file_get_contents` | `file_get_contents($path): string\|false` | |
| `file_put_contents` | `file_put_contents($path, $data): int\|false` | Returns bytes written |
| `file_exists` | `file_exists($path): bool` | |
| `is_file` | `is_file($path): bool` | |
| `is_dir` | `is_dir($path): bool` | |
| `mkdir` | `mkdir($path, $mode?, $recursive?): bool` | |
| `rmdir` | `rmdir($path): bool` | |
| `unlink` | `unlink($path): bool` | |
| `rename` | `rename($old, $new): bool` | |
| `copy` | `copy($source, $dest): bool` | |
| `realpath` | `realpath($path): string\|false` | |
| `dirname` | `dirname($path): string` | |
| `basename` | `basename($path, $suffix?): string` | |
| `pathinfo` | `pathinfo($path): array` | dirname, basename, extension, filename |
| `glob` | `glob($pattern): array\|false` | Uses `glob` crate or manual impl |
| `filesize` | `filesize($path): int\|false` | |
| `filemtime` | `filemtime($path): int\|false` | Unix timestamp |

**Security consideration:** File paths should be validated (no null bytes, optionally restrict to certain directories in web mode).

### Batch 6: Type & Miscellaneous (20 functions)

No external dependencies.

| Function | Signature | Notes |
|----------|-----------|-------|
| `var_dump` | `var_dump($value): void` | Print type + value recursively |
| `print_r` | `print_r($value, $return?): string\|void` | Readable output |
| `gettype` | `gettype($value): string` | "integer", "double", "string", etc. |
| `is_array` | `is_array($v): bool` | |
| `is_string` | `is_string($v): bool` | |
| `is_int` | `is_int($v): bool` | Alias: `is_integer`, `is_long` |
| `is_float` | `is_float($v): bool` | Alias: `is_double` |
| `is_bool` | `is_bool($v): bool` | |
| `is_null` | `is_null($v): bool` | |
| `is_numeric` | `is_numeric($v): bool` | Checks string numeric too |
| `is_object` | `is_object($v): bool` | |
| `settype` | `settype(&$var, $type): bool` | VM special |
| `strval` | `strval($v): string` | |
| `floatval` | `floatval($v): float` | Alias: `doubleval` |
| `array_walk` | `array_walk(&$arr, $callback): bool` | VM special + callback |
| `extract` | `extract($arr): int` | VM special: writes to symbol table |
| `die` / `exit` | `die($msg?): void` | Terminate execution |
| `sleep` | `sleep($seconds): int` | `std::thread::sleep` |
| `microtime` | `microtime($as_float?): string\|float` | |

## Technical Approach

### File Organization

New builtin modules under `src/zend/vm/builtins/`:
- `arrays.rs` — Extend existing (Batch 1)
- `strings.rs` — Extend existing (Batch 3)
- `math.rs` — Extend existing (minor additions)
- `json.rs` — New file (Batch 2)
- `regex.rs` — New file (Batch 4)
- `files.rs` — New file (Batch 5)
- `types.rs` — New file (Batch 6)

### VM Special Handling Pattern

For functions that need to modify arguments by reference (`sort`, `preg_match`, `settype`, etc.):

```
// In vm.rs DoFcall handler, before normal dispatch:
// 1. Detect function name is a "mutating builtin"
// 2. Resolve first argument's variable name from the SendVal operand
// 3. Call the builtin with mutable access to the symbol table entry
// 4. The builtin modifies the Zval in-place
```

This avoids implementing full reference semantics while supporting the most common use cases.

### Dependencies

Add to `Cargo.toml`:
```toml
serde_json = "1"     # Batch 2: JSON
regex = "1"           # Batch 4: Regular expressions
```

### Testing Strategy

Each batch gets a dedicated test file in `tests/fixtures/`:
- `97_array_functions.php` — Batch 1
- `98_json_functions.php` — Batch 2
- `99_string_functions2.php` — Batch 3
- `100_regex_functions.php` — Batch 4
- `101_file_functions.php` — Batch 5
- `102_type_functions.php` — Batch 6

Each test exercises all new functions with expected output, registered in `tests/test_config.txt`.

## Implementation Order

Batch 1 (arrays) → Batch 2 (JSON) → Batch 3 (strings) → Batch 4 (regex) → Batch 5 (files) → Batch 6 (types/misc)

Estimated total: ~84 new functions, bringing RPHP from 29 to ~113 built-in functions.
