# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Crate lints: `unsafe_code = "forbid"`; clippy `unwrap_used`, `expect_used`, `wildcard_imports`, `todo`,
  `unimplemented`, `dbg_macro`, `mem_forget`, `print_stdout` denied (allowed only where justified, and in
  tests for the first three).
- `cargo-deny` check (`deny.toml`) in CI: advisories, license allow-list, sources.
- `--cache-ttl <SECS>` (default 180): seconds a service registration file read is reused.

### Changed

- Logging replaced: `--debug` and the JSON-lines `--log` file are gone. Verbosity is incremental on
  stderr: `-v` one line per request (`GET /path -> 200 OK via http://...`), `-vv` also shortened
  single-line path replacements, `-vvv` full path replacements, `-vvvv` also request and response
  contents.
- Existing Linux paths outside `/mnt` (`/tmp/...`) translate to `\\wsl.localhost\<distro>\...` in
  whole response string values.
- Embedded path translation: `file:` URLs become canonical `file:///C:/...`, and left boundaries
  prevent mid-word `/mnt/` matches.
- Ignore overruns of the extension window and non-char-boundary slicing in embedded path translation.
- Two-space indentation (`rustfmt.toml` `tab_spaces = 2`), hand-formatted, rustfmt not run.
- Upstream URL and password come from a single registration file read, reused for `--cache-ttl`
  seconds instead of being re-read on every request, and re-read right after a failed upstream call
  or a 401/403 reply.
- Path translation no longer touches the filesystem: embedded paths stop at the whitespace/quote
  rule instead of probing `Path::exists` (each probe cost 1-4 ms on `/mnt/c`, so a response with a
  thousand paths took seconds), and whole-string Linux paths outside `/mnt` convert to UNC even
  when they do not exist.

## [0.1.0] - 2026-12-24

### Added

- Initial release: reverse proxy that translates Windows and WSL paths between a native Windows
  VS Code client and an OpenCode server running in WSL.
- JSON and SSE path translation in both directions, including paths embedded in tool output.
- Upstream discovery: URL and password re-read from the OpenCode service registration file on every
  request (explicit `--upstream` / `--password` flags win).
- Upstream Basic auth injection so the Windows extension host needs no credentials.
- `--debug` message log (JSON lines) with a default location under the user's state directory;
  `--log` only changes that location.
