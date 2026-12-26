//! Reads the auto-generated password of an OpenCode service registration.
//!
//! File shape (written by `opencode serve --service`):
//! `{"id": "...", "version": "2.6.6", "url": "http://127.0.0.1:49374", "pid": 123, "password": "..."}`

use serde_json::Value;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// `.url` and `.password` of one registration file; both None when the file is
/// missing or unusable.
#[derive(Debug, Default, PartialEq)]
pub struct Registration {
  pub url: Option<String>,
  pub password: Option<String>,
}

/// Default registration file: `$XDG_STATE_HOME/opencode/service.json`,
/// or `$HOME/.local/state/opencode/service.json`.
pub fn default_service_file() -> PathBuf {
  let state_dir = match env::var("XDG_STATE_HOME") {
    Ok(dir) if !dir.is_empty() => PathBuf::from(dir),
    _ => PathBuf::from(env::var("HOME").unwrap_or_default()).join(".local/state"),
  };
  state_dir.join("opencode").join("service.json")
}

/// Reads and parses the registration file once, returning both values.
pub fn read_registration(path: &Path) -> Registration {
  let mut registration = Registration::default();

  let Ok(text) = fs::read_to_string(path) else {
    return registration;
  };
  let Ok(value) = serde_json::from_str::<Value>(&text) else {
    return registration;
  };

  registration.password = value
    .get("password")
    .and_then(Value::as_str)
    .filter(|password| !password.is_empty())
    .map(str::to_owned);

  let url = value.get("url").and_then(Value::as_str).unwrap_or_default();
  let url = url.trim();
  if url.starts_with("http://") || url.starts_with("https://") {
    registration.url = Some(url.trim_end_matches('/').to_owned());
  }

  registration
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn reads_url_and_password_from_registration_file() {
    let path = env::temp_dir().join("opencode-wsl-proxy-service-test.json");
    fs::write(&path, r#"{"url":"http://127.0.0.1:49374/","password":"secret123"}"#).unwrap();
    let expected = Registration {
      url: Some("http://127.0.0.1:49374".to_string()),
      password: Some("secret123".to_string()),
    };
    let actual = read_registration(&path);
    fs::remove_file(&path).ok();
    assert_eq!(actual, expected);
  }

  #[test]
  fn missing_registration_file_gives_defaults() {
    let path = env::temp_dir().join("opencode-wsl-proxy-missing.json");
    let expected = Registration::default();
    let actual = read_registration(&path);
    assert_eq!(actual, expected);
  }

  #[test]
  fn broken_registration_file_gives_defaults() {
    let path = env::temp_dir().join("opencode-wsl-proxy-broken.json");
    fs::write(&path, "not json").unwrap();
    let expected = Registration::default();
    let actual = read_registration(&path);
    fs::remove_file(&path).ok();
    assert_eq!(actual, expected);
  }

  #[test]
  fn empty_password_is_dropped() {
    let path = env::temp_dir().join("opencode-wsl-proxy-empty-password.json");
    fs::write(&path, r#"{"url":"http://127.0.0.1:49374","password":""}"#).unwrap();
    let expected = Some("http://127.0.0.1:49374".to_string());
    let actual = read_registration(&path).url;
    fs::remove_file(&path).ok();
    assert_eq!(actual, expected);
  }

  #[test]
  fn non_http_url_gives_none() {
    let path = env::temp_dir().join("opencode-wsl-proxy-badurl.json");
    fs::write(&path, r#"{"url":"not-a-url","password":"x"}"#).unwrap();
    let expected = None;
    let actual = read_registration(&path).url;
    fs::remove_file(&path).ok();
    assert_eq!(actual, expected);
  }
}
