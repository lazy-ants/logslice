use std::borrow::Cow;

use crate::level::Level;

/// A parsed log line: `<RFC3339 timestamp> <LEVEL> <message>`.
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

/// Brings a timestamp, or a prefix of one, to a form that sorts by time as a string: in UTC,
/// without the zone and the zeros that end a fraction. Otherwise `10:00:00.500Z` sorts before
/// `10:00:00Z`, because `.` is less than `Z`.
pub fn sort_key(timestamp: &str) -> Cow<'_, str> {
    match split_zone(timestamp) {
        Some((local, offset)) if offset != 0 => match to_utc(local, offset) {
            Some(utc) => Cow::Owned(trim_fraction(&utc).to_string()),
            None => Cow::Borrowed(trim_fraction(local)),
        },
        Some((utc, _)) => Cow::Borrowed(trim_fraction(utc)),
        None => Cow::Borrowed(trim_fraction(timestamp)),
    }
}

fn trim_fraction(t: &str) -> &str {
    if t.contains('.') {
        t.trim_end_matches('0').trim_end_matches('.')
    } else {
        t
    }
}

/// Whether `s` can bound a time window: a prefix of `YYYY-MM-DDTHH:MM:SS.fff`, with an optional
/// zone once it has minutes.
pub fn is_bound(s: &str) -> bool {
    const SHAPE: &[u8] = b"0000-00-00T00:00:00.";
    let (body, min_len) = match split_zone(s) {
        Some((body, _)) => (body, MINUTES),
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

/// Length of `YYYY-MM-DDTHH:MM`.
const MINUTES: usize = 16;

/// Splits off `Z` or `+HH:MM` and returns the offset from UTC in minutes.
fn split_zone(timestamp: &str) -> Option<(&str, i64)> {
    if let Some(utc) = timestamp.strip_suffix(['Z', 'z']) {
        return Some((utc, 0));
    }
    let (local, zone) = timestamp.split_at_checked(timestamp.len().checked_sub(6)?)?;
    let (sign, zone) = match zone.split_at_checked(1)? {
        ("+", zone) => (1, zone),
        ("-", zone) => (-1, zone),
        _ => return None,
    };
    let (hours, minutes) = zone.split_once(':')?;
    let (hours, minutes) = (number(hours, 23)?, number(minutes, 59)?);
    Some((local, sign * (hours * 60 + minutes)))
}

/// Two digits, at most `max`.
fn number(s: &str, max: i64) -> Option<i64> {
    let digits = s.len() == 2 && s.bytes().all(|b| b.is_ascii_digit());
    s.parse().ok().filter(|n| digits && *n <= max)
}

/// Shifts `YYYY-MM-DDTHH:MM...` by the offset and leaves the seconds as they are.
fn to_utc(local: &str, offset: i64) -> Option<String> {
    let (minutes, seconds) = local.split_at_checked(MINUTES)?;
    let (date, time) = minutes.split_once('T')?;
    let (year, month_day) = date.split_once('-')?;
    let (month, day) = month_day.split_once('-')?;
    let (hour, minute) = time.split_once(':')?;
    let days = days_from_civil(year.parse().ok()?, number(month, 12)?, number(day, 31)?);
    let total = (days * 24 + number(hour, 23)?) * 60 + number(minute, 59)? - offset;
    let (year, month, day) = civil_from_days(total.div_euclid(24 * 60));
    let time = total.rem_euclid(24 * 60);
    (0..=9999).contains(&year).then(|| {
        format!(
            "{year:04}-{month:02}-{day:02}T{:02}:{:02}{seconds}",
            time / 60,
            time % 60
        )
    })
}

/// Days from 0000-03-01 in the Gregorian calendar. Years start in March here, which puts the
/// leap day at the end.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = year - i64::from(month <= 2);
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    year * 365 + year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400) + day_of_year
}

/// The inverse of `days_from_civil`.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let era = days.div_euclid(146_097);
    let day = days.rem_euclid(146_097);
    let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
    let day_of_year = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    (era * 400 + year + i64::from(month <= 2), month, day)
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
    fn sort_key_converts_offsets_to_utc() {
        for (local, utc) in [
            ("2026-12-01T12:30:00+02:00", "2026-12-01T10:30:00"),
            ("2026-12-01T12:30:00.250-05:30", "2026-12-01T18:00:00.25"),
            ("2027-01-01T00:30:00+01:00", "2026-12-31T23:30:00"),
            ("2028-02-28T23:00:00-02:00", "2028-02-29T01:00:00"),
            ("2100-03-01T00:00:00+00:01", "2100-02-28T23:59:00"),
            ("2026-12-01T12:30+02:00", "2026-12-01T10:30"),
        ] {
            assert_eq!(sort_key(local), utc, "{local}");
        }
        // Not a date, so there is nothing to convert.
        assert_eq!(sort_key("2026-99-01T10:00:00+02:00"), "2026-99-01T10:00:00");
    }

    #[test]
    fn every_day_of_800_years_survives_the_conversion() {
        let first = days_from_civil(1600, 1, 1);
        let mut previous = (1599, 12, 31);
        for days in first..first + 2 * 146_097 {
            let date = civil_from_days(days);
            assert_eq!(days_from_civil(date.0, date.1, date.2), days);
            assert!(date > previous, "{date:?} after {previous:?}");
            previous = date;
        }
        assert_eq!(previous, (2399, 12, 31));
    }

    #[test]
    fn bounds_are_prefixes_of_a_timestamp() {
        for ok in [
            "2026",
            "2026-12-01",
            "2026-12-01T10:00",
            "2026-12-01T10:00Z",
            "2026-12-01T10:00:00.25Z",
            "2026-12-01T10:00:00+00:00",
            "2026-12-01T10:00-05:30",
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
            "2026-12-01T10:00:00+24:00",
            "2026-12-01T10:00:00+2:00",
            "2026-12-01+02:00",
            "é+02:00",
            "2026-12-01T10:00:00.5x",
        ] {
            assert!(!is_bound(bad), "{bad}");
        }
    }
}
