//! The live event stream.

use super::{S, Stage};
use crate::live::Shared;
use crate::machine::Machine;
use crate::runs::Ctx;
use crate::sse::{frame, ping};
use axum::body::Body;
use axum::extract::State;
use axum::http::header;
use axum::response::{IntoResponse, Response};
use futures_util::Stream;
use std::convert::Infallible;
use std::sync::{Arc, PoisonError};
use std::time::Duration;
use tokio::sync::broadcast::error::RecvError;

/// How often a stream without news says that it is still there.
const PING: Duration = Duration::from_secs(15);
/// How often the demo looks at its computer.
const LOOK: Duration = Duration::from_secs(2);

pub async fn live(State(app): S) -> Response {
    let live = match &app.stage {
        Stage::Project { live, .. } => live,
        Stage::Demo { ctx, .. } => return events(of_demo(ctx.clone())),
    };
    // Subscribed under the lock: no event is both in the snapshot and in the stream.
    let (snap, rx) = {
        let s = live.shared.lock().unwrap_or_else(PoisonError::into_inner);
        (
            serde_json::to_string(&*s).unwrap_or_default(),
            live.tx.subscribe(),
        )
    };
    let first = frame("snapshot", &snap);
    events(futures_util::stream::unfold(
        (Some(first), rx),
        |(first, mut rx)| async move {
            if let Some(f) = first {
                return Some((f, (None, rx)));
            }
            let out = match tokio::time::timeout(PING, rx.recv()).await {
                Err(_) => ping(),
                Ok(Ok(m)) => frame(&m.0, &m.1),
                Ok(Err(RecvError::Lagged(_))) => frame("reload", "true"),
                Ok(Err(RecvError::Closed)) => return None,
            };
            Some((out, (None, rx)))
        },
    ))
}

/// The demo's wave is over, but its computer is told live: what is saved in its settings shows there.
fn of_demo(ctx: Arc<Ctx>) -> impl Stream<Item = String> + Send + 'static {
    let machine = Machine::read(&ctx);
    let first = Shared {
        machine: machine.clone(),
        ..Shared::default()
    };
    let first = frame(
        "snapshot",
        &serde_json::to_string(&first).unwrap_or_default(),
    );
    futures_util::stream::unfold(
        (Some(first), machine, ctx),
        |(first, sent, ctx)| async move {
            if let Some(f) = first {
                return Some((f, (None, sent, ctx)));
            }
            for _ in 0..PING.as_secs() / LOOK.as_secs() {
                tokio::time::sleep(LOOK).await;
                let now = Machine::read(&ctx);
                if let (Some(new), Some(old)) = (&now, &sent)
                    && new.is_news(old)
                {
                    let text = serde_json::to_string(new).unwrap_or_default();
                    return Some((frame("machine", &text), (None, now, ctx)));
                }
            }
            Some((ping(), (None, sent, ctx)))
        },
    )
}

fn events(frames: impl Stream<Item = String> + Send + 'static) -> Response {
    let frames = futures_util::StreamExt::map(frames, Ok::<String, Infallible>);
    (
        [(header::CONTENT_TYPE, "text/event-stream")],
        Body::from_stream(frames),
    )
        .into_response()
}
