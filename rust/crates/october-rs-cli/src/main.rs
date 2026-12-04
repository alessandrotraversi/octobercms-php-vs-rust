//! The `october-rs` binary: checks the configuration, then hands the process arguments to the
//! Laravel Rust application (`serve` by default; `migrate`, `db:seed`, `key:generate`, ...).

use std::process::ExitCode;

use std::path::Path;
use std::sync::Arc;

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
    load_theme(&working_dir.join(&config.theme_path))?;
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

/// Opens the theme and parses every template once (ADR 0005). Template errors are reported and the
/// server still starts; they surface again on the requests that use those files.
fn load_theme(path: &Path) -> Result<(), String> {
    let theme = october_rs::theme::Theme::open(path).map_err(|error| error.to_string())?;
    let (files, errors) = theme.scan().map_err(|error| error.to_string())?;
    for error in &errors {
        eprintln!("october-rs: theme error: {error}");
    }
    println!(
        "october-rs: theme {} loaded: {} templates, {} with errors",
        theme.name(),
        files.len(),
        errors.len()
    );
    let router = october_rs::routing::Router::new(Arc::new(theme));
    let table = router.table();
    for problem in october_rs::routing::problems(&table) {
        eprintln!("october-rs: {problem}");
    }
    println!("october-rs: {} routes", table.routes.len());
    let registry = Arc::new(october_rs::component::Registry::builtin());
    for problem in october_rs::component::check(router.theme(), &registry) {
        eprintln!("october-rs: component error: {problem}");
    }
    let engine = october_rs::render::Engine::new(
        Arc::new(router),
        october_rs::render::Settings::from_env(),
        registry,
    );
    october_rs::framework::theme::set_active(Arc::new(engine));
    Ok(())
}
