//! The HTTP side: the page, the run list, replays, one agent's timeline and the live event stream. What a wave left
//! behind is in `web/wave.rs`, the settings are in `web/settings.rs`, the switches in `web/notes.rs`.

mod notes;
mod settings;
mod stream;
mod wave;

use crate::ctx::Ctx;
use crate::demo::Demo;
use crate::discover::{self, valid_agent, valid_run};
use crate::guard;
use crate::live::{Live, now_ms};
use crate::model::RunInfo;
use crate::page;
use crate::runs;
use crate::source::{Files, Source};
use crate::standing::Standing;
use axum::Router;
use axum::extract::{DefaultBodyLimit, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::Semaphore;

/// What is shown: a project, live and past, or the invented wave.
pub enum Stage {
    Project(Live),
    Demo(Box<Demo>),
}

pub struct App {
    stage: Stage,
    standing: Arc<Standing>,
    /// Lets one request at a time read transcripts: a wave is using the computer too.
    reading: Arc<Semaphore>,
    /// What is found at once need not wait behind that.
    quick: Arc<Semaphore>,
}

/// How many quick answers are looked up at once.
const QUICK: usize = 4;

type S = State<Arc<App>>;

pub fn router(stage: Stage, standing: Arc<Standing>, port: u16) -> Router {
    let app = App {
        stage,
        standing,
        reading: Arc::new(Semaphore::new(1)),
        quick: Arc::new(Semaphore::new(QUICK)),
    };
    Router::new()
        .route("/", get(page::index))
        .route("/app/{*file}", get(page::asset))
        .route("/api/info", get(info_json))
        .route("/api/runs", get(list_runs))
        .route("/api/replay", get(replay))
        .route("/api/agent", get(agent))
        .route("/api/live", get(stream::live))
        .route("/api/report", get(wave::report))
        .route("/api/changes", get(wave::list))
        .route("/api/picture", get(wave::picture))
        .route("/api/tests", get(wave::tests))
        .route("/api/messages", get(wave::messages))
        .route("/api/testfile", get(wave::testfile))
        .route("/api/document", get(wave::document))
        .route("/api/settings", get(settings::read).post(settings::save))
        .route("/api/notes", get(notes::read).post(notes::save))
        // Of all requests only a change of the settings or the notes has a body.
        .layer(DefaultBodyLimit::max(64 << 10))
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
    let done = in_turn(&app.reading, work).await;
    done.unwrap_or_else(|| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

/// None when the work broke.
async fn in_turn<T: Send + 'static>(
    turns: &Arc<Semaphore>,
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let turn = turns.clone().acquire_owned().await.ok()?;
    let work = move || {
        // Held by the work itself: it goes on when the page has stopped waiting for it.
        let _turn = turn;
        work()
    };
    tokio::task::spawn_blocking(work).await.ok()
}

async fn info_json(State(app): S) -> Response {
    json(&app.standing.info())
}

async fn list_runs(State(app): S) -> Response {
    off_thread(&app.clone(), move || {
        let ctx = app.standing.ctx();
        match &app.stage {
            Stage::Demo(wave) => json(&[wave.snapshot(&ctx.rules).run]),
            Stage::Project(_) => json(&runs_of(&ctx)),
        }
    })
    .await
}

/// Every wave of the project, the newest first.
fn runs_of(ctx: &Ctx) -> Vec<RunInfo> {
    let now = now_ms();
    let mut out = Vec::new();
    for rd in ctx.runs() {
        let stamp = rd.record.as_ref().map(|p| discover::mtime_ms(p));
        if let Some(info) = stamp.and_then(|at| ctx.kept.listed(&rd.id, at)) {
            out.extend(info);
            continue;
        }
        let info = ctx
            .is_ours(&rd)
            .then(|| runs::describe(&ctx.rules.red, &Files { ctx, rd: &rd }, now).run);
        if let Some(at) = stamp {
            ctx.kept.list(&rd.id, at, info.clone());
        }
        out.extend(info);
    }
    out.sort_by_key(|r| std::cmp::Reverse(runs::began(r)));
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
    off_thread(&app.clone(), move || {
        let ctx = app.standing.ctx();
        match &app.stage {
            Stage::Demo(wave) if wave.id() == q.run => json(&wave.snapshot(&ctx.rules)),
            Stage::Demo(_) => StatusCode::NOT_FOUND.into_response(),
            Stage::Project(_) => replay_of(&ctx, &q),
        }
    })
    .await
}

fn replay_of(ctx: &Ctx, q: &ReplayQ) -> Response {
    let after = q.after.clamp(0, 72) * 3600 * 1000;
    let key = format!("{}|{after}", q.run);
    if let Some(hit) = ctx.kept.replay(&key) {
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
        ctx.kept.keep_replay(key, body.clone());
    }
    json_text(body)
}

fn find(ctx: &Ctx, id: &str) -> Option<discover::RunDir> {
    // The only error is that there is none.
    valid_run(id).then(|| ctx.wave(id).ok())?
}

#[derive(Deserialize)]
struct AgentQ {
    run: String,
    id: String,
}

async fn agent(State(app): S, Query(q): Query<AgentQ>) -> Response {
    if !valid_agent(&q.id) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    on_run(app, q.run, move |ctx, src| {
        json(&runs::parse_agent(&ctx.rules, src, &q.id).1)
    })
    .await
}

/// Answers from what is kept of one run; 404 when there is no such run.
async fn on_run(
    app: Arc<App>,
    run: String,
    answer: impl FnOnce(&Ctx, &dyn Source) -> Response + Send + 'static,
) -> Response {
    off_thread(&app.clone(), move || {
        let answer = with_run(&app, &run, answer);
        answer.unwrap_or_else(|| StatusCode::NOT_FOUND.into_response())
    })
    .await
}

/// None when there is no such run.
fn with_run<T>(app: &App, run: &str, work: impl FnOnce(&Ctx, &dyn Source) -> T) -> Option<T> {
    let ctx = app.standing.ctx();
    match &app.stage {
        Stage::Demo(wave) => (wave.id() == run).then(|| work(&ctx, &**wave)),
        Stage::Project(_) => {
            let rd = find(&ctx, run)?;
            Some(work(&ctx, &Files { ctx: &ctx, rd: &rd }))
        }
    }
}
