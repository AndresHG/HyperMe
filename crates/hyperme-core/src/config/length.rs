//! The maximum length went from 120 to 300 seconds (#1233; owner, 22 December 2026). HyperMe wrote
//! the 120 into every `config.toml`, so a new default alone would reach no existing copy.

/// The setting as HyperMe wrote it up to 0.3.2.
const OLD: &str =
    "# Recording stops and is processed at this length. 5 to 600.\nmax_length_s = 120\n";
/// As it is written now, in the default config too.
const NEW: &str = "# Recording stops and is processed at this length, in seconds; the last 10 are counted down in\n# the pill. 5 to 600.\nmax_length_s = 300\n";

/// Moves a limit HyperMe wrote to 300, or `None` when there is nothing to move. The limit is
/// HyperMe's own only while it still reads 120 under the comment written with it; that comment is
/// replaced too, so a 120 chosen later is never moved. Any other value stays.
pub fn raise_max_length(text: &str) -> Option<String> {
    replaced(text, OLD, NEW)
}

/// A new config with the limit as 0.3.2 wrote it, for the rig's scenarios: the reverse move.
pub fn with_old_max_length(text: &str) -> Option<String> {
    replaced(text, NEW, OLD)
}

fn replaced(text: &str, old: &str, new: &str) -> Option<String> {
    let crlf = |lines: &str| lines.replace('\n', "\r\n");
    if text.contains(old) {
        Some(text.replacen(old, new, 1))
    } else if text.contains(&crlf(old)) {
        Some(text.replacen(&crlf(old), &crlf(new), 1))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #1233 AC-7: every released config moves to 300 once, whatever its line ending; a value
    /// someone set, and a 120 set after the move, stay.
    #[test]
    fn only_the_limit_hyperme_wrote_is_raised() {
        for before in [
            include_str!("../../tests/fixtures/config-v0.1.0.toml"),
            include_str!("../../tests/fixtures/config-v0.2.0.toml"),
            include_str!("../../tests/fixtures/config-v0.3.0.toml"),
        ] {
            for before in [before.to_owned(), before.replace('\n', "\r\n")] {
                let after = raise_max_length(&before).expect("moved");
                let path = std::path::Path::new("config.toml");
                let config = super::super::Config::parse(&after, path).unwrap();
                assert_eq!(config.dictation.max_length_s, 300);
                assert_eq!(raise_max_length(&after), None);
                // Nothing else in the file moved.
                assert_eq!(with_old_max_length(&after).as_deref(), Some(&*before));
                let chosen = after.replace("max_length_s = 300", "max_length_s = 120");
                assert_eq!(raise_max_length(&chosen), None);
                let own = before.replace("max_length_s = 120", "max_length_s = 90");
                assert_eq!(raise_max_length(&own), None);
            }
        }
        assert!(super::super::DEFAULT_CONFIG.contains(NEW));
    }
}
