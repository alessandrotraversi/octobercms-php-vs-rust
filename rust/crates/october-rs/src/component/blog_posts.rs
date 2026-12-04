//! `blogPosts`: a page of posts with pagination.

use std::collections::BTreeMap;

use serde_json::{Map, Value as Json, json};

use super::{BoxFuture, Component, Outcome, PropertyKind, PropertySpec, RunContext};
use crate::template::date;

pub struct BlogPosts;

const PROPERTIES: &[PropertySpec] = &[
    PropertySpec {
        name: "postsPerPage",
        kind: PropertyKind::Integer { min: 1, max: 50 },
        default: "10",
    },
    PropertySpec {
        name: "pageNumber",
        kind: PropertyKind::Integer {
            min: 1,
            max: 1_000_000,
        },
        default: "1",
    },
    PropertySpec {
        name: "sortOrder",
        kind: PropertyKind::Choice(&["published_at desc", "published_at asc"]),
        default: "published_at desc",
    },
    PropertySpec {
        name: "postPage",
        kind: PropertyKind::Text,
        default: "blog/post",
    },
];

fn number(ctx: &RunContext<'_>, name: &str, default: u64) -> u64 {
    ctx.properties
        .get(name)
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(default)
}

/// The URL of the page being rendered, showing page `n` of the list.
fn list_url(ctx: &RunContext<'_>, n: u64) -> Result<Option<String>, String> {
    let Some(param) = ctx.sources.get("pageNumber") else {
        return Ok(None);
    };
    let mut params = BTreeMap::new();
    if n > 1 {
        params.insert(param.clone(), n.to_string());
    }
    let path = ctx
        .table
        .url(ctx.page, &params, None)
        .map_err(|e| e.to_string())?;
    Ok(Some(format!("{}{path}", ctx.base_url)))
}

impl Component for BlogPosts {
    fn name(&self) -> &'static str {
        "blogPosts"
    }

    fn properties(&self) -> &'static [PropertySpec] {
        PROPERTIES
    }

    fn default_markup(&self) -> &'static str {
        include_str!("../../../../../shared/component-markup/blogPosts/default.htm")
    }

    fn run<'a>(&'a self, ctx: RunContext<'a>) -> BoxFuture<'a, Result<Outcome, String>> {
        Box::pin(async move {
            let per_page = number(&ctx, "postsPerPage", 10).max(1);
            let current = number(&ctx, "pageNumber", 1).max(1);
            let ascending = ctx
                .properties
                .get("sortOrder")
                .is_some_and(|s| s == "published_at asc");
            let post_page = ctx
                .properties
                .get("postPage")
                .map_or("blog/post", String::as_str);
            let offset = (current - 1).saturating_mul(per_page);
            let (posts, total) = ctx.store.list(offset, per_page, ascending).await?;
            let last = total.div_ceil(per_page).max(1);
            let mut items = Vec::with_capacity(posts.len());
            for post in posts {
                let params = BTreeMap::from([("slug".to_owned(), post.slug.clone())]);
                let path = ctx
                    .table
                    .url(post_page, &params, None)
                    .map_err(|e| e.to_string())?;
                items.push(json!({
                    "id": post.id,
                    "title": post.title,
                    "slug": post.slug,
                    "excerpt": post.excerpt,
                    "published_at": date::to_sql(post.published_at),
                    "url": format!("{}{path}", ctx.base_url),
                }));
            }
            let previous_url = if current > 1 {
                list_url(&ctx, (current - 1).min(last))?
            } else {
                None
            };
            let next_url = if current < last {
                list_url(&ctx, current + 1)?
            } else {
                None
            };
            let mut vars = Map::new();
            vars.insert("posts".to_owned(), Json::Array(items));
            vars.insert(
                "pagination".to_owned(),
                json!({
                    "current": current,
                    "last": last,
                    "per_page": per_page,
                    "total": total,
                    "previous_url": previous_url,
                    "next_url": next_url,
                }),
            );
            Ok(Outcome::Vars(vars))
        })
    }
}
