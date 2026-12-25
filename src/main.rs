//! Reverse proxy that translates Windows <-> WSL paths for OpenCode.
//!
//! Usage: opencode-wsl-proxy [options]   (see --help)

mod config;
mod msglog;
mod paths;
mod proxy;
mod reply;
mod rewrite;
mod service;

use axum::Router;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use msglog::MessageLog;
use paths::PathMap;
use reqwest::{redirect, Client};
use serde_json::Value;
use std::path::PathBuf;
use std::process::exit;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::signal::ctrl_c;
#[cfg(unix)]
use tokio::signal::unix::{signal, SignalKind};

/// Where the upstream Basic auth header comes from.
enum AuthMode {
    /// Prebuilt "Basic ..." header; empty means "send no auth".
    Fixed(String),
    /// Read `.password` from the service registration file on every request.
    FromServiceFile(PathBuf),
}

/// Shared proxy state handed to every request.
struct App {
    client: Client,
    /// Explicit --upstream; None means "follow service.json on every request".
    upstream: Option<String>,
    /// Used when service.json cannot be read.
    default_upstream: String,
    service_path: PathBuf,
    user: String,
    auth: AuthMode,
    map: PathMap,
    debug: bool,
    log: Option<MessageLog>,
}

impl App {
    fn upstream_url(&self) -> String {
        self.upstream
            .clone()
            .or_else(|| service::read_url(&self.service_path))
            .unwrap_or_else(|| self.default_upstream.clone())
    }

    fn auth_header(&self) -> Option<String> {
        match &self.auth {
            AuthMode::Fixed(header) if header.is_empty() => None,
            AuthMode::Fixed(header) => Some(header.clone()),
            AuthMode::FromServiceFile(path) => {
                let password = service::read_password(path)?;
                let token = BASE64_STANDARD.encode(format!("{}:{password}", self.user));
                Some(format!("Basic {token}"))
            }
        }
    }

    fn log(&self, kind: &str, meta: Value, body: &[u8]) {
        if let Some(log) = &self.log {
            log.write(kind, meta, body);
        }
    }
}

#[tokio::main]
async fn main() {
    let config = config::parse_args();

    let auth = if config.password.is_empty() {
        eprintln!(
            "password: read from {} on every request",
            config.service_path.display()
        );
        AuthMode::FromServiceFile(config.service_path.clone())
    } else {
        let token = BASE64_STANDARD.encode(format!("{}:{}", config.user, config.password));
        AuthMode::Fixed(format!("Basic {token}"))
    };

    let log = match config.debug {
        false => None,
        true => {
            let path = if config.log_file.is_empty() {
                config::default_log_file()
            } else {
                PathBuf::from(&config.log_file)
            };

            match MessageLog::open(&path) {
                Ok(log) => {
                    eprintln!("message log: {}", path.display());
                    Some(log)
                }
                Err(error) => {
                    eprintln!("cannot open log file {}: {error}", path.display());
                    exit(1);
                }
            }
        }
    };

    let app = Arc::new(App {
        client: Client::builder()
            .redirect(redirect::Policy::none())
            .build()
            .expect("http client"),
        upstream:
            config
                .upstream_given
                .then(|| config.upstream.trim_end_matches('/').to_string()),
        default_upstream: "http://127.0.0.1:4096".to_string(),
        service_path: config.service_path.clone(),
        user: config.user.clone(),
        auth,
        map: PathMap::detect(),
        debug: config.debug,
        log,
    });

    let upstream_desc = match &app.upstream {
        Some(url) => format!("fixed {url}"),
        None => format!(
            "service.json {} (fallback {})",
            app.service_path.display(),
            app.default_upstream
        ),
    };

    eprintln!("listening on {} -> {}", config.listen, upstream_desc);

    let router = Router::new().fallback(proxy::handle_request).with_state(app);

    let listener = match TcpListener::bind(config.listen.as_str()).await {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("cannot listen on {}: {error}", config.listen);
            exit(1);
        }
    };

    if let Err(error) = axum::serve(listener, router)
        .with_graceful_shutdown(shutdown_signal())
        .await
    {
        eprintln!("server error: {error}");
    }
}

/// Waits for SIGINT (Ctrl+C) or SIGTERM (systemd stop), then exits cleanly.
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
