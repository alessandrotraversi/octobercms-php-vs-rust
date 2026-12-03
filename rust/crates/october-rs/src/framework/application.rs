//! Builds and runs the Laravel Rust application (ADR 0021).

use laravel::Application;
use laravel::foundation::ApplicationBuilder;

pub use std::process::ExitCode;

/// The application: routes, health check and the demo migrations.
fn builder() -> ApplicationBuilder {
    Application::configure()
        .with_routing(|routing, _| {
            routing.web(super::routes::web).health("/up");
        })
        .with_migrations(laravel::db::migrations!(
            "src/framework/database/migrations"
        ))
        // Seeders live in this library crate, not in the binary crate (ADR 0003).
        .with_seeders(|seeders, _| {
            seeders.discover(env!("CARGO_CRATE_NAME"));
        })
        // Commands also live in this library crate (`theme:inspect`, later `compat:check`).
        .with_commands(|commands, _| {
            commands.discover(env!("CARGO_CRATE_NAME"));
        })
}

/// Runs the application with the process arguments: no command (or `serve`) starts the HTTP
/// server; any other command (`migrate`, `db:seed`, `key:generate`, ...) runs that command.
pub fn run() -> ExitCode {
    builder().run()
}
