//! Library part of `logslice`: parsing and filtering of log lines.

pub mod filter;
pub mod level;
pub mod parser;

use std::io::{self, BufRead, Write};

use filter::Filter;

/// Copies matching lines from `input` to `output` and returns how many matched.
/// Continuation lines (stack traces) following a matching entry are kept so
/// context is not lost.
pub fn slice<R: BufRead, W: Write>(input: R, mut output: W, filter: &Filter) -> io::Result<usize> {
    let mut matched = 0;
    let mut in_match = false;
    for line in input.lines() {
        let line = line?;
        match parser::parse_line(&line) {
            Some(entry) => {
                in_match = filter.matches(&entry);
                if in_match {
                    matched += 1;
                    writeln!(output, "{line}")?;
                }
            }
            None if in_match => writeln!(output, "{line}")?,
            None => {}
        }
    }
    Ok(matched)
}
