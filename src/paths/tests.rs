  use super::*;

  fn map() -> PathMap {
    PathMap::from_mounts("drvfs /mnt/c virtiofs rw 0 0\n").with_distro("Ubuntu")
  }

  #[test]
  fn windows_backslash_path_becomes_linux_path() {
    let map = map();
    let input = r"C:\Users\Fabrizio\project";
    let expected = Some("/mnt/c/Users/Fabrizio/project".to_string());
    let actual = map.windows_to_linux(input);
    assert_eq!(actual, expected);
  }

  #[test]
  fn windows_forward_slash_path_becomes_linux_path() {
    let map = map();
    let input = "C:/Users/Fabrizio/project/";
    let expected = Some("/mnt/c/Users/Fabrizio/project/".to_string());
    let actual = map.windows_to_linux(input);
    assert_eq!(actual, expected);
  }

  #[test]
  fn unmounted_drive_stays_none() {
    let map = map();
    let input = r"Z:\foo";
    let expected = None;
    let actual = map.windows_to_linux(input);
    assert_eq!(actual, expected);
  }

  #[test]
  fn non_path_text_stays_none() {
    let map = map();
    let input = "hello";
    let expected = None;
    let actual = map.windows_to_linux(input);
    assert_eq!(actual, expected);
  }

  #[test]
  fn matching_wsl_unc_becomes_linux_path() {
    let map = map();
    let input = r"\\wsl.localhost\Ubuntu\home\fabrizio\p";
    let expected = Some("/home/fabrizio/p".to_string());
    let actual = map.windows_to_linux(input);
    assert_eq!(actual, expected);
  }

  #[test]
  fn foreign_wsl_unc_stays_none() {
    let map = map();
    let input = r"\\wsl.localhost\Other\home\x";
    let expected = None;
    let actual = map.windows_to_linux(input);
    assert_eq!(actual, expected);
  }

  #[test]
  fn mounted_linux_path_becomes_windows_path() {
    let map = map();
    let input = "/mnt/c/Users/x";
    let expected = Some(r"C:\Users\x".to_string());
    let actual = map.linux_to_windows(input);
    assert_eq!(actual, expected);
  }

  #[test]
  fn drive_root_becomes_windows_root() {
    let map = map();
    let input = "/mnt/c";
    let expected = Some(r"C:\".to_string());
    let actual = map.linux_to_windows(input);
    assert_eq!(actual, expected);
  }

  #[test]
  fn non_mount_letter_stays_none() {
    let map = map();
    let input = "/mnt/cdrom";
    let expected = None;
    let actual = map.linux_to_windows(input);
    assert_eq!(actual, expected);
  }

  #[test]
  fn unmounted_linux_path_stays_none() {
    let map = map();
    let input = "/usr/bin";
    let expected = None;
    let actual = map.linux_to_windows(input);
    assert_eq!(actual, expected);
  }

  #[test]
  fn embedded_linux_path_in_text_is_translated() {
    let map = map();
    let input = "edited /mnt/c/Users/x/src/main.rs now";
    let expected = r"edited C:\Users\x\src\main.rs now".to_string();
    let actual = map.translate_text(input);
    assert_eq!(actual, expected);
  }

  #[test]
  fn lookalike_mount_in_text_stays() {
    let map = map();
    let input = "/mnt/cdrom stays";
    let expected = "/mnt/cdrom stays".to_string();
    let actual = map.translate_text(input);
    assert_eq!(actual, expected);
  }

  #[test]
  fn text_without_paths_stays() {
    let map = map();
    let input = "nothing here";
    let expected = "nothing here".to_string();
    let actual = map.translate_text(input);
    assert_eq!(actual, expected);
  }

#[test]
fn mid_word_mount_is_not_a_path() {
  let map = map();
  let input = "foo/mnt/c/bar";
  let expected = "foo/mnt/c/bar".to_string();
  let actual = map.translate_text(input);
  assert_eq!(actual, expected);
}

#[test]
fn url_path_is_not_a_mount_path() {
  let map = map();
  let input = "https://example.com/mnt/c/x";
  let expected = "https://example.com/mnt/c/x".to_string();
  let actual = map.translate_text(input);
  assert_eq!(actual, expected);
}

#[test]
fn file_url_gets_canonical_windows_form() {
  let map = map();
  let input = "open file:///mnt/c/Users/x.jar now";
  let expected = "open file:///C:/Users/x.jar now".to_string();
  let actual = map.translate_text(input);
  assert_eq!(actual, expected);
}

#[test]
fn short_file_url_gets_canonical_windows_form() {
  let map = map();
  let input = "open file:/mnt/c/x now";
  let expected = "open file:///C:/x now".to_string();
  let actual = map.translate_text(input);
  assert_eq!(actual, expected);
}

#[test]
fn file_scheme_lookalike_is_not_rewritten() {
  let map = map();
  let input = "profile:/mnt/c/x";
  let expected = "profile:/mnt/c/x".to_string();
  let actual = map.translate_text(input);
  assert_eq!(actual, expected);
}

#[test]
fn embedded_path_with_space_extends_to_existing_path() {
  let map = map();
  let input = "see /mnt/c/My Documents/x now";
  let expected = r"see C:\My Documents\x now".to_string();
  let actual = map.translate_text_with(input, &|path| path == "/mnt/c/My Documents/x");
  assert_eq!(actual, expected);
}

#[test]
fn missing_extended_path_falls_back_to_stop_rule() {
  let map = map();
  let input = "see /mnt/c/My Documents/x now";
  let expected = r"see C:\My Documents/x now".to_string();
  let actual = map.translate_text_with(input, &|_| false);
  assert_eq!(actual, expected);
}

#[test]
fn file_url_with_space_encodes_percent_twenty() {
  let map = map();
  let input = "file:/mnt/c/a b.txt";
  let expected = "file:///C:/a%20b.txt".to_string();
  let actual = map.translate_text_with(input, &|path| path == "/mnt/c/a b.txt");
  assert_eq!(actual, expected);
}

#[test]
fn extension_window_cuts_at_char_boundary() {
  let map = map();
  let input = format!("see /mnt/c/Users/x ab{}", "→".repeat(400));
  let expected = format!("see C:\\Users\\x ab{}", "→".repeat(400));
  let actual = map.translate_text_with(&input, &|_| false);
  assert_eq!(actual, expected);
}

#[test]
fn multibyte_before_file_scheme_does_not_panic() {
  let map = map();
  let input = "x→file:/mnt/c/y z";
  let expected = "x→file:///C:/y z".to_string();
  let actual = map.translate_text_with(input, &|_| false);
  assert_eq!(actual, expected);
}

#[test]
fn existing_wsl_path_becomes_unc_path() {
  let map = map();
  let input = "/tmp";
  let expected = "\\\\wsl.localhost\\Ubuntu\\tmp".to_string();
  let actual = map.translate_value(input);
  assert_eq!(actual, expected);
}

#[test]
fn missing_wsl_path_stays() {
  let map = map();
  let input = "/no/such/path/owp-test";
  let expected = "/no/such/path/owp-test".to_string();
  let actual = map.translate_value(input);
  assert_eq!(actual, expected);
}

#[test]
fn wsl_unc_path_needs_distro_name() {
  let map = PathMap::from_mounts("drvfs /mnt/c virtiofs rw 0 0\n");
  let input = "/tmp";
  let expected = "/tmp".to_string();
  let actual = map.translate_value(input);
  assert_eq!(actual, expected);
}
