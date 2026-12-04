//! The only module that uses Laravel Rust (ADR 0003). Everything Laravel Rust provides reaches the
//! rest of October RS through the functions and types re-exported here.

mod application;
mod commands;
mod pages;
mod routes;
mod store;
pub mod theme;

#[path = "database/seeders/mod.rs"]
pub mod seeders;

pub use application::{ExitCode, run};
