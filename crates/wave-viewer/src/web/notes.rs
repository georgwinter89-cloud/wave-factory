//! The switches' side: what the project's notes say, and the request that changes one entry of them.

use super::settings::refused;
use super::{S, in_turn, json, json_text, off_thread};
use crate::ctx::Ctx;
use crate::notes::{self, Desk};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use std::sync::Arc;

fn desk(ctx: &Ctx) -> Desk<'_> {
    Desk {
        computer: ctx.computer.as_ref(),
        red: &ctx.rules.red,
    }
}

/// The page asks every few seconds: as long as nothing changed that the answer comes from, it is the one of before.
pub async fn read(State(app): S) -> Response {
    let standing = app.standing.clone();
    let hit = in_turn(&app.quick, move || kept(&standing.ctx()).ok()).await;
    if let Some(body) = hit.flatten() {
        return json_text(body.as_ref().clone());
    }
    off_thread(&app.clone(), move || {
        let ctx = app.standing.ctx();
        // Another page may have asked while this one waited.
        let stamp = match kept(&ctx) {
            Ok(body) => return json_text(body.as_ref().clone()),
            Err(stamp) => stamp,
        };
        let Ok(body) = serde_json::to_string(&desk(&ctx).answer()) else {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        };
        // What changed while it was made may be in it or not.
        if let Some(stamp) = stamp.filter(|stamp| ctx.computer.stamp().as_ref() == Some(stamp)) {
            ctx.kept.keep_notes(stamp, Arc::new(body.clone()));
        }
        json_text(body)
    })
    .await
}

/// The answer that still holds, else the stamp to keep a new one with.
fn kept(ctx: &Ctx) -> Result<Arc<String>, Option<String>> {
    let stamp = ctx.computer.stamp();
    let body = stamp.as_ref().and_then(|stamp| ctx.kept.notes(stamp));
    body.ok_or(stamp)
}

pub async fn save(State(app): S, body: Bytes) -> Response {
    // One at a time, as the settings: a second click must see what the first one changed.
    off_thread(&app.clone(), move || {
        notes::save(&desk(&app.standing.ctx()), &body).map_or_else(refused, |saved| json(&saved))
    })
    .await
}
