//! What every request must pass and every answer carries.

use axum::extract::{Request, State};
use axum::http::{HeaderName, HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

/// Only this program's own files run, and nothing leaves for another host.
const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; \
                   connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

const HEADERS: [(HeaderName, HeaderValue); 6] = [
    (
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CSP),
    ),
    (
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    ),
    (
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    ),
    (header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY")),
    (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
    (
        HeaderName::from_static("cross-origin-resource-policy"),
        HeaderValue::from_static("same-origin"),
    ),
];

/// A foreign page can point its own host name at 127.0.0.1 and then read answers as if they were its own; the Host
/// header gives it away.
pub async fn guard(State(port): State<u16>, request: Request, next: Next) -> Response {
    let asks_itself = !request.uri().path().starts_with("/api/") || is_own_page(&request, port);
    let mut response = if is_addressed(&request, port) && asks_itself {
        next.run(request).await
    } else {
        StatusCode::FORBIDDEN.into_response()
    };
    response.headers_mut().extend(HEADERS);
    response
}

fn is_addressed(request: &Request, port: u16) -> bool {
    let mut hosts = request.headers().get_all(header::HOST).iter();
    let host = hosts.next().and_then(|h| h.to_str().ok()).unwrap_or("");
    hosts.next().is_none() && is_local(host, port)
}

/// Whether the page itself or its user asks. Another site could not read the answer, but it could keep the computer
/// busy with reading transcripts. The browser names who asks; a request without these headers comes from no page.
fn is_own_page(request: &Request, port: u16) -> bool {
    let all = |name: &str, good: fn(&str, u16) -> bool| {
        let mut values = request.headers().get_all(name).iter();
        values.all(|v| v.to_str().is_ok_and(|v| good(v, port)))
    };
    all("sec-fetch-site", |v, _| matches!(v, "same-origin" | "none"))
        && all("origin", |v, port| {
            v.strip_prefix("http://")
                .is_some_and(|host| is_local(host, port))
        })
}

fn is_local(host: &str, port: u16) -> bool {
    host.rsplit_once(':')
        .is_some_and(|(name, p)| matches!(name, "127.0.0.1" | "localhost") && p == port.to_string())
}
