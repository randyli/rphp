// Extension system — trait and registry for loadable extensions (e.g. MySQL)

use crate::error::RuntimeError;
use crate::zend::types::Zval;

#[cfg(feature = "mysql")]
pub mod mysql;

#[cfg(feature = "sqlite")]
pub mod sqlite;

/// Extension trait — shared across all VM instances (must be Send+Sync).
///
/// Extensions live at the server level as `Arc<dyn Extension>` and are
/// injected into each per-request VM. The `call()` method receives a
/// tokio runtime handle so extensions can bridge async I/O (e.g. database
/// queries) from within the synchronous VM execution thread.
pub trait Extension: Send + Sync {
    /// Extension name (e.g. "mysql")
    fn name(&self) -> &str;

    /// List of PHP function names this extension provides
    fn functions(&self) -> Vec<&str>;

    /// Call an extension function. Receives tokio Handle for async ops.
    fn call(
        &self,
        func_name: &str,
        args: Vec<Zval>,
        lineno: u32,
        handle: &tokio::runtime::Handle,
    ) -> Result<Zval, RuntimeError>;
}
