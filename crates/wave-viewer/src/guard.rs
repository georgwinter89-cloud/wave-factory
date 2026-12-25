//! What every request must pass and every answer carries.

use crate::peer;
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{HeaderName, HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use std::net::{Ipv4Addr, SocketAddr};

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
    let refusal = if !is_addressed(&request, port) || !asks_itself {
        Some(StatusCode::FORBIDDEN)
    } else if matches!(*request.method(), Method::GET | Method::HEAD) {
        None
    } else {
        may_change(&request, port)
    };
    let mut response = match refusal {
        Some(status) => status.into_response(),
        None => next.run(request).await,
    };
    for (name, value) in HEADERS {
        // An answer may allow less than all others do.
        response.headers_mut().entry(name).or_insert(value);
    }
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

/// Why a request may not change anything; nothing when it may. It has to come from this very page, which says so itself,
/// and from a program of the same user: a command that is saved here runs later as that user, and every user of this
/// computer reaches the port.
fn may_change(request: &Request, port: u16) -> Option<StatusCode> {
    let one = |name: HeaderName| {
        let mut all = request.headers().get_all(name).iter();
        let first = all.next()?.to_str().ok()?;
        all.next().is_none().then_some(first)
    };
    let origin = one(header::ORIGIN).and_then(|o| o.strip_prefix("http://"));
    let is_page = origin.is_some() && origin == one(header::HOST);
    let mut sites = request.headers().get_all("sec-fetch-site").iter();
    let peer = request.extensions().get::<ConnectInfo<SocketAddr>>();
    let own = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    if !is_page
        || !sites.all(|site| site == "same-origin")
        || !peer.is_some_and(|p| peer::is_same_user(p.0, own))
    {
        return Some(StatusCode::FORBIDDEN);
    }
    let kind = one(header::CONTENT_TYPE).unwrap_or("");
    let kind = kind.split(';').next().unwrap_or("").trim();
    (!kind.eq_ignore_ascii_case("application/json")).then_some(StatusCode::UNSUPPORTED_MEDIA_TYPE)
}

fn is_local(host: &str, port: u16) -> bool {
    host.rsplit_once(':')
        .is_some_and(|(name, p)| matches!(name, "127.0.0.1" | "localhost") && p == port.to_string())
}
