# Third-party code in this repository

Code we did not write, vendored unmodified. Rust crates come from crates.io through `Cargo.lock`
and are checked by `cargo deny` (licenses in `rust/deny.toml`); they are not listed here.

| Name | Version | License | Files | Source | Why |
| --- | --- | --- | --- | --- | --- |
| Larajax client | 3.1.0 | MIT — "Copyright (c) 2026 Responsiv Pty. Ltd. (trading as October CMS)"; file headers say "Copyright 2025 Responsiv Pty. Ltd." | `rust/crates/october-rs/assets/larajax/3.1.0/framework.js`, `framework-bundle.js`, `framework.min.js`, `framework-bundle.min.js`, `LICENSE.md` (all from `dist/`) | npm `larajax@3.1.0` (`https://registry.npmjs.org/larajax/-/larajax-3.1.0.tgz`, integrity `sha512-OiD7WesB8+poksRze9FKefDd1ppAlypxIwjhGthThYm2PYQJDCs1LDmIQZqI+dOoxU7TiCRfhWVWESpI22lvfA==`); license text from `https://github.com/larajax/larajax` (`LICENSE.md`, commit `baa32dd`) because the npm tarball ships no license file | `{% framework %}` serves it (ADR 0010) |

Checked on 2026-12-04: `package.json` declares `MIT`; the repository's `LICENSE.md` is the MIT text
above. The `dist/` files are copied byte for byte; their SHA-256 sums are recorded in
`rust/crates/october-rs/assets/larajax/3.1.0/SHA256SUMS`.
