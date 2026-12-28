# logslice

[![CI](https://github.com/lazy-ants/logslice/actions/workflows/ci.yml/badge.svg)](https://github.com/lazy-ants/logslice/actions/workflows/ci.yml) [![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

Filter log files by level, time window and substring. Zero dependencies, written in Rust.

Expected line format: `<RFC3339 UTC timestamp> <LEVEL> <message>`. Lines that do not match
(for example stack traces) are kept together with the entry they follow.

Levels, from least to most severe: `TRACE`, `DEBUG`, `INFO`, `WARN` (`WARNING`), `ERROR` (`ERR`),
`FATAL` (`CRITICAL`, `CRIT`), in any case.

```bash
logslice --level warn app.log
logslice --since 2026-12-01T10:00 --until 2026-12-01T11:00 --contains timeout app.log
journalctl -u myapp -o cat | logslice --level error
```

With `journalctl`, `-o cat` prints the bare message, so this works when your service itself logs in
the format above. The other journalctl output modes prefix host and unit names, which `logslice`
does not parse.

Timestamps are compared as strings, so `--since`/`--until` accept any prefix of an RFC3339 UTC
timestamp. `--since` is inclusive, `--until` is exclusive.

Exit codes: `0` matches found, `1` no matches, `2` usage or I/O error.

## Build

```bash
cargo build --release
cargo test
docker build -t logslice .
```

## License

MIT © Lazy Ants
