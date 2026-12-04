//! `PostStore` over the configured database (SQLite natively, MariaDB in the cluster).

use laravel::db;
use laravel::time::Timestamp;

use crate::component::{BoxFuture, Message, MessageStore, Post, PostStore};

pub struct DbStore;

fn post(row: &db::AnyRow) -> laravel::Result<Post> {
    let published_at: Timestamp = row.try_get("published_at")?;
    Ok(Post {
        id: row.try_get("id")?,
        title: row.try_get("title")?,
        slug: row.try_get("slug")?,
        excerpt: row.try_get("excerpt")?,
        content_html: row.try_get("content_html")?,
        published_at: published_at.as_second(),
    })
}

impl PostStore for DbStore {
    fn list(
        &self,
        offset: u64,
        limit: u64,
        ascending: bool,
    ) -> BoxFuture<'_, Result<(Vec<Post>, u64), String>> {
        Box::pin(async move {
            let run = async {
                let total = db::query!("SELECT COUNT(*) FROM demo_posts")
                    .scalar::<i64>()
                    .await?
                    .unwrap_or(0);
                let limit = i64::try_from(limit).unwrap_or(i64::MAX);
                let offset = i64::try_from(offset).unwrap_or(i64::MAX);
                // Always a unique tiebreaker so both databases return the same order (PRD F01).
                let rows = if ascending {
                    db::query!(
                        "SELECT id, title, slug, excerpt, content_html, published_at FROM demo_posts
                         ORDER BY published_at ASC, id ASC LIMIT {limit} OFFSET {offset}"
                    )
                    .select()
                    .await?
                } else {
                    db::query!(
                        "SELECT id, title, slug, excerpt, content_html, published_at FROM demo_posts
                         ORDER BY published_at DESC, id DESC LIMIT {limit} OFFSET {offset}"
                    )
                    .select()
                    .await?
                };
                let posts = rows.iter().map(post).collect::<laravel::Result<Vec<_>>>()?;
                laravel::Result::Ok((posts, u64::try_from(total).unwrap_or(0)))
            };
            run.await.map_err(|error: laravel::Error| error.to_string())
        })
    }

    fn by_slug<'a>(&'a self, slug: &'a str) -> BoxFuture<'a, Result<Option<Post>, String>> {
        Box::pin(async move {
            let run = async {
                let row = db::query!(
                    "SELECT id, title, slug, excerpt, content_html, published_at FROM demo_posts WHERE slug = {slug}"
                )
                .select_one()
                .await?;
                row.as_ref().map(post).transpose()
            };
            run.await.map_err(|error: laravel::Error| error.to_string())
        })
    }
}

impl MessageStore for DbStore {
    fn insert(&self, message: Message) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async move {
            let created_at = laravel::now().timestamp();
            db::query!(
                "INSERT INTO demo_messages (name, email, message, created_at)
                 VALUES ({message.name}, {message.email}, {message.message}, {created_at})"
            )
            .insert()
            .await
            .map(|_| ())
            .map_err(|error| error.to_string())
        })
    }
}
