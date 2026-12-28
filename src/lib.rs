//! Library part of `logslice`: parsing and filtering of log lines.

pub mod filter;
pub mod level;
pub mod parser;

use std::io::{self, BufRead, Write};

use filter::Filter;

/// Copies matching lines from `input` to `output` and returns how many matched.
/// Continuation lines (stack traces) following a matching entry are kept so
/// context is not lost.
/// Lines are copied byte for byte, so they do not have to be valid UTF-8.
pub fn slice<R: BufRead, W: Write>(
    mut input: R,
    mut output: W,
    filter: &Filter,
) -> io::Result<usize> {
    let mut matched = 0;
    let mut in_match = false;
    let mut line = Vec::new();
    while input.read_until(b'\n', &mut line)? != 0 {
        let text = String::from_utf8_lossy(&line);
        // Any other line continues the entry before it and shares its fate.
        if let Some(entry) = parser::parse_line(text.trim_end_matches(['\r', '\n'])) {
            in_match = filter.matches(&entry);
            matched += usize::from(in_match);
        }
        if in_match {
            output.write_all(&line)?;
            if !line.ends_with(b"\n") {
                output.write_all(b"\n")?;
            }
        }
        line.clear();
    }
    // A `BufWriter` that is dropped swallows the error of its last write.
    output.flush()?;
    Ok(matched)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sliced(input: &[u8], filter: &Filter) -> (Vec<u8>, usize) {
        let mut out = Vec::new();
        let matched = slice(input, &mut out, filter).unwrap();
        (out, matched)
    }

    #[test]
    fn copies_lines_that_are_not_utf8() {
        let input = b"2026-12-01T10:00:00Z INFO caf\xe9\n\xff\xfe\n2026-12-01T10:00:01Z ERROR e\n";
        assert_eq!(
            sliced(input, &Filter::default()),
            (input.to_vec(), 2),
            "every byte is kept and reading goes on"
        );
    }

    #[test]
    fn keeps_windows_line_endings_and_ends_the_last_line() {
        let input = b"2026-12-01T10:00:00Z INFO\r\n2026-12-01T10:00:01Z INFO b";
        let (out, matched) = sliced(input, &Filter::default());
        assert_eq!(matched, 2);
        assert_eq!(
            out,
            b"2026-12-01T10:00:00Z INFO\r\n2026-12-01T10:00:01Z INFO b\n"
        );
    }

    #[test]
    fn reports_an_error_of_the_last_buffered_write() {
        struct Full;
        impl Write for Full {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::Error::other("disk full"))
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let input: &[u8] = b"2026-12-01T10:00:00Z INFO a\n";
        let out = io::BufWriter::new(Full);
        assert!(slice(input, out, &Filter::default()).is_err());
    }
}
