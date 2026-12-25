//! Path translation between Windows and WSL.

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
            let letter = target.strip_prefix("/mnt/").unwrap_or("");

            let mut letters = letter.chars();
            if let (Some(ch), None) = (letters.next(), letters.next()) {
                if ch.is_ascii_alphabetic() {
                    drives.push((ch.to_ascii_lowercase(), ch.to_ascii_uppercase()));
                }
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

    /// Replaces every "/mnt/c/..." occurrence inside arbitrary text.
    pub fn translate_text(&self, text: &str) -> String {
        if !text.contains("/mnt/") {
            return text.to_owned();
        }

        let mut result = String::with_capacity(text.len());
        let mut rest = text;

        while let Some(found) = rest.find("/mnt/") {
            let (before, tail) = rest.split_at(found);
            result.push_str(before);

            match self.translate_one_path(tail) {
                Some((windows_path, consumed)) => {
                    result.push_str(&windows_path);
                    rest = &tail[consumed..];
                }
                None => {
                    result.push_str("/mnt/");
                    rest = &tail["/mnt/".len()..];
                }
            }
        }

        result.push_str(rest);

        result
    }

    /// Whole-value helper used for response strings: exact match first, then text inside.
    pub fn translate_value(&self, value: &str) -> String {
        if let Some(windows) = self.linux_to_windows(value) {
            return windows;
        }
        self.translate_text(value)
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

    fn translate_one_path(&self, text: &str) -> Option<(String, usize)> {
        let letter_pos = "/mnt/".len();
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

        let end = path_length(&text[after_letter..]);
        let end = after_letter + end;

        let path = &text[..end];
        let windows = self.linux_to_windows(path)?;

        Some((windows, end))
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

fn path_length(text: &str) -> usize {
    for (index, ch) in text.char_indices() {
        if ch.is_whitespace() || "'\"`<>|*?,;()[]{}".contains(ch) {
            return index;
        }
    }
    text.len()
}

#[cfg(test)]
mod tests;
