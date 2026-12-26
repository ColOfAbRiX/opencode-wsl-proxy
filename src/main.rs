//! Reverse proxy that translates Windows <-> WSL paths for OpenCode.
//!
//! Usage: opencode-wsl-proxy [options]   (see --help)

#![cfg_attr(
  test,
  allow(clippy::unwrap_used, clippy::expect_used, clippy::wildcard_imports)
)]

mod config;
mod paths;
mod proxy;
mod reply;
mod rewrite;
mod service;
mod verbose;

use axum::Router;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use paths::PathMap;
use reqwest::{redirect, Client};
use std::path::PathBuf;
use std::process::exit;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tokio::net::TcpListener;
use tokio::signal::ctrl_c;
#[cfg(unix)]
use tokio::signal::unix::{signal, SignalKind};

/// Where the upstream Basic auth header comes from.
enum AuthMode {
  /// Prebuilt "Basic ..." header; empty means "send no auth".
  Fixed(String),
  /// `.password` comes from the service registration file.
  FromServiceFile,
}

/// Shared proxy state handed to every request.
struct App {
  client: Client,
  /// Explicit --upstream; None means "follow service.json".
  upstream: Option<String>,
  /// Used when service.json cannot be read.
  default_upstream: String,
  service_path: PathBuf,
  user: String,
  auth: AuthMode,
  map: PathMap,
  verbosity: u8,
  /// How long one service.json read is reused.
  cache_ttl: Duration,
  /// Last service.json read, reused until the TTL expires.
  cache: Mutex<Option<CachedUpstream>>,
}

/// Upstream URL and Authorization header taken from a single service.json read.
#[derive(Clone)]
struct CachedUpstream {
  at: Instant,
  upstream: String,
  auth: Option<String>,
}

impl App {
  /// Upstream URL and Authorization header for one request. Reads service.json
  /// at most once per `cache_ttl`, plus once more after a failed upstream call.
  fn resolve(&self) -> (String, Option<String>) {
    match (self.upstream.clone(), self.fixed_auth()) {
      (Some(upstream), Some(auth)) => (upstream, auth),
      (upstream, auth) => self.cached_resolve(upstream, auth),
    }
  }

  /// Some only when the Authorization header is fully known from the flags.
  fn fixed_auth(&self) -> Option<Option<String>> {
    match &self.auth {
      AuthMode::Fixed(header) if header.is_empty() => Some(None),
      AuthMode::Fixed(header) => Some(Some(header.clone())),
      AuthMode::FromServiceFile => None,
    }
  }

  fn cached_resolve(
    &self,
    fixed_upstream: Option<String>,
    fixed_auth: Option<Option<String>>,
  ) -> (String, Option<String>) {
    if let Some(cached) = self.lock_cache().clone() {
      if cached.at.elapsed() < self.cache_ttl {
        return (
          fixed_upstream.unwrap_or(cached.upstream),
          fixed_auth.unwrap_or(cached.auth),
        );
      }
    }

    let registration = service::read_registration(&self.service_path);
    let upstream = fixed_upstream.unwrap_or_else(|| {
      registration.url.unwrap_or_else(|| self.default_upstream.clone())
    });
    let auth = fixed_auth.unwrap_or_else(|| {
      registration.password.as_deref().map(|password| basic_auth(&self.user, password))
    });

    *self.lock_cache() = Some(CachedUpstream {
      at: Instant::now(),
      upstream: upstream.clone(),
      auth: auth.clone(),
    });

    (upstream, auth)
  }

  /// Drops the cached values so the next request reads service.json again.
  fn invalidate_cache(&self) {
    *self.lock_cache() = None;
  }

  fn lock_cache(&self) -> MutexGuard<'_, Option<CachedUpstream>> {
    self.cache.lock().unwrap_or_else(PoisonError::into_inner)
  }
}

/// "Basic ..." header for one user/password pair.
fn basic_auth(user: &str, password: &str) -> String {
  let token = BASE64_STANDARD.encode(format!("{user}:{password}"));
  format!("Basic {token}")
}

#[tokio::main]
#[allow(clippy::expect_used)] // client builder and signal registration cannot fail in practice
async fn main() {
  let config = config::parse_args();

  let auth = 
    if config.password.is_empty() {
      eprintln!(
        "password: read from {} (cached {}s)",
        config.service_path.display(),
        config.cache_ttl
      );
      AuthMode::FromServiceFile
    } else {
      AuthMode::Fixed(basic_auth(&config.user, &config.password))
    };

  let client = 
    Client::builder()
      .redirect(redirect::Policy::none())
      .build()
      .expect("http client");

  let upstream =
    config
      .upstream_given
      .then(|| config.upstream.trim_end_matches('/').to_string());

  let app = 
    App {
      client,
      upstream,
      default_upstream: "http://127.0.0.1:4096".to_string(),
      service_path: config.service_path.clone(),
      user: config.user.clone(),
      auth,
      map: PathMap::detect(),
      verbosity: config.verbosity,
      cache_ttl: Duration::from_secs(config.cache_ttl),
      cache: Mutex::new(None),
    };

  let app = Arc::new(app);

  let upstream_desc = 
    match &app.upstream {
      Some(url) => 
        format!("fixed {url}"),
      None => format!(
        "service.json {} (fallback {}, cached {}s)",
        app.service_path.display(),
        app.default_upstream,
        app.cache_ttl.as_secs()
      ),
    };

  eprintln!("listening on {} -> {}", config.listen, upstream_desc);

  let router = 
    Router::new()
      .fallback(proxy::handle_request)
      .with_state(app);

  let listener = 
    match TcpListener::bind(config.listen.as_str()).await {
      Ok(listener) => 
        listener,
      Err(error) => {
        eprintln!("cannot listen on {}: {error}", config.listen);
        exit(1);
      }
    };

  if let Err(error) = 
    axum::serve(listener, router)
      .with_graceful_shutdown(shutdown_signal())
      .await {
        eprintln!("server error: {error}");
      }
}

/// Waits for SIGINT (Ctrl+C) or SIGTERM (systemd stop), then exits cleanly.
#[allow(clippy::expect_used)] // SIGTERM handler registration only fails when the OS resource is exhausted
async fn shutdown_signal() {
  #[cfg(unix)]
  {
    let mut sigterm = signal(SignalKind::terminate()).expect("SIGTERM handler");

    tokio::select! {
      _ = ctrl_c() => {}
      _ = sigterm.recv() => {}
    }
  }

  #[cfg(not(unix))]
  {
    let _ = ctrl_c().await;
  }

  eprintln!("shutting down");
}
