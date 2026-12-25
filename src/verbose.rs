//! Verbosity-gated diagnostic output on stderr.
//! Levels: 0 quiet, 1 one line per request, 2 path replacements, 3 contents.

/// Bodies longer than this are cut off in verbose output.
const MAX_BODY: usize = 128 * 1024;

/// Prints one line per translated path when verbosity is at least 2.
pub fn print_replacements(verbosity: u8, label: &str, replacements: &[(String, String)]) {
  if verbosity < 2 {
    return;
  }

  for (from, to) in replacements {
    eprintln!("  {label}: {from} -> {to}");
  }
}

/// Prints a message body when verbosity is at least 3.
pub fn print_body(verbosity: u8, label: &str, body: &[u8]) {
  if verbosity < 3 {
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
