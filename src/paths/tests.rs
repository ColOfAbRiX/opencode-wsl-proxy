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
