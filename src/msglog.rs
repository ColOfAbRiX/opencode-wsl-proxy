//! Appends every message that crosses the proxy to a JSON-lines log file.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::sync::Mutex;

pub struct MessageLog {
    file: Mutex<File>,
}

impl MessageLog {
    /// Creates the parent directory if needed and opens the file for appending.
    pub fn open(path: &std::path::Path) -> std::io::Result<MessageLog> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        Ok(MessageLog { file: Mutex::new(file) })
    }

    /// Writes one line: {"kind": ..., "t": ..., ...meta..., "body": ...}.
    /// Bodies longer than 128 KiB are cut off (flagged with "truncated": true).
    pub fn write(&self, kind: &str, meta: serde_json::Value, body: &[u8]) {
        const MAX_BODY: usize = 128 * 1024;
        let truncated = body.len() > MAX_BODY;
        let kept = &body[..body.len().min(MAX_BODY)];
        let body_text = String::from_utf8_lossy(kept);

        let mut fields = match meta {
            serde_json::Value::Object(fields) => fields,
            _ => serde_json::Map::new(),
        };
        fields.insert("kind".into(), kind.into());
        fields.insert("t".into(), json_milliseconds());
        fields.insert("truncated".into(), truncated.into());
        fields.insert("body".into(), body_text.into());
        let line = serde_json::Value::Object(fields);

        let Ok(text) = serde_json::to_string(&line) else {
            return;
        };
        match self.file.lock() {
            Ok(mut file) => {
                if writeln!(file, "{text}").is_err() {
                    eprintln!("message log: write failed");
                }
            }
            Err(_) => eprintln!("message log: file lock poisoned"),
        }
    }
}

fn json_milliseconds() -> serde_json::Value {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    now.into()
}
