//! Rewrites JSON and SSE messages between the two path directions.

use crate::paths::PathMap;
use serde_json::Value;

/// Request direction: Windows paths -> WSL Linux paths.
/// Only whole-string values that are exactly a Windows path are changed;
/// prose and code inside messages stay untouched.
pub fn translate_request_json(map: &PathMap, value: &mut Value) {
    match value {
        Value::String(text) => {
            if let Some(linux) = map.windows_to_linux(text) {
                *text = linux;
            }
        }
        Value::Array(items) => {
            for item in items {
                translate_request_json(map, item);
            }
        }
        Value::Object(fields) => {
            for item in fields.values_mut() {
                translate_request_json(map, item);
            }
        }
        _ => {}
    }
}

/// Response direction: WSL Linux paths -> Windows paths.
/// Applies to every string, including paths embedded in tool output and diffs.
pub fn translate_response_json(map: &PathMap, value: &mut Value) {
    match value {
        Value::String(text) => {
            let translated = map.translate_value(text);
            if translated != *text {
                *text = translated;
            }
        }
        Value::Array(items) => {
            for item in items {
                translate_response_json(map, item);
            }
        }
        Value::Object(fields) => {
            for item in fields.values_mut() {
                translate_response_json(map, item);
            }
        }
        _ => {}
    }
}

/// Rewrites the JSON payload of one complete SSE line ("data: {...}").
/// Lines that are not JSON data lines are returned unchanged.
pub fn translate_sse_line(map: &PathMap, line: &str) -> String {
    let (body, newline) = match line.strip_suffix('\r') {
        Some(body) => (body, "\r"),
        None => (line, ""),
    };
    let Some(rest) = body.strip_prefix("data:") else {
        return line.to_owned();
    };
    let (prefix, payload) = match rest.strip_prefix(' ') {
        Some(payload) => ("data: ", payload),
        None => ("data:", rest),
    };
    let Ok(mut value) = serde_json::from_str::<Value>(payload) else {
        return line.to_owned();
    };
    translate_response_json(map, &mut value);
    let Ok(serialized) = serde_json::to_string(&value) else {
        return line.to_owned();
    };
    format!("{prefix}{serialized}{newline}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn map() -> PathMap {
        PathMap::from_mounts("drvfs /mnt/c virtiofs rw 0 0\n")
    }

    #[test]
    fn request_translates_whole_path_field() {
        let map = map();
        let mut input = json!({"location": {"directory": r"C:\Users\Fabrizio\project"}});
        let expected = json!({"location": {"directory": "/mnt/c/Users/Fabrizio/project"}});
        translate_request_json(&map, &mut input);
        assert_eq!(input, expected);
    }

    #[test]
    fn request_leaves_path_inside_prose_untouched() {
        let map = map();
        let mut input = json!({"text": r"see C:\Users\Fabrizio\project for details"});
        let expected = json!({"text": r"see C:\Users\Fabrizio\project for details"});
        translate_request_json(&map, &mut input);
        assert_eq!(input, expected);
    }

    #[test]
    fn response_translates_whole_path_field() {
        let map = map();
        let mut input = json!({"location": {"directory": "/mnt/c/Users/Fabrizio/project"}});
        let expected = json!({"location": {"directory": r"C:\Users\Fabrizio\project"}});
        translate_response_json(&map, &mut input);
        assert_eq!(input, expected);
    }

    #[test]
    fn response_translates_path_inside_text() {
        let map = map();
        let mut input = json!({"part": "edited /mnt/c/Users/Fabrizio/project/src/main.rs"});
        let expected = json!({"part": r"edited C:\Users\Fabrizio\project\src\main.rs"});
        translate_response_json(&map, &mut input);
        assert_eq!(input, expected);
    }

    #[test]
    fn sse_data_line_is_translated() {
        let map = map();
        let input = r#"data: {"a":"/mnt/c/p"}"#;
        let expected = r#"data: {"a":"C:\\p"}"#;
        let actual = translate_sse_line(&map, input);
        assert_eq!(actual, expected);
    }

    #[test]
    fn sse_non_data_line_stays() {
        let map = map();
        let input = "event: ping";
        let expected = "event: ping".to_string();
        let actual = translate_sse_line(&map, input);
        assert_eq!(actual, expected);
    }
}
