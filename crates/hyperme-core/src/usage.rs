//! The numbers Insights counts (specs/235-insights): what a dictation adds to the day's totals,
//! and the outcomes a command can end with. Numbers only; no text is kept (R-1).

use time::Date;

/// One local day's totals (R-1), as the history store keeps them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UsageDay {
    pub day: Date,
    pub dictations: u64,
    pub words: u64,
    pub speaking_ms: u64,
    pub replacements: u64,
    pub cleanup_words: u64,
    /// Commands by outcome, in [`CommandOutcome::ALL`] order.
    pub commands: [u64; 6],
    pub questions: u64,
}

/// How a voice command ended (spec 27, R-28), in the order and words of the Commands page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CommandOutcome {
    Done,
    Confirmed,
    Dropped,
    Undone,
    Failed,
    /// The deadline of spec 27, R-20, kept apart from `Failed`.
    TookTooLong,
}

impl CommandOutcome {
    /// Every outcome, in display order: the index is the outcome's place in a day's counts.
    pub const ALL: [CommandOutcome; 6] = [
        CommandOutcome::Done,
        CommandOutcome::Confirmed,
        CommandOutcome::Dropped,
        CommandOutcome::Undone,
        CommandOutcome::Failed,
        CommandOutcome::TookTooLong,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CommandOutcome::Done => "Done",
            CommandOutcome::Confirmed => "Confirmed",
            CommandOutcome::Dropped => "Dropped",
            CommandOutcome::Undone => "Undone",
            CommandOutcome::Failed => "Failed",
            CommandOutcome::TookTooLong => "Took too long",
        }
    }

    /// The outcome's place in [`ALL`](Self::ALL).
    pub fn index(self) -> usize {
        self as usize
    }
}

/// Milliseconds of audio in `samples` mono samples at `rate` per second.
pub fn speaking_ms(samples: u64, rate: u32) -> u64 {
    if rate == 0 {
        return 0;
    }
    samples * 1000 / u64::from(rate)
}

/// The longest pair of texts whose words are compared one by one; past it, only the
/// difference in length is counted, so a runaway dictation never costs a quadratic table.
const MAX_CELLS: usize = 4_000_000;

/// Words cleanup changed between the transcript and the pasted text (R-1): words removed, added
/// or replaced, by a word-level edit script. Case and punctuation alone are not a change.
pub fn words_changed(before: &str, after: &str) -> u64 {
    let a = words(before);
    let b = words(after);
    // The common head and tail need no table.
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[head..], &b[head..]);
    let tail = a
        .iter()
        .rev()
        .zip(b.iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (a, b) = (&a[..a.len() - tail], &b[..b.len() - tail]);
    if a.is_empty() || b.is_empty() || a.len().saturating_mul(b.len()) > MAX_CELLS {
        return a.len().max(b.len()) as u64;
    }
    // A replacement counts once: changed = longer - longest common subsequence.
    let mut row = vec![0u32; b.len() + 1];
    for x in a {
        let mut diagonal = 0;
        for (j, y) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = if x == y {
                diagonal + 1
            } else {
                above.max(row[j])
            };
            diagonal = above;
        }
    }
    (a.len().max(b.len()) - row[b.len()] as usize) as u64
}

/// Lower-case words with punctuation stripped; a token of punctuation alone is dropped.
fn words(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|w| {
            w.chars()
                .filter(|c| c.is_alphanumeric())
                .flat_map(char::to_lowercase)
                .collect::<String>()
        })
        .filter(|w| !w.is_empty())
        .collect()
}
