# RPHP Embedded Web Server Design

## Overview

Add an embedded HTTP server to RPHP, enabling it to serve PHP scripts over HTTP while retaining full CLI interpreter functionality. Single binary, two modes:

```bash
rphp script.php              # CLI mode (existing)
rphp serve --port 8080       # Web server mode (new)
```

## Architecture

```
HTTP Request
    |
    v
+----------------+
|  axum server   |  (async, tokio runtime)
|  route dispatch|
+-------+--------+
        | spawn_blocking
        v
+----------------+
|  RequestContext |  build $_GET, $_POST, $_SERVER, $_COOKIE, headers
+-------+--------+
        |
        v
+----------------+
|  RPHP VM       |  new instance per request, inject superglobals
|  execute()     |  script output -> ResponseBuffer
+-------+--------+
        |
        v
+----------------+
| ResponseBuffer |  body + status code + headers
+-------+--------+
        |
        v
HTTP Response
```

Key decisions:
- **axum** for HTTP handling (async, Rust community standard)
- **spawn_blocking** bridges async axum to synchronous VM
- Per-request VM isolation (no shared state between requests)
- Existing CLI path untouched

## Milestones

### M1: HTTP Server + Basic Web Support

**Goal**: Serve PHP scripts over HTTP with GET/POST parameters and custom headers.

**New dependencies**:
- `axum` - HTTP framework
- `tokio` - async runtime
- `clap` - CLI argument parsing

**New modules**:
```
src/
  main.rs              # clap dispatch: CLI / serve
  sapi/
    cli.rs             # existing CLI logic extracted here
    server.rs          # axum server + routing
  zend/
    vm/
      vm.rs            # output buffering + superglobal injection
      builtins/
        web.rs         # header(), http_response_code()
```

**VM changes**:
1. Output buffering - `echo` collects to buffer in web mode, prints to stdout in CLI mode
2. Superglobal injection - `$_GET`, `$_POST`, `$_SERVER` as ZendArray before script execution
3. New API: `execute_web(script, ctx) -> Result<WebResponse, RuntimeError>`

**Request lifecycle**:
1. axum matches URL path to docroot file
2. Build RequestContext from HTTP request
3. spawn_blocking: new VM, inject superglobals, execute script
4. Collect output buffer + headers + status code into HTTP response

**Routing rules**:
- `.php` files -> VM execution
- Other files (.html, .css, .js, .png) -> static file serving
- Directory requests -> try `index.php`, then `index.html`
- Not found -> 404 error page

**Validation**:
```php
<?php
$name = $_GET["name"] ?? "World";
header("X-Powered-By: RPHP");
echo "<h1>Hello $name!</h1>";
echo "<p>Method: {$_SERVER["REQUEST_METHOD"]}</p>";
```
```bash
curl "http://localhost:8080/index.php?name=RPHP"
```

### M2: JSON + Cookie + File Operations

**Goal**: Support JSON APIs, cookie management, and basic file I/O.

**New dependency**:
- `serde_json` - JSON parsing/serialization

**JSON**:
- `json_encode($value)` - Zval to JSON string (recursive arrays/objects)
- `json_decode($string)` - JSON string to Zval via serde_json

**Cookies**:
- `$_COOKIE` - parsed from request `Cookie` header
- `setcookie($name, $value, $expire, $path)` - appends `Set-Cookie` response header

**File operations**:
- `file_get_contents($path)` - read file to string
- `file_put_contents($path, $data)` - write string to file
- `file_exists($path)` - check file existence

All implemented with Rust `std::fs`, no fopen/fclose stream API needed.

**Validation**:
```php
<?php
header("Content-Type: application/json");
setcookie("visited", "true", time() + 3600);
$data = ["status" => "ok", "visitors" => (int)$_COOKIE["count"] ?? 0];
echo json_encode($data);
```

### M3: Session + File Upload

**Goal**: Support server-side sessions and file uploads for complete web applications.

**New dependency**:
- `uuid` - session ID generation

**Sessions**:
- `session_start()` - load existing session by `PHPSESSID` cookie or create new
- `$_SESSION` - read/write session data as superglobal array
- Storage: file-based, one file per session in `/tmp/rphp_sessions/`, JSON serialized
- Auto-save `$_SESSION` to file at request end
- `session_destroy()` - delete session file

**File uploads**:
- Parse `multipart/form-data` request body (axum `Multipart` extractor)
- `$_FILES` superglobal injection:
  - `$_FILES["field"]["name"]` - original filename
  - `$_FILES["field"]["tmp_name"]` - temporary file path
  - `$_FILES["field"]["size"]` - file size
  - `$_FILES["field"]["type"]` - MIME type
- Temp files stored in temporary directory, cleaned up after request
- `move_uploaded_file($tmp, $dest)` - move temp file to destination

**Validation**:
```php
<?php
session_start();
if ($_SERVER["REQUEST_METHOD"] === "POST") {
    move_uploaded_file($_FILES["avatar"]["tmp_name"], "./uploads/avatar.png");
    $_SESSION["avatar"] = "avatar.png";
}
echo "Current avatar: " . ($_SESSION["avatar"] ?? "none");
```

## VM Modifications

### Output Buffering

```rust
pub struct ZendVM {
    // New fields
    output_buffer: Option<Vec<u8>>,  // None = CLI mode (direct stdout)
    response_headers: Vec<(String, String)>,
    response_code: u16,
}
```

Echo behavior:
```rust
match &mut self.output_buffer {
    Some(buf) => buf.extend_from_slice(text.as_bytes()),
    None => print!("{}", text),  // CLI mode, unchanged
}
```

### Superglobal Injection

```rust
pub struct WebContext {
    pub get: HashMap<String, String>,
    pub post: HashMap<String, String>,
    pub server: HashMap<String, String>,
    pub cookies: HashMap<String, String>,
    pub files: Vec<UploadedFile>,      // M3
    pub session: Option<Session>,       // M3
}
```

VM method: `pub fn with_web_context(mut self, ctx: WebContext) -> Self`

Converts WebContext fields to ZendArray values in global symbol table before script execution.

### Public API

New function for web mode:
```rust
pub fn execute_web(script: &str, ctx: WebContext) -> Result<WebResponse, RuntimeError>
```

Existing `execute_script()` unchanged for CLI compatibility.

## CLI Interface

```bash
# CLI mode (default, backward compatible)
rphp script.php
rphp run script.php

# Web server mode
rphp serve [options]
  --port <PORT>        Listen port, default 8080
  --host <HOST>        Listen address, default 127.0.0.1
  --docroot <DIR>      Document root, default current directory
```

Startup output:
```
RPHP Development Server v0.1.0
Listening on http://127.0.0.1:8080
Document root: /Users/xxx/www
Press Ctrl+C to stop
```

Request log format:
```
[2026-03-04 15:30:00] GET /index.php 200 12ms
[2026-03-04 15:30:01] GET /style.css 200 1ms
```
