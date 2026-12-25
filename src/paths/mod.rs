//! Path translation between Windows and WSL.

mod embed;

use std::env;
use std::fs;

/// Knows which Windows drives are mounted under /mnt (for example /mnt/c -> C:).
pub struct PathMap {
  /// (lowercase Linux letter, uppercase Windows drive letter)
  drives: Vec<(char, char)>,
  /// WSL distribution name, for \\wsl.localhost\<distro>\... paths.
  wsl_distro: String,
}

impl PathMap {
  /// Reads the mounts from /proc/mounts and the distribution name from the environment.
  pub fn detect() -> PathMap {
    let mounts = fs::read_to_string("/proc/mounts").unwrap_or_default();
    let distro = env::var("WSL_DISTRO_NAME").unwrap_or_default();
    PathMap::from_mounts(&mounts).with_distro(&distro)
  }

  /// Keeps only mount points shaped like a single drive letter: /mnt/c, /mnt/d, ...
  pub fn from_mounts(mounts: &str) -> PathMap {
    let mut drives = Vec::new();

    for line in mounts.lines() {
      let mut words = line.split_whitespace();
      let _device = words.next();
      let target = words.next().unwrap_or("");

      if let Some(ch) = single_drive_letter(target) {
        drives.push((ch.to_ascii_lowercase(), ch.to_ascii_uppercase()));
      }
    }

    drives.sort();
    drives.dedup();

    PathMap { drives, wsl_distro: String::new() }
  }

  pub fn with_distro(mut self, distro: &str) -> PathMap {
    self.wsl_distro = distro.to_owned();
    self
  }

  /// "C:\Users\x" or "C:/Users/x" -> Some("/mnt/c/Users/x").
  /// Also accepts "\\wsl.localhost\<distro>\...". Returns None when it is not a Windows path.
  pub fn windows_to_linux(&self, value: &str) -> Option<String> {
    // WSL UNC path: \\wsl.localhost\Ubuntu\home\x
    if let Some(rest) = self.strip_wsl_unc(value) {
      return Some(format!("/{rest}"));
    }

    // Normal drive path: C:\... or C:/...
    let rest = strip_drive_prefix(value)?;
    let drive = rest.0;
    let tail = rest.1;

    let letter = self.linux_letter_for_drive(drive)?;
    let tail = tail.replace('\\', "/");

    Some(format!("/mnt/{letter}/{tail}"))
  }

  /// "/mnt/c/Users/x" -> Some("C:\Users\x"). Returns None when it is not a mounted Linux path.
  pub fn linux_to_windows(&self, value: &str) -> Option<String> {
    let rest = value.strip_prefix("/mnt/")?;
    let mut chars = rest.chars();
    let letter = chars.next()?;
    let drive = self.windows_drive_for_letter(letter)?;
    let after_letter = chars.as_str();

    let tail = match after_letter.strip_prefix('/') {
      Some(tail) => format!("{drive}:\\{}", tail.replace('/', "\\")),
      None if after_letter.is_empty() => format!("{drive}:\\"),
      None => return None,
    };

    Some(tail)
  }

  // Private helpers below.

  fn linux_letter_for_drive(&self, drive: char) -> Option<char> {
    let upper = drive.to_ascii_uppercase();
    self.drives.iter().find(|(_, u)| *u == upper).map(|(l, _)| *l)
  }

  fn windows_drive_for_letter(&self, letter: char) -> Option<char> {
    let lower = letter.to_ascii_lowercase();
    self.drives.iter().find(|(l, _)| *l == lower).map(|(_, u)| *u)
  }

  fn strip_wsl_unc(&self, value: &str) -> Option<String> {
    if self.wsl_distro.is_empty() {
      return None;
    }

    for prefix in ["\\\\wsl.localhost\\", "\\\\wsl$\\"] {
      let Some(rest) = value.strip_prefix(prefix) else { continue };
      let rest = rest.replace('\\', "/");
      let Some((distro, path)) = rest.split_once('/') else { continue };
      if distro.eq_ignore_ascii_case(&self.wsl_distro) {
        return Some(path.to_owned());
      }
    }
    None
  }
}

/// "/mnt/c" -> Some('c'); other shapes and longer names -> None.
fn single_drive_letter(target: &str) -> Option<char> {
  let letter = target.strip_prefix("/mnt/")?;
  let mut letters = letter.chars();
  let ch = letters.next()?;
  if letters.next().is_some() || !ch.is_ascii_alphabetic() {
    return None;
  }

  Some(ch)
}

fn strip_drive_prefix(value: &str) -> Option<(char, &str)> {
  let bytes = value.as_bytes();
  if bytes.len() < 3 || bytes[1] != b':' || (bytes[2] != b'\\' && bytes[2] != b'/') {
    return None;
  }
  let drive = value.chars().next()?;
  if !drive.is_ascii_alphabetic() {
    return None;
  }
  Some((drive, &value[3..]))
}

#[cfg(test)]
mod tests;
