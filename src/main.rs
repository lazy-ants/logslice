use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Write};
use std::process::ExitCode;

use logslice::filter::Filter;
use logslice::parser::is_bound;
use logslice::slice;

const USAGE: &str =
    "usage: logslice [--level LEVEL] [--since TS] [--until TS] [--contains TEXT] [FILE]...
       logslice --help | --version

Reads the files in the order given, and stdin for \"-\" or when there is no FILE.
Exit code: 0 matches found, 1 no matches, 2 usage or I/O error.";

enum Command {
    Help,
    Version,
    Slice(Filter, Vec<OsString>),
}

fn parse_args(args: impl Iterator<Item = OsString>) -> Result<Command, String> {
    let mut filter = Filter::default();
    let mut files = Vec::new();
    let mut it = args;
    while let Some(arg) = it.next() {
        let mut value = |name: &str| {
            it.next()
                .ok_or(format!("{name} requires a value"))?
                .into_string()
                .map_err(|v| format!("{name}: {} is not valid UTF-8", v.display()))
        };
        match arg.to_str() {
            Some("--level") => filter.min_level = Some(value("--level")?.parse()?),
            Some("--since") => filter.since = Some(bound("--since", value("--since")?)?),
            Some("--until") => filter.until = Some(bound("--until", value("--until")?)?),
            Some("--contains") => filter.contains = Some(value("--contains")?),
            Some("-h" | "--help") => return Ok(Command::Help),
            Some("-V" | "--version") => return Ok(Command::Version),
            Some("--") => files.extend(it.by_ref()),
            Some(s) if s.starts_with('-') && s != "-" => return Err(format!("unknown option {s}")),
            // A file name does not have to be valid UTF-8.
            _ => files.push(arg),
        }
    }
    Ok(Command::Slice(filter, files))
}

fn bound(name: &str, value: String) -> Result<String, String> {
    if is_bound(&value) {
        Ok(value)
    } else {
        Err(format!(
            "{name}: expected a timestamp or the start of one, like 2026-12-01T10:00, got \"{value}\""
        ))
    }
}

fn print(text: &str) -> ExitCode {
    // Not `println!`, which panics when the reader has gone.
    let _ = writeln!(io::stdout(), "{text}");
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let (filter, mut files) = match parse_args(std::env::args_os().skip(1)) {
        Ok(Command::Slice(filter, files)) => (filter, files),
        Ok(Command::Help) => return print(USAGE),
        Ok(Command::Version) => return print(concat!("logslice ", env!("CARGO_PKG_VERSION"))),
        Err(msg) => {
            eprintln!("error: {msg}");
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };

    if files.is_empty() {
        files.push("-".into());
    }

    let mut stdout = BufWriter::new(io::stdout().lock());
    let mut matched = 0;
    let mut unreadable = false;
    for path in &files {
        let result = if path == "-" {
            slice(io::stdin().lock(), &mut stdout, &filter)
        } else {
            match open(path) {
                Ok(f) => slice(BufReader::new(f), &mut stdout, &filter),
                Err(e) => {
                    // The other files are still worth reading; the exit code tells.
                    eprintln!("error: {}: {e}", path.display());
                    unreadable = true;
                    continue;
                }
            }
        };
        match result {
            Ok(n) => matched += n,
            // The reader has what it wanted, as in `logslice app.log | head`.
            Err(e) if e.kind() == io::ErrorKind::BrokenPipe => return ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
        }
    }

    if unreadable {
        ExitCode::from(2)
    } else if matched == 0 {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

/// Opens a file for reading. Unix opens a directory too and only fails to read it.
fn open(path: &OsStr) -> io::Result<File> {
    let file = File::open(path)?;
    if file.metadata()?.is_dir() {
        return Err(io::Error::other("is a directory"));
    }
    Ok(file)
}
