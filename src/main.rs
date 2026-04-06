use clap::{Parser, Subcommand};
use std::fs;

#[derive(Parser)]
#[command(name = "rphp", version, about = "PHP interpreter written in Rust")]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    /// PHP script to execute (shorthand for `rphp run <script>`)
    script: Option<String>,
}

#[derive(Subcommand)]
enum Commands {
    /// Execute a PHP script (same as `rphp <script>`)
    Run {
        /// PHP script file to execute
        script: String,
    },
    /// Start the built-in web server
    Serve {
        /// Port to listen on
        #[arg(long, default_value_t = 8080)]
        port: u16,

        /// Host address to bind to
        #[arg(long, default_value = "127.0.0.1")]
        host: String,

        /// Document root directory
        #[arg(long)]
        docroot: Option<String>,
    },
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Some(Commands::Run { script }) => run_script(&script),
        Some(Commands::Serve {
            port,
            host,
            docroot,
        }) => {
            let docroot = docroot.unwrap_or_else(|| {
                std::env::current_dir()
                    .expect("Failed to get current directory")
                    .to_string_lossy()
                    .to_string()
            });

            // Load project config from docroot/rphp.toml
            let docroot_path = std::path::PathBuf::from(&docroot)
                .canonicalize()
                .unwrap_or_else(|_| {
                    eprintln!("Error: document root '{}' does not exist", docroot);
                    std::process::exit(1);
                });
            let config = rphp::sapi::config::RphpConfig::load(&docroot_path);

            // Extensions are built inside the server runtime to ensure
            // connection pools are bound to the correct I/O driver.
            rphp::sapi::server::start_server(&host, port, &docroot, config);
        }
        None => {
            if let Some(script) = cli.script {
                run_script(&script);
            } else {
                eprintln!("Usage: rphp <script.php> or rphp serve [options]");
                eprintln!("Try 'rphp --help' for more information.");
                std::process::exit(1);
            }
        }
    }
}

fn run_script(filename: &str) {
    let source = fs::read_to_string(filename).unwrap_or_else(|e| {
        eprintln!("Error reading file {}: {}", filename, e);
        std::process::exit(1);
    });

    match rphp::execute_script_with_path(&source, filename) {
        Ok(_) => {}
        Err(e) => {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    }
}
