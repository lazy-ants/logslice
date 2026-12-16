# Contributing

Bug reports and focused pull requests are welcome.

## Setup

A stable Rust toolchain (edition 2021). There are no external crates.

```sh
cargo build
cargo test --locked
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

CI runs the last three on every push and pull request; run them locally before you open one.

## Layout

- `src/parser.rs`: splitting a log line into timestamp, level and message.
- `src/level.rs`: level names and ordering.
- `src/filter.rs`: level, time-window and substring filters.
- `src/main.rs`: flags, I/O and the process exit code.
- `tests/cli.rs`: end-to-end tests that run the built binary.

## Guidelines

- Please do not add dependencies.
- Behaviour changes come with tests, including a failing-input case where relevant.
- Keep commits focused, with a short imperative subject in the `type(scope): summary` style.
- Security issues: do not open a public issue; use GitHub's private vulnerability reporting
  on the repository.
