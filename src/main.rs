use std::fs::File;
use std::io::{self, BufReader, BufWriter};
use std::process::ExitCode;

use logslice::filter::Filter;
use logslice::parser::is_bound;
use logslice::slice;

const USAGE: &str =
    "usage: logslice [--level LEVEL] [--since TS] [--until TS] [--contains TEXT] [FILE]

Reads stdin when FILE is omitted. Exit code: 0 matches found, 1 no matches, 2 usage error.";

fn parse_args(args: &[String]) -> Result<(Filter, Option<String>), String> {
    let mut filter = Filter::default();
    let mut file = None;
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
            s => file = Some(s.to_string()),
        }
    }
    Ok((filter, file))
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
    let (filter, file) = match parse_args(&args) {
        Ok(v) => v,
        Err(msg) => {
            if !msg.is_empty() {
                eprintln!("error: {msg}");
            }
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };

    let stdout = BufWriter::new(io::stdout().lock());
    let result = match file {
        Some(path) => match File::open(&path) {
            Ok(f) => slice(BufReader::new(f), stdout, &filter),
            Err(e) => {
                eprintln!("error: {path}: {e}");
                return ExitCode::from(2);
            }
        },
        None => slice(io::stdin().lock(), stdout, &filter),
    };

    match result {
        Ok(0) => ExitCode::from(1),
        Ok(_) => ExitCode::SUCCESS,
        // The reader has what it wanted, as in `logslice app.log | head`.
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}
