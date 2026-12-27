//! What the log page shows: the whole log narrowed by a filter and a search.

/// The page stays quick however long the log is.
pub const MAX_LINES: usize = 500;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Stutter,
    Wake,
    Errors,
}

impl Filter {
    pub const EVERY: [Filter; 4] = [Self::All, Self::Stutter, Self::Wake, Self::Errors];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "Alle",
            Self::Stutter => "Ruckler",
            Self::Wake => "Ton-Start",
            Self::Errors => "Fehler",
        }
    }

    /// `line` is in lower case.
    fn takes(self, line: &str) -> bool {
        let any = |words: &[&str]| words.iter().any(|w| line.contains(w));
        match self {
            Self::All => true,
            Self::Stutter => any(&["stutter"]),
            Self::Wake => any(&["wake took"]),
            Self::Errors => any(&["panic", "error", "fehl", "failed", "removed", "not closed"]),
        }
    }
}

/// The newest `MAX_LINES` lines that pass, oldest first. Every word of
/// `search` has to appear in the line, in any case.
pub fn lines(log: &str, filter: Filter, search: &str) -> String {
    let words: Vec<String> = search.split_whitespace().map(str::to_lowercase).collect();
    let mut found: Vec<&str> = log
        .lines()
        .rev()
        .filter(|line| {
            let line = line.to_lowercase();
            filter.takes(&line) && words.iter().all(|w| line.contains(w))
        })
        .take(MAX_LINES)
        .collect();
    found.reverse();
    found.join("\n")
}

#[cfg(test)]
mod tests {
    use super::{lines, Filter, MAX_LINES};

    const LOG: &str = "10:00 UTC  stutter in0 -> out1: 4 gaps\n\
        10:01 UTC  wake took 40 ms\n\
        10:02 UTC  Headset: device removed";

    #[test]
    fn filter_and_search_narrow_the_log() {
        assert_eq!(lines(LOG, Filter::All, ""), LOG);
        assert!(lines(LOG, Filter::Stutter, "").starts_with("10:00"));
        assert!(lines(LOG, Filter::Wake, "").ends_with("40 ms"));
        assert!(lines(LOG, Filter::Errors, "").contains("Headset"));
        assert!(lines(LOG, Filter::All, "HEADSET removed").starts_with("10:02"));
        assert_eq!(lines(LOG, Filter::Stutter, "headset"), "");
    }

    #[test]
    fn only_the_newest_lines_are_shown() {
        let log: Vec<String> = (0..MAX_LINES + 3).map(|n| n.to_string()).collect();
        let shown = lines(&log.join("\n"), Filter::All, "");
        assert_eq!(shown.lines().count(), MAX_LINES);
        assert!(shown.starts_with("3\n"));
    }
}
