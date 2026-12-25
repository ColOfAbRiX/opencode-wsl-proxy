//! Command-line configuration for opencode-wsl-proxy.

use crate::service;
use std::env;
use std::path::PathBuf;
use std::process::exit;

/// Everything the proxy was started with, from command-line flags and environment.
pub struct Config {
    pub listen: String,
    pub upstream: String,
    pub upstream_given: bool,
    pub user: String,
    pub password: String,
    pub service_path: PathBuf,
    pub log_file: String,
    pub debug: bool,
}

/// Prints the --help text.
pub fn print_help() {
    println!(
        "opencode-wsl-proxy - translate Windows/WSL paths between Varro and an OpenCode server

USAGE:
    opencode-wsl-proxy [OPTIONS]

OPTIONS:
    --listen <ADDR>       address to listen on          (default: 127.0.0.1:4097)
    --upstream <URL>      OpenCode server URL           (default: .url from the service registration
                                                         file, read again on every request;
                                                         fallback http://127.0.0.1:4096)
    --user <NAME>         Basic auth user for upstream  (default: opencode)
    --password <PW>       Basic auth password           (default: OPENCODE_SERVER_PASSWORD env var,
                                                         then the service registration file)
    --service-file <PATH> service.json used for the password fallback
                          (default: $XDG_STATE_HOME/opencode/service.json
                                    or $HOME/.local/state/opencode/service.json)
    --log <FILE>          message log file            (default: $XDG_STATE_HOME/opencode-wsl-proxy/
                                                       messages.jsonl, or $HOME/.local/state/
                                                       opencode-wsl-proxy/messages.jsonl;
                                                       only changes the default location;
                                                       \"-\" writes to stderr instead, for
                                                       systemd/journald)
    --debug               write every message to the log file and print one status line per
                          request to stderr
    --help                show this help
    --version, -V         print the version and exit

PASSWORD ORDER: --password, then OPENCODE_SERVER_PASSWORD, then .password
from the service registration file.
"
    );
}

/// Parses command-line flags and environment variables into a Config.
pub fn parse_args() -> Config {
    let mut config = Config {
        listen: "127.0.0.1:4097".to_string(),
        upstream: String::new(),
        upstream_given: false,
        user: "opencode".to_string(),
        password: String::new(),
        service_path: PathBuf::new(),
        log_file: String::new(),
        debug: false,
    };

    let mut args = env::args().skip(1);
    let mut service_file_arg = String::new();

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--listen" => config.listen = take_flag_value(&mut args, &arg),
            "--upstream" => {
                config.upstream = take_flag_value(&mut args, &arg);
                config.upstream_given = true;
            }
            "--user" => config.user = take_flag_value(&mut args, &arg),
            "--password" => config.password = take_flag_value(&mut args, &arg),
            "--service-file" => service_file_arg = take_flag_value(&mut args, &arg),
            "--log" => config.log_file = take_flag_value(&mut args, &arg),
            "--debug" => config.debug = true,
            "--help" | "-h" => {
                print_help();
                exit(0);
            }
            "--version" | "-V" => {
                println!("opencode-wsl-proxy {}", env!("CARGO_PKG_VERSION"));
                exit(0);
            }
            other => {
                eprintln!("unknown argument: {other}");
                print_help();
                exit(2);
            }
        }
    }

    config.service_path = resolve_service_file(service_file_arg);

    if config.password.is_empty() {
        config.password = env::var("OPENCODE_SERVER_PASSWORD").unwrap_or_default();
    }

    config
}

fn resolve_service_file(service_file_arg: String) -> PathBuf {
    if service_file_arg.is_empty() {
        service::default_service_file()
    } else {
        PathBuf::from(service_file_arg)
    }
}

/// Default message log location under the user's state directory.
pub fn default_log_file() -> PathBuf {
    let state_dir = match env::var("XDG_STATE_HOME") {
        Ok(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => {
            let home = env::var("HOME").unwrap_or_default();
            PathBuf::from(home).join(".local/state")
        }
    };

    state_dir
        .join("opencode-wsl-proxy")
        .join("messages.jsonl")
}

fn take_flag_value(args: &mut impl Iterator<Item = String>, flag: &str) -> String {
    match args.next() {
        Some(value) => value,
        None => {
            eprintln!("missing value for {flag}");
            exit(2);
        }
    }
}
