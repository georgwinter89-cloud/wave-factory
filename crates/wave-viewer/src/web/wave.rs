//! What a wave left behind: its agents' reports, its changes and tests, and the project's documents.

use super::{AgentQ, S, Stage, in_turn, json, off_thread, on_run, with_run};
use crate::changes::{self, Wave, writers};
use crate::ctx::Ctx;
use crate::discover::valid_agent;
use crate::documents;
use crate::live::now_ms;
use crate::messages::{LaneFiles, Talk};
use crate::report as reports;
use crate::runs;
use crate::source::Source;
use crate::testfile;
use axum::extract::{Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};

pub async fn report(State(app): S, Query(q): Query<AgentQ>) -> Response {
    if !valid_agent(&q.id) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    on_run(app, q.run, move |ctx, src| {
        let red = &ctx.rules.red;
        let found = runs::describe(red, src, now_ms());
        match reports::of(red, src, &found, &q.id) {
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

pub async fn list(State(app): S, Query(q): Query<ChangesQ>) -> Response {
    on_run(app, q.run, move |ctx, src| {
        let red = &ctx.rules.red;
        let wave = Wave::read(&ctx.project, src, &runs::describe(red, src, now_ms()));
        if q.file.is_none() && q.id.is_none() {
            return json(&wave.files(red));
        }
        let mut list = wave.patches(red, src, q.file.as_deref(), q.id.as_deref());
        let addresses = std::mem::take(&mut list.addresses);
        ctx.kept.remember_addresses(src.id(), addresses);
        json(&list)
    })
    .await
}

#[derive(Deserialize)]
pub struct PictureQ {
    run: String,
    key: String,
}

/// A picture that a change gave the address of. A drawing can hold scripts: whoever opens the address by itself gets a page
/// that may do nothing.
const PICTURE_CSP: &str =
    "default-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; sandbox";

pub async fn picture(State(app): S, Query(q): Query<PictureQ>) -> Response {
    let answer = |picture| match picture {
        Some((kind, bytes)) => {
            let headers = [
                (header::CONTENT_TYPE, kind),
                (header::CONTENT_SECURITY_POLICY, PICTURE_CSP),
            ];
            (headers, bytes).into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    };
    // One that is remembered need not wait behind an answer that reads a whole wave.
    let (run, key, own) = (q.run.clone(), q.key.clone(), app.clone());
    let quick = in_turn(&app.quick, move || {
        with_run(&own, &run, |ctx, src| changes::remembered(ctx, src, &key))
    });
    if let Some(found) = quick.await.flatten().flatten() {
        return answer(found);
    }
    on_run(app, q.run, move |ctx, src| {
        answer(changes::picture(ctx, src, &q.key))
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
        // Settings that cannot be read say nothing about this project.
        let settings = ctx.computer.settings().ok();
        // The list of protected projects names their main checkouts.
        let protected = settings.map(|s| s.protects(&ctx.project.checkout));
        json(&log.answer(protected, &writers(src, &found.agents, found.run.live)))
    })
    .await
}

/// What the events do not say of a wave's messages: how the record is, and the files of the lanes.
#[derive(Serialize)]
struct Messages {
    #[serde(flatten)]
    talk: Talk,
    #[serde(flatten)]
    files: LaneFiles,
}

pub async fn messages(State(app): S, Query(q): Query<RunQ>) -> Response {
    on_run(app, q.run, |ctx, src| {
        let red = &ctx.rules.red;
        let found = runs::describe(red, src, now_ms());
        let talk = src.talk(&found.plan.wave);
        let files = Wave::read(&ctx.project, src, &found).lane_files(red, &found.plan, &talk);
        json(&Messages { talk, files })
    })
    .await
}

#[derive(Deserialize)]
pub struct TestQ {
    run: String,
    #[serde(rename = "crate", default)]
    krate: String,
    #[serde(default)]
    target: String,
    #[serde(default)]
    name: String,
}

pub async fn testfile(State(app): S, Query(q): Query<TestQ>) -> Response {
    on_run(app, q.run, move |ctx, src| {
        let red = &ctx.rules.red;
        let log = src.tests(&runs::describe(red, src, now_ms()).plan.wave);
        let ran = log.newest(&q.krate, &q.target, &q.name);
        match ran.and_then(|ran| testfile::answer(&ctx.project, red, src, &ran)) {
            Some(answer) => json(&answer),
            None => StatusCode::NOT_FOUND.into_response(),
        }
    })
    .await
}

#[derive(Deserialize)]
pub struct DocumentQ {
    /// None before the first wave: the documents are the project's own, and a wave only adds its plan to them.
    run: Option<String>,
    key: String,
}

pub async fn document(State(app): S, Query(q): Query<DocumentQ>) -> Response {
    let DocumentQ { run, key } = q;
    let Some(run) = run else {
        return off_thread(&app.clone(), move || {
            let ctx = app.standing.ctx();
            match &app.stage {
                Stage::Demo(wave) => opened(&ctx, &|file| wave.document(file), &key, ""),
                Stage::Project(_) => {
                    let root = &ctx.project.root;
                    opened(&ctx, &|file| documents::open(root, file), &key, "")
                }
            }
        })
        .await;
    };
    on_run(app, run, move |ctx, src| {
        let wave = runs::describe(&ctx.rules.red, src, now_ms()).plan.wave;
        opened(ctx, &|file| src.document(file), &key, &wave)
    })
    .await
}

fn opened(ctx: &Ctx, open: documents::Open, key: &str, wave: &str) -> Response {
    match documents::opened(open, key, wave) {
        Some(file) => json(&documents::read(&ctx.rules.red, open, file)),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
