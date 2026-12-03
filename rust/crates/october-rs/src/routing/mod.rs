//! The October RS page router (F04, ADR 0007): page `url` patterns matched behind the framework's
//! fallback route, rebuilt when pages change.

pub mod pattern;
mod table;

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

pub use table::{Conflict, Match, PageEntry, Route, RouteError, Table, UrlError};

use crate::theme::{Kind, PathError, Theme, ThemeError};

/// Live routing for one theme. The table is an immutable value replaced when the page set or a
/// page's `url` changes; requests that find no page look at the folder again (at most once per
/// `rescan` interval) so a page added a moment ago is routable on the next request.
pub struct Router {
    theme: Arc<Theme>,
    recheck: Duration,
    rescan: Duration,
    state: Mutex<State>,
}

struct State {
    table: Arc<Table>,
    checked: Option<Instant>,
    rescanned: Option<Instant>,
}

impl Router {
    pub fn new(theme: Arc<Theme>) -> Router {
        Router::with_timing(
            theme,
            Duration::from_millis(250),
            Duration::from_millis(100),
        )
    }

    pub fn with_timing(theme: Arc<Theme>, recheck: Duration, rescan: Duration) -> Router {
        Router {
            theme,
            recheck,
            rescan,
            state: Mutex::new(State {
                table: Arc::new(Table::default()),
                checked: None,
                rescanned: None,
            }),
        }
    }

    pub fn theme(&self) -> &Arc<Theme> {
        &self.theme
    }

    /// The current table, rebuilt first if pages changed since the last check.
    pub fn table(&self) -> Arc<Table> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let stale = state
            .checked
            .is_none_or(|checked| checked.elapsed() >= self.recheck);
        if stale {
            let names = self.theme.pages();
            self.refresh(&mut state, names);
        }
        Arc::clone(&state.table)
    }

    /// The page for a request path.
    pub fn find(&self, path: &str) -> (Arc<Table>, Option<Match>) {
        let table = self.table();
        if let Some(found) = table.find(path) {
            return (table, Some(found));
        }
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let allowed = state.rescanned.is_none_or(|at| at.elapsed() >= self.rescan);
        if !allowed {
            return (Arc::clone(&state.table), None);
        }
        state.rescanned = Some(Instant::now());
        let names = self.theme.list(Kind::Page);
        self.refresh(&mut state, names);
        let table = Arc::clone(&state.table);
        drop(state);
        let found = table.find(path);
        (table, found)
    }

    fn refresh(&self, state: &mut State, names: Result<Vec<String>, ThemeError>) {
        state.checked = Some(Instant::now());
        let mut inputs = Vec::new();
        let mut errors = Vec::new();
        match names {
            Ok(names) => {
                for name in names {
                    match self.theme.get(Kind::Page, &name) {
                        Ok(file) => {
                            let url = file.sections.settings.get("url");
                            inputs.push(PageEntry {
                                file: file.relative_path.clone(),
                                page: name.strip_suffix(".htm").unwrap_or(&name).to_owned(),
                                line: url.map_or(1, |entry| entry.line),
                                url: url
                                    .and_then(|entry| entry.value.as_str())
                                    .map(str::to_owned),
                            });
                        }
                        // Deleted since the folder was listed.
                        Err(ThemeError::Path(PathError::NotFound { .. })) => {}
                        Err(error) => errors.push(RouteError {
                            file: format!("pages/{name}"),
                            line: 0,
                            message: error.to_string(),
                        }),
                    }
                }
            }
            Err(error) => errors.push(RouteError {
                file: "pages".to_owned(),
                line: 0,
                message: error.to_string(),
            }),
        }
        let unchanged = state.table.inputs == inputs && state.table.errors.len() == errors.len();
        if !unchanged {
            state.table = Arc::new(Table::build(inputs, errors));
        }
    }
}

/// One line per problem found while building the table: conflicts, and pages whose `url` cannot be
/// routed. (Files that do not parse are reported by the theme scan.)
pub fn problems(table: &Table) -> Vec<String> {
    let conflicts = table
        .conflicts
        .iter()
        .map(|conflict| format!("route conflict: {conflict}"));
    let errors = table
        .errors
        .iter()
        .filter(|error| error.line > 0)
        .map(|error| format!("route error: {error}"));
    conflicts.chain(errors).collect()
}

/// The `october-rs routes` table.
pub fn describe(table: &Table) -> String {
    let rows: Vec<[String; 3]> = table
        .routes
        .iter()
        .map(|route| {
            let params: Vec<String> = route
                .pattern
                .segments
                .iter()
                .filter_map(|segment| match segment {
                    pattern::Segment::Param(p) => {
                        let mut traits = Vec::new();
                        if p.wildcard {
                            traits.push("wildcard".to_owned());
                        }
                        if p.optional {
                            traits.push("optional".to_owned());
                        }
                        if let Some(default) = &p.default {
                            traits.push(format!("default {default}"));
                        }
                        if let Some(constraint) = &p.constraint {
                            traits.push(format!("matches {}", constraint.source));
                        }
                        Some(if traits.is_empty() {
                            p.name.clone()
                        } else {
                            format!("{} ({})", p.name, traits.join(", "))
                        })
                    }
                    pattern::Segment::Static { .. } => None,
                })
                .collect();
            [
                format!("{}:{}", route.file, route.line),
                route.pattern.source.clone(),
                if params.is_empty() {
                    "-".to_owned()
                } else {
                    params.join("; ")
                },
            ]
        })
        .collect();
    let header = ["PAGE".to_owned(), "URL".to_owned(), "PARAMETERS".to_owned()];
    let widths = [0, 1].map(|i| {
        rows.iter()
            .chain(std::iter::once(&header))
            .map(|row| row[i].chars().count())
            .max()
            .unwrap_or(0)
    });
    let mut out = String::new();
    for row in std::iter::once(&header).chain(&rows) {
        out.push_str(&format!(
            "{:w0$}  {:w1$}  {}\n",
            row[0],
            row[1],
            row[2],
            w0 = widths[0],
            w1 = widths[1]
        ));
    }
    out.push_str(&format!("{} routes\n", rows.len()));
    for line in problems(table) {
        out.push_str(&line);
        out.push('\n');
    }
    for error in table.errors.iter().filter(|error| error.line == 0) {
        out.push_str(&format!("theme error: {error}\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &std::path::Path, name: &str, text: &str) {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn pages_added_changed_and_deleted_without_restart() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "pages/home.htm", "url = \"/\"\n==\nhome");
        let theme = Arc::new(
            Theme::with_timing(dir.path(), Duration::ZERO, Duration::from_secs(3600)).unwrap(),
        );
        let router = Router::with_timing(
            Arc::clone(&theme),
            Duration::from_secs(3600),
            Duration::ZERO,
        );
        assert!(router.find("/").1.is_some());
        assert!(router.find("/new").1.is_none());
        // Added: the miss lists the folder again.
        write(dir.path(), "pages/new.htm", "url = \"/new\"\n==\nnew");
        assert_eq!(
            router.find("/new").1.map(|m| m.file).as_deref(),
            Some("pages/new.htm")
        );
        // Changed url: picked up at the next check.
        write(dir.path(), "pages/new.htm", "url = \"/newer\"\n==\nnew");
        let router = Router::with_timing(Arc::clone(&theme), Duration::ZERO, Duration::ZERO);
        assert!(router.find("/newer").1.is_some());
        // Deleted: gone once the table is checked again.
        std::fs::remove_file(dir.path().join("pages/new.htm")).unwrap();
        assert!(router.find("/newer").1.is_none());
    }
}
