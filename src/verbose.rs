//! Verbosity-gated diagnostic output on stderr.
//! Levels: 0 quiet, 1 one line per request, 2 shortened path replacements,
//! 3 full path replacements, 4 request/response contents.

/// Bodies longer than this are cut off in verbose output.
const MAX_BODY: usize = 128 * 1024;
/// Characters kept per side of a shortened replacement at verbosity 2.
const PREVIEW_CHARS: usize = 300;

/// Prints one line per translated path when verbosity is at least 2.
pub fn print_replacements(verbosity: u8, label: &str, replacements: &[(String, String)]) {
  if verbosity < 2 {
    return;
  }

  let full = verbosity >= 3;
  for (from, to) in replacements {
    eprintln!("{}", replacement_line(label, from, to, full));
  }
}

/// Full text (may span lines) at verbosity 3+, single-line preview at verbosity 2.
pub fn replacement_line(label: &str, from: &str, to: &str, full: bool) -> String {
  if full {
    format!("  {label}: {from} -> {to}")
  } else {
    format!("  {label}: {} -> {}", preview(from), preview(to))
  }
}

/// Single-line, length-capped preview of one replacement side.
pub fn preview(text: &str) -> String {
  let escaped = text.replace('\r', "\\r").replace('\n', "\\n").replace('\t', "\\t");
  let count = escaped.chars().count();
  if count <= PREVIEW_CHARS {
    return escaped;
  }

  let kept: String = escaped.chars().take(PREVIEW_CHARS).collect();
  format!("{kept}…(+{} chars)", count - PREVIEW_CHARS)
}

/// Prints a message body when verbosity is at least 4.
pub fn print_body(verbosity: u8, label: &str, body: &[u8]) {
  if verbosity < 4 {
    return;
  }

  let truncated = body.len() > MAX_BODY;
  let kept = &body[..body.len().min(MAX_BODY)];
  let text = String::from_utf8_lossy(kept);

  if truncated {
    eprintln!("  {label}: {text}...(truncated)");
  } else {
    eprintln!("  {label}: {text}");
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn short_replacement_stays_on_one_line() {
    let from = "x\nb";
    let to = "y";
    let expected = "  response path: x\\nb -> y".to_string();
    let actual = replacement_line("response path", from, to, false);
    assert_eq!(actual, expected);
  }

  #[test]
  fn long_replacement_is_capped() {
    let from = "x".repeat(350);
    let to = "y";
    let expected = format!("  response path: {}…(+50 chars) -> y", "x".repeat(300));
    let actual = replacement_line("response path", &from, to, false);
    assert_eq!(actual, expected);
  }

  #[test]
  fn full_replacement_keeps_everything() {
    let from = "a\nb";
    let to = "c";
    let expected = "  response path: a\nb -> c".to_string();
    let actual = replacement_line("response path", from, to, true);
    assert_eq!(actual, expected);
  }
}
