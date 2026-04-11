use axum::{
    body::Body,
    extract::{Query, State},
    http::{header, HeaderMap, Method, StatusCode, Uri},
    response::Response,
    routing::any,
    Router,
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::ext::Extension;
use crate::sapi::config::RphpConfig;
use crate::{execute_web_with_extensions, WebContext};

struct AppState {
    docroot: PathBuf,
    extensions: Vec<Arc<dyn Extension>>,
}

/// Build extensions must be called within a tokio runtime context
/// so that connection pools are bound to the correct I/O driver.
#[allow(unused_variables)]
pub async fn build_extensions_async(
    config: &RphpConfig,
    docroot: &PathBuf,
) -> Vec<Arc<dyn Extension>> {
    #[allow(unused_mut)]
    let mut extensions: Vec<Arc<dyn Extension>> = Vec::new();

    for (name, ext_config) in &config.extensions {
        if !ext_config.enabled {
            continue;
        }

        match name.as_str() {
            #[cfg(feature = "mysql")]
            "mysql" => {
                let url = ext_config.settings.get("url").cloned().unwrap_or_else(|| {
                    eprintln!("Error: mysql extension requires 'url' setting in rphp.toml");
                    std::process::exit(1);
                });
                let max_connections: u32 = ext_config
                    .settings
                    .get("max_connections")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(10);

                match crate::ext::mysql::MySqlExtension::new(&url, max_connections).await {
                    Ok(ext) => {
                        eprintln!("Extension loaded: mysql (pool max={})", max_connections);
                        extensions.push(Arc::new(ext));
                    }
                    Err(e) => {
                        eprintln!("Error: failed to connect to MySQL: {}", e);
                        std::process::exit(1);
                    }
                }
            }
            #[cfg(not(feature = "mysql"))]
            "mysql" => {
                eprintln!("Warning: mysql extension enabled in rphp.toml but binary was not compiled with --features mysql");
            }
            #[cfg(feature = "sqlite")]
            "sqlite" => {
                let path_str = ext_config
                    .settings
                    .get("path")
                    .cloned()
                    .unwrap_or_else(|| "rphp.db".to_string());
                let db_path = if std::path::Path::new(&path_str).is_absolute() {
                    path_str
                } else {
                    docroot.join(&path_str).to_string_lossy().to_string()
                };
                match crate::ext::sqlite::SqliteExtension::new(&db_path) {
                    Ok(ext) => {
                        eprintln!("Extension loaded: sqlite (db={})", db_path);
                        extensions.push(Arc::new(ext));
                    }
                    Err(e) => {
                        eprintln!("Error: failed to open SQLite '{}': {}", db_path, e);
                        std::process::exit(1);
                    }
                }
            }
            #[cfg(not(feature = "sqlite"))]
            "sqlite" => {
                eprintln!("Warning: sqlite extension enabled in rphp.toml but binary was not compiled with --features sqlite");
            }
            _ => {
                eprintln!("Warning: unknown extension '{}' in rphp.toml", name);
            }
        }
    }

    extensions
}

pub fn start_server(host: &str, port: u16, docroot: &str, config: RphpConfig) {
    let rt = tokio::runtime::Runtime::new().expect("Failed to create tokio runtime");
    rt.block_on(async {
        let docroot = PathBuf::from(docroot).canonicalize().unwrap_or_else(|_| {
            eprintln!("Error: document root '{}' does not exist", docroot);
            std::process::exit(1);
        });

        // Build extensions inside the server runtime so connection pools
        // are bound to this runtime's I/O driver.
        let extensions = build_extensions_async(&config, &docroot).await;

        let state = Arc::new(AppState {
            docroot: docroot.clone(),
            extensions,
        });

        let app = Router::new()
            .fallback(any(handle_request))
            .with_state(state);

        let addr = format!("{}:{}", host, port);
        eprintln!("RPHP Development Server v{}", env!("CARGO_PKG_VERSION"));
        eprintln!("Listening on http://{}", addr);
        eprintln!("Document root: {}", docroot.display());
        eprintln!("Press Ctrl+C to stop");

        let listener = tokio::net::TcpListener::bind(&addr)
            .await
            .unwrap_or_else(|e| {
                eprintln!("Error: failed to bind to {}: {}", addr, e);
                std::process::exit(1);
            });
        axum::serve(listener, app).await.unwrap();
    });
}

async fn handle_request(
    State(state): State<Arc<AppState>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    Query(query_params): Query<HashMap<String, String>>,
    body: Body,
) -> Response {
    let path = uri.path();

    // Determine file path from URI
    let mut file_path = state.docroot.join(path.trim_start_matches('/'));

    // Directory index: try index.php then index.html
    if file_path.is_dir() {
        let index_php = file_path.join("index.php");
        let index_html = file_path.join("index.html");
        if index_php.exists() {
            file_path = index_php;
        } else if index_html.exists() {
            file_path = index_html;
        } else {
            return not_found();
        }
    }

    // Security: prevent path traversal
    let canonical = match file_path.canonicalize() {
        Ok(p) => p,
        Err(_) => return not_found(),
    };
    if !canonical.starts_with(&state.docroot) {
        return not_found();
    }

    if !canonical.exists() {
        return not_found();
    }

    let extension = canonical.extension().and_then(|e| e.to_str()).unwrap_or("");

    let start = std::time::Instant::now();

    let extensions = state.extensions.clone();
    let response = if extension == "php" {
        handle_php(
            &canonical,
            &method,
            &headers,
            query_params,
            body,
            extensions,
        )
        .await
    } else {
        serve_static(&canonical).await
    };

    let elapsed = start.elapsed();
    let status = if let Ok(ref r) = response {
        r.status().as_u16()
    } else {
        500
    };
    eprintln!(
        "[{}] {} {} {} {}ms",
        chrono_now(),
        method,
        path,
        status,
        elapsed.as_millis()
    );

    response.unwrap_or_else(|_| internal_error())
}

async fn handle_php(
    file_path: &PathBuf,
    method: &Method,
    headers: &HeaderMap,
    query_params: HashMap<String, String>,
    body: Body,
    extensions: Vec<Arc<dyn Extension>>,
) -> Result<Response, ()> {
    let source = std::fs::read_to_string(file_path).map_err(|_| ())?;
    let file_path_str = file_path.to_string_lossy().to_string();

    // Parse POST body (application/x-www-form-urlencoded)
    let post_params = if method == Method::POST {
        let body_bytes = axum::body::to_bytes(body, 1024 * 1024 * 10)
            .await
            .unwrap_or_default();
        let body_str = String::from_utf8_lossy(&body_bytes);
        let content_type = headers
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if content_type.contains("application/x-www-form-urlencoded") {
            url_decode_params(&body_str)
        } else {
            HashMap::new()
        }
    } else {
        HashMap::new()
    };

    // Build $_SERVER
    let mut server = HashMap::new();
    server.insert("REQUEST_METHOD".to_string(), method.to_string());
    server.insert(
        "REQUEST_URI".to_string(),
        file_path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string(),
    );
    server.insert("SCRIPT_FILENAME".to_string(), file_path_str.clone());
    server.insert(
        "SERVER_SOFTWARE".to_string(),
        format!("RPHP/{}", env!("CARGO_PKG_VERSION")),
    );
    if let Some(host_val) = headers.get(header::HOST).and_then(|v| v.to_str().ok()) {
        server.insert("HTTP_HOST".to_string(), host_val.to_string());
    }
    if let Some(ua) = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
    {
        server.insert("HTTP_USER_AGENT".to_string(), ua.to_string());
    }

    // Parse cookies from Cookie header
    let cookies = headers
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .map(parse_cookies)
        .unwrap_or_default();

    let ctx = WebContext {
        get: query_params,
        post: post_params,
        server,
        cookies,
    };

    // Execute PHP in a blocking thread (VM is synchronous)
    let result = tokio::task::spawn_blocking(move || {
        execute_web_with_extensions(&source, &file_path_str, ctx, extensions)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|_| ())?;

    match result {
        Ok(web_response) => {
            let mut builder = Response::builder().status(web_response.status_code);

            // Set default Content-Type if not specified by script
            let has_content_type = web_response
                .headers
                .iter()
                .any(|(k, _)| k.eq_ignore_ascii_case("Content-Type"));
            if !has_content_type {
                builder = builder.header("Content-Type", "text/html; charset=UTF-8");
            }

            for (name, value) in &web_response.headers {
                builder = builder.header(name.as_str(), value.as_str());
            }

            Ok(builder
                .body(Body::from(web_response.body))
                .unwrap_or_else(|_| internal_error()))
        }
        Err(e) => {
            let error_body = format!(
                "<html><body><h1>500 Internal Server Error</h1><pre>{}</pre></body></html>",
                e
            );
            Ok(Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .header("Content-Type", "text/html; charset=UTF-8")
                .body(Body::from(error_body))
                .unwrap())
        }
    }
}

async fn serve_static(file_path: &PathBuf) -> Result<Response, ()> {
    let content = std::fs::read(file_path).map_err(|_| ())?;
    let content_type = guess_content_type(file_path);

    Ok(Response::builder()
        .status(StatusCode::OK)
        .header("Content-Type", content_type)
        .body(Body::from(content))
        .unwrap())
}

fn not_found() -> Response {
    Response::builder()
        .status(StatusCode::NOT_FOUND)
        .header("Content-Type", "text/html; charset=UTF-8")
        .body(Body::from(
            "<html><body><h1>404 Not Found</h1></body></html>",
        ))
        .unwrap()
}

fn internal_error() -> Response {
    Response::builder()
        .status(StatusCode::INTERNAL_SERVER_ERROR)
        .header("Content-Type", "text/html; charset=UTF-8")
        .body(Body::from(
            "<html><body><h1>500 Internal Server Error</h1></body></html>",
        ))
        .unwrap()
}

fn guess_content_type(path: &PathBuf) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" | "htm" => "text/html; charset=UTF-8",
        "css" => "text/css",
        "js" => "application/javascript",
        "json" => "application/json",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "txt" => "text/plain; charset=UTF-8",
        "xml" => "application/xml",
        "pdf" => "application/pdf",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

fn url_decode_params(input: &str) -> HashMap<String, String> {
    let mut params = HashMap::new();
    for pair in input.split('&') {
        if let Some((key, value)) = pair.split_once('=') {
            let key = url_decode(key);
            let value = url_decode(value);
            params.insert(key, value);
        }
    }
    params
}

fn url_decode(input: &str) -> String {
    let input = input.replace('+', " ");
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
    String::from_utf8(bytes).unwrap_or_default()
}

fn parse_cookies(cookie_header: &str) -> HashMap<String, String> {
    let mut cookies = HashMap::new();
    for part in cookie_header.split(';') {
        let part = part.trim();
        if let Some((name, value)) = part.split_once('=') {
            cookies.insert(name.trim().to_string(), value.trim().to_string());
        }
    }
    cookies
}

fn chrono_now() -> String {
    // Simple timestamp without external chrono dependency
    use std::time::SystemTime;
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs();
    // Simple UTC timestamp formatting
    let hours = (secs % 86400) / 3600;
    let minutes = (secs % 3600) / 60;
    let seconds = secs % 60;
    format!("{:02}:{:02}:{:02}", hours, minutes, seconds)
}
