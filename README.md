# opencode-wsl-proxy

Path-translating reverse proxy between a native Windows VS Code client and an OpenCode server running in WSL.

- Listens on `127.0.0.1:4097`; with no flags it follows the registered OpenCode service (`.url` and `.password` from service.json, read at most once per `--cache-ttl` seconds), with fallback port 4096.
- Requests: whole-string Windows paths (`C:\Users\...`, `\\wsl.localhost\<distro>\...`) become Linux paths (`/mnt/c/Users/...`), in JSON bodies and in query params `directory`, `path`, `location[directory]`.
- Responses (JSON and SSE): Linux paths under `/mnt/<drive>` become Windows paths (`C:\...`), including paths embedded in tool output and diffs. Whole-string values that are existing Linux paths outside `/mnt` (e.g. `/tmp/...`) become `\\wsl.localhost\<distro>\...`.
- Injects upstream Basic auth, so the Windows extension host needs no credentials.
- OpenCode's own port and database are untouched; sessions keep Linux paths in the database.

## Build and test

```sh
cargo test
cargo build --release
```

With the broken rustup default (Windows toolchain active in WSL): prefix with `+1.89.0-x86_64-unknown-linux-gnu`.

## Run

Zero-config — follows the registered OpenCode service:

```sh
target/release/opencode-wsl-proxy -v
```

Or fixed endpoints — a dedicated server:

```sh
# terminal 1: OpenCode server
OPENCODE_SERVER_USERNAME=opencode OPENCODE_SERVER_PASSWORD=choose-a-password \
  opencode serve --port 4096 --hostname 127.0.0.1

# terminal 2: proxy
target/release/opencode-wsl-proxy \
  --upstream http://127.0.0.1:4096 --password choose-a-password -v
```

## Options

| Option | Default | Purpose |
| --- | --- | --- |
| `--listen <ADDR>` | `127.0.0.1:4097` | Listen address |
| `--upstream <URL>` | `.url` from the service registration file (cached for `--cache-ttl` seconds); fallback `http://127.0.0.1:4096` | OpenCode server URL |
| `--user <NAME>` | `opencode` | Upstream Basic auth user |
| `--password <PW>` | see order below | Upstream Basic auth password |
| `--service-file <PATH>` | `$XDG_STATE_HOME/opencode/service.json` or `$HOME/.local/state/opencode/service.json` | Registration file for URL and password fallback |
| `--cache-ttl <SECS>` | `180` | Seconds a registration file read is reused; also re-read right after a failed upstream call or a 401/403 reply |
| `-v`, `-vv`, `-vvv`, `-vvvv` | quiet | stderr verbosity: `-v` one line per request; `-vv` also shortened path replacements; `-vvv` full path replacements; `-vvvv` also request/response contents |
| `--help` | | Usage |

**Order:** explicit `--upstream` / `--password` win; otherwise `.url` and `.password` come from the registration file, read at most once per `--cache-ttl` seconds (one file read for both) and re-read immediately after a failed upstream call or a 401/403 reply — a service restart on a new port or with a new password needs no proxy restart. A fresh `opencode serve` started without an explicit password generates its own random one (printed as `server password ...` on its stdout), which the fallback cannot know.

## Verbosity

Everything goes to stderr (journald captures it); stdout stays silent.

| Level | Output |
| --- | --- |
| (none) | no per-request output — startup and shutdown lines only |
| `-v` | one line per request: `GET /api/session/ses_... -> 200 OK via http://127.0.0.1:49374` |
| `-vv` | also every path replacement, both directions, one line each: `  request path: C:\... -> /mnt/c/...` / `  response path: /mnt/c/... -> C:\...`; newlines escaped and each side cut at 300 chars with `…(+N chars)` |
| `-vvv` | full path replacements (may span lines, complete JSON content) |
| `-vvvv` | also request and response bodies (SSE event lines included), cut at 128 KiB with `...(truncated)` |

Flags are repeatable (`-v -v` equals `-vv`).

## VS Code (Windows user settings)

Configure the OpenCode client extension to use port `4097` with auto-start disabled, then reload the VS Code window. WSL2 mirrored networking must be on (`.wslconfig`: `networkingMode=mirrored`).

## Limitations

- Request translation only converts string values that are exactly a Windows path; Windows paths embedded in prompts stay untouched.
- Embedded path translation stops at whitespace/quotes/brackets; paths containing those characters convert only when the whole string is the path.
- Mount map is read from `/proc/mounts` at startup; mount changes need a restart.
- WebSocket upgrades (pty/browser tunnels) are not proxied.

## Logging conventions

The binary follows standard Linux conventions, ready for a systemd unit:

- stdout stays silent at runtime; only `--help` and `--version` print to it.
- All diagnostics (startup, per-request lines, shutdown, errors) go to stderr without
  timestamps — journald adds its own.
- Exit codes: `0` success, `1` runtime error, `2` usage error; SIGINT/SIGTERM shut down
  gracefully with exit `0`.
- No log files: stderr is the log (systemd journal captures it); raise detail with `-v`/`-vv`/`-vvv`/`-vvvv`.

## Contributing

See [CONTRIBUTING.md](.github/CONTRIBUTING.md). By participating you agree to the
[Code of Conduct](.github/CODE_OF_CONDUCT.md).

## License

MIT — see [LICENSE](LICENSE).
