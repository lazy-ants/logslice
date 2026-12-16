use crate::level::Level;

/// A parsed log line: `<RFC3339-UTC timestamp> <LEVEL> <message>`.
#[derive(Debug, PartialEq, Eq)]
pub struct Entry<'a> {
    pub timestamp: &'a str,
    pub level: Level,
    pub message: &'a str,
}

/// Parses a single line. Returns `None` for lines that do not match the format
/// (stack traces, blank lines, ...).
pub fn parse_line(line: &str) -> Option<Entry<'_>> {
    let mut parts = line.splitn(3, ' ');
    let timestamp = parts.next()?;
    let level = parts.next()?.parse().ok()?;
    let message = parts.next().unwrap_or("");
    if !looks_like_timestamp(timestamp) {
        return None;
    }
    Some(Entry {
        timestamp,
        level,
        message,
    })
}

/// Cheap structural check for `YYYY-MM-DDTHH:MM:SS...`; enough because
/// filtering compares timestamps lexicographically.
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
        assert_eq!(e.level, Level::Error);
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
        assert!(parse_line("2026-12-01T10:00:00Z NOPE message").is_none());
    }
}
