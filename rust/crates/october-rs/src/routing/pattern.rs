//! October page URL patterns (`/blog/:slug`, `/blog/:page?1`, `/blog/:id|^[0-9]+$`,
//! `/blog/:category*/:slug`), as `docs/product/parity/routing.md` specifies.

use regex::{Regex, RegexBuilder};

use crate::theme::path::percent_decode;

/// October allows patterns of this many segments at most (PRD F04).
pub const MAX_SEGMENTS: usize = 16;
const REGEX_SIZE_LIMIT: usize = 1 << 20;

#[derive(Debug, Clone)]
pub struct Constraint {
    pub source: String,
    regex: Regex,
}

#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub optional: bool,
    pub default: Option<String>,
    pub constraint: Option<Constraint>,
    pub wildcard: bool,
}

#[derive(Debug, Clone)]
pub enum Segment {
    /// Decoded text as written, and lowercased for matching (URLs are case-insensitive).
    Static {
        text: String,
        lower: String,
    },
    Param(Param),
}

#[derive(Debug, Clone)]
pub struct Pattern {
    pub source: String,
    pub segments: Vec<Segment>,
    /// Things October does differently from what the pattern seems to say.
    pub notes: Vec<String>,
}

/// Parameter values of a match, in pattern order. `None` is an optional parameter without a value.
pub type Values = Vec<(String, Option<String>)>;

pub fn parse(url: &str) -> Result<Pattern, String> {
    if !url.starts_with('/') {
        return Err("a page URL must start with `/`".to_owned());
    }
    let parts: Vec<&str> = url.split('/').filter(|part| !part.is_empty()).collect();
    if parts.len() > MAX_SEGMENTS {
        return Err(format!(
            "{} segments exceed the limit of {MAX_SEGMENTS}",
            parts.len()
        ));
    }
    let mut segments = Vec::with_capacity(parts.len());
    let mut seen_wildcard = false;
    for part in parts {
        let Some(spec) = part.strip_prefix(':') else {
            // Static text may follow a wildcard (`/:make*/edit`).
            let text = percent_decode(part);
            let lower = text.to_lowercase();
            segments.push(Segment::Static { text, lower });
            continue;
        };
        let param = parse_param(spec)?;
        if segments
            .iter()
            .any(|s| matches!(s, Segment::Param(p) if p.name == param.name))
        {
            return Err(format!("parameter `:{}` appears twice", param.name));
        }
        if seen_wildcard && param.wildcard {
            return Err("a URL can contain only one wildcard parameter".to_owned());
        }
        if seen_wildcard && param.optional {
            return Err(format!(
                "optional parameter `:{}` cannot follow a wildcard",
                param.name
            ));
        }
        seen_wildcard |= param.wildcard;
        segments.push(Segment::Param(param));
    }
    // An optional parameter followed by anything that is not optional is required (October docs).
    let mut notes = Vec::new();
    let mut tail_optional = true;
    for segment in segments.iter_mut().rev() {
        match segment {
            Segment::Param(param) if param.optional => {
                if !tail_optional {
                    param.optional = false;
                    notes.push(format!(
                        "`:{}` is optional but not at the end; October treats it as required",
                        param.name
                    ));
                }
            }
            _ => tail_optional = false,
        }
    }
    Ok(Pattern {
        source: url.to_owned(),
        segments,
        notes,
    })
}

fn parse_param(spec: &str) -> Result<Param, String> {
    let name_end = spec
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(spec.len());
    let name = &spec[..name_end];
    if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) {
        return Err(format!(
            "`:{spec}` does not start with a valid parameter name"
        ));
    }
    let rest = &spec[name_end..];
    let (modifiers, expression) = match rest.split_once('|') {
        Some((modifiers, expression)) => (modifiers, Some(expression)),
        None => (rest, None),
    };
    let (optional, default, wildcard) = match modifiers {
        "" => (false, None, false),
        "*" => (false, None, true),
        "?*" => (true, None, true),
        _ => match modifiers.strip_prefix('?') {
            Some(default) if !default.contains(['*', '?']) => (
                true,
                (!default.is_empty()).then(|| default.to_owned()),
                false,
            ),
            _ => return Err(format!("unexpected `{modifiers}` after `:{name}`")),
        },
    };
    let constraint = match expression {
        None => None,
        Some(_) if wildcard => {
            return Err(format!(
                "wildcard `:{name}` cannot have a regular expression"
            ));
        }
        Some("") => return Err(format!("empty regular expression for `:{name}`")),
        Some(expression) => {
            let regex = RegexBuilder::new(expression)
                .size_limit(REGEX_SIZE_LIMIT)
                .build()
                .map_err(|error| format!("invalid regular expression for `:{name}`: {error}"))?;
            Some(Constraint {
                source: expression.to_owned(),
                regex,
            })
        }
    };
    Ok(Param {
        name: name.to_owned(),
        optional,
        default,
        constraint,
        wildcard,
    })
}

impl Pattern {
    /// Matches decoded, non-empty path segments.
    pub fn matches(&self, path: &[String], lower: &[String]) -> Option<Values> {
        let mut values = Vec::new();
        self.match_from(0, path, lower, 0, &mut values)
            .then_some(values)
    }

    fn match_from(
        &self,
        index: usize,
        path: &[String],
        lower: &[String],
        at: usize,
        values: &mut Values,
    ) -> bool {
        let Some(segment) = self.segments.get(index) else {
            return at == path.len();
        };
        match segment {
            Segment::Static { lower: text, .. } => {
                lower.get(at) == Some(text)
                    && self.match_from(index + 1, path, lower, at + 1, values)
            }
            Segment::Param(param) if param.wildcard => {
                let tail = self.segments.len() - index - 1;
                let available = path.len().saturating_sub(at);
                if available < tail {
                    return false;
                }
                let take = available - tail;
                if take == 0 && !param.optional {
                    return false;
                }
                let value = (take > 0).then(|| path[at..at + take].join("/"));
                values.push((param.name.clone(), value.or_else(|| param.default.clone())));
                self.match_from(index + 1, path, lower, at + take, values) || {
                    values.pop();
                    false
                }
            }
            Segment::Param(param) => match path.get(at) {
                Some(value) => {
                    if param
                        .constraint
                        .as_ref()
                        .is_some_and(|c| !c.regex.is_match(value))
                    {
                        return false;
                    }
                    values.push((param.name.clone(), Some(value.clone())));
                    self.match_from(index + 1, path, lower, at + 1, values) || {
                        values.pop();
                        false
                    }
                }
                None if param.optional => {
                    values.push((param.name.clone(), param.default.clone()));
                    self.match_from(index + 1, path, lower, at, values)
                }
                None => false,
            },
        }
    }

    /// Precedence key: static segments first, then constrained, plain, optional and wildcard
    /// parameters; compared segment by segment (shorter wins on a tie).
    pub fn rank(&self) -> Vec<u8> {
        self.segments
            .iter()
            .map(|segment| match segment {
                Segment::Static { .. } => 0,
                Segment::Param(p) if p.wildcard && p.optional => 5,
                Segment::Param(p) if p.wildcard => 4,
                Segment::Param(p) if p.optional => 3,
                Segment::Param(p) if p.constraint.is_some() => 1,
                Segment::Param(_) => 2,
            })
            .collect()
    }

    /// The pattern with parameter names and defaults removed: two pages with the same shape match
    /// exactly the same paths.
    pub fn shape(&self) -> String {
        let mut shape = String::new();
        for segment in &self.segments {
            shape.push('/');
            match segment {
                Segment::Static { lower, .. } => shape.push_str(lower),
                Segment::Param(p) => {
                    shape.push(':');
                    if p.optional {
                        shape.push('?');
                    }
                    if p.wildcard {
                        shape.push('*');
                    }
                    if let Some(c) = &p.constraint {
                        shape.push('|');
                        shape.push_str(&c.source);
                    }
                }
            }
        }
        if shape.is_empty() {
            shape.push('/');
        }
        shape
    }
}

/// Splits a request path into decoded segments and their lowercase forms; a trailing slash and
/// repeated slashes are ignored.
pub fn split_path(path: &str) -> (Vec<String>, Vec<String>) {
    let decoded: Vec<String> = path
        .split('/')
        .filter(|part| !part.is_empty())
        .map(percent_decode)
        .collect();
    let lower = decoded.iter().map(|s| s.to_lowercase()).collect();
    (decoded, lower)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matches(url: &str, path: &str) -> Option<Vec<(String, Option<String>)>> {
        let (segments, lower) = split_path(path);
        parse(url).unwrap().matches(&segments, &lower)
    }

    fn values(pairs: &[(&str, Option<&str>)]) -> Option<Values> {
        Some(
            pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), v.map(str::to_owned)))
                .collect(),
        )
    }

    #[test]
    fn static_and_required() {
        assert_eq!(matches("/blog", "/blog"), values(&[]));
        assert_eq!(matches("/blog", "/BLOG/"), values(&[]));
        assert_eq!(matches("/", "/"), values(&[]));
        assert_eq!(matches("/blog", "/blog/x"), None);
        assert_eq!(
            matches("/blog/post/:post_id", "/blog/post/something"),
            values(&[("post_id", Some("something"))])
        );
        assert_eq!(matches("/blog/post/:post_id", "/blog/post"), None);
        assert_eq!(
            matches("/blog/:slug", "/blog/caf%C3%A9"),
            values(&[("slug", Some("café"))])
        );
    }

    #[test]
    fn optional_and_default() {
        assert_eq!(
            matches("/blog/post/:post_id?", "/blog/post"),
            values(&[("post_id", None)])
        );
        assert_eq!(
            matches("/blog/category/:category_id?10", "/blog/category"),
            values(&[("category_id", Some("10"))])
        );
        assert_eq!(
            matches("/blog/category/:category_id?10", "/blog/category/3"),
            values(&[("category_id", Some("3"))])
        );
        // Optional in the middle is required.
        let pattern = parse("/blog/:post_id?/comments").unwrap();
        assert_eq!(pattern.notes.len(), 1);
        assert_eq!(matches("/blog/:post_id?/comments", "/blog/comments"), None);
        assert_eq!(
            matches("/blog/:post_id?/comments", "/blog/7/comments"),
            values(&[("post_id", Some("7"))])
        );
    }

    #[test]
    fn constraints() {
        assert_eq!(
            matches("/blog/:post_id|^[0-9]+$/comments", "/blog/10/comments"),
            values(&[("post_id", Some("10"))])
        );
        assert_eq!(
            matches("/blog/:post_id|^[0-9]+$/comments", "/blog/ten/comments"),
            None
        );
        assert_eq!(
            matches("/blog/:post_name?|^[a-z0-9\\-]+$", "/blog/my-blog-post"),
            values(&[("post_name", Some("my-blog-post"))])
        );
        assert_eq!(
            matches("/blog/:post_name?|^[a-z0-9\\-]+$", "/blog"),
            values(&[("post_name", None)])
        );
        assert_eq!(
            matches("/blog/:post_name?|^[a-z0-9\\-]+$", "/blog/My_Post"),
            None
        );
    }

    #[test]
    fn wildcards() {
        assert_eq!(
            matches(
                "/color/:color/make/:make*/edit",
                "/color/brown/make/volkswagen/beetle/retro/edit"
            ),
            values(&[
                ("color", Some("brown")),
                ("make", Some("volkswagen/beetle/retro"))
            ])
        );
        assert_eq!(
            matches("/blog/:category*/:slug", "/blog/a/b/post"),
            values(&[("category", Some("a/b")), ("slug", Some("post"))])
        );
        assert_eq!(matches("/blog/:category*/:slug", "/blog/post"), None);
        assert_eq!(matches("/blog/:slug?*", "/blog"), values(&[("slug", None)]));
        assert_eq!(
            matches("/blog/:slug?*", "/blog/a/b"),
            values(&[("slug", Some("a/b"))])
        );
    }

    #[test]
    fn invalid_patterns() {
        let error = |url: &str| parse(url).unwrap_err();
        assert_eq!(error("blog"), "a page URL must start with `/`");
        assert_eq!(
            error("/a/:x*/:y*"),
            "a URL can contain only one wildcard parameter"
        );
        assert_eq!(
            error("/a/:x*/:y?"),
            "optional parameter `:y` cannot follow a wildcard"
        );
        assert_eq!(
            error("/a/:x*|^a$"),
            "wildcard `:x` cannot have a regular expression"
        );
        assert_eq!(error("/a/:x/:x"), "parameter `:x` appears twice");
        assert_eq!(
            error("/a/:"),
            "`:` does not start with a valid parameter name"
        );
        assert_eq!(error("/a/:x!"), "unexpected `!` after `:x`");
        assert!(error("/a/:x|(").starts_with("invalid regular expression for `:x`"));
        assert_eq!(
            error(&"/a".repeat(17)),
            "17 segments exceed the limit of 16"
        );
    }

    #[test]
    fn rank_and_shape() {
        let rank = |url: &str| parse(url).unwrap().rank();
        assert!(rank("/blog/about") < rank("/blog/:slug"));
        assert!(rank("/blog/:id|^[0-9]+$") < rank("/blog/:slug"));
        assert!(rank("/blog/:slug") < rank("/blog/:page?1"));
        assert!(rank("/blog") < rank("/blog/:page?"));
        assert_eq!(
            parse("/Blog/:slug").unwrap().shape(),
            parse("/blog/:name").unwrap().shape()
        );
        assert_ne!(
            parse("/blog/:a").unwrap().shape(),
            parse("/blog/:a?").unwrap().shape()
        );
        assert_eq!(parse("/").unwrap().shape(), "/");
    }
}
