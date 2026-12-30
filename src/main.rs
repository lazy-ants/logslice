use std::fs::File;
use std::io::{self, BufReader, BufWriter};
use std::process::ExitCode;

use logslice::filter::Filter;
use logslice::parser::is_bound;
use logslice::slice;

const USAGE: &str =
    "usage: logslice [--level LEVEL] [--since TS] [--until TS] [--contains TEXT] [FILE]...

Reads the files in the order given, and stdin for \"-\" or when there is no FILE. Exit code: 0 matches found, 1 no matches, 2 usage error.";

fn parse_args(args: &[String]) -> Result<(Filter, Vec<String>), String> {
    let mut filter = Filter::default();
    let mut files = Vec::new();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = |name: &str| it.next().cloned().ok_or(format!("{name} requires a value"));
        match arg.as_str() {
            "--level" => filter.min_level = Some(value("--level")?.parse()?),
            "--since" => filter.since = Some(bound("--since", value("--since")?)?),
            "--until" => filter.until = Some(bound("--until", value("--until")?)?),
            "--contains" => filter.contains = Some(value("--contains")?),
            "-h" | "--help" => return Err(String::new()),
            s if s.starts_with("--") => return Err(format!("unknown option {s}")),
            s => files.push(s.to_string()),
        }
    }
    Ok((filter, files))
}

fn bound(name: &str, value: String) -> Result<String, String> {
    if is_bound(&value) {
        Ok(value)
    } else {
        Err(format!(
            "{name}: expected a UTC timestamp or the start of one, like 2026-12-01T10:00, got \"{value}\""
        ))
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (filter, mut files) = match parse_args(&args) {
        Ok(v) => v,
        Err(msg) => {
            if !msg.is_empty() {
                eprintln!("error: {msg}");
            }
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
                    eprintln!("error: {path}: {e}");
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
fn open(path: &str) -> io::Result<File> {
    let file = File::open(path)?;
    if file.metadata()?.is_dir() {
        return Err(io::Error::other("is a directory"));
    }
    Ok(file)
}
