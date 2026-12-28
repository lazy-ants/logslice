use std::io::Write;
use std::process::{Command, Stdio};

const SAMPLE: &str = "\
2026-12-01T10:00:00Z INFO service started
2026-12-01T10:05:00Z ERROR upstream timeout
    at proxy.rs:42
    at main.rs:7
2026-12-01T10:06:00Z DEBUG heartbeat
2026-12-01T11:00:00Z WARN slow response
";

fn run(args: &[&str], input: &str) -> (String, i32) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_logslice"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    (
        String::from_utf8(out.stdout).unwrap(),
        out.status.code().unwrap(),
    )
}

#[test]
fn keeps_stack_trace_of_matching_entry() {
    let (out, code) = run(&["--level", "error"], SAMPLE);
    assert_eq!(code, 0);
    assert_eq!(out.lines().count(), 3);
    assert!(out.contains("at proxy.rs:42"));
    assert!(!out.contains("heartbeat"));
}

#[test]
fn time_window_and_contains() {
    let (out, _) = run(
        &[
            "--since",
            "2026-12-01T10:05",
            "--until",
            "2026-12-01T11:00",
            "--contains",
            "heartbeat",
        ],
        SAMPLE,
    );
    assert_eq!(out.trim(), "2026-12-01T10:06:00Z DEBUG heartbeat");
}

#[test]
fn exit_one_when_nothing_matches_and_two_on_bad_args() {
    assert_eq!(run(&["--contains", "nope"], SAMPLE).1, 1);
    assert_eq!(run(&["--level", "verbose"], SAMPLE).1, 2);
    assert_eq!(run(&["--bogus"], SAMPLE).1, 2);
    assert_eq!(run(&["--since", "yesterday"], SAMPLE).1, 2);
    assert_eq!(run(&["--until", "2026-12-01 11:00"], SAMPLE).1, 2);
}

#[test]
fn fatal_is_kept_and_trace_is_not_taken_for_a_stack_trace() {
    let input = "\
2026-12-01T10:00:00Z FATAL out of memory
2026-12-01T10:00:01Z ERROR refused
2026-12-01T10:00:02Z TRACE noise
";
    let (out, _) = run(&["--level", "error"], input);
    assert!(out.contains("out of memory"));
    assert!(out.contains("refused"));
    assert!(!out.contains("noise"));
}

#[test]
fn a_closed_output_pipe_is_not_an_error() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_logslice"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    // Fails once the child has exited, which is what this test is about.
    let _ = child
        .stdin
        .take()
        .unwrap()
        .write_all(SAMPLE.repeat(1000).as_bytes());
    let out = child.wait_with_output().unwrap();
    assert_eq!(String::from_utf8(out.stderr).unwrap(), "");
    assert_eq!(out.status.code(), Some(0));
}
