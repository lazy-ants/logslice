use crate::level::Level;
use crate::parser::{sort_key, Entry};

/// Criteria an entry must satisfy. All set criteria are ANDed.
#[derive(Debug, Default, Clone)]
pub struct Filter {
    pub min_level: Option<Level>,
    /// Inclusive lower bound (RFC3339 prefix, UTC unless it has an offset, e.g. `2026-12-01T10:00`).
    pub since: Option<String>,
    /// Exclusive upper bound.
    pub until: Option<String>,
    pub contains: Option<String>,
}

impl Filter {
    pub fn matches(&self, e: &Entry<'_>) -> bool {
        if let Some(min) = self.min_level {
            // `None`, an unknown level, is less than any other.
            if e.level < Some(min) {
                return false;
            }
        }
        if let Some(since) = &self.since {
            if sort_key(e.timestamp) < sort_key(since) {
                return false;
            }
        }
        if let Some(until) = &self.until {
            if sort_key(e.timestamp) >= sort_key(until) {
                return false;
            }
        }
        if let Some(needle) = &self.contains {
            if !e.message.contains(needle.as_str()) {
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_line;

    fn entry(line: &str) -> Entry<'_> {
        parse_line(line).unwrap()
    }

    #[test]
    fn empty_filter_matches_everything() {
        assert!(Filter::default().matches(&entry("2026-12-01T10:00:00Z DEBUG x")));
    }

    #[test]
    fn min_level_excludes_lower() {
        let f = Filter {
            min_level: Some(Level::Warn),
            ..Default::default()
        };
        assert!(!f.matches(&entry("2026-12-01T10:00:00Z INFO x")));
        assert!(f.matches(&entry("2026-12-01T10:00:00Z WARN x")));
        assert!(f.matches(&entry("2026-12-01T10:00:00Z ERROR x")));
    }

    #[test]
    fn time_window_is_since_inclusive_until_exclusive() {
        let f = Filter {
            since: Some("2026-12-01T10:00:00Z".into()),
            until: Some("2026-12-01T11:00:00Z".into()),
            ..Default::default()
        };
        assert!(!f.matches(&entry("2026-12-01T09:59:59Z INFO x")));
        assert!(f.matches(&entry("2026-12-01T10:00:00Z INFO x")));
        assert!(f.matches(&entry("2026-12-01T10:59:59Z INFO x")));
        assert!(!f.matches(&entry("2026-12-01T11:00:00Z INFO x")));
    }

    #[test]
    fn contains_checks_message_only() {
        let f = Filter {
            contains: Some("timeout".into()),
            ..Default::default()
        };
        assert!(f.matches(&entry("2026-12-01T10:00:00Z ERROR upstream timeout")));
        assert!(!f.matches(&entry("2026-12-01T10:00:00Z ERROR refused")));
    }

    #[test]
    fn fractions_of_a_second_fall_on_the_right_side_of_the_window() {
        let f = Filter {
            since: Some("2026-12-01T10:00:00Z".into()),
            until: Some("2026-12-01T11:00:00Z".into()),
            ..Default::default()
        };
        assert!(f.matches(&entry("2026-12-01T10:00:00.500Z INFO x")));
        assert!(f.matches(&entry("2026-12-01T10:59:59.999Z INFO x")));
        assert!(!f.matches(&entry("2026-12-01T11:00:00.001Z INFO x")));
    }
}
