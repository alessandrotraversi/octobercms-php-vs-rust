//! Pre-flight checks run before `serve` binds its port (F01). Each failure has the exact message
//! from the PRD and makes the binary exit with code 1 before anything is served.

use std::fs::OpenOptions;
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::path::Path;
use std::time::Duration;

use crate::config::Config;

/// Why October RS refuses to start.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum StartupError {
    #[error("theme folder not found: {path} (set OCTOBER_RS_THEME)")]
    ThemeNotFound { path: String },
    #[error("port {port} is already in use; set OCTOBER_RS_PORT or stop the other process")]
    PortInUse { port: u16 },
    #[error("cannot listen on {host}:{port}: {reason}")]
    CannotListen {
        host: String,
        port: u16,
        reason: String,
    },
    #[error("cannot open database at {url}: {reason}")]
    Database { url: String, reason: String },
}

/// Runs every check in order: theme folder, database, port.
pub fn check(config: &Config, working_dir: &Path) -> Result<(), StartupError> {
    check_theme(config, working_dir)?;
    if let Some(url) = &config.database_url {
        check_database(url, working_dir)?;
    }
    check_port(&config.host, config.port)
}

/// The theme folder must exist and be a directory.
pub fn check_theme(config: &Config, working_dir: &Path) -> Result<(), StartupError> {
    let path = working_dir.join(&config.theme_path);
    if path.is_dir() {
        Ok(())
    } else {
        Err(StartupError::ThemeNotFound {
            path: config.theme_path.display().to_string(),
        })
    }
}

/// The port must be free: binding it and releasing it is the most direct test.
pub fn check_port(host: &str, port: u16) -> Result<(), StartupError> {
    let addresses: Vec<SocketAddr> = (host, port)
        .to_socket_addrs()
        .map_err(|error| StartupError::CannotListen {
            host: host.to_owned(),
            port,
            reason: error.to_string(),
        })?
        .collect();
    let mut last_error = None;
    for address in addresses {
        match TcpListener::bind(address) {
            Ok(listener) => {
                drop(listener);
                return Ok(());
            }
            Err(error) if error.kind() == std::io::ErrorKind::AddrInUse => {
                return Err(StartupError::PortInUse { port });
            }
            Err(error) => last_error = Some(error.to_string()),
        }
    }
    Err(StartupError::CannotListen {
        host: host.to_owned(),
        port,
        reason: last_error.unwrap_or_else(|| "no address to bind".to_owned()),
    })
}

/// SQLite: the database file must be openable (created if missing, as `?mode=rwc` would).
/// MySQL/MariaDB: the server must accept a TCP connection within 3 seconds.
pub fn check_database(url: &str, working_dir: &Path) -> Result<(), StartupError> {
    let fail = |reason: String| StartupError::Database {
        url: redact(url),
        reason,
    };
    if let Some(rest) = url.strip_prefix("sqlite:") {
        let path = rest.trim_start_matches("//");
        let path = path.split('?').next().unwrap_or(path);
        if path.is_empty() || path == ":memory:" {
            return Ok(());
        }
        let path = working_dir.join(path);
        return OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map(drop)
            .map_err(|error| fail(error.to_string()));
    }
    if let Some(rest) = url
        .strip_prefix("mysql://")
        .or_else(|| url.strip_prefix("mariadb://"))
    {
        let authority = rest.split('/').next().unwrap_or(rest);
        let host_port = authority.rsplit('@').next().unwrap_or(authority);
        let host_port = if host_port.contains(':') {
            host_port.to_owned()
        } else {
            format!("{host_port}:3306")
        };
        let addresses: Vec<SocketAddr> = host_port
            .to_socket_addrs()
            .map_err(|error| fail(error.to_string()))?
            .collect();
        let mut last_error = "no address".to_owned();
        for address in addresses {
            match TcpStream::connect_timeout(&address, Duration::from_secs(3)) {
                Ok(_) => return Ok(()),
                Err(error) => last_error = error.to_string(),
            }
        }
        return Err(fail(last_error));
    }
    // Other drivers (PostgreSQL) are not used by the PoC; let the framework report them.
    Ok(())
}

/// Replaces credentials in a URL: `mysql://user:secret@host/db` → `mysql://***@host/db`.
pub fn redact(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_owned();
    };
    let authority_end = rest.find('/').unwrap_or(rest.len());
    match rest[..authority_end].rfind('@') {
        Some(at) => format!("{scheme}://***{}", &rest[at..]),
        None => url.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn config(theme: &str) -> Config {
        Config {
            theme_path: PathBuf::from(theme),
            host: "127.0.0.1".into(),
            port: 0,
            database_url: None,
        }
    }

    #[test]
    fn missing_theme_error_message() {
        let dir = std::env::temp_dir();
        let error = check_theme(&config("/tmp/october-rs-no-such-theme"), &dir).unwrap_err();
        assert_eq!(
            error.to_string(),
            "theme folder not found: /tmp/october-rs-no-such-theme (set OCTOBER_RS_THEME)"
        );
    }

    #[test]
    fn existing_theme_passes() {
        let dir = std::env::temp_dir();
        assert!(check_theme(&config("."), &dir).is_ok());
    }

    #[test]
    fn port_in_use_error_message() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let error = check_port("127.0.0.1", port).unwrap_err();
        assert_eq!(
            error.to_string(),
            format!("port {port} is already in use; set OCTOBER_RS_PORT or stop the other process")
        );
    }

    #[test]
    fn free_port_passes() {
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        assert!(check_port("127.0.0.1", port).is_ok());
    }

    #[test]
    fn sqlite_in_missing_directory_fails() {
        let error = check_database(
            "sqlite:///nonexistent-dir/x.sqlite?mode=rwc",
            Path::new("/"),
        )
        .unwrap_err();
        assert!(
            error.to_string().starts_with(
                "cannot open database at sqlite:///nonexistent-dir/x.sqlite?mode=rwc: "
            )
        );
    }

    #[test]
    fn sqlite_relative_path_is_created() {
        let dir = std::env::temp_dir().join(format!("october-rs-startup-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(check_database("sqlite://db.sqlite?mode=rwc", &dir).is_ok());
        assert!(dir.join("db.sqlite").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn database_url_credentials_redacted() {
        assert_eq!(
            redact("mysql://app:s3cret@db:3306/october_rs"),
            "mysql://***@db:3306/october_rs"
        );
        assert_eq!(
            redact("sqlite://storage/x.sqlite"),
            "sqlite://storage/x.sqlite"
        );
        let error = check_database("mysql://app:s3cret@127.0.0.1:1/x", Path::new("/")).unwrap_err();
        assert!(!error.to_string().contains("s3cret"));
    }
}
