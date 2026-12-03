//! Seeders. The default seeder resets the demo tables and loads the 25 posts from the shared seed
//! file, so both editions hold the same rows (ADR 0019) and seeding twice changes nothing.

use laravel::db;
use laravel::db::seeder;
use laravel::time::Timestamp;
use serde::Deserialize;

/// The shared seed definition, embedded at compile time.
pub const DEMO_POSTS_JSON: &str = include_str!("../../../../../../../shared/seed/demo-posts.json");

#[derive(Debug, Deserialize)]
struct DemoPost {
    id: i64,
    title: String,
    slug: String,
    excerpt: String,
    content_html: String,
    published_at: Timestamp,
}

fn demo_posts() -> laravel::Result<Vec<DemoPost>> {
    serde_json::from_str(DEMO_POSTS_JSON).map_err(|error| {
        laravel::Error::msg(format!("shared/seed/demo-posts.json is invalid: {error}"))
    })
}

/// Seed the application's database.
#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    let posts = demo_posts()?;
    db::query!("DELETE FROM demo_messages").delete().await?;
    db::query!("DELETE FROM demo_posts").delete().await?;
    for post in &posts {
        db::query!(
            "INSERT INTO demo_posts (id, title, slug, excerpt, content_html, published_at)
             VALUES ({post.id}, {post.title}, {post.slug}, {post.excerpt}, {post.content_html}, {post.published_at})"
        )
        .insert()
        .await?;
    }
    println!("seeded {} demo posts, 0 demo messages", posts.len());
    Ok(())
}
