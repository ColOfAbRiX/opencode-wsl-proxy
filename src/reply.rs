//! Sends the OpenCode reply back to Varro, translating paths on the way.

use axum::body::{Body, Bytes};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use crate::rewrite;
use crate::App;
use futures_util::StreamExt;
use serde_json::json;
use std::pin::Pin;
use std::sync::Arc;

/// Upstream body stream that carries SSE events.
type UpstreamStream = Pin<Box<dyn futures_util::Stream<Item = reqwest::Result<Bytes>> + Send>>;

pub fn finish_event_stream(
    app: Arc<App>,
    upstream_response: reqwest::Response,
    status: StatusCode,
    response_headers: &HeaderMap,
    content_type: &str,
) -> Response {
    app.log(
        "response_from_upstream",
        json!({"status": status.as_u16(), "ct": content_type}),
        b"begin event-stream",
    );
    let stream = sse_stream(Box::pin(upstream_response.bytes_stream()), app);
    response_with_headers(status, response_headers, Body::from_stream(stream))
}

pub async fn finish_buffered_reply(
    app: Arc<App>,
    upstream_response: reqwest::Response,
    status: StatusCode,
    response_headers: HeaderMap,
    content_type: String,
) -> Response {
    let raw_response = match upstream_response.bytes().await {
        Ok(bytes) => bytes,
        Err(error) => {
            return text_response(
                StatusCode::BAD_GATEWAY,
                format!("upstream body error: {error}"),
            )
        }
    };
    app.log(
        "response_from_upstream",
        json!({"status": status.as_u16(), "ct": content_type}),
        &raw_response,
    );
    let translated_body = translate_response_body(&app.map, &content_type, &raw_response);
    app.log(
        "response",
        json!({"status": status.as_u16(), "ct": content_type}),
        &translated_body,
    );
    response_with_headers(status, &response_headers, Body::from(translated_body))
}

pub fn lowercased_header(headers: &HeaderMap, name: &str) -> String {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase()
}

pub fn text_response(status: StatusCode, text: String) -> Response {
    Response::builder()
        .status(status)
        .header("content-type", "text/plain; charset=utf-8")
        .body(Body::from(text))
        .expect("static response headers are valid")
}

fn translate_response_body(map: &crate::PathMap, content_type: &str, body: &[u8]) -> Bytes {
    if !content_type.contains("json") || body.is_empty() {
        return Bytes::copy_from_slice(body);
    }
    let Ok(mut value) = serde_json::from_slice::<serde_json::Value>(body) else {
        return Bytes::copy_from_slice(body);
    };
    rewrite::translate_response_json(map, &mut value);
    match serde_json::to_vec(&value) {
        Ok(bytes) => Bytes::from(bytes),
        Err(_) => Bytes::copy_from_slice(body),
    }
}

fn response_with_headers(status: StatusCode, headers: &HeaderMap, body: Body) -> Response {
    let mut builder = Response::builder().status(status);
    for (name, value) in headers.iter() {
        if matches!(
            name.as_str().to_ascii_lowercase().as_str(),
            "connection" | "transfer-encoding" | "content-length" | "keep-alive"
        ) {
            continue;
        }
        builder = builder.header(name.as_str(), value.as_bytes());
    }
    builder.body(body).unwrap_or_else(|error| {
        text_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("cannot build response: {error}"),
        )
    })
}

fn sse_stream(
    upstream: UpstreamStream,
    app: Arc<App>,
) -> impl futures_util::Stream<Item = Result<Bytes, std::io::Error>> + Send + 'static {
    struct SseBuffer {
        upstream: UpstreamStream,
        app: Arc<App>,
        buffered: Vec<u8>,
        finished: bool,
    }
    let buffer = SseBuffer {
        upstream,
        app,
        buffered: Vec::new(),
        finished: false,
    };
    futures_util::stream::unfold(buffer, |mut buffer| async move {
        loop {
            // Wait until a full line (or the end of the stream) has arrived.
            let newline_at = buffer.buffered.iter().position(|b| *b == b'\n');
            let ready_index = match newline_at {
                Some(index) => Some(index),
                None if buffer.finished && !buffer.buffered.is_empty() => {
                    Some(buffer.buffered.len() - 1)
                }
                None if buffer.finished => return None,
                None => None,
            };
            let line = match ready_index {
                Some(index) => take_line(&mut buffer.buffered, index),
                None => {
                    match buffer.upstream.next().await {
                        Some(Ok(chunk)) => {
                            buffer.buffered.extend_from_slice(&chunk);
                            continue;
                        }
                        Some(Err(error)) => {
                            buffer.finished = true;
                            return Some((Err(std::io::Error::other(error)), buffer));
                        }
                        None => {
                            buffer.finished = true;
                            continue;
                        }
                    }
                }
            };

            let translated = rewrite::translate_sse_line(&buffer.app.map, &line);
            buffer.app.log("sse", json!({}), translated.as_bytes());
            let mut output = translated;
            if newline_at.is_some() {
                output.push('\n');
            }
            return Some((Ok(Bytes::from(output)), buffer));
        }
    })
}

fn take_line(buffered: &mut Vec<u8>, index: usize) -> String {
    let mut bytes: Vec<u8> = buffered.drain(..=index).collect();
    if bytes.last() == Some(&b'\n') {
        bytes.pop();
    }
    if bytes.last() == Some(&b'\r') {
        bytes.pop();
    }
    String::from_utf8_lossy(&bytes).into_owned()
}
