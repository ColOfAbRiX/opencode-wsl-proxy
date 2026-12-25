# Contributing

We are very happy to welcome new contributors!

## How can I contribute?

### Report a bug

If you think you have found a bug, please search our issue tracker to see if anyone has already
reported it.

If you are the first to have noticed it, please create an issue using the bug report template and
provide everything that might help us resolve it. The "how to reproduce" is the most important part
as it is the only way we have to see and catch the bug: the exact flags you started the proxy with,
the Windows/WSL path pair involved, and the output you expected.

To capture the proxy side of the problem, start it with `-v` (or `-vv`/`-vvv` for path
replacements and message contents) and attach the stderr excerpt (redact prompts, file
contents, and credentials first).

You are welcome to try and fix your bug by submitting a pull request (see the Pull requests section
below).

### Feature requests and enhancements

We are open to feature requests, be sure to search our issue tracker to see if anyone has already
asked for it.

### Pull requests

The easiest way to contribute is to pick an issue labelled as a bug or feature and submit a pull
request.

Before opening the pull request, please make sure that:

- the code builds with `cargo build --release`
- the tests pass with `cargo test`
- clippy is clean with `cargo clippy -- -D warnings`
- new behavior comes with new tests (inputs, expected value, actual value — one scenario per test)

We use GitHub Actions to run the same checks on every push and pull request.

Please note that this project may not be perfect and we reserve the right to reject any pull
request that does not meet the project's standards or that does not fit the project's goals.
