//! The active render engine (theme, router) for HTTP handlers; the asset route (F02).

use std::sync::{Arc, OnceLock};

use laravel::http::File;
use laravel::prelude::*;

use crate::render::Engine;
use crate::theme::{Theme, path::percent_decode};

static ACTIVE: OnceLock<Arc<Engine>> = OnceLock::new();

/// Installs the render engine (with its router and theme) built at startup. Later calls are ignored.
pub fn set_active(engine: Arc<Engine>) {
    let _ = ACTIVE.set(engine);
}

/// The active theme, if `serve` installed one.
pub fn active() -> Option<Arc<Theme>> {
    ACTIVE.get().map(|engine| Arc::clone(engine.theme()))
}

/// The active render engine, if `serve` installed one.
pub fn engine() -> Option<Arc<Engine>> {
    ACTIVE.get().cloned()
}

/// `GET /themes/{theme}/assets/{*path}`: a file under the active theme's `assets/` folder.
/// Anything that would leave that folder is a 404 and a security log line (ADR 0005).
pub async fn asset(Params((theme_name, path)): Params<(String, String)>) -> Response {
    let Some(theme) = active() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if theme_name != theme.name() {
        return StatusCode::NOT_FOUND.into_response();
    }
    // One canonicalize call: cheap enough to run on the request task.
    match theme.asset(&percent_decode(&path)) {
        Ok(file) => File::new(file).into_response(),
        Err(error) => {
            if error.is_security_event() {
                tracing::warn!(target: "security", requested = %path, "refused asset path outside the theme");
            }
            StatusCode::NOT_FOUND.into_response()
        }
    }
}
