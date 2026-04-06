// RPHP project configuration — reads rphp.toml from the docroot

use std::collections::HashMap;
use std::path::Path;

/// Top-level RPHP project configuration.
#[derive(Debug, Default)]
pub struct RphpConfig {
    pub extensions: HashMap<String, ExtensionConfig>,
}

/// Configuration for a single extension.
#[derive(Debug)]
pub struct ExtensionConfig {
    pub enabled: bool,
    pub settings: HashMap<String, String>,
}

impl RphpConfig {
    /// Load config from `<docroot>/rphp.toml`. Returns default if file not found.
    pub fn load(docroot: &Path) -> Self {
        let config_path = docroot.join("rphp.toml");
        if !config_path.exists() {
            return Self::default();
        }
        let content = match std::fs::read_to_string(&config_path) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("Warning: failed to read {}: {}", config_path.display(), e);
                return Self::default();
            }
        };
        match Self::parse(&content) {
            Ok(config) => config,
            Err(e) => {
                eprintln!("Warning: failed to parse {}: {}", config_path.display(), e);
                Self::default()
            }
        }
    }

    fn parse(content: &str) -> Result<Self, String> {
        let table: toml::Table = content
            .parse::<toml::Table>()
            .map_err(|e| format!("TOML parse error: {}", e))?;

        let mut extensions = HashMap::new();

        if let Some(toml::Value::Table(ext_table)) = table.get("extensions") {
            for (name, value) in ext_table {
                if let toml::Value::Table(ext_config) = value {
                    let enabled = ext_config
                        .get("enabled")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);

                    let mut settings = HashMap::new();
                    for (k, v) in ext_config {
                        if k == "enabled" {
                            continue;
                        }
                        let val_str = match v {
                            toml::Value::String(s) => s.clone(),
                            toml::Value::Integer(i) => i.to_string(),
                            toml::Value::Float(f) => f.to_string(),
                            toml::Value::Boolean(b) => b.to_string(),
                            _ => continue,
                        };
                        settings.insert(k.clone(), val_str);
                    }

                    extensions.insert(name.clone(), ExtensionConfig { enabled, settings });
                }
            }
        }

        Ok(RphpConfig { extensions })
    }
}
