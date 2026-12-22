//! The HTTP side: the page, the run list, replays, one agent's timeline and the live event stream.

use crate::discover::{self, valid_agent, valid_run};
use crate::guard;
use crate::live::{Live, now_ms};
use crate::model::RunInfo;
use crate::page;
use crate::runs::{self, Ctx, Snapshot};
use crate::source::Files;
use crate::sse::{frame, ping};
use axum::Router;
use axum::body::Body;
use axum::extract::{Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::sync::Semaphore;
use tokio::sync::broadcast::error::RecvError;

/// What is shown: a project, live and past, or the invented wave.
pub enum Stage {
    Project { ctx: Arc<Ctx>, live: Live },
    Demo(Box<Snapshot>),
}

/// What the page asks for first.
#[derive(Serialize)]
pub struct Info {
    pub demo: bool,
    /// The language named on the command line, or empty.
    pub lang: String,
    pub project: String,
    pub devices: Vec<DeviceInfo>,
    pub gate_b: bool,
    pub release: bool,
    pub notes: Vec<crate::say::Say>,
}

#[derive(Serialize)]
pub struct DeviceInfo {
    pub name: String,
    pub note: String,
}

pub struct App {
    stage: Stage,
    info: Info,
    /// Finished runs of the list, by id and the time of their record.
    list: Mutex<HashMap<String, (i64, Option<RunInfo>)>>,
    /// Replays that cannot change any more.
    replays: Mutex<HashMap<String, Arc<String>>>,
    /// Lets one request at a time read transcripts: a wave is using the computer too.
    reading: Arc<Semaphore>,
}

type S = State<Arc<App>>;

/// The replays kept in memory; each can be several megabytes.
const REPLAYS: usize = 6;

pub fn router(stage: Stage, info: Info, port: u16) -> Router {
    let app = App {
        stage,
        info,
        list: Mutex::default(),
        replays: Mutex::default(),
        reading: Arc::new(Semaphore::new(1)),
    };
    Router::new()
        .route("/", get(page::index))
        .route("/app/{*file}", get(page::asset))
        .route("/api/info", get(info_json))
        .route("/api/runs", get(list_runs))
        .route("/api/replay", get(replay))
        .route("/api/agent", get(agent))
        .route("/api/live", get(live_stream))
        .with_state(Arc::new(app))
        .layer(axum::middleware::from_fn_with_state(port, guard::guard))
}

fn json<T: Serialize>(v: &T) -> Response {
    match serde_json::to_string(v) {
        Ok(s) => json_text(s),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn json_text(s: String) -> Response {
    ([(header::CONTENT_TYPE, "application/json")], s).into_response()
}

/// Reads files away from the threads that serve the page.
async fn off_thread(app: &App, work: impl FnOnce() -> Response + Send + 'static) -> Response {
    let failed = || StatusCode::INTERNAL_SERVER_ERROR.into_response();
    let Ok(turn) = app.reading.clone().acquire_owned().await else {
        return failed();
    };
    let work = move || {
        // Held by the work itself: it goes on when the page has stopped waiting for it.
        let _turn = turn;
        work()
    };
    tokio::task::spawn_blocking(work)
        .await
        .unwrap_or_else(|_| failed())
}

async fn info_json(State(app): S) -> Response {
    json(&app.info)
}

async fn list_runs(State(app): S) -> Response {
    off_thread(&app.clone(), move || match &app.stage {
        Stage::Demo(snap) => json(&[&snap.run]),
        Stage::Project { ctx, .. } => json(&runs_of(&app, ctx)),
    })
    .await
}

/// Every wave of the project, the newest first.
fn runs_of(app: &App, ctx: &Ctx) -> Vec<RunInfo> {
    let now = now_ms();
    let mut out = Vec::new();
    for rd in ctx.runs() {
        let stamp = rd.record.as_ref().map(|p| discover::mtime_ms(p));
        let mut list = app.list.lock().unwrap_or_else(PoisonError::into_inner);
        if let (Some(at), Some((seen, info))) = (stamp, list.get(&rd.id))
            && at == *seen
        {
            out.extend(info.clone());
            continue;
        }
        let info = ctx
            .is_ours(&rd)
            .then(|| runs::describe(&ctx.rules.red, &Files { ctx, rd: &rd }, now).run);
        if let Some(at) = stamp {
            list.insert(rd.id.clone(), (at, info.clone()));
        }
        out.extend(info);
    }
    // A run without a record whose start the desk's transcript does not tell has only its last change.
    out.sort_by_key(|r| std::cmp::Reverse(if r.start > 0 { r.start } else { r.end }));
    out
}

#[derive(Deserialize)]
struct ReplayQ {
    run: String,
    /// Hours to show after the wave's end.
    #[serde(default)]
    after: i64,
}

async fn replay(State(app): S, Query(q): Query<ReplayQ>) -> Response {
    off_thread(&app.clone(), move || match &app.stage {
        Stage::Demo(snap) if snap.run.id == q.run => json(snap),
        Stage::Demo(_) => StatusCode::NOT_FOUND.into_response(),
        Stage::Project { ctx, .. } => replay_of(&app, ctx, &q),
    })
    .await
}

fn replay_of(app: &App, ctx: &Ctx, q: &ReplayQ) -> Response {
    let after = q.after.clamp(0, 72) * 3600 * 1000;
    let key = format!("{}|{after}", q.run);
    let kept = app
        .replays
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&key)
        .cloned();
    if let Some(hit) = kept {
        return json_text(hit.as_ref().clone());
    }
    let Some(rd) = find(ctx, &q.run) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let now = now_ms();
    let snap = runs::snapshot(&ctx.rules, &Files { ctx, rd: &rd }, after, now);
    let Ok(body) = serde_json::to_string(&snap) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    // While the time after the wave is still running, more can happen in it.
    if rd.record.is_some() && now > snap.run.end.saturating_add(after) {
        let mut kept = app.replays.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.len() >= REPLAYS {
            kept.clear();
        }
        kept.insert(key, Arc::new(body.clone()));
    }
    json_text(body)
}

fn find(ctx: &Ctx, id: &str) -> Option<discover::RunDir> {
    let rd = valid_run(id).then(|| ctx.runs().into_iter().find(|d| d.id == id))??;
    ctx.is_ours(&rd).then_some(rd)
}

#[derive(Deserialize)]
struct AgentQ {
    run: String,
    id: String,
}

async fn agent(State(app): S, Query(q): Query<AgentQ>) -> Response {
    off_thread(&app.clone(), move || {
        let Stage::Project { ctx, .. } = &app.stage else {
            return StatusCode::NOT_FOUND.into_response();
        };
        if !valid_agent(&q.id) {
            return StatusCode::BAD_REQUEST.into_response();
        }
        match find(ctx, &q.run) {
            Some(rd) => json(&runs::parse_agent(&ctx.rules, &Files { ctx, rd: &rd }, &q.id).1),
            None => StatusCode::NOT_FOUND.into_response(),
        }
    })
    .await
}

async fn live_stream(State(app): S) -> Response {
    let Stage::Project { live, .. } = &app.stage else {
        return StatusCode::NOT_FOUND.into_response();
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
    let stream = futures_util::stream::unfold((Some(first), rx), |(first, mut rx)| async move {
        if let Some(f) = first {
            return Some((Ok::<String, Infallible>(f), (None, rx)));
        }
        let out = match tokio::time::timeout(Duration::from_secs(15), rx.recv()).await {
            Err(_) => ping(),
            Ok(Ok(m)) => frame(&m.0, &m.1),
            Ok(Err(RecvError::Lagged(_))) => frame("reload", "true"),
            Ok(Err(RecvError::Closed)) => return None,
        };
        Some((Ok(out), (None, rx)))
    });
    (
        [(header::CONTENT_TYPE, "text/event-stream")],
        Body::from_stream(stream),
    )
        .into_response()
}
