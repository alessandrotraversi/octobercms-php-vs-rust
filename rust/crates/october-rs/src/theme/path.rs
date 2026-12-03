//! Turning names from templates and URLs into files inside the theme folder (ADR 0005).
//!
//! The only way to reach a theme file from a name: relative names only, no `..`, no absolute
//! paths, no NUL, at most five subdirectories for templates, and the canonical result (symlinks
//! resolved) must stay inside the canonical theme folder.

use std::path::{Component, Path, PathBuf};

/// Subdirectory depth October allows for pages, partials, layouts and content (assets: unlimited).
pub const MAX_TEMPLATE_DEPTH: usize = 5;

/// Why a name was refused or not found.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PathError {
    /// The name tries to leave its folder (`..`, absolute path, NUL, symlink out). A security event.
    #[error("refused path `{name}`: it leaves the theme folder")]
    Escapes { name: String },
    #[error("`{name}` is nested deeper than {MAX_TEMPLATE_DEPTH} subdirectories")]
    TooDeep { name: String },
    #[error("`{name}` not found")]
    NotFound { name: String },
}

impl PathError {
    /// Whether this refusal should be logged as a security event.
    pub fn is_security_event(&self) -> bool {
        matches!(self, PathError::Escapes { .. })
    }
}

/// Resolves `name` under `root/folder`. `max_depth` limits subdirectories (`None` = unlimited).
/// `root` must already be canonical.
pub fn resolve(
    root: &Path,
    folder: &str,
    name: &str,
    max_depth: Option<usize>,
) -> Result<PathBuf, PathError> {
    let escapes = || PathError::Escapes {
        name: name.to_owned(),
    };
    if name.is_empty() || name.contains('\0') || name.contains('\\') {
        return Err(escapes());
    }
    let relative = Path::new(name);
    let mut depth = 0;
    for component in relative.components() {
        match component {
            Component::Normal(_) => depth += 1,
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(escapes());
            }
        }
    }
    if let Some(max) = max_depth
        && depth > max + 1
    {
        return Err(PathError::TooDeep {
            name: name.to_owned(),
        });
    }
    let base = root.join(folder);
    let candidate = base.join(relative);
    let canonical = candidate.canonicalize().map_err(|_| PathError::NotFound {
        name: name.to_owned(),
    })?;
    // A symlink (or anything else) that resolves outside the theme folder is refused.
    if !canonical.starts_with(root) {
        return Err(escapes());
    }
    if !canonical.is_file() {
        return Err(PathError::NotFound {
            name: name.to_owned(),
        });
    }
    Ok(canonical)
}

/// Percent-decodes a URL path segment sequence (`%2e%2e%2f` → `../`) before resolving, so encoded
/// traversal is caught by [`resolve`]. Invalid escapes are kept as written.
pub fn percent_decode(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && index + 2 < bytes.len()
            && let (Some(high), Some(low)) = (hex(bytes[index + 1]), hex(bytes[index + 2]))
        {
            out.push(high * 16 + low);
            index += 3;
            continue;
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("partials/blog")).unwrap();
        std::fs::create_dir_all(dir.path().join("assets/css")).unwrap();
        std::fs::write(dir.path().join("partials/blog/card.htm"), "<p>card</p>").unwrap();
        std::fs::write(dir.path().join("assets/css/site.css"), "body{}").unwrap();
        dir
    }

    #[test]
    fn resolves_names_inside_the_theme() {
        let dir = theme();
        let root = dir.path().canonicalize().unwrap();
        let path = resolve(&root, "partials", "blog/card.htm", Some(MAX_TEMPLATE_DEPTH)).unwrap();
        assert!(path.ends_with("partials/blog/card.htm"));
        assert!(resolve(&root, "assets", "css/site.css", None).is_ok());
    }

    #[test]
    fn refuses_traversal_and_absolute_paths() {
        let dir = theme();
        let root = dir.path().canonicalize().unwrap();
        for name in ["../secret", "blog/../../x", "/etc/passwd", "a\0b", "..\\x"] {
            let error = resolve(&root, "partials", name, Some(5)).unwrap_err();
            assert!(error.is_security_event(), "{name}: {error:?}");
        }
    }

    #[test]
    fn refuses_symlinks_that_leave_the_theme() {
        let dir = theme();
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("secret.txt"), "secret").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(
            outside.path().join("secret.txt"),
            dir.path().join("assets/leak.txt"),
        )
        .unwrap();
        let root = dir.path().canonicalize().unwrap();
        #[cfg(unix)]
        assert!(
            resolve(&root, "assets", "leak.txt", None)
                .unwrap_err()
                .is_security_event()
        );
    }

    #[test]
    fn missing_files_and_depth() {
        let dir = theme();
        let root = dir.path().canonicalize().unwrap();
        assert!(matches!(
            resolve(&root, "partials", "nope.htm", Some(5)),
            Err(PathError::NotFound { .. })
        ));
        assert!(matches!(
            resolve(&root, "partials", "a/b/c/d/e/f/g.htm", Some(5)),
            Err(PathError::TooDeep { .. })
        ));
    }

    #[test]
    fn percent_decoding() {
        assert_eq!(percent_decode("..%2fsecret"), "../secret");
        assert_eq!(percent_decode("%2E%2E/x"), "../x");
        assert_eq!(percent_decode("a%zzb"), "a%zzb");
        assert_eq!(percent_decode("100%"), "100%");
    }
}
