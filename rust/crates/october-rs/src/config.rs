//! October RS configuration read from the process environment and the `.env` file.
//!
//! The binary reads Laravel Rust's own variables (`DATABASE_URL`, `SERVER_HOST`, `SERVER_PORT`,
//! `APP_*`) plus `OCTOBER_RS_THEME` (ADR 0021). This module reads the few values October RS checks
//! before the framework starts; it never touches Laravel Rust types.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Default theme folder, relative to the working directory.
pub const DEFAULT_THEME: &str = "themes/demo";
/// Laravel Rust's default host and port when `SERVER_HOST` / `SERVER_PORT` are unset.
pub const DEFAULT_HOST: &str = "127.0.0.1";
pub const DEFAULT_PORT: u16 = 8000;

/// Values October RS validates before serving.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// Theme folder, absolute or relative to the working directory.
    pub theme_path: PathBuf,
    pub host: String,
    pub port: u16,
    /// `DATABASE_URL`, when set.
    pub database_url: Option<String>,
}

/// A configuration value that cannot be used.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error("SERVER_PORT must be a number from 1 to 65535, found `{0}`")]
    InvalidPort(String),
}

impl Config {
    /// Reads the process environment, falling back to `<dir>/.env` for unset variables,
    /// as Laravel Rust does.
    pub fn load(dir: &Path) -> Result<Self, ConfigError> {
        let file = std::fs::read_to_string(dir.join(".env"))
            .map(|text| parse_dotenv(&text))
            .unwrap_or_default();
        let get = |key: &str| std::env::var(key).ok().or_else(|| file.get(key).cloned());
        Self::from_lookup(get)
    }

    /// Builds the configuration from any key lookup (used by tests).
    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let non_empty = |key: &str| get(key).filter(|value| !value.trim().is_empty());
        let port = match non_empty("SERVER_PORT") {
            Some(raw) => raw
                .trim()
                .parse::<u16>()
                .ok()
                .filter(|port| *port > 0)
                .ok_or(ConfigError::InvalidPort(raw))?,
            None => DEFAULT_PORT,
        };
        Ok(Self {
            theme_path: PathBuf::from(
                non_empty("OCTOBER_RS_THEME").unwrap_or_else(|| DEFAULT_THEME.to_owned()),
            ),
            host: non_empty("SERVER_HOST").unwrap_or_else(|| DEFAULT_HOST.to_owned()),
            port,
            database_url: non_empty("DATABASE_URL"),
        })
    }
}

/// Parses `KEY=VALUE` lines; ignores blank lines, comments and `export ` prefixes; strips one pair
/// of matching quotes and trailing ` # comments` on unquoted values.
pub fn parse_dotenv(text: &str) -> HashMap<String, String> {
    let mut values = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line);
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        let value = match value.chars().next() {
            Some(quote @ ('"' | '\'')) if value.len() >= 2 && value.ends_with(quote) => {
                &value[1..value.len() - 1]
            }
            _ => value.split(" #").next().unwrap_or(value).trim(),
        };
        values.insert(key.trim().to_owned(), value.to_owned());
    }
    values
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lookup<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |key| {
            pairs
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| (*v).to_owned())
        }
    }

    #[test]
    fn config_defaults_to_themes_demo() {
        let config = Config::from_lookup(lookup(&[])).unwrap();
        assert_eq!(config.theme_path, PathBuf::from("themes/demo"));
        assert_eq!(config.host, "127.0.0.1");
        assert_eq!(config.port, 8000);
        assert_eq!(config.database_url, None);
    }

    #[test]
    fn config_reads_environment() {
        let config = Config::from_lookup(lookup(&[
            ("OCTOBER_RS_THEME", "/srv/theme"),
            ("SERVER_HOST", "0.0.0.0"),
            ("SERVER_PORT", "8090"),
            ("DATABASE_URL", "sqlite://x.sqlite"),
        ]))
        .unwrap();
        assert_eq!(config.theme_path, PathBuf::from("/srv/theme"));
        assert_eq!(config.host, "0.0.0.0");
        assert_eq!(config.port, 8090);
        assert_eq!(config.database_url.as_deref(), Some("sqlite://x.sqlite"));
    }

    #[test]
    fn invalid_port_is_rejected() {
        assert_eq!(
            Config::from_lookup(lookup(&[("SERVER_PORT", "http")])),
            Err(ConfigError::InvalidPort("http".into()))
        );
        assert!(Config::from_lookup(lookup(&[("SERVER_PORT", "0")])).is_err());
    }

    #[test]
    fn empty_values_fall_back_to_defaults() {
        let config =
            Config::from_lookup(lookup(&[("OCTOBER_RS_THEME", " "), ("DATABASE_URL", "")]))
                .unwrap();
        assert_eq!(config.theme_path, PathBuf::from("themes/demo"));
        assert_eq!(config.database_url, None);
    }

    #[test]
    fn dotenv_parsing() {
        let values =
            parse_dotenv("# c\nA=1\nexport B=\"two words\"\nC='x' \nD=plain # note\n\nbroken\n");
        assert_eq!(values.get("A").map(String::as_str), Some("1"));
        assert_eq!(values.get("B").map(String::as_str), Some("two words"));
        assert_eq!(values.get("C").map(String::as_str), Some("x"));
        assert_eq!(values.get("D").map(String::as_str), Some("plain"));
        assert!(!values.contains_key("broken"));
    }
}
