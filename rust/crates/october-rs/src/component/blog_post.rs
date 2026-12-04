//! `blogPost`: one post by slug; an unknown slug is a 404.

use serde_json::{Map, json};

use super::{BoxFuture, Component, Outcome, PropertyKind, PropertySpec, RunContext};
use crate::template::date;

pub struct BlogPost;

const PROPERTIES: &[PropertySpec] = &[PropertySpec {
    name: "slug",
    kind: PropertyKind::Text,
    default: "",
}];

impl Component for BlogPost {
    fn name(&self) -> &'static str {
        "blogPost"
    }

    fn properties(&self) -> &'static [PropertySpec] {
        PROPERTIES
    }

    fn default_markup(&self) -> &'static str {
        include_str!("../../../../../shared/component-markup/blogPost/default.htm")
    }

    fn run<'a>(&'a self, ctx: RunContext<'a>) -> BoxFuture<'a, Result<Outcome, String>> {
        Box::pin(async move {
            let slug = ctx.properties.get("slug").map_or("", String::as_str);
            if slug.is_empty() {
                return Ok(Outcome::NotFound);
            }
            let Some(post) = ctx.store.by_slug(slug).await? else {
                return Ok(Outcome::NotFound);
            };
            let mut vars = Map::new();
            vars.insert(
                "post".to_owned(),
                json!({
                    "id": post.id,
                    "title": post.title,
                    "slug": post.slug,
                    "excerpt": post.excerpt,
                    "content_html": post.content_html,
                    "published_at": date::to_sql(post.published_at),
                }),
            );
            Ok(Outcome::Vars(vars))
        })
    }
}
