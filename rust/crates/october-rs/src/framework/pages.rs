//! The fallback route: every request no other route took goes to the page router and the render
//! pipeline (F04, F05, F07; ADR 0007, ADR 0008). Components read the database through `DbStore`.

use laravel::http::{Json, Method};
use laravel::prelude::*;
use laravel::view::Html;

use super::store::DbStore;
use crate::ajax;
use crate::render::{NOT_FOUND_BODY, Reply};

pub async fn page(request: Request) -> Response {
    // Kubernetes probes are not visitors: they are left out of the access log.
    let probe = request
        .header("user-agent")
        .is_some_and(|agent| agent.starts_with("kube-probe/"));
    let response = serve(request).await;
    // One access line per page or AJAX request, inside the framework's request span (method,
    // path, id). The E2E suite reads it to see that every pod served requests (F13, ADR 0020).
    if !probe {
        tracing::info!(target: "october_rs::access", status = response.status().as_u16(), "served");
    }
    response
}

async fn serve(request: Request) -> Response {
    let Some(engine) = super::theme::engine() else {
        return (StatusCode::NOT_FOUND, NOT_FOUND_BODY).into_response();
    };
    let path = request.path().to_owned();
    if request.method() == Method::POST && request.header(ajax::HANDLER_HEADER).is_some() {
        return ajax_reply(engine, path, &request).await;
    }
    respond(engine.reply(&path, &DbStore).await)
}

/// AJAX handlers run in their own task with a 5 s limit: a panic or a timeout becomes a generic
/// error and the server keeps serving (PRD F08). CSRF and the 1 MB body limit are checked by
/// middleware before this runs.
async fn ajax_reply(
    engine: std::sync::Arc<crate::render::Engine>,
    path: String,
    request: &Request,
) -> Response {
    let body = request
        .content()
        .map(|bytes| bytes.to_vec())
        .unwrap_or_default();
    let parsed = ajax::AjaxRequest::parse(|name| request.header(name), &body);
    let response = match parsed {
        Err(message) => ajax::AjaxResponse::error(400, message),
        Ok(parsed) => {
            let task =
                laravel::task::spawn(async move { engine.ajax(&path, &parsed, &DbStore).await });
            match laravel::task::timeout(std::time::Duration::from_secs(5), task).await {
                Ok(Ok(response)) => response,
                Ok(Err(_panic)) => {
                    tracing::error!(target: "october_rs::ajax", "the AJAX handler panicked");
                    ajax::AjaxResponse::fatal(500, crate::render::GENERIC_ERROR)
                }
                Err(_timeout) => {
                    tracing::error!(target: "october_rs::ajax", "the AJAX handler took longer than 5 s");
                    ajax::AjaxResponse::fatal(500, crate::render::GENERIC_ERROR)
                }
            }
        }
    };
    let status = StatusCode::from_u16(response.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    (status, Json(response.to_value()))
        .into_response()
        .with_header("x-ajax-response", "1")
}

/// `GET /october-rs/larajax/{version}/{file}`: the vendored Larajax client (ADR 0010).
pub async fn client(Params((version, file)): Params<(String, String)>) -> Response {
    let body: &'static [u8] = match (version.as_str(), file.as_str()) {
        (ajax::CLIENT_VERSION, "framework.min.js") => ajax::CLIENT_JS,
        (ajax::CLIENT_VERSION, "framework-bundle.min.js") => ajax::CLIENT_BUNDLE_JS,
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    (StatusCode::OK, body.to_vec())
        .into_response()
        .with_header("content-type", "text/javascript; charset=utf-8")
        .with_header("cache-control", "public, max-age=31536000, immutable")
}

fn respond(reply: Reply) -> Response {
    let status = StatusCode::from_u16(reply.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let response = if reply.html {
        (status, Html::raw(reply.body)).into_response()
    } else {
        (status, reply.body).into_response()
    };
    let mut response = match reply.request_id {
        Some(id) => response.with_header("x-request-id", id),
        None => response,
    };
    // Headers from the page's `resources` component (validated when it ran, F14).
    for (name, value) in reply.headers {
        response = response.with_header(name, value);
    }
    response
}
