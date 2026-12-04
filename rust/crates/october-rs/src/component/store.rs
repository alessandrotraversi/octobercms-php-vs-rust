//! Where components read demo posts. The framework adapter implements [`PostStore`] over the database;
//! [`MemoryStore`] holds the shared seed for tests.

use std::future::Future;
use std::pin::Pin;

use serde::{Deserialize, Serialize};

use crate::template::date;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Post {
    pub id: i64,
    pub title: String,
    pub slug: String,
    pub excerpt: String,
    pub content_html: String,
    /// Unix seconds, UTC.
    pub published_at: i64,
}

pub trait PostStore: Send + Sync {
    /// Posts ordered by `published_at`, then `id` (descending unless `ascending`), and the total count.
    fn list(
        &self,
        offset: u64,
        limit: u64,
        ascending: bool,
    ) -> BoxFuture<'_, Result<(Vec<Post>, u64), String>>;

    fn by_slug<'a>(&'a self, slug: &'a str) -> BoxFuture<'a, Result<Option<Post>, String>>;
}

/// A contact form submission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub name: String,
    pub email: String,
    pub message: String,
}

pub trait MessageStore: Send + Sync {
    fn insert(&self, message: Message) -> BoxFuture<'_, Result<(), String>>;
}

#[derive(Debug, Default)]
pub struct MemoryStore {
    posts: Vec<Post>,
    /// Stored messages; `fail_writes` makes `insert` fail (to test the error path).
    pub messages: std::sync::Mutex<Vec<Message>>,
    pub fail_writes: bool,
}

#[derive(Deserialize)]
struct SeedPost {
    id: i64,
    title: String,
    slug: String,
    excerpt: String,
    content_html: String,
    published_at: String,
}

/// The shared seed (`shared/seed/demo-posts.json`), embedded.
pub const SEED_JSON: &str = include_str!("../../../../../shared/seed/demo-posts.json");

impl MemoryStore {
    pub fn new(posts: Vec<Post>) -> MemoryStore {
        MemoryStore {
            posts,
            ..MemoryStore::default()
        }
    }

    /// A store whose message writes fail (the database-error path).
    pub fn failing() -> MemoryStore {
        MemoryStore {
            fail_writes: true,
            ..MemoryStore::default()
        }
    }

    pub fn stored(&self) -> Vec<Message> {
        self.messages
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// The 25 seeded posts.
    pub fn seed() -> Result<MemoryStore, String> {
        let seed: Vec<SeedPost> = serde_json::from_str(SEED_JSON).map_err(|e| e.to_string())?;
        let posts = seed
            .into_iter()
            .map(|p| {
                Ok(Post {
                    published_at: date::parse(&p.published_at)
                        .ok_or_else(|| format!("bad published_at `{}`", p.published_at))?,
                    id: p.id,
                    title: p.title,
                    slug: p.slug,
                    excerpt: p.excerpt,
                    content_html: p.content_html,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(MemoryStore::new(posts))
    }
}

impl PostStore for MemoryStore {
    fn list(
        &self,
        offset: u64,
        limit: u64,
        ascending: bool,
    ) -> BoxFuture<'_, Result<(Vec<Post>, u64), String>> {
        let mut posts = self.posts.clone();
        posts.sort_by_key(|p| (p.published_at, p.id));
        if !ascending {
            posts.reverse();
        }
        let total = posts.len() as u64;
        let page = posts
            .into_iter()
            .skip(usize::try_from(offset).unwrap_or(usize::MAX))
            .take(usize::try_from(limit).unwrap_or(usize::MAX))
            .collect();
        Box::pin(std::future::ready(Ok((page, total))))
    }

    fn by_slug<'a>(&'a self, slug: &'a str) -> BoxFuture<'a, Result<Option<Post>, String>> {
        let post = self.posts.iter().find(|p| p.slug == slug).cloned();
        Box::pin(std::future::ready(Ok(post)))
    }
}

impl MessageStore for MemoryStore {
    fn insert(&self, message: Message) -> BoxFuture<'_, Result<(), String>> {
        let result = if self.fail_writes {
            Err("database is read-only".to_owned())
        } else {
            self.messages
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(message);
            Ok(())
        };
        Box::pin(std::future::ready(result))
    }
}
