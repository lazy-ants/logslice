use std::io::{ErrorKind, Write};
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
    // The program may exit before it reads stdin, for example when an argument is wrong.
    if let Err(e) = child.stdin.take().unwrap().write_all(input.as_bytes()) {
        assert_eq!(e.kind(), ErrorKind::BrokenPipe);
    }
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
    // More than a pipe holds, so the program is sure to exit before all of it is written.
    assert_eq!(run(&["--bogus"], &SAMPLE.repeat(1000)).1, 2);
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

/// Writes `content` to a file of this test run and returns its path.
fn log_file(name: &str, content: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, content).unwrap();
    path.into_os_string().into_string().unwrap()
}

#[test]
fn reads_every_file_in_the_order_given() {
    let old = log_file(
        "order-old.log",
        "2026-12-01T10:00:00Z ERROR first\n    at old.rs:1",
    );
    let new = log_file(
        "order-new.log",
        "    at cut.rs:1\n2026-12-01T10:00:01Z ERROR second\n",
    );
    let (out, code) = run(&["--level", "error", &old, "-", &new], SAMPLE);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "\
2026-12-01T10:00:00Z ERROR first
    at old.rs:1
2026-12-01T10:05:00Z ERROR upstream timeout
    at proxy.rs:42
    at main.rs:7
2026-12-01T10:00:01Z ERROR second
",
        "a line that continues nothing in its own file is left out"
    );
}

#[test]
fn a_match_in_any_file_counts() {
    let hit = log_file("any-hit.log", "2026-12-01T10:00:00Z ERROR a\n");
    let miss = log_file("any-miss.log", "2026-12-01T10:00:00Z INFO b\n");
    assert_eq!(run(&["--level", "error", &hit, &miss], "").1, 0);
    assert_eq!(run(&["--level", "error", &miss, &miss], "").1, 1);
}

#[test]
fn an_unreadable_file_does_not_hide_the_others() {
    let good = log_file("good.log", "2026-12-01T10:00:00Z ERROR a\n");
    let directory = env!("CARGO_TARGET_TMPDIR");
    let missing = format!("{directory}/missing.log");
    let (out, code) = run(&[&missing, directory, &good], "");
    assert_eq!(out, "2026-12-01T10:00:00Z ERROR a\n");
    assert_eq!(code, 2);
}

#[test]
fn help_goes_to_stdout_and_succeeds() {
    for flag in ["-h", "--help"] {
        let (out, code) = run(&[flag], "");
        assert!(out.starts_with("usage: logslice"), "{flag}");
        assert_eq!(code, 0, "{flag}");
    }
}

#[test]
fn a_dash_starts_an_option_unless_it_follows_two_dashes() {
    let stderr = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_logslice"))
            .args(args)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        String::from_utf8(out.stderr).unwrap()
    };
    assert!(stderr(&["-l", "error"]).starts_with("error: unknown option -l"));
    assert!(stderr(&["--", "-no-such-file"]).starts_with("error: -no-such-file: "));
}

#[cfg(unix)]
#[test]
fn arguments_that_are_not_utf8_do_not_panic() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let latin1 = OsStr::from_bytes(b"caf\xe9.log");
    for args in [&[latin1][..], &[OsStr::new("--contains"), latin1]] {
        let out = Command::new(env!("CARGO_BIN_EXE_logslice"))
            .args(args)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(out.stderr.starts_with(b"error: "), "{args:?}");
    }
}

#[test]
fn an_entry_without_a_level_does_not_continue_the_one_before() {
    let input = "\
2026-12-01T10:00:00Z ERROR refused
    at proxy.rs:42
2026-12-01T10:00:01Z listening on :8080
    port 8080
";
    let (out, _) = run(&["--level", "error"], input);
    assert!(out.contains("proxy.rs"));
    assert!(!out.contains("8080"));
    let (out, _) = run(&["--contains", "listening"], input);
    assert_eq!(out.lines().count(), 2, "it can be found by its text");
}

#[test]
fn offsets_are_taken_into_account() {
    let input = "\
2026-12-01T12:30:00+02:00 INFO inside
2026-12-01T10:30:00+02:00 INFO outside
";
    for (since, until) in [
        ("2026-12-01T10:00", "2026-12-01T11:00"),
        ("2026-12-01T12:00+02:00", "2026-12-01T05:00-06:00"),
    ] {
        let (out, _) = run(&["--since", since, "--until", until], input);
        assert_eq!(out, "2026-12-01T12:30:00+02:00 INFO inside\n", "{since}");
    }
}

#[test]
fn version_is_the_one_of_the_package() {
    let expected = format!("logslice {}\n", env!("CARGO_PKG_VERSION"));
    assert_eq!(run(&["--version"], ""), (expected.clone(), 0));
    assert_eq!(run(&["-V"], ""), (expected, 0));
}
