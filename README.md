# logslice

[![CI](https://github.com/lazy-ants/logslice/actions/workflows/ci.yml/badge.svg)](https://github.com/lazy-ants/logslice/actions/workflows/ci.yml) [![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

Filter log files by level, time window and substring. Zero dependencies, written in Rust.

Expected line format: `<RFC3339 timestamp> <LEVEL> <message>`. Lines that do not
start with a timestamp (for example stack traces) are kept together with the entry they follow. A line
with a timestamp but no known level is an entry of its own, which `--level` leaves out.

Levels, from least to most severe: `TRACE`, `DEBUG`, `INFO`, `NOTICE`, `WARN` (`WARNING`),
`ERROR` (`ERR`), `FATAL` (`CRITICAL`, `CRIT`, `ALERT`, `PANIC`, `EMERG`, `EMERGENCY`), in any case.
The level can also be written as `[INFO]` or `INFO:`.

```bash
logslice --level warn app.log
logslice --level error app.log.1 app.log
logslice --since 2026-12-01T10:00 --until 2026-12-01T11:00 --contains timeout app.log
journalctl -u myapp -o cat | logslice --level error
```

With `journalctl`, `-o cat` prints the bare message, so this works when your service itself logs in
the format above. The other journalctl output modes prefix host and unit names, which `logslice`
does not parse.

Several files are read in the order given; their entries are not merged by time. `-` stands for
stdin, which is also read when no file is given. A file that cannot be read is reported and the
others are still filtered, but the exit code is then `2`. Put
`--` before a file name that starts with a dash.

`--since`/`--until` accept an RFC3339 timestamp or any prefix of one, such as `2026-12-01`; anything
else is a usage error. `--since` is inclusive, `--until` is exclusive. Both are in UTC unless they end
in an offset, as in `2026-12-01T10:00+02:00`. Offsets in the log are converted for the comparison and
printed as they were.

Exit codes: `0` matches found, `1` no matches, `2` usage or I/O error.

## Install

Download a binary for Linux, macOS or Windows from the
[releases](https://github.com/lazy-ants/logslice/releases), or build it with Rust:

```bash
cargo install --locked --git https://github.com/lazy-ants/logslice
```

## Build

```bash
cargo build --release
cargo test
docker build -t logslice .
```

## License

MIT © Lazy Ants
