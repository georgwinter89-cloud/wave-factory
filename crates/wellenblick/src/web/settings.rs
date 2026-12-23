//! The settings page's side: what holds, and the only request that changes something.

use super::{App, S, json, off_thread};
use crate::settings::{self, Desk, Refusal};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

fn desk(app: &App) -> Desk<'_> {
    let ctx = app.stage.ctx();
    Desk {
        computer: ctx.computer.as_ref(),
        red: &ctx.rules.red,
        name: &ctx.project.name,
        home: &ctx.home,
    }
}

pub async fn read(State(app): S) -> Response {
    off_thread(&app.clone(), move || json(&desk(&app).answer())).await
}

pub async fn save(State(app): S, body: Bytes) -> Response {
    // One at a time: two pages that save at once must see each other's changes.
    off_thread(&app.clone(), move || {
        let (status, errors) = match settings::save(&desk(&app), &body) {
            Ok(saved) => return json(&saved),
            Err(Refusal::Never(e)) => (StatusCode::FORBIDDEN, e),
            Err(Refusal::Stale) => (StatusCode::CONFLICT, Vec::new()),
            Err(Refusal::Wrong(e)) => (StatusCode::UNPROCESSABLE_ENTITY, e),
            Err(Refusal::Failed(e)) => (StatusCode::INTERNAL_SERVER_ERROR, e),
        };
        (status, json(&json!({ "errors": errors }))).into_response()
    })
    .await
}
