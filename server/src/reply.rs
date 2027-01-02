//! Answers over HTTP, and the headers that every one of them has.

use axum::body::Body;
use axum::http::header::{self, HeaderMap, HeaderName, HeaderValue};
use axum::http::{Response, StatusCode};

pub type Reply = Response<Body>;

/// Only what comes from Smidvi itself may run or load. `wasm-unsafe-eval` lets the app,
/// which is WebAssembly, start. It does not allow `eval` in JavaScript.
const CSP: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self'; media-src 'self' blob:; connect-src 'self'; manifest-src 'self'; frame-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

pub fn reply(status: StatusCode, mime: &str, data: impl Into<Body>) -> Reply {
    let mut r = Response::new(data.into());
    *r.status_mut() = status;
    let mime =
        HeaderValue::from_str(mime).unwrap_or(HeaderValue::from_static("application/octet-stream"));
    r.headers_mut().insert(header::CONTENT_TYPE, mime);
    r
}

pub fn word(status: StatusCode, text: &'static str) -> Reply {
    reply(status, "text/plain; charset=utf-8", text)
}

pub fn json(status: StatusCode, value: &impl serde::Serialize) -> Reply {
    let mut r = reply(
        status,
        "application/json",
        serde_json::to_vec(value).unwrap_or_default(),
    );
    set(&mut r, header::CACHE_CONTROL, "no-store");
    r
}

pub fn set(r: &mut Reply, name: HeaderName, value: &'static str) {
    r.headers_mut()
        .insert(name, HeaderValue::from_static(value));
}

/// Added to everything. An answer with a stricter policy of its own keeps that.
pub fn guard(h: &mut HeaderMap) {
    h.entry(header::CONTENT_SECURITY_POLICY)
        .or_insert(HeaderValue::from_static(CSP));
    h.entry(header::X_FRAME_OPTIONS)
        .or_insert(HeaderValue::from_static("DENY"));
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A new name that nobody can guess: `bytes` random bytes in hex.
pub fn random(bytes: usize) -> String {
    let mut b = vec![0u8; bytes];
    getrandom::fill(&mut b).expect("the system gives random bytes");
    hex(&b)
}

pub fn sha(data: &[u8]) -> String {
    hex(&<sha2::Sha256 as sha2::Digest>::digest(data))
}
