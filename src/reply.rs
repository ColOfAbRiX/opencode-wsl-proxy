//! Sends the OpenCode reply back to the client, translating paths on the way.

use crate::rewrite::{self, Replacements};
use crate::verbose::{print_body, print_replacements};
use crate::App;
use axum::body::{Body, Bytes};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use futures_util::{stream, Stream, StreamExt};
use serde_json::Value;
use std::io;
use std::pin::Pin;
use std::sync::Arc;

/// Upstream body stream that carries SSE events.
type UpstreamStream = Pin<Box<dyn Stream<Item = reqwest::Result<Bytes>> + Send>>;

pub fn finish_event_stream(
  app: Arc<App>,
  upstream_response: reqwest::Response,
  status: StatusCode,
  response_headers: &HeaderMap,
) -> Response {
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
  print_body(app.verbosity, "response body", &raw_response);

  let (translated_body, replacements) =
    translate_response_body(&app.map, &content_type, &raw_response);
  print_replacements(app.verbosity, "response path", &replacements);

  response_with_headers(status, &response_headers, Body::from(translated_body))
}

pub fn lowercased_header(headers: &HeaderMap, name: &str) -> String {
  let value =
    headers
      .get(name)
      .and_then(|value| value.to_str().ok())
      .unwrap_or("");

  value.to_ascii_lowercase()
}

#[allow(clippy::expect_used)] // the headers are static and always valid
pub fn text_response(status: StatusCode, text: String) -> Response {
  Response::builder()
    .status(status)
    .header("content-type", "text/plain; charset=utf-8")
    .body(Body::from(text))
    .expect("static response headers are valid")
}

fn translate_response_body(
  map: &crate::PathMap,
  content_type: &str,
  body: &[u8],
) -> (Bytes, Replacements) {
  if !content_type.contains("json") || body.is_empty() {
    return (Bytes::copy_from_slice(body), Vec::new());
  }
  let Ok(mut value) = serde_json::from_slice::<Value>(body) else {
    return (Bytes::copy_from_slice(body), Vec::new());
  };

  let replacements = rewrite::translate_response_json(map, &mut value);

  match serde_json::to_vec(&value) {
    Ok(bytes) => (Bytes::from(bytes), replacements),
    Err(_) => (Bytes::copy_from_slice(body), Vec::new()),
  }
}

fn response_with_headers(status: StatusCode, headers: &HeaderMap, body: Body) -> Response {
  let mut builder = Response::builder().status(status);

  for (name, value) in headers.iter() {
    let lower_name = name.as_str().to_ascii_lowercase();
    if matches!(
      lower_name.as_str(),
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
) -> impl Stream<Item = Result<Bytes, io::Error>> + Send + 'static {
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

  stream::unfold(buffer, |mut buffer| async move {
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
              return Some((Err(io::Error::other(error)), buffer));
            }
            None => {
              buffer.finished = true;
              continue;
            }
          }
        }
      };

      let (translated, replacements) = rewrite::translate_sse_line(&buffer.app.map, &line);
      print_replacements(buffer.app.verbosity, "sse path", &replacements);
      print_body(buffer.app.verbosity, "sse", translated.as_bytes());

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
