// SQLite extension — provides db_query, db_execute, db_last_insert_id, db_row_count

use rusqlite::{Connection, OpenFlags, Row, Statement, ToSql};
use std::cell::RefCell;
use std::sync::Mutex;

use crate::error::RuntimeError;
use crate::ext::Extension;
use crate::zend::types::{ArrayKey, ZendArray, Zval, ZvalType, ZvalValue};
use std::rc::Rc;

pub struct SqliteExtension {
    conn: Mutex<Connection>,
}

// Per-request thread-local state (Extension is shared via Arc across threads)
thread_local! {
    static LAST_INSERT_ID: RefCell<i64> = const { RefCell::new(0) };
    static ROW_COUNT: RefCell<u64> = const { RefCell::new(0) };
}

impl SqliteExtension {
    pub fn new(path: &str) -> Result<Self, rusqlite::Error> {
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE,
        )?;
        // Enable WAL mode for better concurrent read performance
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;

        // Auto-create tables if they don't exist
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS users (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                username TEXT NOT NULL UNIQUE,
                password_hash TEXT NOT NULL,
                created_at DATETIME DEFAULT CURRENT_TIMESTAMP
            );
            CREATE TABLE IF NOT EXISTS sessions (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                user_id INTEGER NOT NULL,
                token TEXT NOT NULL UNIQUE,
                expires_at INTEGER NOT NULL,
                FOREIGN KEY (user_id) REFERENCES users(id)
            );
            CREATE TABLE IF NOT EXISTS posts (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                user_id INTEGER NOT NULL,
                title TEXT NOT NULL,
                content TEXT NOT NULL,
                created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
                FOREIGN KEY (user_id) REFERENCES users(id)
            );",
        )?;

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }
}

impl Extension for SqliteExtension {
    fn name(&self) -> &str {
        "sqlite"
    }

    fn functions(&self) -> Vec<&str> {
        vec![
            "db_query",
            "db_execute",
            "db_last_insert_id",
            "db_row_count",
        ]
    }

    fn call(
        &self,
        func_name: &str,
        args: Vec<Zval>,
        lineno: u32,
        _handle: &tokio::runtime::Handle,
    ) -> Result<Zval, RuntimeError> {
        match func_name {
            "db_query" => self.db_query(args, lineno),
            "db_execute" => self.db_execute(args, lineno),
            "db_last_insert_id" => self.db_last_insert_id(lineno),
            "db_row_count" => self.db_row_count(lineno),
            _ => Err(RuntimeError::new(
                format!("sqlite: unknown function '{}'", func_name),
                lineno,
            )),
        }
    }
}

impl SqliteExtension {
    /// db_query($sql, $params = []) → array of associative arrays
    fn db_query(
        &self,
        args: Vec<Zval>,
        lineno: u32,
    ) -> Result<Zval, RuntimeError> {
        if args.is_empty() || args.len() > 2 {
            return Err(RuntimeError::new(
                "db_query() expects 1-2 parameters: (string $sql, array $params = [])".to_string(),
                lineno,
            ));
        }

        let sql = zval_to_string(&args[0], lineno, "db_query", 1)?;
        let params = if args.len() > 1 {
            zval_to_param_vec(&args[1], lineno, "db_query")?
        } else {
            vec![]
        };

        let conn = self.conn.lock().map_err(|e| {
            RuntimeError::new(format!("db_query() lock error: {}", e), lineno)
        })?;

        let mut stmt = conn.prepare(&sql).map_err(|e| {
            RuntimeError::new(format!("db_query() error: {}", e), lineno)
        })?;

        let column_names: Vec<String> = stmt
            .column_names()
            .iter()
            .map(|s| s.to_string())
            .collect();

        let result = query_rows(&mut stmt, &column_names, &params, lineno)?;

        Ok(Zval {
            value: ZvalValue::Array(Rc::new(RefCell::new(result))),
            type_info: ZvalType::Array,
            refcount: 1,
            is_ref: false,
        })
    }

    /// db_execute($sql, $params = []) → int (affected rows)
    fn db_execute(
        &self,
        args: Vec<Zval>,
        lineno: u32,
    ) -> Result<Zval, RuntimeError> {
        if args.is_empty() || args.len() > 2 {
            return Err(RuntimeError::new(
                "db_execute() expects 1-2 parameters: (string $sql, array $params = [])"
                    .to_string(),
                lineno,
            ));
        }

        let sql = zval_to_string(&args[0], lineno, "db_execute", 1)?;
        let params = if args.len() > 1 {
            zval_to_param_vec(&args[1], lineno, "db_execute")?
        } else {
            vec![]
        };

        let conn = self.conn.lock().map_err(|e| {
            RuntimeError::new(format!("db_execute() lock error: {}", e), lineno)
        })?;

        let param_refs: Vec<&dyn ToSql> = params.iter().map(|p| p as &dyn ToSql).collect();
        let affected = conn
            .execute(&sql, rusqlite::params_from_iter(param_refs.into_iter()))
            .map_err(|e| RuntimeError::new(format!("db_execute() error: {}", e), lineno))?;

        let last_id = conn.last_insert_rowid();

        // Store in thread-local for db_last_insert_id() / db_row_count()
        LAST_INSERT_ID.with(|id| *id.borrow_mut() = last_id);
        ROW_COUNT.with(|count| *count.borrow_mut() = affected as u64);

        Ok(Zval::new_long(affected as i64))
    }

    /// db_last_insert_id() → int
    fn db_last_insert_id(&self, _lineno: u32) -> Result<Zval, RuntimeError> {
        let id = LAST_INSERT_ID.with(|id| *id.borrow());
        Ok(Zval::new_long(id))
    }

    /// db_row_count() → int
    fn db_row_count(&self, _lineno: u32) -> Result<Zval, RuntimeError> {
        let count = ROW_COUNT.with(|c| *c.borrow());
        Ok(Zval::new_long(count as i64))
    }
}

/// Execute a SELECT and convert all rows to a ZendArray
fn query_rows(
    stmt: &mut Statement<'_>,
    column_names: &[String],
    params: &[SqliteParam],
    lineno: u32,
) -> Result<ZendArray, RuntimeError> {
    let param_refs: Vec<&dyn ToSql> = params.iter().map(|p| p as &dyn ToSql).collect();
    let rows = stmt
        .query_map(rusqlite::params_from_iter(param_refs.into_iter()), |row| {
            sqlite_row_to_zval(row, column_names)
        })
        .map_err(|e| RuntimeError::new(format!("db_query() error: {}", e), lineno))?;

    let mut result = ZendArray::new();
    for row_result in rows {
        let row_arr = row_result.map_err(|e| {
            RuntimeError::new(format!("db_query() row conversion error: {}", e), lineno)
        })?;
        result.push(row_arr);
    }

    Ok(result)
}

// --- Parameter types ---

#[derive(Debug, Clone)]
enum SqliteParam {
    Null,
    Int(i64),
    Float(f64),
    Str(String),
    Bool(bool),
}

impl ToSql for SqliteParam {
    fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
        use rusqlite::types::{ToSqlOutput, Value};
        match self {
            SqliteParam::Null => Ok(ToSqlOutput::Owned(Value::Null)),
            SqliteParam::Int(n) => Ok(ToSqlOutput::Owned(Value::Integer(*n))),
            SqliteParam::Float(f) => Ok(ToSqlOutput::Owned(Value::Real(*f))),
            SqliteParam::Str(s) => Ok(ToSqlOutput::Borrowed(rusqlite::types::ValueRef::Text(
                s.as_bytes(),
            ))),
            SqliteParam::Bool(b) => Ok(ToSqlOutput::Owned(Value::Integer(if *b { 1 } else { 0 }))),
        }
    }
}

// --- Helper functions ---

fn zval_to_string(
    zval: &Zval,
    lineno: u32,
    func: &str,
    param_num: usize,
) -> Result<String, RuntimeError> {
    match &zval.value {
        ZvalValue::String(s) => Ok(s.borrow().val.clone()),
        _ => Err(RuntimeError::new(
            format!("{}() expects parameter {} to be string", func, param_num),
            lineno,
        )),
    }
}

fn zval_to_param_vec(
    zval: &Zval,
    lineno: u32,
    func: &str,
) -> Result<Vec<SqliteParam>, RuntimeError> {
    match &zval.value {
        ZvalValue::Array(arr) => {
            let arr_ref = arr.borrow();
            let mut params = Vec::new();
            for i in 0..arr_ref.len() {
                let key = ArrayKey::Long(i as i64);
                if let Some(val) = arr_ref.get(&key) {
                    params.push(zval_to_param(val));
                }
            }
            Ok(params)
        }
        _ => Err(RuntimeError::new(
            format!("{}() expects parameter 2 to be array", func),
            lineno,
        )),
    }
}

fn zval_to_param(zval: &Zval) -> SqliteParam {
    match &zval.value {
        ZvalValue::Null => SqliteParam::Null,
        ZvalValue::Bool(b) => SqliteParam::Bool(*b),
        ZvalValue::Long(n) => SqliteParam::Int(*n),
        ZvalValue::Double(f) => SqliteParam::Float(*f),
        ZvalValue::String(s) => SqliteParam::Str(s.borrow().val.clone()),
        _ => SqliteParam::Str(format!("{:?}", zval)),
    }
}

fn sqlite_row_to_zval(row: &Row, column_names: &[String]) -> Result<Zval, rusqlite::Error> {
    let mut row_arr = ZendArray::new();
    for (i, name) in column_names.iter().enumerate() {
        let val = sqlite_value_to_zval(row, i)?;
        row_arr.insert(ArrayKey::String(name.clone()), val);
    }
    Ok(Zval {
        value: ZvalValue::Array(Rc::new(RefCell::new(row_arr))),
        type_info: ZvalType::Array,
        refcount: 1,
        is_ref: false,
    })
}

fn sqlite_value_to_zval(row: &Row, idx: usize) -> Result<Zval, rusqlite::Error> {
    // Try integer first
    if let Ok(v) = row.get::<_, Option<i64>>(idx) {
        return Ok(v.map(Zval::new_long).unwrap_or_else(Zval::new_null));
    }
    // Try real
    if let Ok(v) = row.get::<_, Option<f64>>(idx) {
        return Ok(v.map(Zval::new_double).unwrap_or_else(Zval::new_null));
    }
    // Try text
    if let Ok(v) = row.get::<_, Option<String>>(idx) {
        return Ok(v.map(Zval::new_string).unwrap_or_else(Zval::new_null));
    }
    // Default to null
    Ok(Zval::new_null())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zend::types::ZvalValue;

    #[test]
    fn test_sqlite_extension_basic() {
        let tmp_path = std::env::temp_dir().join("rphp_test_basic.db");
        let _ = std::fs::remove_file(&tmp_path);

        let ext = SqliteExtension::new(tmp_path.to_str().unwrap()).unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let _handle = rt.handle().clone();

        // Test db_execute: INSERT
        let insert_args = make_string_array(&["testuser", "hash123"]);
        let result = ext
            .db_execute(
                vec![
                    Zval::new_string("INSERT INTO users (username, password_hash) VALUES (?, ?)".to_string()),
                    insert_args,
                ],
                1,
            )
            .unwrap();
        assert_eq!(result.to_long(), 1);

        // Test db_last_insert_id
        let result = ext.db_last_insert_id(1).unwrap();
        assert_eq!(result.to_long(), 1);

        // Test db_query: SELECT (no params needed)
        let result = ext
            .db_query(
                vec![Zval::new_string("SELECT id, username FROM users WHERE id = 1".to_string())],
                1,
            )
            .unwrap();
        if let ZvalValue::Array(arr) = &result.value {
            let arr_ref = arr.borrow();
            assert_eq!(arr_ref.len(), 1);
        } else {
            panic!("Expected array");
        }

        // Test db_row_count
        let update_args = make_string_array(&["updated"]);
        ext.db_execute(
            vec![
                Zval::new_string("UPDATE users SET username = ? WHERE id = 1".to_string()),
                update_args,
            ],
            1,
        )
        .unwrap();
        let row_result = ext.db_row_count(1).unwrap();
        assert_eq!(row_result.to_long(), 1);

        // Cleanup
        let _ = std::fs::remove_file(&tmp_path);
        let _ = std::fs::remove_file(format!("{}-wal", tmp_path.display()));
        let _ = std::fs::remove_file(format!("{}-shm", tmp_path.display()));
    }

    #[test]
    fn test_sqlite_extension_auto_tables() {
        let tmp_path = std::env::temp_dir().join("rphp_test_auto_tables.db");
        let _ = std::fs::remove_file(&tmp_path);

        // Creating the extension should auto-create tables
        let ext = SqliteExtension::new(tmp_path.to_str().unwrap()).unwrap();

        // Verify tables exist (includes sqlite_sequence for AUTOINCREMENT)
        let result = ext
            .db_query(
                vec![Zval::new_string(
                    "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'".to_string(),
                )],
                1,
            )
            .unwrap();
        if let ZvalValue::Array(arr) = &result.value {
            let arr_ref = arr.borrow();
            assert_eq!(arr_ref.len(), 3); // users, sessions, posts
        } else {
            panic!("Expected array");
        }

        // Cleanup
        let _ = std::fs::remove_file(&tmp_path);
        let _ = std::fs::remove_file(format!("{}-wal", tmp_path.display()));
        let _ = std::fs::remove_file(format!("{}-shm", tmp_path.display()));
    }

    fn make_string_array(values: &[&str]) -> Zval {
        let mut arr = ZendArray::new();
        for v in values {
            arr.push(Zval::new_string(v.to_string()));
        }
        Zval {
            value: ZvalValue::Array(Rc::new(RefCell::new(arr))),
            type_info: ZvalType::Array,
            refcount: 1,
            is_ref: false,
        }
    }
}

