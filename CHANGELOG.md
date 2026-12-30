# Changelog

## 0.2.0

Some logs now give a different result than with 0.1.0:

- Every file on the command line is read, in the order given. Only the last one was, without a
  warning. `-` is stdin. A file that cannot be read is reported, the others are still filtered and
  the exit code is 2.
- A line with a timestamp but no known level is an entry of its own. It was taken for a continuation
  of the entry before it, so it showed up under `--level error`.
- Timestamps with an offset, such as `+02:00`, are converted to UTC for `--since` and `--until`, which
  can have an offset too.
- Timestamps with a fraction of a second fall on the right side of the time window.
- `--since` and `--until` that are not timestamps are a usage error.

Also new:

- Levels `TRACE`, `NOTICE`, `FATAL`, `ALERT`, `PANIC` and `EMERG`, right-aligned levels, `[INFO]` and
  `INFO:`.
- `--version`, and binaries for Linux, macOS and Windows with every release.
- `--help` prints to stdout and succeeds.
- Lines and file names that are not valid UTF-8 no longer stop the program.
- A failed write is reported, and a closed pipe, as in `logslice app.log | head`, is not an error.

## 0.1.0

First release.
