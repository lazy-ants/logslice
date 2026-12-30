use crate::level::Level;

/// A parsed log line: `<RFC3339-UTC timestamp> <LEVEL> <message>`.
#[derive(Debug, PartialEq, Eq)]
pub struct Entry<'a> {
    pub timestamp: &'a str,
    /// `None` when no known level follows the timestamp; `message` is then all of the rest.
    pub level: Option<Level>,
    pub message: &'a str,
}

/// Parses a single line. Returns `None` for lines that do not start with a timestamp
/// (stack traces, blank lines, ...).
pub fn parse_line(line: &str) -> Option<Entry<'_>> {
    let (timestamp, rest) = line.split_once(' ').unwrap_or((line, ""));
    if !looks_like_timestamp(timestamp) {
        return None;
    }
    // Loggers that right-align the level write `...Z  INFO message`.
    let rest = rest.trim_start_matches(' ');
    let (word, after) = rest.split_once(' ').unwrap_or((rest, ""));
    let level = parse_level(word);
    Some(Entry {
        timestamp,
        level,
        message: if level.is_some() { after } else { rest },
    })
}

/// `INFO`, `[INFO]` or `INFO:`.
fn parse_level(word: &str) -> Option<Level> {
    let word = word.trim_end_matches(':');
    word.strip_prefix('[')
        .and_then(|w| w.strip_suffix(']'))
        .unwrap_or(word)
        .parse()
        .ok()
}

/// Brings a UTC timestamp, or a prefix of one, to a form that sorts by time as a string: without
/// the zone and the zeros that end a fraction. Otherwise `10:00:00.500Z` sorts before
/// `10:00:00Z`, because `.` is less than `Z`.
pub fn sort_key(timestamp: &str) -> &str {
    let t = strip_utc(timestamp).unwrap_or(timestamp);
    if t.contains('.') {
        t.trim_end_matches('0').trim_end_matches('.')
    } else {
        t
    }
}

/// Whether `s` can bound a time window: a prefix of `YYYY-MM-DDTHH:MM:SS.fff`, with an optional
/// UTC zone once it has minutes.
pub fn is_bound(s: &str) -> bool {
    const SHAPE: &[u8] = b"0000-00-00T00:00:00.";
    let (body, min_len) = match strip_utc(s) {
        Some(body) => (body, "YYYY-MM-DDTHH:MM".len()),
        None => (s, 1),
    };
    body.len() >= min_len
        && body
            .bytes()
            .enumerate()
            .all(|(i, b)| match SHAPE.get(i).unwrap_or(&b'0') {
                b'0' => b.is_ascii_digit(),
                separator => b == *separator,
            })
}

fn strip_utc(timestamp: &str) -> Option<&str> {
    timestamp
        .strip_suffix(['Z', 'z'])
        .or_else(|| timestamp.strip_suffix("+00:00"))
}

/// Cheap structural check for `YYYY-MM-DDTHH:MM:SS...`; enough because
/// filtering compares timestamps lexicographically (see `sort_key`).
fn looks_like_timestamp(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 19
        && b[4] == b'-'
        && b[7] == b'-'
        && b[10] == b'T'
        && b[13] == b':'
        && b[16] == b':'
        && b[..4].iter().all(u8::is_ascii_digit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_line() {
        let e = parse_line("2026-12-01T10:00:00Z ERROR db connection lost").unwrap();
        assert_eq!(e.timestamp, "2026-12-01T10:00:00Z");
        assert_eq!(e.level, Some(Level::Error));
        assert_eq!(e.message, "db connection lost");
    }

    #[test]
    fn allows_empty_message() {
        let e = parse_line("2026-12-01T10:00:00Z INFO").unwrap();
        assert_eq!(e.message, "");
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_line("").is_none());
        assert!(parse_line("    at com.example.Foo.bar(Foo.java:42)").is_none());
        assert!(parse_line("2026-12-01 10:00:00 INFO wrong separator").is_none());
    }

    #[test]
    fn a_line_with_a_timestamp_is_an_entry_even_without_a_level() {
        for (line, message) in [
            ("2026-12-01T10:00:00Z NOPE message", "NOPE message"),
            ("2026-12-01T10:00:00Z started", "started"),
            ("2026-12-01T10:00:00Z", ""),
        ] {
            let e = parse_line(line).unwrap();
            assert_eq!((e.level, e.message), (None, message), "{line}");
        }
    }

    #[test]
    fn accepts_a_right_aligned_level() {
        let e = parse_line("2026-12-01T10:00:00Z  INFO started").unwrap();
        assert_eq!(e.level, Some(Level::Info));
        assert_eq!(e.message, "started");
    }

    #[test]
    fn accepts_a_level_in_brackets_or_with_a_colon() {
        for level in ["[WARN]", "WARN:", "[WARN]:"] {
            let line = format!("2026-12-01T10:00:00Z {level} slow");
            let e = parse_line(&line).unwrap();
            assert_eq!((e.level, e.message), (Some(Level::Warn), "slow"), "{level}");
        }
    }

    #[test]
    fn sort_key_orders_fractions_by_time() {
        assert!(sort_key("2026-12-01T10:00:00.500Z") > sort_key("2026-12-01T10:00:00Z"));
        assert!(sort_key("2026-12-01T10:00:00.500Z") < sort_key("2026-12-01T10:00:01Z"));
        for same in [
            "2026-12-01T10:00:00",
            "2026-12-01T10:00:00.000Z",
            "2026-12-01T10:00:00+00:00",
        ] {
            assert_eq!(sort_key(same), sort_key("2026-12-01T10:00:00Z"));
        }
        assert_eq!(sort_key("2026-12-01T10:00"), "2026-12-01T10:00");
    }

    #[test]
    fn bounds_are_prefixes_of_a_utc_timestamp() {
        for ok in [
            "2026",
            "2026-12-01",
            "2026-12-01T10:00",
            "2026-12-01T10:00Z",
            "2026-12-01T10:00:00.25Z",
            "2026-12-01T10:00:00+00:00",
        ] {
            assert!(is_bound(ok), "{ok}");
        }
        for bad in [
            "",
            "Z",
            "yesterday",
            "10:00",
            "2026-12-01 10:00",
            "2026-12-01Z",
            "2026-12-01T10:00:00+02:00",
            "2026-12-01T10:00:00.5x",
        ] {
            assert!(!is_bound(bad), "{bad}");
        }
    }
}
