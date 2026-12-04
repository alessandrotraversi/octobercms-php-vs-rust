//! The fallback route: every request no other route took goes to the page router and the render
//! pipeline (F04, F05; ADR 0007, ADR 0008).

use laravel::prelude::*;
use laravel::view::Html;

use crate::render::{NOT_FOUND_BODY, Reply};

pub async fn page(request: Request) -> Response {
    let Some(engine) = super::theme::engine() else {
        return (StatusCode::NOT_FOUND, NOT_FOUND_BODY).into_response();
    };
    let path = request.path().to_owned();
    // Rendering reads files and runs templates: keep it off the async workers.
    let reply = laravel::task::spawn_blocking(move || engine.reply(&path)).await;
    match reply {
        Ok(reply) => respond(reply),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn respond(reply: Reply) -> Response {
    let status = StatusCode::from_u16(reply.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let response = if reply.html {
        (status, Html::raw(reply.body)).into_response()
    } else {
        (status, reply.body).into_response()
    };
    match reply.request_id {
        Some(id) => response.with_header("x-request-id", id),
        None => response,
    }
}
