# opencode-wsl-proxy

Path-translating reverse proxy between a native Windows VS Code / Varro client and an OpenCode server running in WSL.

- Listens on `127.0.0.1:4097`; with no flags it follows the registered OpenCode service (`.url` and `.password` from service.json, re-read on every request), with fallback port 4096.
- Requests: whole-string Windows paths (`C:\Users\...`, `\\wsl.localhost\<distro>\...`) become Linux paths (`/mnt/c/Users/...`), in JSON bodies and in query params `directory`, `path`, `location[directory]`.
- Responses (JSON and SSE): Linux paths under `/mnt/<drive>` become Windows paths (`C:\...`), including paths embedded in tool output and diffs.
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
target/release/opencode-wsl-proxy --debug
```

`--debug` writes every message to the default log file (`~/.local/state/opencode-wsl-proxy/messages.jsonl`); `--log <FILE>` only moves that file.

Or fixed endpoints — a dedicated server:

```sh
# terminal 1: OpenCode server
OPENCODE_SERVER_USERNAME=opencode OPENCODE_SERVER_PASSWORD=choose-a-password \
  opencode serve --port 4096 --hostname 127.0.0.1

# terminal 2: proxy
target/release/opencode-wsl-proxy \
  --upstream http://127.0.0.1:4096 --password choose-a-password --debug
```

## Options

| Option | Default | Purpose |
| --- | --- | --- |
| `--listen <ADDR>` | `127.0.0.1:4097` | Listen address |
| `--upstream <URL>` | `.url` from the service registration file (re-read every request); fallback `http://127.0.0.1:4096` | OpenCode server URL |
| `--user <NAME>` | `opencode` | Upstream Basic auth user |
| `--password <PW>` | see order below | Upstream Basic auth password |
| `--service-file <PATH>` | `$XDG_STATE_HOME/opencode/service.json` or `$HOME/.local/state/opencode/service.json` | Registration file for URL and password fallback |
| `--log <FILE>` | `$XDG_STATE_HOME/opencode-wsl-proxy/messages.jsonl`, else `$HOME/.local/state/opencode-wsl-proxy/messages.jsonl` | Message log location; only changes the default — logging is enabled by `--debug` |
| `--debug` | off | Write every message to the log file and print one status line per request on stderr |
| `--help` | | Usage |

**Order:** explicit `--upstream` / `--password` win; otherwise `.url` and `.password` come from the registration file, both re-read on every request — a service restart on a new port or with a new password needs no proxy restart. A fresh `opencode serve` started without an explicit password generates its own random one (printed as `server password ...` on its stdout), which the fallback cannot know.

## Debug log (`--debug`)

Enabled by `--debug`; `--log <FILE>` only changes the location (parent directories are created).
JSON lines, one entry per message:

- `request` / `request_to_upstream` — Varro's message before and after translation
- `response_from_upstream` / `response` — OpenCode's reply before and after translation
- `sse` — every event line sent to Varro

Bodies are cut at 128 KiB (`"truncated": true`). Reproduce the problem, then share the log file.

## Varro (Windows VS Code user settings)

```json
{
  "varro.server.autoStart": false,
  "varro.server.port": 4097
}
```

Reload the VS Code window. WSL2 mirrored networking must be on (`.wslconfig`: `networkingMode=mirrored`).

## Limitations

- Request translation only converts string values that are exactly a Windows path; Windows paths embedded in prompts stay untouched.
- Embedded path translation stops at whitespace/quotes/brackets; paths containing those characters convert only when the whole string is the path.
- Mount map is read from `/proc/mounts` at startup; mount changes need a restart.
- WebSocket upgrades (pty/browser tunnels) are not proxied.

## Logging conventions

The binary follows standard Linux conventions, ready for a systemd unit:

- stdout stays silent at runtime; only `--help` and `--version` print to it.
- All diagnostics (startup, `--debug` status lines, shutdown, errors) go to stderr without
  timestamps — journald adds its own.
- Exit codes: `0` success, `1` runtime error, `2` usage error; SIGINT/SIGTERM shut down
  gracefully with exit `0`.
- No log files by default: run under systemd and the journal captures stderr. The message log is
  opt-in via `--debug`, and `--log -` writes it to stderr as JSON lines instead of a file.

## Contributing

See [CONTRIBUTING.md](.github/CONTRIBUTING.md). By participating you agree to the
[Code of Conduct](.github/CODE_OF_CONDUCT.md).

## License

MIT — see [LICENSE](LICENSE).
