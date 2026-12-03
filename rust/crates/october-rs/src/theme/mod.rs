//! F02 — the theme loader (ADR 0004, ADR 0005).
//!
//! Reads an October theme folder at runtime: layouts, pages, partials and content files, parsed
//! once and cached by path, size and modification time. A changed file is re-parsed on its next
//! lookup; new and deleted pages show up in [`Theme::pages`] without a restart. Plain Rust: no
//! framework types, blocking file I/O (callers on async runtimes use `spawn_blocking`).

pub mod file;
pub mod ini;
pub mod inspect;
pub mod path;

use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

pub use file::{CodeSection, Sections};
pub use path::PathError;

/// Largest template file October RS reads.
pub const MAX_FILE_BYTES: u64 = 1024 * 1024;
/// Most template files (layouts, pages, partials, content) one theme may hold.
pub const MAX_TEMPLATE_FILES: usize = 2000;

/// The kinds of theme files and the folder each lives in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Layout,
    Page,
    Partial,
    Content,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Layout, Kind::Page, Kind::Partial, Kind::Content];

    pub fn folder(self) -> &'static str {
        match self {
            Kind::Layout => "layouts",
            Kind::Page => "pages",
            Kind::Partial => "partials",
            Kind::Content => "content",
        }
    }

    /// File extensions read for this kind.
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Kind::Content => &["htm", "md", "txt"],
            _ => &["htm"],
        }
    }

    /// Content files have no sections: their whole text is the body (`{name}` placeholders, not
    /// Twig). Layouts, pages and partials are sectioned.
    pub fn is_sectioned(self) -> bool {
        !matches!(self, Kind::Content)
    }

    /// The kind whose folder is the first component of a theme-relative path.
    pub fn from_relative(path: &Path) -> Option<Kind> {
        let first = path.components().next()?.as_os_str().to_str()?;
        Kind::ALL.into_iter().find(|kind| kind.folder() == first)
    }
}

/// A loaded template file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateFile {
    pub kind: Kind,
    /// Path relative to the theme folder, with `/` separators (`pages/blog/post.htm`).
    pub relative_path: String,
    /// Name templates use: path inside the kind's folder (`blog/post.htm`).
    pub name: String,
    pub sections: Sections,
}

/// Why a theme file could not be loaded. `Display` gives the message shown to theme authors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThemeError {
    /// `<file>:<line>: <message>`
    Syntax {
        file: String,
        line: usize,
        message: String,
    },
    NotUtf8 {
        file: String,
        byte: usize,
    },
    TooLarge {
        file: String,
        bytes: u64,
    },
    TooManyFiles {
        count: usize,
    },
    Path(PathError),
    Io {
        file: String,
        message: String,
    },
    NotATheme {
        path: String,
    },
}

impl fmt::Display for ThemeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ThemeError::Syntax {
                file,
                line,
                message,
            } => write!(f, "{file}:{line}: {message}"),
            ThemeError::NotUtf8 { file, byte } => {
                write!(f, "{file}: not valid UTF-8 at byte {byte}")
            }
            ThemeError::TooLarge { file, bytes } => {
                write!(
                    f,
                    "{file}: {:.1} MB exceeds the 1 MB template limit",
                    *bytes as f64 / (1024.0 * 1024.0)
                )
            }
            ThemeError::TooManyFiles { count } => {
                write!(
                    f,
                    "theme has {count} template files; the limit is {MAX_TEMPLATE_FILES}"
                )
            }
            ThemeError::Path(error) => error.fmt(f),
            ThemeError::Io { file, message } => write!(f, "{file}: {message}"),
            ThemeError::NotATheme { path } => write!(f, "theme folder not found: {path}"),
        }
    }
}

impl std::error::Error for ThemeError {}

impl From<PathError> for ThemeError {
    fn from(error: PathError) -> Self {
        ThemeError::Path(error)
    }
}

/// Parses a template's text. `relative_path` is used in messages only.
pub fn parse_template(
    kind: Kind,
    relative_path: &str,
    name: &str,
    text: &str,
) -> Result<TemplateFile, ThemeError> {
    let sections = if kind.is_sectioned() {
        file::parse(text).map_err(|error| ThemeError::Syntax {
            file: relative_path.to_owned(),
            line: error.line,
            message: error.message,
        })?
    } else {
        Sections {
            settings: ini::Ini::default(),
            code: None,
            markup: text.to_owned(),
            markup_first_line: 1,
        }
    };
    Ok(TemplateFile {
        kind,
        relative_path: relative_path.to_owned(),
        name: name.to_owned(),
        sections,
    })
}

/// Reads and parses one file, enforcing the size limit and UTF-8.
pub fn read_template(
    path: &Path,
    kind: Kind,
    relative_path: &str,
    name: &str,
) -> Result<TemplateFile, ThemeError> {
    let io = |error: std::io::Error| ThemeError::Io {
        file: relative_path.to_owned(),
        message: error.to_string(),
    };
    let bytes_len = std::fs::metadata(path).map_err(io)?.len();
    if bytes_len > MAX_FILE_BYTES {
        return Err(ThemeError::TooLarge {
            file: relative_path.to_owned(),
            bytes: bytes_len,
        });
    }
    let bytes = std::fs::read(path).map_err(io)?;
    let text = String::from_utf8(bytes).map_err(|error| ThemeError::NotUtf8 {
        file: relative_path.to_owned(),
        byte: error.utf8_error().valid_up_to(),
    })?;
    parse_template(kind, relative_path, name, &text)
}

#[derive(Debug)]
struct Cached {
    modified: Option<SystemTime>,
    len: u64,
    checked: Instant,
    file: Arc<TemplateFile>,
}

#[derive(Debug, Default)]
struct PageList {
    listed: Option<Instant>,
    names: Vec<String>,
}

/// A theme folder with a parse cache. Cheap to share (`Arc<Theme>`); safe across threads.
#[derive(Debug)]
pub struct Theme {
    root: PathBuf,
    name: String,
    /// How long a cached file is trusted before its metadata is checked again (ADR 0005: 250 ms).
    recheck: Duration,
    /// How long the page listing is trusted before the folder is listed again (ADR 0005: 1 s).
    relist: Duration,
    files: Mutex<HashMap<PathBuf, Cached>>,
    pages: Mutex<PageList>,
}

impl Theme {
    /// Opens `path` as a theme folder with the production timings.
    pub fn open(path: &Path) -> Result<Theme, ThemeError> {
        Theme::with_timing(path, Duration::from_millis(250), Duration::from_secs(1))
    }

    /// Opens with explicit timings (tests use zero to observe every change at once).
    pub fn with_timing(
        path: &Path,
        recheck: Duration,
        relist: Duration,
    ) -> Result<Theme, ThemeError> {
        let root = path
            .canonicalize()
            .ok()
            .filter(|root| root.is_dir())
            .ok_or_else(|| ThemeError::NotATheme {
                path: path.display().to_string(),
            })?;
        let name = root
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        Ok(Theme {
            root,
            name,
            recheck,
            relist,
            files: Mutex::new(HashMap::new()),
            pages: Mutex::new(PageList::default()),
        })
    }

    /// Canonical theme folder.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The theme's folder name (`demo`), used in asset URLs.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Loads `name` of `kind` (`blog/card` or `blog/card.htm`), from the cache when unchanged.
    pub fn get(&self, kind: Kind, name: &str) -> Result<Arc<TemplateFile>, ThemeError> {
        let file_name = with_default_extension(kind, name);
        let path = path::resolve(
            &self.root,
            kind.folder(),
            &file_name,
            Some(path::MAX_TEMPLATE_DEPTH),
        )?;
        if !kind
            .extensions()
            .iter()
            .any(|ext| path.extension().is_some_and(|actual| actual == *ext))
        {
            return Err(PathError::NotFound {
                name: name.to_owned(),
            }
            .into());
        }
        let relative_path = format!("{}/{}", kind.folder(), file_name);
        self.load(&path, kind, &relative_path, &file_name)
    }

    /// Resolves an asset path (`css/site.css`, already percent-decoded) under `assets/`.
    pub fn asset(&self, name: &str) -> Result<PathBuf, PathError> {
        path::resolve(&self.root, "assets", name, None)
    }

    /// Names of all pages (`blog/post.htm`), sorted. The folder is listed again at most once per
    /// relist interval, so added and deleted pages appear without a restart.
    pub fn pages(&self) -> Result<Vec<String>, ThemeError> {
        let mut list = self.pages.lock().unwrap_or_else(PoisonError::into_inner);
        let stale = list
            .listed
            .is_none_or(|listed| listed.elapsed() >= self.relist);
        if stale {
            list.names = self.list(Kind::Page)?;
            list.listed = Some(Instant::now());
        }
        Ok(list.names.clone())
    }

    /// Lists template names of `kind`, sorted, enforcing depth and extension rules.
    pub fn list(&self, kind: Kind) -> Result<Vec<String>, ThemeError> {
        let base = self.root.join(kind.folder());
        let mut names = Vec::new();
        if base.is_dir() {
            collect(&base, &base, kind, 0, &mut names)?;
        }
        names.sort();
        Ok(names)
    }

    /// Parses every template once (startup scan, ADR 0005). Returns the files that loaded and the
    /// errors of those that did not; fails only if the theme exceeds the file-count limit.
    pub fn scan(&self) -> Result<(Vec<Arc<TemplateFile>>, Vec<ThemeError>), ThemeError> {
        let mut all = Vec::new();
        for kind in Kind::ALL {
            all.extend(self.list(kind)?.into_iter().map(|name| (kind, name)));
        }
        if all.len() > MAX_TEMPLATE_FILES {
            return Err(ThemeError::TooManyFiles { count: all.len() });
        }
        let mut files = Vec::new();
        let mut errors = Vec::new();
        for (kind, name) in all {
            match self.get(kind, &name) {
                Ok(file) => files.push(file),
                Err(error) => errors.push(error),
            }
        }
        Ok((files, errors))
    }

    fn load(
        &self,
        path: &Path,
        kind: Kind,
        relative_path: &str,
        name: &str,
    ) -> Result<Arc<TemplateFile>, ThemeError> {
        let mut files = self.files.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(cached) = files.get_mut(path) {
            if cached.checked.elapsed() < self.recheck {
                return Ok(cached.file.clone());
            }
            let meta = std::fs::metadata(path).ok();
            let modified = meta.as_ref().and_then(|meta| meta.modified().ok());
            let len = meta.as_ref().map_or(0, std::fs::Metadata::len);
            if modified == cached.modified && len == cached.len {
                cached.checked = Instant::now();
                return Ok(cached.file.clone());
            }
        }
        let meta = std::fs::metadata(path).map_err(|error| ThemeError::Io {
            file: relative_path.to_owned(),
            message: error.to_string(),
        })?;
        let file = Arc::new(read_template(path, kind, relative_path, name)?);
        files.insert(
            path.to_path_buf(),
            Cached {
                modified: meta.modified().ok(),
                len: meta.len(),
                checked: Instant::now(),
                file: file.clone(),
            },
        );
        Ok(file)
    }
}

fn with_default_extension(kind: Kind, name: &str) -> String {
    let has_extension = Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| kind.extensions().contains(&ext));
    if has_extension {
        name.to_owned()
    } else {
        format!("{name}.htm")
    }
}

fn collect(
    base: &Path,
    dir: &Path,
    kind: Kind,
    depth: usize,
    names: &mut Vec<String>,
) -> Result<(), ThemeError> {
    let io = |error: std::io::Error| ThemeError::Io {
        file: dir.display().to_string(),
        message: error.to_string(),
    };
    for entry in std::fs::read_dir(dir).map_err(io)? {
        let path = entry.map_err(io)?.path();
        if path.is_dir() {
            if depth < path::MAX_TEMPLATE_DEPTH {
                collect(base, &path, kind, depth + 1, names)?;
            }
        } else if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| kind.extensions().contains(&ext))
            && let Ok(relative) = path.strip_prefix(base)
        {
            names.push(relative.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, relative: &str, text: &str) {
        let path = dir.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn theme_dir() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "layouts/default.htm",
            "name = \"Default\"\n==\n<html>{% page %}</html>\n",
        );
        write(
            dir.path(),
            "pages/home.htm",
            "url = \"/\"\nlayout = \"default\"\n==\n<h1>Home</h1>\n",
        );
        write(
            dir.path(),
            "pages/blog/post.htm",
            "url = \"/blog/post/:slug\"\n==\n<h1>Post</h1>\n",
        );
        write(dir.path(), "partials/card.htm", "<p>card</p>\n");
        write(dir.path(), "content/about.md", "# About {name}\n");
        write(dir.path(), "assets/css/site.css", "body{}");
        dir
    }

    fn instant(dir: &Path) -> Theme {
        Theme::with_timing(dir, Duration::ZERO, Duration::ZERO).unwrap()
    }

    #[test]
    fn loads_each_kind() {
        let dir = theme_dir();
        let theme = instant(dir.path());
        assert_eq!(
            theme
                .get(Kind::Page, "home")
                .unwrap()
                .sections
                .settings
                .get("url")
                .unwrap()
                .value
                .as_str(),
            Some("/")
        );
        assert_eq!(
            theme.get(Kind::Partial, "card").unwrap().sections.markup,
            "<p>card</p>\n"
        );
        let content = theme.get(Kind::Content, "about.md").unwrap();
        assert_eq!(content.sections.markup, "# About {name}\n");
        assert_eq!(
            theme
                .get(Kind::Layout, "default.htm")
                .unwrap()
                .relative_path,
            "layouts/default.htm"
        );
        assert_eq!(
            theme.name(),
            dir.path().file_name().unwrap().to_str().unwrap()
        );
    }

    #[test]
    fn edited_file_is_reloaded_on_next_lookup() {
        let dir = theme_dir();
        let theme = instant(dir.path());
        assert_eq!(
            theme.get(Kind::Partial, "card").unwrap().sections.markup,
            "<p>card</p>\n"
        );
        write(
            dir.path(),
            "partials/card.htm",
            "<p>edited card, longer</p>\n",
        );
        assert_eq!(
            theme.get(Kind::Partial, "card").unwrap().sections.markup,
            "<p>edited card, longer</p>\n"
        );
    }

    #[test]
    fn unchanged_file_comes_from_cache() {
        let dir = theme_dir();
        let theme = instant(dir.path());
        let first = theme.get(Kind::Partial, "card").unwrap();
        let second = theme.get(Kind::Partial, "card").unwrap();
        assert!(Arc::ptr_eq(&first, &second));
    }

    #[test]
    fn added_and_deleted_pages_appear_in_listing() {
        let dir = theme_dir();
        let theme = instant(dir.path());
        assert_eq!(theme.pages().unwrap(), vec!["blog/post.htm", "home.htm"]);
        write(
            dir.path(),
            "pages/about.htm",
            "url = \"/about\"\n==\n<p>About</p>\n",
        );
        std::fs::remove_file(dir.path().join("pages/home.htm")).unwrap();
        assert_eq!(theme.pages().unwrap(), vec!["about.htm", "blog/post.htm"]);
        assert!(matches!(
            theme.get(Kind::Page, "home"),
            Err(ThemeError::Path(PathError::NotFound { .. }))
        ));
    }

    #[test]
    fn error_messages() {
        let dir = theme_dir();
        write(
            dir.path(),
            "pages/blog.htm",
            "url = \"/blog\"\ntitle blog\n==\n<p></p>\n",
        );
        std::fs::write(
            dir.path().join("partials/bad.htm"),
            [b'o', b'k', 0xff, b'!'],
        )
        .unwrap();
        write(dir.path(), "pages/huge.htm", &"x".repeat(1_468_007));
        let theme = instant(dir.path());
        assert_eq!(
            theme.get(Kind::Page, "blog").unwrap_err().to_string(),
            "pages/blog.htm:2: expected `key = value` or `[section]`, found `title blog`"
        );
        assert_eq!(
            theme.get(Kind::Partial, "bad").unwrap_err().to_string(),
            "partials/bad.htm: not valid UTF-8 at byte 2"
        );
        assert_eq!(
            theme.get(Kind::Page, "huge").unwrap_err().to_string(),
            "pages/huge.htm: 1.4 MB exceeds the 1 MB template limit"
        );
    }

    #[test]
    fn traversal_is_refused() {
        let dir = theme_dir();
        let theme = instant(dir.path());
        assert!(matches!(
            theme.get(Kind::Partial, "../pages/home"),
            Err(ThemeError::Path(PathError::Escapes { .. }))
        ));
        assert!(
            theme
                .asset("../pages/home.htm")
                .unwrap_err()
                .is_security_event()
        );
        assert!(theme.asset("css/site.css").is_ok());
    }

    #[test]
    fn scan_reports_errors_without_failing() {
        let dir = theme_dir();
        write(dir.path(), "pages/broken.htm", "bad line\n==\n<p></p>\n");
        let theme = instant(dir.path());
        let (files, errors) = theme.scan().unwrap();
        assert_eq!(files.len(), 5);
        assert_eq!(errors.len(), 1);
        assert!(errors[0].to_string().starts_with("pages/broken.htm:1:"));
    }

    #[test]
    fn missing_folder_is_not_a_theme() {
        assert!(matches!(
            Theme::open(Path::new("/nonexistent/theme")),
            Err(ThemeError::NotATheme { .. })
        ));
    }
}
