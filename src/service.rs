//! Reads the auto-generated password of an OpenCode service registration.
//!
//! File shape (written by `opencode serve --service`):
//! `{"id": "...", "version": "2.6.6", "url": "http://127.0.0.1:49374", "pid": 123, "password": "..."}`

use std::path::{Path, PathBuf};

/// Default registration file: `$XDG_STATE_HOME/opencode/service.json`,
/// or `$HOME/.local/state/opencode/service.json`.
pub fn default_service_file() -> PathBuf {
    let state_dir = match std::env::var("XDG_STATE_HOME") {
        Ok(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".local/state"),
    };
    state_dir.join("opencode").join("service.json")
}

/// Returns the `.password` value of the registration file, or None when the
/// file is missing or does not contain a password.
pub fn read_password(path: &Path) -> Option<String> {
    let value = read_json(path)?;
    let password = value.get("password")?.as_str()?;
    if password.is_empty() {
        return None;
    }
    Some(password.to_owned())
}

/// Returns the `.url` value of the registration file (for example
/// "http://127.0.0.1:49374"), or None when the file is missing or unusable.
pub fn read_url(path: &Path) -> Option<String> {
    let value = read_json(path)?;
    let url = value.get("url")?.as_str()?.trim().to_owned();
    if url.is_empty() || !url.starts_with("http://") && !url.starts_with("https://") {
        return None;
    }
    Some(url.trim_end_matches('/').to_owned())
}

fn read_json(path: &Path) -> Option<serde_json::Value> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_password_from_registration_file() {
        let path = std::env::temp_dir().join("opencode-wsl-proxy-service-test.json");
        std::fs::write(&path, r#"{"url":"http://127.0.0.1:49374","password":"secret123"}"#).unwrap();
        let expected = Some("secret123".to_string());
        let actual = read_password(&path);
        std::fs::remove_file(&path).ok();
        assert_eq!(actual, expected);
    }

    #[test]
    fn missing_registration_file_gives_no_password() {
        let path = std::env::temp_dir().join("opencode-wsl-proxy-missing.json");
        let expected = None;
        let actual = read_password(&path);
        assert_eq!(actual, expected);
    }

    #[test]
    fn broken_registration_file_gives_no_password() {
        let path = std::env::temp_dir().join("opencode-wsl-proxy-broken.json");
        std::fs::write(&path, "not json").unwrap();
        let expected = None;
        let actual = read_password(&path);
        std::fs::remove_file(&path).ok();
        assert_eq!(actual, expected);
    }

    #[test]
    fn reads_url_from_registration_file() {
        let path = std::env::temp_dir().join("opencode-wsl-proxy-url.json");
        std::fs::write(&path, r#"{"url":"http://127.0.0.1:49374/","password":"x"}"#).unwrap();
        let expected = Some("http://127.0.0.1:49374".to_string());
        let actual = read_url(&path);
        std::fs::remove_file(&path).ok();
        assert_eq!(actual, expected);
    }

    #[test]
    fn non_http_url_gives_none() {
        let path = std::env::temp_dir().join("opencode-wsl-proxy-badurl.json");
        std::fs::write(&path, r#"{"url":"not-a-url"}"#).unwrap();
        let expected = None;
        let actual = read_url(&path);
        std::fs::remove_file(&path).ok();
        assert_eq!(actual, expected);
    }
}
