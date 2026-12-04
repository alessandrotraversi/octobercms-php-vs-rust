//! An immutable route table built from the theme's pages (ADR 0007).

use std::collections::{BTreeMap, HashMap};
use std::fmt;

use serde::Serialize;

use super::pattern::{self, Pattern, Segment, Values, split_path};

/// One page as the router sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageEntry {
    /// `pages/blog/post.htm`
    pub file: String,
    /// `blog/post` (the name `|page` uses)
    pub page: String,
    /// Line of the `url` setting (1 when it is missing).
    pub line: usize,
    pub url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Route {
    pub page: String,
    pub file: String,
    pub line: usize,
    pub pattern: Pattern,
}

/// Two pages that match exactly the same paths; the first one in precedence order wins.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Conflict {
    pub url: String,
    pub file: String,
    pub line: usize,
    pub other_url: String,
    pub other_file: String,
    pub other_line: usize,
}

impl fmt::Display for Conflict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{} (`{}`) and {}:{} (`{}`) match the same paths; {} is used",
            self.file,
            self.line,
            self.url,
            self.other_file,
            self.other_line,
            self.other_url,
            self.file
        )
    }
}

/// A page that cannot be routed: no `url`, an invalid pattern, or a file that does not parse.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RouteError {
    pub file: String,
    pub line: usize,
    pub message: String,
}

impl fmt::Display for RouteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line == 0 {
            write!(f, "{}", self.message)
        } else {
            write!(f, "{}:{}: {}", self.file, self.line, self.message)
        }
    }
}

/// The result of matching a request path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    pub page: String,
    pub file: String,
    pub url: String,
    pub params: Values,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UrlError {
    UnknownPage { page: String },
    MissingParameter { page: String, parameter: String },
}

impl fmt::Display for UrlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownPage { page } => write!(f, "page \"{page}\" not found"),
            Self::MissingParameter { page, parameter } => {
                write!(f, "page \"{page}\" needs parameter \"{parameter}\"")
            }
        }
    }
}

impl std::error::Error for UrlError {}

#[derive(Debug, Default)]
pub struct Table {
    /// What the table was built from (to detect changes).
    pub inputs: Vec<PageEntry>,
    /// Routes in precedence order.
    pub routes: Vec<Route>,
    pub conflicts: Vec<Conflict>,
    pub errors: Vec<RouteError>,
    by_first: HashMap<String, Vec<usize>>,
    /// Routes whose first segment is a parameter, or that have no segments (`/`).
    dynamic: Vec<usize>,
    by_page: HashMap<String, usize>,
}

impl Table {
    pub fn build(inputs: Vec<PageEntry>, mut errors: Vec<RouteError>) -> Table {
        let mut routes = Vec::new();
        for entry in &inputs {
            let Some(url) = &entry.url else {
                errors.push(RouteError {
                    file: entry.file.clone(),
                    line: entry.line,
                    message: "the page has no `url` setting".to_owned(),
                });
                continue;
            };
            match pattern::parse(url) {
                Ok(pattern) => routes.push(Route {
                    page: entry.page.clone(),
                    file: entry.file.clone(),
                    line: entry.line,
                    pattern,
                }),
                Err(message) => errors.push(RouteError {
                    file: entry.file.clone(),
                    line: entry.line,
                    message: format!("invalid url `{url}`: {message}"),
                }),
            }
        }
        routes.sort_by(|a, b| {
            a.pattern
                .rank()
                .cmp(&b.pattern.rank())
                .then_with(|| a.file.cmp(&b.file))
        });
        let mut conflicts = Vec::new();
        let mut shapes: HashMap<String, usize> = HashMap::new();
        let mut by_first: HashMap<String, Vec<usize>> = HashMap::new();
        let mut dynamic = Vec::new();
        let mut by_page = HashMap::new();
        for (index, route) in routes.iter().enumerate() {
            by_page.insert(route.page.clone(), index);
            match shapes.get(&route.pattern.shape()) {
                Some(&winner) => {
                    let first = &routes[winner];
                    conflicts.push(Conflict {
                        url: first.pattern.source.clone(),
                        file: first.file.clone(),
                        line: first.line,
                        other_url: route.pattern.source.clone(),
                        other_file: route.file.clone(),
                        other_line: route.line,
                    });
                    continue;
                }
                None => {
                    shapes.insert(route.pattern.shape(), index);
                }
            }
            match route.pattern.segments.first() {
                Some(Segment::Static { lower, .. }) => {
                    by_first.entry(lower.clone()).or_default().push(index);
                }
                _ => dynamic.push(index),
            }
        }
        Table {
            inputs,
            routes,
            conflicts,
            errors,
            by_first,
            dynamic,
            by_page,
        }
    }

    /// The page for a request path, in precedence order.
    pub fn find(&self, path: &str) -> Option<Match> {
        let (segments, lower) = split_path(path);
        let statics = lower
            .first()
            .and_then(|first| self.by_first.get(first))
            .map_or(&[][..], Vec::as_slice);
        // Both lists are in precedence order; walk them merged.
        let (mut s, mut d) = (0, 0);
        loop {
            let index = match (statics.get(s), self.dynamic.get(d)) {
                (Some(&a), Some(&b)) if a < b => {
                    s += 1;
                    a
                }
                (Some(&a), None) => {
                    s += 1;
                    a
                }
                (_, Some(&b)) => {
                    d += 1;
                    b
                }
                (None, None) => return None,
            };
            let route = &self.routes[index];
            if let Some(params) = route.pattern.matches(&segments, &lower) {
                return Some(Match {
                    page: route.page.clone(),
                    file: route.file.clone(),
                    url: route.pattern.source.clone(),
                    params,
                });
            }
        }
    }

    /// The theme's 404 page: the page whose URL is `/404` (October docs).
    pub fn not_found_page(&self) -> Option<&Route> {
        self.routes.iter().find(|r| r.pattern.shape() == "/404")
    }

    /// The URL of `page` (`blog/post`, `.htm` optional). Parameters come from `params`, then from
    /// `current` (October reuses the current page's parameters unless told not to). Optional
    /// parameters without a value are left out from the end.
    pub fn url(
        &self,
        page: &str,
        params: &BTreeMap<String, String>,
        current: Option<&Values>,
    ) -> Result<String, UrlError> {
        let name = page.strip_suffix(".htm").unwrap_or(page);
        let route = self
            .by_page
            .get(name)
            .map(|&i| &self.routes[i])
            .ok_or_else(|| UrlError::UnknownPage {
                page: name.to_owned(),
            })?;
        // A current value equal to the parameter's default came from the default, not from the
        // URL, and October v4 does not carry it over (OBSERVED, fixtures components/blog-list).
        let from_current = |param: &pattern::Param| {
            current
                .and_then(|values| {
                    values
                        .iter()
                        .find(|(k, _)| *k == param.name)
                        .and_then(|(_, v)| v.clone())
                })
                .filter(|value| param.default.as_deref() != Some(value.as_str()))
        };
        let mut parts: Vec<Option<String>> = Vec::with_capacity(route.pattern.segments.len());
        for segment in &route.pattern.segments {
            match segment {
                Segment::Static { text, .. } => parts.push(Some(encode(text, false))),
                Segment::Param(param) => {
                    let value = params
                        .get(&param.name)
                        .cloned()
                        .or_else(|| from_current(param));
                    match value {
                        Some(value) => parts.push(Some(encode(&value, param.wildcard))),
                        None if param.optional => parts.push(None),
                        None => {
                            return Err(UrlError::MissingParameter {
                                page: name.to_owned(),
                                parameter: param.name.clone(),
                            });
                        }
                    }
                }
            }
        }
        while parts.last().is_some_and(Option::is_none) {
            parts.pop();
        }
        let parts: Vec<String> = parts.into_iter().map(Option::unwrap_or_default).collect();
        Ok(format!("/{}", parts.join("/")))
    }
}

/// Percent-encodes a path segment (keeping `/` inside wildcard values).
fn encode(value: &str, keep_slash: bool) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(byte as char)
            }
            b'/' if keep_slash => out.push('/'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(file: &str, line: usize, url: Option<&str>) -> PageEntry {
        let page = file
            .strip_prefix("pages/")
            .and_then(|f| f.strip_suffix(".htm"))
            .unwrap_or(file)
            .to_owned();
        PageEntry {
            file: file.to_owned(),
            page,
            line,
            url: url.map(str::to_owned),
        }
    }

    fn demo() -> Table {
        Table::build(
            vec![
                entry("pages/home.htm", 1, Some("/")),
                entry("pages/blog.htm", 1, Some("/blog/:page?1")),
                entry("pages/blog/post.htm", 2, Some("/blog/post/:slug")),
                entry("pages/about.htm", 1, Some("/about")),
                entry(
                    "pages/archive.htm",
                    1,
                    Some("/blog/:year|^[0-9]{4}$/:month?"),
                ),
                entry("pages/catch.htm", 1, Some("/:anything*")),
                entry("pages/404.htm", 1, Some("/404")),
            ],
            Vec::new(),
        )
    }

    fn found(table: &Table, path: &str) -> Option<(String, Values)> {
        table.find(path).map(|m| (m.file, m.params))
    }

    #[test]
    fn precedence() {
        let table = demo();
        assert_eq!(
            found(&table, "/").map(|f| f.0).as_deref(),
            Some("pages/home.htm")
        );
        assert_eq!(
            found(&table, "/blog"),
            Some((
                "pages/blog.htm".to_owned(),
                vec![("page".to_owned(), Some("1".to_owned()))]
            ))
        );
        assert_eq!(
            found(&table, "/blog/2").map(|f| f.0).as_deref(),
            Some("pages/blog.htm")
        );
        assert_eq!(
            found(&table, "/blog/2024").map(|f| f.0).as_deref(),
            Some("pages/archive.htm")
        );
        assert_eq!(
            found(&table, "/blog/post/hello").map(|f| f.0).as_deref(),
            Some("pages/blog/post.htm")
        );
        assert_eq!(
            found(&table, "/ABOUT/").map(|f| f.0).as_deref(),
            Some("pages/about.htm")
        );
        assert_eq!(
            found(&table, "/x/y/z").map(|f| f.0).as_deref(),
            Some("pages/catch.htm")
        );
        assert_eq!(
            table.not_found_page().map(|r| r.file.as_str()),
            Some("pages/404.htm")
        );
    }

    #[test]
    fn conflicts_and_errors() {
        let table = Table::build(
            vec![
                entry("pages/a.htm", 1, Some("/blog/:slug")),
                entry("pages/b.htm", 3, Some("/Blog/:name")),
                entry("pages/c.htm", 1, None),
                entry("pages/d.htm", 2, Some("blog")),
            ],
            vec![RouteError {
                file: "pages/e.htm".to_owned(),
                line: 2,
                message: "expected `key = value` or `[section]`, found `x`".to_owned(),
            }],
        );
        assert_eq!(table.conflicts.len(), 1);
        assert_eq!(
            table.conflicts[0].to_string(),
            "pages/a.htm:1 (`/blog/:slug`) and pages/b.htm:3 (`/Blog/:name`) match the same paths; pages/a.htm is used"
        );
        assert_eq!(
            found(&table, "/blog/x").map(|f| f.0).as_deref(),
            Some("pages/a.htm")
        );
        let errors: Vec<String> = table.errors.iter().map(ToString::to_string).collect();
        assert_eq!(
            errors,
            vec![
                "pages/e.htm:2: expected `key = value` or `[section]`, found `x`",
                "pages/c.htm:1: the page has no `url` setting",
                "pages/d.htm:2: invalid url `blog`: a page URL must start with `/`",
            ]
        );
    }

    #[test]
    fn url_generation() {
        let table = demo();
        let params = |pairs: &[(&str, &str)]| -> BTreeMap<String, String> {
            pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect()
        };
        assert_eq!(
            table.url("blog/post", &params(&[("slug", "hello")]), None),
            Ok("/blog/post/hello".to_owned())
        );
        assert_eq!(
            table.url("blog/post.htm", &params(&[("slug", "a b/c")]), None),
            Ok("/blog/post/a%20b%2Fc".to_owned())
        );
        assert_eq!(
            table.url("blog/post", &params(&[]), None),
            Err(UrlError::MissingParameter {
                page: "blog/post".to_owned(),
                parameter: "slug".to_owned()
            })
        );
        assert_eq!(
            table
                .url("blog/post", &params(&[]), None)
                .unwrap_err()
                .to_string(),
            "page \"blog/post\" needs parameter \"slug\""
        );
        assert_eq!(
            table.url("blog", &params(&[]), None),
            Ok("/blog".to_owned())
        );
        assert_eq!(
            table.url("blog", &params(&[("page", "3")]), None),
            Ok("/blog/3".to_owned())
        );
        assert_eq!(table.url("home", &params(&[]), None), Ok("/".to_owned()));
        assert_eq!(
            table.url("catch", &params(&[("anything", "a/b")]), None),
            Ok("/a/b".to_owned())
        );
        let current = vec![("slug".to_owned(), Some("kept".to_owned()))];
        assert_eq!(
            table.url("blog/post", &params(&[]), Some(&current)),
            Ok("/blog/post/kept".to_owned())
        );
        assert_eq!(
            table
                .url("nope", &params(&[]), None)
                .unwrap_err()
                .to_string(),
            "page \"nope\" not found"
        );
    }
}
