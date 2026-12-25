//! What a wave left behind: its agents' reports, its changes and tests, and the project's documents.

use super::{AgentQ, S, in_turn, json, on_run, with_run};
use crate::changes::{self, Wave, writers};
use crate::discover::valid_agent;
use crate::documents;
use crate::live::now_ms;
use crate::report as reports;
use crate::runs;
use crate::testfile;
use axum::extract::{Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;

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
    run: String,
    key: String,
}

pub async fn document(State(app): S, Query(q): Query<DocumentQ>) -> Response {
    on_run(app, q.run, move |ctx, src| {
        let red = &ctx.rules.red;
        let wave = runs::describe(red, src, now_ms()).plan.wave;
        match documents::opened(src, &q.key, &wave) {
            Some(file) => json(&documents::read(red, src, file)),
            None => StatusCode::NOT_FOUND.into_response(),
        }
    })
    .await
}
