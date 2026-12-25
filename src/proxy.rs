//! Receives Varro requests, translates paths, forwards them to OpenCode.

use crate::reply::{finish_buffered_reply, finish_event_stream, lowercased_header, text_response};
use crate::rewrite;
use crate::{App, PathMap};
use axum::body::{to_bytes, Body, Bytes};
use axum::extract::State;
use axum::http::{HeaderMap, Method, StatusCode, Uri};
use axum::response::Response;
use reqwest::Method as ReqwestMethod;
use serde_json::{json, Value};
use std::sync::Arc;
use url::form_urlencoded;

/// The request as it will be sent to OpenCode: chosen URL, target URL, translated body.
struct UpstreamRequest {
    upstream: String,
    target: String,
    body: Bytes,
}

pub async fn handle_request(
    State(app): State<Arc<App>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Body,
) -> Response {
    // 1. Read the request body Varro sent to us.
    let raw_body = match to_bytes(body, usize::MAX).await {
        Ok(bytes) => bytes,
        Err(error) => {
            return text_response(
                StatusCode::BAD_REQUEST,
                format!("cannot read request body: {error}"),
            )
        }
    };

    let content_type = lowercased_header(&headers, "content-type");

    // 2. Translate Windows paths in query parameters and in the JSON body.
    let upstream_request = prepare_upstream_request(&app, &method, &uri, &content_type, &raw_body);

    // 3. Send it to the OpenCode server in WSL.
    let upstream_response = match send_to_upstream(
        &app,
        &method,
        &upstream_request.target,
        &headers,
        upstream_request.body,
    )
    .await
    {
        Ok(response) => response,
        Err(error) => {
            return text_response(StatusCode::BAD_GATEWAY, format!("upstream error: {error}"))
        }
    };
    if app.debug {
        log_upstream_status(&method, &uri, &upstream_request.upstream, upstream_response.status());
    }

    // 4. SSE events arrive as a long-lived stream; translate them line by line.
    let status =
        StatusCode::from_u16(upstream_response.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    let response_headers = upstream_response.headers().clone();
    let response_ct = lowercased_header(&response_headers, "content-type");
    if response_ct.contains("event-stream") {
        return finish_event_stream(app, upstream_response, status, &response_headers, &response_ct);
    }

    // 5. Everything else is a complete message: read it, translate it, send it back.
    finish_buffered_reply(app, upstream_response, status, response_headers, response_ct).await
}

fn prepare_upstream_request(
    app: &App,
    method: &Method,
    uri: &Uri,
    content_type: &str,
    raw_body: &Bytes,
) -> UpstreamRequest {
    app.log(
        "request",
        json!({"method": method.as_str(), "path": uri.path(), "query": uri.query().unwrap_or(""), "ct": content_type}),
        raw_body,
    );

    let upstream = app.upstream_url();
    let target = build_upstream_url(&upstream, uri.path(), uri.query(), &app.map);
    let translated_body = translate_request_body(&app.map, content_type, raw_body);

    app.log(
        "request_to_upstream",
        json!({"method": method.as_str(), "path": uri.path(), "ct": content_type}),
        &translated_body,
    );

    UpstreamRequest {
        upstream,
        target,
        body: translated_body,
    }
}

fn log_upstream_status(method: &Method, uri: &Uri, upstream: &str, status: StatusCode) {
    eprintln!("{} {} -> {} via {}", method.as_str(), uri.path(), status, upstream);
}

fn build_upstream_url(upstream: &str, path: &str, query: Option<&str>, map: &PathMap) -> String {
    let Some(query) = query else {
        return format!("{upstream}{path}");
    };

    let mut out = form_urlencoded::Serializer::new(String::new());
    for (key, value) in form_urlencoded::parse(query.as_bytes()) {
        let value = match map.windows_to_linux(&value) {
            Some(linux) if matches!(key.as_ref(), "directory" | "path" | "location[directory]") => linux,
            _ => value.to_string(),
        };
        out.append_pair(&key, &value);
    }

    format!("{upstream}{path}?{}", out.finish())
}

fn translate_request_body(map: &PathMap, content_type: &str, body: &[u8]) -> Bytes {
    if !content_type.contains("json") || body.is_empty() {
        return Bytes::copy_from_slice(body);
    }
    let Ok(mut value) = serde_json::from_slice::<Value>(body) else {
        return Bytes::copy_from_slice(body);
    };

    rewrite::translate_request_json(map, &mut value);

    match serde_json::to_vec(&value) {
        Ok(bytes) => Bytes::from(bytes),
        Err(_) => Bytes::copy_from_slice(body),
    }
}

async fn send_to_upstream(
    app: &Arc<App>,
    method: &Method,
    target: &str,
    headers: &HeaderMap,
    body: Bytes,
) -> Result<reqwest::Response, reqwest::Error> {
    let mut request = app.client.request(
        ReqwestMethod::from_bytes(method.as_str().as_bytes()).unwrap_or(ReqwestMethod::GET),
        target,
    );

    for (name, value) in headers.iter() {
        if is_hop_by_hop(name.as_str()) || name.as_str().eq_ignore_ascii_case("authorization") {
            continue;
        }
        request = request.header(name.as_str(), value.as_bytes());
    }

    if let Some(header) = app.auth_header() {
        request = request.header("authorization", header);
    }

    request.body(body).send().await
}

fn is_hop_by_hop(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "host"
            | "content-length"
            | "connection"
            | "accept-encoding"
            | "transfer-encoding"
            | "upgrade"
            | "te"
            | "keep-alive"
    )
}
