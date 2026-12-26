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
  pub verbosity: u8,
  /// Seconds a service.json read is reused for.
  pub cache_ttl: u64,
}

/// Prints the --help text.
#[allow(clippy::print_stdout)] // help text goes to stdout by contract
pub fn print_help() {
  println!(
    "opencode-wsl-proxy - translate Windows/WSL paths between a Windows VS Code client and an OpenCode server

USAGE:
    opencode-wsl-proxy [OPTIONS]

OPTIONS:
    --listen <ADDR>       address to listen on          (default: 127.0.0.1:4097)
    --upstream <URL>      OpenCode server URL           (default: .url from the service registration
                                                         file, cached for --cache-ttl seconds;
                                                         fallback http://127.0.0.1:4096)
    --user <NAME>         Basic auth user for upstream  (default: opencode)
    --password <PW>       Basic auth password           (default: OPENCODE_SERVER_PASSWORD env var,
                                                         then the service registration file)
    --service-file <PATH> service.json used for the password fallback
                          (default: $XDG_STATE_HOME/opencode/service.json
                                    or $HOME/.local/state/opencode/service.json)
    --cache-ttl <SECS>    seconds a service.json read is reused (default: 180); the file is
                          also re-read right after a failed upstream call
    -v, -vv, -vvv, -vvvv stderr verbosity (repeatable):
                            -v     one line per request
                            -vv    also path replacements, shortened to one line
                            -vvv   also full path replacements
                            -vvvv  also request and response contents
    --help                show this help
    --version, -V         print the version and exit

PASSWORD ORDER: --password, then OPENCODE_SERVER_PASSWORD, then .password
from the service registration file.
"
  );
}

/// Parses command-line flags and environment variables into a Config.
#[allow(clippy::print_stdout)] // --help and --version must print to stdout
pub fn parse_args() -> Config {
  let mut config = 
    Config {
      listen: "127.0.0.1:4097".to_string(),
      upstream: String::new(),
      upstream_given: false,
      user: "opencode".to_string(),
      password: String::new(),
      service_path: PathBuf::new(),
      verbosity: 0,
      cache_ttl: 180,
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
      "--cache-ttl" => {
        let value = take_flag_value(&mut args, &arg);
        config.cache_ttl = match value.parse::<u64>() {
          Ok(seconds) => seconds,
          Err(_) => {
            eprintln!("--cache-ttl expects seconds, got {value}");
            exit(2);
          }
        };
      }
      "--help" | "-h" => {
        print_help();
        exit(0);
      }
      "--version" | "-V" => {
        println!("opencode-wsl-proxy {}", env!("CARGO_PKG_VERSION"));
        exit(0);
      }
      other => match verbosity_flag(other) {
        Some(level) => config.verbosity = config.verbosity.saturating_add(level).min(4),
        None => {
          eprintln!("unknown argument: {other}");
          print_help();
          exit(2);
        }
      },
    }
  }

  config.service_path = resolve_service_file(service_file_arg);

  if config.password.is_empty() {
    config.password = env::var("OPENCODE_SERVER_PASSWORD").unwrap_or_default();
  }

  config
}

/// "-v" -> 1, "-vv" -> 2, "-vvv" -> 3, "-vvvv" -> 4; anything else -> None.
fn verbosity_flag(arg: &str) -> Option<u8> {
  let dashes = arg.strip_prefix('-')?;
  if dashes.is_empty() || !dashes.chars().all(|ch| ch == 'v') {
    return None;
  }

  Some(dashes.len().min(4) as u8)
}

fn resolve_service_file(service_file_arg: String) -> PathBuf {
  if service_file_arg.is_empty() {
    service::default_service_file()
  } else {
    PathBuf::from(service_file_arg)
  }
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
