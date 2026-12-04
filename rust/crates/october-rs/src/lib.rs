//! October RS: October CMS themes served by Laravel Rust.
//!
//! Architecture rules live in `.claude/skills/october-rs-arch/SKILL.md` and `docs/adr/`.
//! Only [`framework`] may use Laravel Rust (ADR 0003); every other module is plain Rust.

pub mod config;
pub mod framework;
pub mod render;
pub mod startup;

pub mod ajax;
pub mod compat;
pub mod component;
pub mod routing;
pub mod template;
pub mod theme;
