//! Appends every message that crosses the proxy to a JSON-lines log.
//!
//! The log goes to a file, or to stderr when the path is "-".
//! Diagnostics (startup, shutdown, errors) always go to stderr so systemd
//! can capture them with journald.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use serde_json::{Map, Value};

enum Sink {
    File(Mutex<File>),
    Stderr,
}

pub struct MessageLog {
    sink: Sink,
}

impl MessageLog {
    /// Creates the parent directory if needed and opens the file for appending.
    /// The path "-" selects stderr instead of a file.
    pub fn open(path: &Path) -> io::Result<MessageLog> {
        if path == Path::new("-") {
            return Ok(MessageLog { sink: Sink::Stderr });
        }

        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }

        let file = OpenOptions::new().create(true).append(true).open(path)?;

        Ok(MessageLog { sink: Sink::File(Mutex::new(file)) })
    }

    /// Writes one line: {"kind": ..., "t": ..., ...meta..., "body": ...}.
    /// Bodies longer than 128 KiB are cut off (flagged with "truncated": true).
    pub fn write(&self, kind: &str, meta: Value, body: &[u8]) {
        const MAX_BODY: usize = 128 * 1024;
        let truncated = body.len() > MAX_BODY;
        let kept = &body[..body.len().min(MAX_BODY)];
        let body_text = String::from_utf8_lossy(kept);

        let mut fields = match meta {
            Value::Object(fields) => fields,
            _ => Map::new(),
        };
        fields.insert("kind".into(), kind.into());
        fields.insert("t".into(), json_milliseconds());
        fields.insert("truncated".into(), truncated.into());
        fields.insert("body".into(), body_text.into());
        let line = Value::Object(fields);

        let Ok(text) = serde_json::to_string(&line) else {
            return;
        };
        match &self.sink {
            Sink::Stderr => {
                let mut stderr = io::stderr();
                if writeln!(stderr, "{text}").is_err() {
                    eprintln!("message log: write to stderr failed");
                }
            }
            Sink::File(file) => match file.lock() {
                Ok(mut file) => {
                    if writeln!(file, "{text}").is_err() {
                        eprintln!("message log: write failed");
                    }
                }
                Err(_) => eprintln!("message log: file lock poisoned"),
            },
        }
    }
}

fn json_milliseconds() -> Value {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    now.into()
}
