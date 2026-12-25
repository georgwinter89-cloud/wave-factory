//! The settings page's side: what holds, and the request that changes it.

use super::{S, json, off_thread};
use crate::ctx::Ctx;
use crate::settings::{self, Desk, Refusal};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

fn desk(ctx: &Ctx) -> Desk<'_> {
    Desk {
        computer: ctx.computer.as_ref(),
        red: &ctx.rules.red,
        name: &ctx.project.name,
        home: &ctx.home,
    }
}

pub async fn read(State(app): S) -> Response {
    off_thread(&app.clone(), move || {
        json(&desk(&app.standing.ctx()).answer())
    })
    .await
}

pub async fn save(State(app): S, body: Bytes) -> Response {
    // One at a time: two pages that save at once must see each other's changes.
    off_thread(&app.clone(), move || {
        settings::save(&desk(&app.standing.ctx()), &body).map_or_else(refused, |saved| json(&saved))
    })
    .await
}

/// Why nothing was changed, here and at the switches.
pub fn refused(why: Refusal) -> Response {
    let (status, errors) = match why {
        Refusal::Never(e) => (StatusCode::FORBIDDEN, e),
        Refusal::Stale(e) => (StatusCode::CONFLICT, e),
        Refusal::Wrong(e) => (StatusCode::UNPROCESSABLE_ENTITY, e),
        Refusal::Failed(e) => (StatusCode::INTERNAL_SERVER_ERROR, e),
    };
    (status, json(&json!({ "errors": errors }))).into_response()
}
