//! The page's files, built into the program.

use axum::extract::Path;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};

const HTML: &str = "text/html; charset=utf-8";
const CSS: &str = "text/css; charset=utf-8";
const JS: &str = "text/javascript; charset=utf-8";

macro_rules! files {
    ($($name:literal: $mime:expr,)*) => {
        &[$(($name, $mime, include_str!(concat!("../web/", $name)))),*]
    };
}

pub const FILES: &[(&str, &str, &str)] = files! {
    "style.css": CSS,
    "notes.css": CSS,
    "messages.css": CSS,
    "narrow.css": CSS,
    "lang/en.js": JS,
    "lang/en-notes.js": JS,
    "lang/en-messages.js": JS,
    "lang/de.js": JS,
    "lang/de-notes.js": JS,
    "lang/de-messages.js": JS,
    "util.js": JS,
    "words.js": JS,
    "layout.js": JS,
    "racks.js": JS,
    "stations.js": JS,
    "routes.js": JS,
    "skeleton.js": JS,
    "draw.js": JS,
    "people.js": JS,
    "context.js": JS,
    "computer.js": JS,
    "parts.js": JS,
    "slots.js": JS,
    "machines.js": JS,
    "balls.js": JS,
    "state.js": JS,
    "messages.js": JS,
    "ticker.js": JS,
    "held.js": JS,
    "panels.js": JS,
    "camera.js": JS,
    "focus.js": JS,
    "asked.js": JS,
    "pieces.js": JS,
    "large.js": JS,
    "sort.js": JS,
    "report.js": JS,
    "diff.js": JS,
    "pictures.js": JS,
    "changes.js": JS,
    "tests.js": JS,
    "testfile.js": JS,
    "messages-files.js": JS,
    "markdown.js": JS,
    "notes.js": JS,
    "notes-page.js": JS,
    "notes-plans.js": JS,
    "notes-side.js": JS,
    "documents.js": JS,
    "settings.js": JS,
    "settings-machine.js": JS,
    "settings-project.js": JS,
    "settings-page.js": JS,
    "still.js": JS,
    "live.js": JS,
    "replay.js": JS,
    "input.js": JS,
    "head.js": JS,
    "app.js": JS,
};

pub async fn index() -> Response {
    (
        [(header::CONTENT_TYPE, HTML)],
        include_str!("../web/index.html"),
    )
        .into_response()
}

pub async fn asset(Path(file): Path<String>) -> Response {
    match FILES.iter().find(|(name, _, _)| *name == file) {
        Some((_, mime, body)) => ([(header::CONTENT_TYPE, *mime)], *body).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
