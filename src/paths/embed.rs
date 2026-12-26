//! Embedded path translation inside free text (assistant prose, tool output).

use super::PathMap;

/// Characters that end a path candidate while scanning text.
const PATH_STOP_CHARS: &str = "'\"`<>|*?,;()[]{}";

const FILE_SCHEME: &str = "file:";

impl PathMap {
  /// Whole-value helper used for response strings: exact match first, then WSL UNC, then text inside.
  pub fn translate_value(&self, value: &str) -> String {
    if let Some(windows) = self.linux_to_windows(value) {
      return windows;
    }
    if let Some(windows) = self.wsl_unc_path(value) {
      return windows;
    }
    self.translate_text(value)
  }

  /// Linux path outside /mnt -> "\\\\wsl.localhost\\<distro>\\...", whole value only.
  fn wsl_unc_path(&self, value: &str) -> Option<String> {
    if self.wsl_distro.is_empty() || !value.starts_with('/') || value.starts_with("/mnt/") {
      return None;
    }

    let trimmed = value.trim_end_matches('/');
    if trimmed.is_empty() || trimmed.contains('\n') {
      return None;
    }

    let tail = trimmed.trim_start_matches('/').replace('/', "\\");
    Some(format!("\\\\wsl.localhost\\{}\\{tail}", self.wsl_distro))
  }

  /// Replaces every "/mnt/c/..." occurrence inside arbitrary text.
  pub fn translate_text(&self, text: &str) -> String {
    if !text.contains("/mnt/") {
      return text.to_owned();
    }

    let mut result = String::with_capacity(text.len());
    let mut pos = 0;

    while let Some(found) = text[pos..].find("/mnt/") {
      let start = pos + found;
      let scheme_start = file_scheme_start(text, start);

      if !left_boundary_ok(text, start) && scheme_start.is_none() {
        result.push_str(&text[pos..start + "/mnt/".len()]);
        pos = start + "/mnt/".len();
        continue;
      }

      let Some(extent) = self.path_extent(text, start) else {
        result.push_str(&text[pos..start + "/mnt/".len()]);
        pos = start + "/mnt/".len();
        continue;
      };

      let candidate = &text[start..extent];

      if let Some(scheme_start) = scheme_start {
        if let Some(url_path) = self.windows_file_url_path(candidate) {
          result.push_str(&text[pos..scheme_start]);
          result.push_str("file:///");
          result.push_str(&url_path);

          pos = extent;
          continue;
        }
      }

      let Some(windows) = self.linux_to_windows(candidate) else {
        result.push_str(&text[pos..start + "/mnt/".len()]);
        pos = start + "/mnt/".len();
        continue;
      };

      result.push_str(&text[pos..start]);
      result.push_str(&windows);

      pos = extent;
    }

    result.push_str(&text[pos..]);

    result
  }

  // Private helpers below.

  /// End index of the path candidate that starts at `start` (the "/mnt/" slash).
  fn path_extent(&self, text: &str, start: usize) -> Option<usize> {
    let letter_pos = start + "/mnt/".len();
    let letter = text[letter_pos..].chars().next()?;
    let after_letter = letter_pos + letter.len_utf8();
    let next = text[after_letter..].chars().next();

    // Must look like /mnt/c/... or end right after the letter; /mnt/cdrom must not match.
    let boundary_ok = match next {
      None => true,
      Some(ch) => !ch.is_alphanumeric() && ch != '_' && ch != '-' && ch != '.',
    };
    if !boundary_ok || self.windows_drive_for_letter(letter).is_none() {
      return None;
    }

    Some(after_letter + path_length(&text[after_letter..]))
  }

  /// "C:/Users/x" (forward slashes) for a Linux path, with spaces percent-encoded.
  fn windows_file_url_path(&self, linux_path: &str) -> Option<String> {
    let rest = linux_path.strip_prefix("/mnt/")?;
    let mut chars = rest.chars();
    let letter = chars.next()?;
    let drive = self.windows_drive_for_letter(letter)?;
    let tail = chars.as_str();
    let tail = tail.strip_prefix('/').unwrap_or(tail);
    let encoded = tail.replace('%', "%25").replace(' ', "%20");

    Some(format!("{drive}:/{encoded}"))
  }
}

/// A "/mnt/" at `start` is a path only when nothing path-like precedes it.
fn left_boundary_ok(text: &str, start: usize) -> bool {
  match text[..start].chars().last() {
    None => true,
    Some(ch) => !(ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.' | '/' | '\\' | ':')),
  }
}

/// Byte index where a "file:" scheme starts before the path at `start`, if any.
fn file_scheme_start(text: &str, start: usize) -> Option<usize> {
  let mut scheme_end = start;
  while scheme_end > 0 && text.as_bytes()[scheme_end - 1] == b'/' {
    scheme_end -= 1;
  }

  let slashes = start - scheme_end;
  if slashes > 2 || scheme_end < FILE_SCHEME.len() {
    return None;
  }

  let candidate_start = scheme_end - FILE_SCHEME.len();
  if !text.is_char_boundary(candidate_start) {
    return None;
  }
  if !text[candidate_start..scheme_end].eq_ignore_ascii_case(FILE_SCHEME) {
    return None;
  }

  let before = text[..candidate_start].chars().last();
  match before {
    Some(ch) if ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.') => None,
    _ => Some(candidate_start),
  }
}

fn path_length(text: &str) -> usize {
  for (index, ch) in text.char_indices() {
    if ch.is_whitespace() || PATH_STOP_CHARS.contains(ch) {
      return index;
    }
  }
  text.len()
}
