//! The switches' side: what the project's notes say, and the request that changes one entry of them.

use super::settings::refused;
use super::{App, S, json, off_thread};
use crate::notes::{self, Desk};
use axum::body::Bytes;
use axum::extract::State;
use axum::response::Response;

fn desk(app: &App) -> Desk<'_> {
    let ctx = app.stage.ctx();
    Desk {
        computer: ctx.computer.as_ref(),
        red: &ctx.rules.red,
    }
}

pub async fn read(State(app): S) -> Response {
    off_thread(&app.clone(), move || json(&desk(&app).answer())).await
}

pub async fn save(State(app): S, body: Bytes) -> Response {
    // One at a time, as the settings: a second click must see what the first one changed.
    off_thread(&app.clone(), move || {
        notes::save(&desk(&app), &body).map_or_else(refused, |saved| json(&saved))
    })
    .await
}
