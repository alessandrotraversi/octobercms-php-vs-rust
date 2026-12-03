//! The active theme and its router for HTTP handlers; the asset route (F02).

use std::sync::{Arc, OnceLock};

use laravel::http::File;
use laravel::prelude::*;

use crate::routing::Router;
use crate::theme::{Theme, path::percent_decode};

static ACTIVE: OnceLock<Arc<Router>> = OnceLock::new();

/// Installs the router (and its theme) built at startup. Later calls are ignored.
pub fn set_active(router: Arc<Router>) {
    let _ = ACTIVE.set(router);
}

/// The active theme, if `serve` installed one.
pub fn active() -> Option<Arc<Theme>> {
    ACTIVE.get().map(|router| Arc::clone(router.theme()))
}

/// The active router, if `serve` installed one.
pub fn router() -> Option<Arc<Router>> {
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
