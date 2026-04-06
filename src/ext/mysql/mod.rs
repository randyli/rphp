// MySQL extension — provides db_query, db_execute, db_last_insert_id, db_row_count

use sqlx::mysql::{MySqlPoolOptions, MySqlRow};
use sqlx::{Column, MySqlPool, Row};
use std::cell::RefCell;

use crate::error::RuntimeError;
use crate::ext::Extension;
use crate::zend::types::{ArrayKey, ZendArray, Zval, ZvalType, ZvalValue};
use std::rc::Rc;

pub struct MySqlExtension {
    pool: MySqlPool,
}

// Per-request thread-local state (Extension is shared via Arc across threads)
thread_local! {
    static LAST_INSERT_ID: RefCell<i64> = const { RefCell::new(0) };
    static ROW_COUNT: RefCell<u64> = const { RefCell::new(0) };
}

impl MySqlExtension {
    pub async fn new(url: &str, max_connections: u32) -> Result<Self, sqlx::Error> {
        let pool = MySqlPoolOptions::new()
            .max_connections(max_connections)
            .connect(url)
            .await?;
        Ok(Self { pool })
    }
}

impl Extension for MySqlExtension {
    fn name(&self) -> &str {
        "mysql"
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
        handle: &tokio::runtime::Handle,
    ) -> Result<Zval, RuntimeError> {
        match func_name {
            "db_query" => self.db_query(args, lineno, handle),
            "db_execute" => self.db_execute(args, lineno, handle),
            "db_last_insert_id" => self.db_last_insert_id(lineno),
            "db_row_count" => self.db_row_count(lineno),
            _ => Err(RuntimeError::new(
                format!("mysql: unknown function '{}'", func_name),
                lineno,
            )),
        }
    }
}

impl MySqlExtension {
    /// db_query($sql, $params = []) → array of associative arrays
    fn db_query(
        &self,
        args: Vec<Zval>,
        lineno: u32,
        handle: &tokio::runtime::Handle,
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

        let pool = self.pool.clone();
        let rows: Vec<MySqlRow> = handle
            .block_on(async {
                let mut query = sqlx::query(&sql);
                for p in &params {
                    query = bind_param(query, p);
                }
                query.fetch_all(&pool).await
            })
            .map_err(|e| RuntimeError::new(format!("db_query() error: {}", e), lineno))?;

        // Convert rows to PHP array of associative arrays
        let mut result = ZendArray::new();
        for row in &rows {
            let mut row_arr = ZendArray::new();
            for col in row.columns() {
                let col_name = col.name().to_string();
                let val = mysql_value_to_zval(row, col.ordinal());
                row_arr.insert(ArrayKey::String(col_name), val);
            }
            result.push(Zval {
                value: ZvalValue::Array(Rc::new(RefCell::new(row_arr))),
                type_info: ZvalType::Array,
                refcount: 1,
                is_ref: false,
            });
        }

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
        handle: &tokio::runtime::Handle,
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

        let pool = self.pool.clone();
        let result = handle
            .block_on(async {
                let mut query = sqlx::query(&sql);
                for p in &params {
                    query = bind_param(query, p);
                }
                query.execute(&pool).await
            })
            .map_err(|e| RuntimeError::new(format!("db_execute() error: {}", e), lineno))?;

        let affected = result.rows_affected();
        let last_id = result.last_insert_id() as i64;

        // Store in thread-local for db_last_insert_id() / db_row_count()
        LAST_INSERT_ID.with(|id| *id.borrow_mut() = last_id);
        ROW_COUNT.with(|count| *count.borrow_mut() = affected);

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

// --- Helper functions ---

/// Bind parameter types supported by the MySQL driver
#[derive(Debug, Clone)]
enum ParamValue {
    Null,
    Int(i64),
    Float(f64),
    Str(String),
    Bool(bool),
}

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
) -> Result<Vec<ParamValue>, RuntimeError> {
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

fn zval_to_param(zval: &Zval) -> ParamValue {
    match &zval.value {
        ZvalValue::Null => ParamValue::Null,
        ZvalValue::Bool(b) => ParamValue::Bool(*b),
        ZvalValue::Long(n) => ParamValue::Int(*n),
        ZvalValue::Double(f) => ParamValue::Float(*f),
        ZvalValue::String(s) => ParamValue::Str(s.borrow().val.clone()),
        _ => ParamValue::Str(format!("{:?}", zval)),
    }
}

fn bind_param<'q>(
    query: sqlx::query::Query<'q, sqlx::MySql, sqlx::mysql::MySqlArguments>,
    param: &'q ParamValue,
) -> sqlx::query::Query<'q, sqlx::MySql, sqlx::mysql::MySqlArguments> {
    match param {
        ParamValue::Null => query.bind(Option::<String>::None),
        ParamValue::Int(n) => query.bind(*n),
        ParamValue::Float(f) => query.bind(*f),
        ParamValue::Str(s) => query.bind(s.as_str()),
        ParamValue::Bool(b) => query.bind(*b),
    }
}

fn mysql_value_to_zval(row: &MySqlRow, ordinal: usize) -> Zval {
    use sqlx::TypeInfo;
    use sqlx::ValueRef;

    // Check if value is NULL first
    if row
        .try_get_raw(ordinal)
        .map(|v| v.is_null())
        .unwrap_or(true)
    {
        return Zval::new_null();
    }

    let type_name = row.column(ordinal).type_info().name();
    match type_name {
        "BOOLEAN" | "BOOL" | "TINYINT(1)" => row
            .try_get::<bool, _>(ordinal)
            .map(Zval::new_bool)
            .unwrap_or_else(|_| Zval::new_null()),
        "TINYINT" | "SMALLINT" | "MEDIUMINT" | "INT" | "BIGINT" | "TINYINT UNSIGNED"
        | "SMALLINT UNSIGNED" | "MEDIUMINT UNSIGNED" | "INT UNSIGNED" | "BIGINT UNSIGNED" => row
            .try_get::<i64, _>(ordinal)
            .map(Zval::new_long)
            .unwrap_or_else(|_| Zval::new_null()),
        "FLOAT" | "DOUBLE" | "DECIMAL" => row
            .try_get::<f64, _>(ordinal)
            .map(Zval::new_double)
            .unwrap_or_else(|_| Zval::new_null()),
        "TIMESTAMP" => {
            // sqlx maps TIMESTAMP to DateTime<Utc>, not NaiveDateTime
            row.try_get::<chrono::DateTime<chrono::Utc>, _>(ordinal)
                .map(|dt| Zval::new_string(dt.format("%Y-%m-%d %H:%M:%S").to_string()))
                .unwrap_or_else(|_| Zval::new_null())
        }
        "DATETIME" => row
            .try_get::<chrono::NaiveDateTime, _>(ordinal)
            .map(|dt| Zval::new_string(dt.format("%Y-%m-%d %H:%M:%S").to_string()))
            .unwrap_or_else(|_| Zval::new_null()),
        "DATE" => row
            .try_get::<chrono::NaiveDate, _>(ordinal)
            .map(|d| Zval::new_string(d.format("%Y-%m-%d").to_string()))
            .unwrap_or_else(|_| Zval::new_null()),
        "TIME" => row
            .try_get::<chrono::NaiveTime, _>(ordinal)
            .map(|t| Zval::new_string(t.format("%H:%M:%S").to_string()))
            .unwrap_or_else(|_| Zval::new_null()),
        _ => {
            // Default: try as string (works for VARCHAR, TEXT, etc.)
            row.try_get::<String, _>(ordinal)
                .map(Zval::new_string)
                .unwrap_or_else(|_| Zval::new_null())
        }
    }
}
