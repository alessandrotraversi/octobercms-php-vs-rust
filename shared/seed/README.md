# Shared seed data

`demo-posts.json` is the single definition of the 25 demo posts (ADR 0019). October RS embeds it at
compile time (`rust/crates/october-rs/src/framework/database/seeders/`); the PHP edition's seed job
reads the same file. Changing it changes both editions.
