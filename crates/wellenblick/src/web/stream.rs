//! The live event stream.

use super::{S, Stage};
use crate::live::Shared;
use crate::locks::Lock;
use crate::machine::Machine;
use crate::sse::{frame, ping};
use crate::standing::Standing;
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
        Stage::Project(live) => live,
        Stage::Demo(wave) => return events(of_demo(app.standing.clone(), wave.locks())),
    };
    // Subscribed under the lock: no event is both in the snapshot and in the stream.
    let hides = app.standing.ctx().hides;
    let (snap, rx) = {
        let s = live.shared.lock().unwrap_or_else(PoisonError::into_inner);
        // What the rules of before have hidden is not enough any more. The watch begins anew with its next look, and tells
        // the page to load again.
        let snap = if s.hides == hides {
            serde_json::to_string(&*s)
        } else {
            serde_json::to_string(&Shared::default())
        };
        (snap.unwrap_or_default(), live.tx.subscribe())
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
fn of_demo(
    standing: Arc<Standing>,
    locks: Vec<Lock>,
) -> impl Stream<Item = String> + Send + 'static {
    let machine = Machine::read(&standing.ctx());
    let told = standing.version();
    let first = Shared {
        machine: machine.clone(),
        locks,
        ..Shared::default()
    };
    let first = frame(
        "snapshot",
        &serde_json::to_string(&first).unwrap_or_default(),
    );
    futures_util::stream::unfold(
        (Some(first), machine, told, standing),
        |(first, sent, told, standing)| async move {
            if let Some(f) = first {
                return Some((f, (None, sent, told, standing)));
            }
            for _ in 0..PING.as_secs() / LOOK.as_secs() {
                tokio::time::sleep(LOOK).await;
                let now = Machine::read(&standing.look());
                let version = standing.version();
                if version != told {
                    let text = serde_json::to_string(&standing.info()).unwrap_or_default();
                    return Some((frame("info", &text), (None, sent, version, standing)));
                }
                if Machine::is_news(&now, &sent) {
                    let text = serde_json::to_string(&now).unwrap_or_default();
                    return Some((frame("machine", &text), (None, now, told, standing)));
                }
            }
            Some((ping(), (None, sent, told, standing)))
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
