//! What a wave left behind: its agents' reports, its changes and tests, and the project's documents.

use super::{AgentQ, S, json, on_run};
use crate::changes::{Wave, writers};
use crate::discover::valid_agent;
use crate::documents;
use crate::launch;
use crate::live::now_ms;
use crate::report as reports;
use crate::runs;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;

pub async fn report(State(app): S, Query(q): Query<AgentQ>) -> Response {
    if !valid_agent(&q.id) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    on_run(app, q.run, move |ctx, src| {
        let args = launch::args_of(src.record().as_ref(), src.launch().as_ref());
        match reports::of(&ctx.rules.red, src, args.as_ref(), &q.id) {
            Some(report) => json(&report),
            None => StatusCode::NOT_FOUND.into_response(),
        }
    })
    .await
}

#[derive(Deserialize)]
pub struct ChangesQ {
    run: String,
    file: Option<String>,
    id: Option<String>,
}

pub async fn changes(State(app): S, Query(q): Query<ChangesQ>) -> Response {
    on_run(app, q.run, move |ctx, src| {
        let red = &ctx.rules.red;
        let found = runs::describe(red, src, now_ms());
        let (run, agents) = (&found.run, &found.agents);
        let since = runs::live_since(run);
        let wave = Wave::read(&ctx.project, src, &found.plan, agents, run.live, since);
        if q.file.is_none() && q.id.is_none() {
            return json(&wave.files(red));
        }
        json(&wave.patches(red, src, q.file.as_deref(), q.id.as_deref()))
    })
    .await
}

#[derive(Deserialize)]
pub struct RunQ {
    run: String,
}

pub async fn tests(State(app): S, Query(q): Query<RunQ>) -> Response {
    on_run(app, q.run, |ctx, src| {
        let found = runs::describe(&ctx.rules.red, src, now_ms());
        let log = src.tests(&found.plan.wave);
        json(&log.answer(&writers(src, &found.agents, found.run.live)))
    })
    .await
}

#[derive(Deserialize)]
pub struct DocumentQ {
    run: String,
    key: String,
}

pub async fn document(State(app): S, Query(q): Query<DocumentQ>) -> Response {
    on_run(app, q.run, move |ctx, src| {
        let red = &ctx.rules.red;
        let wave = runs::describe(red, src, now_ms()).plan.wave;
        match documents::file_of(&q.key, &wave) {
            Some(file) => json(&documents::read(red, src, file)),
            None => StatusCode::NOT_FOUND.into_response(),
        }
    })
    .await
}
