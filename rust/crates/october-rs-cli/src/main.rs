//! The `october-rs` binary: checks the configuration, then hands the process arguments to the
//! Laravel Rust application (`serve` by default; `migrate`, `db:seed`, `key:generate`, ...).

use std::process::ExitCode;

use october_rs::config::Config;
use october_rs::startup;

fn main() -> ExitCode {
    let command = std::env::args().nth(1);
    let serving = matches!(command.as_deref(), None | Some("serve"));
    if serving && let Err(message) = preflight() {
        eprintln!("{message}");
        return ExitCode::from(1);
    }
    october_rs::framework::run()
}

fn preflight() -> Result<(), String> {
    let working_dir = std::env::current_dir()
        .map_err(|error| format!("cannot read the working directory: {error}"))?;
    let config = Config::load(&working_dir).map_err(|error| error.to_string())?;
    startup::check(&config, &working_dir).map_err(|error| error.to_string())?;
    println!(
        "october-rs: theme {}, database {}, listening on {}:{}",
        config.theme_path.display(),
        config
            .database_url
            .as_deref()
            .map_or_else(|| "(framework default)".to_owned(), startup::redact),
        config.host,
        config.port
    );
    Ok(())
}
