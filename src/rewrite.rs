//! Rewrites JSON and SSE messages between the two path directions.

use crate::paths::PathMap;
use serde_json::Value;

/// (old value, new value) pairs of every string that was translated.
pub type Replacements = Vec<(String, String)>;

/// Request direction: Windows paths -> WSL Linux paths.
/// Only whole-string values that are exactly a Windows path are changed;
/// prose and code inside messages stay untouched.
pub fn translate_request_json(map: &PathMap, value: &mut Value) -> Replacements {
  let mut replacements = Vec::new();
  translate_request_value(map, value, &mut replacements);
  replacements
}

fn translate_request_value(map: &PathMap, value: &mut Value, replacements: &mut Replacements) {
  match value {
    Value::String(text) => {
      if let Some(linux) = map.windows_to_linux(text) {
        replacements.push((text.clone(), linux.clone()));
        *text = linux;
      }
    }
    Value::Array(items) => {
      for item in items {
        translate_request_value(map, item, replacements);
      }
    }
    Value::Object(fields) => {
      for item in fields.values_mut() {
        translate_request_value(map, item, replacements);
      }
    }
    _ => {}
  }
}

/// Response direction: WSL Linux paths -> Windows paths.
/// Applies to every string, including paths embedded in tool output and diffs.
pub fn translate_response_json(map: &PathMap, value: &mut Value) -> Replacements {
  let mut replacements = Vec::new();
  translate_response_value(map, value, &mut replacements);
  replacements
}

fn translate_response_value(map: &PathMap, value: &mut Value, replacements: &mut Replacements) {
  match value {
    Value::String(text) => {
      let translated = map.translate_value(text);
      if translated != *text {
        replacements.push((text.clone(), translated.clone()));
        *text = translated;
      }
    }
    Value::Array(items) => {
      for item in items {
        translate_response_value(map, item, replacements);
      }
    }
    Value::Object(fields) => {
      for item in fields.values_mut() {
        translate_response_value(map, item, replacements);
      }
    }
    _ => {}
  }
}

/// Rewrites the JSON payload of one complete SSE line ("data: {...}").
/// Lines that are not JSON data lines are returned unchanged, with no replacements.
pub fn translate_sse_line(map: &PathMap, line: &str) -> (String, Replacements) {
  let (body, newline) = match line.strip_suffix('\r') {
    Some(body) => (body, "\r"),
    None => (line, ""),
  };
  let Some(rest) = body.strip_prefix("data:") else {
    return (line.to_owned(), Vec::new());
  };
  let (prefix, payload) = match rest.strip_prefix(' ') {
    Some(payload) => ("data: ", payload),
    None => ("data:", rest),
  };
  let Ok(mut value) = serde_json::from_str::<Value>(payload) else {
    return (line.to_owned(), Vec::new());
  };

  let replacements = translate_response_json(map, &mut value);

  let Ok(serialized) = serde_json::to_string(&value) else {
    return (line.to_owned(), Vec::new());
  };

  (format!("{prefix}{serialized}{newline}"), replacements)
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
    let _actual = translate_request_json(&map, &mut input);
    assert_eq!(input, expected);
  }

  #[test]
  fn request_reports_replacement() {
    let map = map();
    let mut input = json!({"directory": r"C:\Users\Fabrizio\project"});
    let expected = vec![(
      r"C:\Users\Fabrizio\project".to_string(),
      "/mnt/c/Users/Fabrizio/project".to_string(),
    )];
    let actual = translate_request_json(&map, &mut input);
    assert_eq!(actual, expected);
  }

  #[test]
  fn request_leaves_path_inside_prose_untouched() {
    let map = map();
    let mut input = json!({"text": r"see C:\Users\Fabrizio\project for details"});
    let expected = json!({"text": r"see C:\Users\Fabrizio\project for details"});
    let _actual = translate_request_json(&map, &mut input);
    assert_eq!(input, expected);
  }

  #[test]
  fn response_translates_whole_path_field() {
    let map = map();
    let mut input = json!({"location": {"directory": "/mnt/c/Users/Fabrizio/project"}});
    let expected = json!({"location": {"directory": r"C:\Users\Fabrizio\project"}});
    let _actual = translate_response_json(&map, &mut input);
    assert_eq!(input, expected);
  }

  #[test]
  fn response_translates_path_inside_text() {
    let map = map();
    let mut input = json!({"part": "edited /mnt/c/Users/Fabrizio/project/src/main.rs"});
    let expected = json!({"part": r"edited C:\Users\Fabrizio\project\src\main.rs"});
    let _actual = translate_response_json(&map, &mut input);
    assert_eq!(input, expected);
  }

  #[test]
  fn sse_data_line_is_translated() {
    let map = map();
    let input = r#"data: {"a":"/mnt/c/p"}"#;
    let expected = r#"data: {"a":"C:\\p"}"#;
    let (actual, _replacements) = translate_sse_line(&map, input);
    assert_eq!(actual, expected);
  }

  #[test]
  fn sse_non_data_line_stays() {
    let map = map();
    let input = "event: ping";
    let expected = "event: ping".to_string();
    let (actual, _replacements) = translate_sse_line(&map, input);
    assert_eq!(actual, expected);
  }
}
